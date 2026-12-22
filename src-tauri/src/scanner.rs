// src-tauri/src/scanner.rs
use crate::models::{FileEntry, ScanProgress};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone)]
pub struct ScanController {
    pub cancel: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub progress: Arc<Mutex<ScanProgress>>,
}

impl Default for ScanController {
    fn default() -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            progress: Arc::new(Mutex::new(ScanProgress {
                drive: String::new(),
                method: "walk".to_string(),
                entries_scanned: 0,
                bytes_scanned: 0,
                elapsed_ms: 0,
                is_running: false,
                is_paused: false,
                is_cancelled: false,
                current_path: String::new(),
                notice: None,
            })),
        }
    }
}

impl ScanController {
    pub fn reset(&self, drive: &str, method: &str) {
        self.cancel.store(false, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        if let Ok(mut p) = self.progress.lock() {
            p.drive = drive.to_string();
            p.method = method.to_string();
            p.entries_scanned = 0;
            p.bytes_scanned = 0;
            p.elapsed_ms = 0;
            p.is_running = true;
            p.is_paused = false;
            p.is_cancelled = false;
            p.current_path = String::new();
            p.notice = None;
        }
    }

    pub fn wait_if_paused(&self) -> bool {
        while self.paused.load(Ordering::Relaxed) {
            if self.cancel.load(Ordering::Relaxed) {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        !self.cancel.load(Ordering::Relaxed)
    }

    pub fn finish(&self, elapsed_ms: u64, cancelled: bool, notice: Option<String>) {
        if let Ok(mut p) = self.progress.lock() {
            p.elapsed_ms = elapsed_ms;
            p.is_running = false;
            p.is_paused = false;
            p.is_cancelled = cancelled;
            if notice.is_some() {
                p.notice = notice;
            }
        }
    }
}

pub struct ScanOutput {
    pub drive: String,
    pub method: String,
    pub entries: Vec<FileEntry>,
    pub total_files: u64,
    pub total_dirs: u64,
    pub total_logical_bytes: u64,
    pub total_allocated_bytes: u64,
    pub duration_ms: u64,
    pub is_partial: bool,
    pub notice: Option<String>,
}

pub fn scan_drive(drive: &str, controller: &ScanController) -> Result<ScanOutput, String> {
    let start = Instant::now();
    let clean_drive = normalize_drive(drive);

    #[cfg(windows)]
    {
        let is_ntfs = is_drive_ntfs(&clean_drive);
        let admin = crate::win_utils::is_admin();

        if is_ntfs && admin {
            controller.reset(&clean_drive, "mft");
            match scan_ntfs_mft(&clean_drive, controller, start) {
                Ok(out) => {
                    controller.finish(out.duration_ms, false, out.notice.clone());
                    return Ok(out);
                }
                Err(err) => {
                    if controller.cancel.load(Ordering::Relaxed) {
                        controller.finish(start.elapsed().as_millis() as u64, true, None);
                        return Err("Scan cancelled.".to_string());
                    }
                    // Automatic graceful fallback to tree walker per PRD R1 / Table 5
                    let notice = format!(
                        "Pembacaan MFT langsung gagal ({err}); beralih otomatis ke pejalan pohon folder."
                    );
                    controller.reset(&clean_drive, "walk");
                    if let Ok(mut p) = controller.progress.lock() {
                        p.notice = Some(notice.clone());
                    }
                    let mut out = scan_tree_walk(&clean_drive, controller, start, Some(notice))?;
                    out.is_partial = false;
                    controller.finish(out.duration_ms, false, out.notice.clone());
                    return Ok(out);
                }
            }
        } else {
            let notice = if is_ntfs && !admin {
                Some("Mode non-administrator: menggunakan pejalan pohon folder. Jalankan sebagai Administrator untuk pemindaian MFT super cepat.".to_string())
            } else {
                Some("Drive non-NTFS: menggunakan pejalan pohon folder standar.".to_string())
            };
            controller.reset(&clean_drive, "walk");
            if let Ok(mut p) = controller.progress.lock() {
                p.notice = notice.clone();
            }
            let out = scan_tree_walk(&clean_drive, controller, start, notice)?;
            controller.finish(out.duration_ms, false, out.notice.clone());
            return Ok(out);
        }
    }

    #[cfg(not(windows))]
    {
        let notice = Some("Mode Linux: menggunakan pejalan pohon folder cepat.".to_string());
        controller.reset(&clean_drive, "walk");
        let out = scan_tree_walk(&clean_drive, controller, start, notice)?;
        controller.finish(out.duration_ms, false, out.notice.clone());
        Ok(out)
    }
}

fn normalize_drive(drive: &str) -> String {
    #[cfg(windows)]
    {
        let trimmed = drive.trim().trim_end_matches('\\').trim_end_matches('/');
        if trimmed.len() == 1 {
            format!("{}:", trimmed.to_uppercase())
        } else {
            trimmed.to_uppercase()
        }
    }
    #[cfg(not(windows))]
    {
        let t = drive.trim();
        if t.is_empty() {
            "/".to_string()
        } else {
            t.to_string()
        }
    }
}

#[cfg(windows)]
fn is_drive_ntfs(drive: &str) -> bool {
    let drives = crate::win_utils::list_drives();
    drives
        .iter()
        .find(|d| d.letter.eq_ignore_ascii_case(drive))
        .map(|d| d.filesystem.eq_ignore_ascii_case("NTFS"))
        .unwrap_or(false)
}

pub fn file_ext_lower(name: &str) -> String {
    match name.rfind('.') {
        Some(idx) if idx > 0 && idx + 1 < name.len() => name[idx + 1..].to_lowercase(),
        _ => String::new(),
    }
}

// =========================================================================
// FAST TREE WALKER (fallback for non-admin, exFAT/FAT32, and Linux)
// =========================================================================

fn scan_tree_walk(
    drive: &str,
    controller: &ScanController,
    start: Instant,
    notice: Option<String>,
) -> Result<ScanOutput, String> {
    let root_str = if cfg!(windows) && drive.ends_with(':') {
        format!("{drive}\\")
    } else {
        drive.to_string()
    };
    let root = Path::new(&root_str);
    if !root.exists() {
        return Err(format!("Drive or path not found: {root_str}"));
    }

    let mut entries: Vec<FileEntry> = Vec::with_capacity(65_536);
    let mut path_to_id: HashMap<String, u64> = HashMap::with_capacity(16_384);
    let mut next_id: u64 = 1;

    let root_norm = root_str.trim_end_matches(['\\', '/']).to_string();
    let root_key = if root_norm.is_empty() { "/".to_string() } else { root_norm };
    path_to_id.insert(root_key.clone(), 1);
    entries.push(FileEntry {
        id: 1,
        parent_id: 0,
        name: root_key.clone(),
        path: root_str.clone(),
        size_logical: 0,
        size_allocated: 0,
        modified_utc: 0,
        accessed_utc: 0,
        is_dir: true,
        is_hardlink_dup: false,
        extension: String::new(),
    });
    next_id += 1;

    let mut total_files = 0u64;
    let mut total_dirs = 1u64;
    let mut total_logical = 0u64;
    let mut total_allocated = 0u64;
    let mut seen_file_ids: HashSet<u64> = HashSet::new();
    let mut skipped_errors = 0u64;

    let walker = walkdir::WalkDir::new(root)
        .follow_links(false)
        .same_file_system(true);

    for item in walker.into_iter().skip(1) {
        if !controller.wait_if_paused() {
            return Err("Scan cancelled.".to_string());
        }
        let Ok(entry) = item else {
            skipped_errors += 1;
            continue;
        };
        let path = entry.path();
        let path_str = path.to_string_lossy().to_string();
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().is_dir();

        let parent_key = path
            .parent()
            .map(|p| {
                let s = p.to_string_lossy().to_string();
                let trimmed = s.trim_end_matches(['\\', '/']).to_string();
                if trimmed.is_empty() { "/".to_string() } else { trimmed }
            })
            .unwrap_or_else(|| root_key.clone());
        let parent_id = *path_to_id.get(&parent_key).unwrap_or(&1);

        let id = next_id;
        next_id += 1;

        if is_dir {
            path_to_id.insert(
                path_str.trim_end_matches(['\\', '/']).to_string(),
                id,
            );
            total_dirs += 1;
            entries.push(FileEntry {
                id,
                parent_id,
                name,
                path: path_str,
                size_logical: 0,
                size_allocated: 0,
                modified_utc: 0,
                accessed_utc: 0,
                is_dir: true,
                is_hardlink_dup: false,
                extension: String::new(),
            });
        } else {
            let mut size_logical = 0u64;
            let mut size_allocated = 0u64;
            let modified_utc;
            let accessed_utc;
            #[cfg(unix)]
            let mut is_hardlink_dup = false;
            #[cfg(not(unix))]
            let is_hardlink_dup = false;

            let mut modified_val = 0i64;
            let mut accessed_val = 0i64;
            if let Ok(meta) = entry.metadata() {
                size_logical = meta.len();
                size_allocated = align_up(size_logical, 4096);
                if let Ok(m) = meta.modified() {
                    if let Ok(dur) = m.duration_since(std::time::UNIX_EPOCH) {
                        modified_val = dur.as_secs() as i64;
                    }
                }
                if let Ok(a) = meta.accessed() {
                    if let Ok(dur) = a.duration_since(std::time::UNIX_EPOCH) {
                        accessed_val = dur.as_secs() as i64;
                    }
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    size_allocated = meta.blocks() * 512;
                    if meta.nlink() > 1 && !seen_file_ids.insert(meta.ino()) {
                        is_hardlink_dup = true;
                    }
                }
            }
            modified_utc = modified_val;
            accessed_utc = accessed_val;
            let _ = &mut seen_file_ids;

            if !is_hardlink_dup {
                total_logical += size_logical;
                total_allocated += size_allocated;
            }
            total_files += 1;

            let extension = file_ext_lower(&name);
            entries.push(FileEntry {
                id,
                parent_id,
                name,
                path: path_str.clone(),
                size_logical,
                size_allocated,
                modified_utc,
                accessed_utc,
                is_dir: false,
                is_hardlink_dup,
                extension,
            });
        }

        if (entries.len() & 0x0FFF) == 0 {
            if let Ok(mut p) = controller.progress.lock() {
                p.entries_scanned = entries.len() as u64;
                p.bytes_scanned = total_logical;
                p.elapsed_ms = start.elapsed().as_millis() as u64;
                p.current_path = path_str_preview(entries.last().map(|e| e.path.as_str()).unwrap_or(""));
            }
        }
    }

    // Aggregate folder sizes bottom-up via topological reverse order
    aggregate_directory_sizes(&mut entries);

    let final_notice = if skipped_errors > 0 {
        let base = notice.unwrap_or_default();
        Some(format!(
            "{base} ({skipped_errors} folder/berkas sistem dilewati karena akses ditolak)."
        )
        .trim()
        .to_string())
    } else {
        notice
    };

    Ok(ScanOutput {
        drive: drive.to_string(),
        method: "walk".to_string(),
        entries,
        total_files,
        total_dirs,
        total_logical_bytes: total_logical,
        total_allocated_bytes: total_allocated,
        duration_ms: start.elapsed().as_millis() as u64,
        is_partial: false,
        notice: final_notice,
    })
}

fn path_str_preview(s: &str) -> String {
    if s.len() <= 96 {
        s.to_string()
    } else {
        format!("...{}", &s[s.len() - 90..])
    }
}

fn align_up(n: u64, align: u64) -> u64 {
    if n == 0 || align == 0 {
        return 0;
    }
    ((n + align - 1) / align) * align
}

pub fn aggregate_directory_sizes(entries: &mut [FileEntry]) {
    let id_to_idx: HashMap<u64, usize> = entries
        .iter()
        .enumerate()
        .map(|(idx, e)| (e.id, idx))
        .collect();

    // Reset dir sizes first
    for e in entries.iter_mut() {
        if e.is_dir {
            e.size_logical = 0;
            e.size_allocated = 0;
        }
    }

    // Accumulate each non-duplicate file up its parent chain
    let len = entries.len();
    for i in 0..len {
        if entries[i].is_dir || entries[i].is_hardlink_dup {
            continue;
        }
        let log = entries[i].size_logical;
        let alloc = entries[i].size_allocated;
        let mut pid = entries[i].parent_id;
        let mut guard = 0usize;
        while pid != 0 && guard < 128 {
            guard += 1;
            if let Some(&pidx) = id_to_idx.get(&pid) {
                if pidx == i {
                    break;
                }
                entries[pidx].size_logical = entries[pidx].size_logical.saturating_add(log);
                entries[pidx].size_allocated = entries[pidx].size_allocated.saturating_add(alloc);
                let next_pid = entries[pidx].parent_id;
                if next_pid == pid {
                    break;
                }
                pid = next_pid;
            } else {
                break;
            }
        }
    }
}

// =========================================================================
// NTFS $MFT DIRECT READER (Windows Admin — WizTree-class speed)
// =========================================================================

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NtfsVolumeDataBuffer {
    volume_serial_number: i64,
    number_sectors: i64,
    total_clusters: i64,
    free_clusters: i64,
    total_reserved: i64,
    bytes_per_sector: u32,
    bytes_per_cluster: u32,
    bytes_per_file_record_segment: u32,
    clusters_per_file_record_segment: u32,
    mft_valid_data_length: i64,
    mft_start_lcn: i64,
    mft2_start_lcn: i64,
    mft_zone_start: i64,
    mft_zone_end: i64,
}

#[cfg(windows)]
struct RawHandle(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for RawHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn scan_ntfs_mft(
    drive: &str,
    controller: &ScanController,
    start: Instant,
) -> Result<ScanOutput, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, SetFilePointerEx, FILE_BEGIN, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Ioctl::FSCTL_GET_NTFS_VOLUME_DATA;
    use windows_sys::Win32::System::IO::DeviceIoControl;

    let vol_path = format!("\\\\.\\{drive}");
    let vol_w: Vec<u16> = OsStr::new(&vol_path).encode_wide().chain(Some(0)).collect();
    let handle = unsafe {
        CreateFileW(
            vol_w.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(format!("Cannot open volume {vol_path} for raw MFT read"));
    }
    let handle = RawHandle(handle);

    let mut vol_data = NtfsVolumeDataBuffer::default();
    let mut bytes_returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle.0,
            FSCTL_GET_NTFS_VOLUME_DATA,
            std::ptr::null(),
            0,
            &mut vol_data as *mut _ as *mut _,
            std::mem::size_of::<NtfsVolumeDataBuffer>() as u32,
            &mut bytes_returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err("FSCTL_GET_NTFS_VOLUME_DATA failed".to_string());
    }

    let bps = vol_data.bytes_per_sector.max(512) as usize;
    let bpc = vol_data.bytes_per_cluster.max(512) as u64;
    let rec_size = vol_data.bytes_per_file_record_segment.max(1024) as usize;
    let mft_start_offset = (vol_data.mft_start_lcn as u64)
        .checked_mul(bpc)
        .ok_or("Invalid MFT start offset")?;

    // Read record 0 ($MFT) to extract $MFT's own data runs (handles fragmented $MFT!)
    let mut rec0 = vec![0u8; rec_size];
    unsafe {
        let mut new_pos = 0i64;
        if SetFilePointerEx(handle.0, mft_start_offset as i64, &mut new_pos, FILE_BEGIN) == 0 {
            return Err("Failed to seek to $MFT record 0".to_string());
        }
        let mut read = 0u32;
        if ReadFile(handle.0, rec0.as_mut_ptr(), rec_size as u32, &mut read, std::ptr::null_mut()) == 0
            || read as usize != rec_size
        {
            return Err("Failed to read $MFT record 0".to_string());
        }
    }
    if !apply_fixup(&mut rec0, bps) {
        return Err("Invalid $MFT record 0 signature or fixup".to_string());
    }
    let mft_runs = extract_mft_data_runs(&rec0).ok_or("Could not parse $MFT data runs")?;
    let total_mft_bytes = vol_data.mft_valid_data_length.max(0) as u64;
    let approx_records = total_mft_bytes / (rec_size as u64);
    if approx_records == 0 {
        return Err("Empty $MFT".to_string());
    }

    // Stream through $MFT runs in 4 MB chunks for low RAM usage and maximum NVMe throughput
    struct RawNode {
        id: u64,
        parent_id: u64,
        name: String,
        size_logical: u64,
        size_allocated: u64,
        modified_utc: i64,
        accessed_utc: i64,
        is_dir: bool,
        is_hardlink_dup: bool,
    }

    let mut nodes: HashMap<u64, RawNode> = HashMap::with_capacity((approx_records / 2).min(2_000_000) as usize);
    let mut mft_idx: u64 = 0;
    let chunk_records = (4 * 1024 * 1024) / rec_size;
    let mut chunk_buf = vec![0u8; chunk_records * rec_size];
    let mut total_files = 0u64;
    let mut total_dirs = 0u64;
    let mut total_logical = 0u64;
    let mut total_allocated = 0u64;
    let mut current_lcn: i64 = 0;
    let mut bytes_processed: u64 = 0;

    for (cluster_count, lcn_delta) in mft_runs {
        if !controller.wait_if_paused() {
            return Err("Scan cancelled.".to_string());
        }
        current_lcn = current_lcn.wrapping_add(lcn_delta);
        if lcn_delta == 0 {
            // sparse run inside $MFT
            mft_idx += (cluster_count * bpc) / (rec_size as u64);
            bytes_processed += cluster_count * bpc;
            continue;
        }
        let run_offset = (current_lcn as u64).saturating_mul(bpc);
        let run_bytes = cluster_count.saturating_mul(bpc);
        let mut run_pos = 0u64;

        unsafe {
            let mut np = 0i64;
            if SetFilePointerEx(handle.0, run_offset as i64, &mut np, FILE_BEGIN) == 0 {
                continue;
            }
        }

        while run_pos < run_bytes && bytes_processed < total_mft_bytes {
            if !controller.wait_if_paused() {
                return Err("Scan cancelled.".to_string());
            }
            let remaining = (run_bytes - run_pos).min(total_mft_bytes - bytes_processed);
            let to_read = remaining.min(chunk_buf.len() as u64) as usize;
            let aligned_read = (to_read / rec_size) * rec_size;
            if aligned_read == 0 {
                break;
            }
            let mut read = 0u32;
            let ok_r = unsafe {
                ReadFile(
                    handle.0,
                    chunk_buf.as_mut_ptr(),
                    aligned_read as u32,
                    &mut read,
                    std::ptr::null_mut(),
                )
            };
            if ok_r == 0 || read == 0 {
                break;
            }
            let recs_in_chunk = (read as usize) / rec_size;
            for r in 0..recs_in_chunk {
                let rec_id = mft_idx;
                mft_idx += 1;
                let off = r * rec_size;
                let rec = &mut chunk_buf[off..off + rec_size];
                if let Some(parsed) = parse_mft_record(rec, rec_id, bps) {
                    if parsed.is_base_record && !parsed.name.is_empty() {
                        if parsed.is_dir {
                            total_dirs += 1;
                        } else {
                            total_files += 1;
                            total_logical = total_logical.saturating_add(parsed.size_logical);
                            total_allocated = total_allocated.saturating_add(parsed.size_allocated);
                        }
                        nodes.insert(
                            rec_id,
                            RawNode {
                                id: rec_id,
                                parent_id: parsed.parent_id,
                                name: parsed.name,
                                size_logical: parsed.size_logical,
                                size_allocated: parsed.size_allocated,
                                modified_utc: parsed.modified_utc,
                                accessed_utc: parsed.accessed_utc,
                                is_dir: parsed.is_dir,
                                is_hardlink_dup: false,
                            },
                        );
                    }
                }
            }
            run_pos += read as u64;
            bytes_processed += read as u64;

            if let Ok(mut p) = controller.progress.lock() {
                p.entries_scanned = nodes.len() as u64;
                p.bytes_scanned = total_logical;
                p.elapsed_ms = start.elapsed().as_millis() as u64;
                p.current_path = format!("{drive}\\$MFT ({:.0}%)", (bytes_processed as f64 / total_mft_bytes.max(1) as f64 * 100.0).min(100.0));
            }
        }
    }

    // Reconstruct full paths using memoized parent chain lookup (root FRN = 5 on NTFS)
    let root_frn = 5u64;
    let root_str = format!("{drive}\\");
    let mut path_cache: HashMap<u64, String> = HashMap::with_capacity(total_dirs as usize + 16);
    path_cache.insert(root_frn, root_str.clone());

    let ids: Vec<u64> = nodes.keys().copied().collect();
    let mut entries: Vec<FileEntry> = Vec::with_capacity(nodes.len());

    // Pre-build parent lookup table for fast path resolution
    let dir_parents: HashMap<u64, (u64, String)> = nodes
        .iter()
        .filter(|(_, n)| n.is_dir)
        .map(|(&id, n)| (id, (n.parent_id, n.name.clone())))
        .collect();

    for id in ids {
        let n = &nodes[&id];
        if id == root_frn {
            entries.push(FileEntry {
                id: root_frn,
                parent_id: 0,
                name: drive.to_string(),
                path: root_str.clone(),
                size_logical: 0,
                size_allocated: 0,
                modified_utc: n.modified_utc,
                accessed_utc: n.accessed_utc,
                is_dir: true,
                is_hardlink_dup: false,
                extension: String::new(),
            });
            continue;
        }
        // Skip internal NTFS metadata files ($MFT, $LogFile, etc.) with id < 24 except root
        if id < 24 {
            continue;
        }

        let parent_path = resolve_ntfs_path(n.parent_id, root_frn, &root_str, &dir_parents, &mut path_cache);
        let full_path = if parent_path.ends_with('\\') {
            format!("{parent_path}{}", n.name)
        } else {
            format!("{parent_path}\\{}", n.name)
        };
        if n.is_dir {
            path_cache.entry(id).or_insert_with(|| full_path.clone());
        }
        let extension = if n.is_dir {
            String::new()
        } else {
            file_ext_lower(&n.name)
        };
        entries.push(FileEntry {
            id: n.id,
            parent_id: n.parent_id,
            name: n.name.clone(),
            path: full_path,
            size_logical: n.size_logical,
            size_allocated: n.size_allocated,
            modified_utc: n.modified_utc,
            accessed_utc: n.accessed_utc,
            is_dir: n.is_dir,
            is_hardlink_dup: n.is_hardlink_dup,
            extension,
        });
    }

    // Aggregate directory sizes from deduplicated base MFT records
    aggregate_directory_sizes(&mut entries);

    // Ensure root record holds full drive sum
    let final_files = entries.iter().filter(|e| !e.is_dir).count() as u64;
    let final_dirs = entries.iter().filter(|e| e.is_dir).count() as u64;
    let final_logical = entries
        .iter()
        .filter(|e| !e.is_dir && !e.is_hardlink_dup)
        .map(|e| e.size_logical)
        .sum();
    let final_alloc = entries
        .iter()
        .filter(|e| !e.is_dir && !e.is_hardlink_dup)
        .map(|e| e.size_allocated)
        .sum();

    let _ = (total_files, total_dirs, total_logical, total_allocated);

    Ok(ScanOutput {
        drive: drive.to_string(),
        method: "mft".to_string(),
        entries,
        total_files: final_files,
        total_dirs: final_dirs,
        total_logical_bytes: final_logical,
        total_allocated_bytes: final_alloc,
        duration_ms: start.elapsed().as_millis() as u64,
        is_partial: false,
        notice: Some("Pemindaian langsung NTFS $MFT selesai (hardlink tidak dihitung ganda).".to_string()),
    })
}

#[cfg(windows)]
fn resolve_ntfs_path(
    start_id: u64,
    root_frn: u64,
    root_str: &str,
    dir_parents: &HashMap<u64, (u64, String)>,
    cache: &mut HashMap<u64, String>,
) -> String {
    if let Some(p) = cache.get(&start_id) {
        return p.clone();
    }
    let mut chain: Vec<(u64, String)> = Vec::new();
    let mut cur = start_id;
    let mut base = root_str.to_string();
    let mut guard = 0usize;

    while cur != root_frn && guard < 128 {
        guard += 1;
        if let Some(p) = cache.get(&cur) {
            base = p.clone();
            break;
        }
        if let Some((parent, name)) = dir_parents.get(&cur) {
            chain.push((cur, name.clone()));
            if *parent == cur {
                break;
            }
            cur = *parent;
        } else {
            break;
        }
    }

    let mut acc = base;
    for (id, name) in chain.into_iter().rev() {
        if acc.ends_with('\\') {
            acc.push_str(&name);
        } else {
            acc.push('\\');
            acc.push_str(&name);
        }
        cache.insert(id, acc.clone());
    }
    acc
}

// --- Pure NTFS parsing functions (unit-testable on any OS) ---

pub fn apply_fixup(record: &mut [u8], bytes_per_sector: usize) -> bool {
    if record.len() < 48 || &record[0..4] != b"FILE" {
        return false;
    }
    let usa_offset = u16::from_le_bytes([record[4], record[5]]) as usize;
    let usa_count = u16::from_le_bytes([record[6], record[7]]) as usize;
    if usa_count < 2 || usa_offset + usa_count * 2 > record.len() {
        return false;
    }
    let usn = [record[usa_offset], record[usa_offset + 1]];
    for i in 1..usa_count {
        let sector_end = i * bytes_per_sector;
        if sector_end > record.len() || sector_end < 2 {
            break;
        }
        if record[sector_end - 2] != usn[0] || record[sector_end - 1] != usn[1] {
            return false;
        }
        record[sector_end - 2] = record[usa_offset + i * 2];
        record[sector_end - 1] = record[usa_offset + i * 2 + 1];
    }
    true
}

pub fn decode_runlist(data: &[u8]) -> Vec<(u64, i64)> {
    let mut runs = Vec::new();
    let mut idx = 0usize;
    while idx < data.len() {
        let header = data[idx];
        if header == 0 {
            break;
        }
        idx += 1;
        let len_size = (header & 0x0F) as usize;
        let off_size = ((header >> 4) & 0x0F) as usize;
        if idx + len_size + off_size > data.len() {
            break;
        }
        let mut run_len = 0u64;
        for b in 0..len_size {
            run_len |= (data[idx + b] as u64) << (b * 8);
        }
        idx += len_size;

        let mut run_off = 0i64;
        if off_size > 0 {
            let mut tmp = [0u8; 8];
            let copy_len = off_size.min(8);
            tmp[..copy_len].copy_from_slice(&data[idx..idx + copy_len]);
            // Sign-extend
            if (tmp[copy_len - 1] & 0x80) != 0 {
                for slot in &mut tmp[copy_len..] {
                    *slot = 0xFF;
                }
            }
            run_off = i64::from_le_bytes(tmp);
            idx += off_size;
        }
        runs.push((run_len, run_off));
    }
    runs
}

pub fn extract_mft_data_runs(rec: &[u8]) -> Option<Vec<(u64, i64)>> {
    if rec.len() < 48 {
        return None;
    }
    let mut off = u16::from_le_bytes([rec[20], rec[21]]) as usize;
    while off + 8 <= rec.len() {
        let attr_type = u32::from_le_bytes([rec[off], rec[off + 1], rec[off + 2], rec[off + 3]]);
        if attr_type == 0xFFFF_FFFF {
            break;
        }
        let attr_len = u32::from_le_bytes([rec[off + 4], rec[off + 5], rec[off + 6], rec[off + 7]]) as usize;
        if attr_len < 16 || off + attr_len > rec.len() {
            break;
        }
        let non_resident = rec[off + 8];
        let name_len = rec[off + 9];
        if attr_type == 0x80 && name_len == 0 && non_resident == 1 && off + 34 <= rec.len() {
            let runs_off = u16::from_le_bytes([rec[off + 32], rec[off + 33]]) as usize;
            if off + runs_off < off + attr_len {
                return Some(decode_runlist(&rec[off + runs_off..off + attr_len]));
            }
        }
        off += attr_len;
    }
    None
}

struct ParsedMftRecord {
    is_base_record: bool,
    is_dir: bool,
    parent_id: u64,
    name: String,
    size_logical: u64,
    size_allocated: u64,
    modified_utc: i64,
    accessed_utc: i64,
}

fn parse_mft_record(rec: &mut [u8], _rec_id: u64, bytes_per_sector: usize) -> Option<ParsedMftRecord> {
    if rec.len() < 48 || &rec[0..4] != b"FILE" {
        return None;
    }
    let flags = u16::from_le_bytes([rec[22], rec[23]]);
    // bit 0 = in use
    if (flags & 0x01) == 0 {
        return None;
    }
    if !apply_fixup(rec, bytes_per_sector) {
        return None;
    }
    let is_dir = (flags & 0x02) != 0;
    // base_file_record == 0 means this is the primary (base) record — avoids double counting hardlinks
    let base_ref = u64::from_le_bytes([
        rec[32], rec[33], rec[34], rec[35], rec[36], rec[37], rec[38], rec[39],
    ]) & 0x0000_FFFF_FFFF_FFFF;
    if base_ref != 0 {
        return None;
    }

    let mut parent_id = 5u64;
    let mut name = String::new();
    let mut best_namespace: u8 = 2; // prefer Win32 (1) or Win32+DOS (3) over DOS (2)
    let mut size_logical = 0u64;
    let mut size_allocated = 0u64;
    let mut modified_utc = 0i64;
    let mut accessed_utc = 0i64;

    let mut off = u16::from_le_bytes([rec[20], rec[21]]) as usize;
    while off + 16 <= rec.len() {
        let attr_type = u32::from_le_bytes([rec[off], rec[off + 1], rec[off + 2], rec[off + 3]]);
        if attr_type == 0xFFFF_FFFF {
            break;
        }
        let attr_len = u32::from_le_bytes([rec[off + 4], rec[off + 5], rec[off + 6], rec[off + 7]]) as usize;
        if attr_len < 16 || off + attr_len > rec.len() {
            break;
        }
        let non_resident = rec[off + 8];
        let name_len = rec[off + 9];

        match attr_type {
            0x10 if non_resident == 0 && off + 22 <= rec.len() => {
                // $STANDARD_INFORMATION
                let content_off = u16::from_le_bytes([rec[off + 20], rec[off + 21]]) as usize;
                let base = off + content_off;
                if base + 32 <= off + attr_len {
                    modified_utc = filetime_to_unix(u64::from_le_bytes([
                        rec[base + 8], rec[base + 9], rec[base + 10], rec[base + 11],
                        rec[base + 12], rec[base + 13], rec[base + 14], rec[base + 15],
                    ]));
                    accessed_utc = filetime_to_unix(u64::from_le_bytes([
                        rec[base + 24], rec[base + 25], rec[base + 26], rec[base + 27],
                        rec[base + 28], rec[base + 29], rec[base + 30], rec[base + 31],
                    ]));
                }
            }
            0x30 if non_resident == 0 && off + 22 <= rec.len() => {
                // $FILE_NAME
                let content_off = u16::from_le_bytes([rec[off + 20], rec[off + 21]]) as usize;
                let base = off + content_off;
                if base + 66 <= off + attr_len {
                    let fn_name_len = rec[base + 64] as usize;
                    let namespace = rec[base + 65];
                    let take = name.is_empty()
                        || (namespace != 2 && best_namespace == 2)
                        || (namespace == 1 && best_namespace == 0);
                    if take && base + 66 + fn_name_len * 2 <= off + attr_len {
                        let p_ref = u64::from_le_bytes([
                            rec[base], rec[base + 1], rec[base + 2], rec[base + 3],
                            rec[base + 4], rec[base + 5], rec[base + 6], rec[base + 7],
                        ]) & 0x0000_FFFF_FFFF_FFFF;
                        let mut u16s = Vec::with_capacity(fn_name_len);
                        for k in 0..fn_name_len {
                            let idx = base + 66 + k * 2;
                            u16s.push(u16::from_le_bytes([rec[idx], rec[idx + 1]]));
                        }
                        parent_id = p_ref;
                        name = String::from_utf16_lossy(&u16s);
                        best_namespace = namespace;
                    }
                }
            }
            0x80 if name_len == 0 => {
                // Unnamed $DATA attribute (actual file content)
                if non_resident == 0 && off + 20 <= rec.len() {
                    let content_len = u32::from_le_bytes([
                        rec[off + 16], rec[off + 17], rec[off + 18], rec[off + 19],
                    ]) as u64;
                    size_logical = content_len;
                    size_allocated = 0; // resident inside MFT record
                } else if non_resident == 1 && off + 56 <= rec.len() {
                    let start_vcn = u64::from_le_bytes([
                        rec[off + 16], rec[off + 17], rec[off + 18], rec[off + 19],
                        rec[off + 20], rec[off + 21], rec[off + 22], rec[off + 23],
                    ]);
                    if start_vcn == 0 {
                        let alloc = u64::from_le_bytes([
                            rec[off + 40], rec[off + 41], rec[off + 42], rec[off + 43],
                            rec[off + 44], rec[off + 45], rec[off + 46], rec[off + 47],
                        ]);
                        let real = u64::from_le_bytes([
                            rec[off + 48], rec[off + 49], rec[off + 50], rec[off + 51],
                            rec[off + 52], rec[off + 53], rec[off + 54], rec[off + 55],
                        ]);
                        size_allocated = alloc;
                        size_logical = real;
                    }
                }
            }
            _ => {}
        }

        off += attr_len;
    }

    let _ = Utc::now();
    Some(ParsedMftRecord {
        is_base_record: true,
        is_dir,
        parent_id,
        name,
        size_logical,
        size_allocated,
        modified_utc,
        accessed_utc,
    })
}

pub fn filetime_to_unix(ft: u64) -> i64 {
    const EPOCH_DIFF: u64 = 116_444_736_000_000_000; // 100ns intervals 1601..1970
    if ft < EPOCH_DIFF {
        0
    } else {
        ((ft - EPOCH_DIFF) / 10_000_000) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_runlist() {
        // Two runs: len=0x10 off=+0x1234, len=0x05 off=-0x02
        let data = [0x21, 0x10, 0x34, 0x12, 0x11, 0x05, 0xFE, 0x00];
        let runs = decode_runlist(&data);
        assert_eq!(runs, vec![(0x10, 0x1234), (0x05, -2)]);
    }

    #[test]
    fn test_filetime_to_unix() {
        assert_eq!(filetime_to_unix(116_444_736_000_000_000), 0);
        assert_eq!(filetime_to_unix(116_444_736_100_000_000), 10);
    }

    #[test]
    fn test_apply_fixup() {
        let mut rec = vec![0u8; 1024];
        rec[0..4].copy_from_slice(b"FILE");
        rec[4..6].copy_from_slice(&48u16.to_le_bytes()); // usa_offset
        rec[6..8].copy_from_slice(&3u16.to_le_bytes()); // 1 usn + 2 sectors
        // USN = 0x1234, orig sector 0 = 0xAABB, orig sector 1 = 0xCCDD
        rec[48..50].copy_from_slice(&0x1234u16.to_le_bytes());
        rec[50..52].copy_from_slice(&0xAABBu16.to_le_bytes());
        rec[52..54].copy_from_slice(&0xCCDDu16.to_le_bytes());
        rec[510..512].copy_from_slice(&0x1234u16.to_le_bytes());
        rec[1022..1024].copy_from_slice(&0x1234u16.to_le_bytes());
        assert!(apply_fixup(&mut rec, 512));
        assert_eq!(&rec[510..512], &0xAABBu16.to_le_bytes());
        assert_eq!(&rec[1022..1024], &0xCCDDu16.to_le_bytes());
    }
}
