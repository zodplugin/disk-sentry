// src-tauri/src/analyzer.rs
use crate::models::{
    DriveAnalysis, DuplicateGroup, ExtensionStat, FileEntry, FileSizeItem, FolderSizeItem,
    SnapshotDiffItem, SnapshotDiffResult, SnapshotMeta, TreemapNode,
};
use chrono::Utc;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

pub fn analyze_snapshot(snapshot: &SnapshotMeta, entries: &[FileEntry]) -> DriveAnalysis {
    let total_drive_bytes = snapshot.total_logical_bytes.max(1) as f64;

    // File counts per direct parent directory
    let mut direct_counts: HashMap<u64, u64> = HashMap::new();
    for e in entries {
        if !e.is_dir {
            *direct_counts.entry(e.parent_id).or_insert(0) += 1;
        }
    }

    // Top 50 folders (excluding drive root itself so causes stand out)
    let mut folders: Vec<&FileEntry> = entries
        .iter()
        .filter(|e| e.is_dir && e.parent_id != 0 && e.size_logical > 0)
        .collect();
    folders.sort_unstable_by(|a, b| b.size_logical.cmp(&a.size_logical));
    let top_folders: Vec<FolderSizeItem> = folders
        .into_iter()
        .take(50)
        .map(|f| FolderSizeItem {
            path: f.path.clone(),
            name: f.name.clone(),
            size_logical: f.size_logical,
            size_allocated: f.size_allocated,
            file_count: *direct_counts.get(&f.id).unwrap_or(&0),
            percent_of_drive: (f.size_logical as f64 / total_drive_bytes * 100.0).min(100.0),
        })
        .collect();

    // Top 50 files
    let mut files: Vec<&FileEntry> = entries
        .iter()
        .filter(|e| !e.is_dir && !e.is_hardlink_dup && e.size_logical > 0)
        .collect();
    files.sort_unstable_by(|a, b| b.size_logical.cmp(&a.size_logical));
    let top_files: Vec<FileSizeItem> = files
        .into_iter()
        .take(50)
        .map(|f| FileSizeItem {
            path: f.path.clone(),
            name: f.name.clone(),
            extension: f.extension.clone(),
            size_logical: f.size_logical,
            size_allocated: f.size_allocated,
            modified_utc: f.modified_utc,
            accessed_utc: f.accessed_utc,
            percent_of_drive: (f.size_logical as f64 / total_drive_bytes * 100.0).min(100.0),
        })
        .collect();

    // Extension breakdown (top 20 + "other")
    let mut ext_map: HashMap<String, (u64, u64)> = HashMap::new();
    for e in entries {
        if e.is_dir || e.is_hardlink_dup {
            continue;
        }
        let key = if e.extension.is_empty() {
            "(tanpa ekstensi)".to_string()
        } else {
            format!(".{}", e.extension)
        };
        let slot = ext_map.entry(key).or_insert((0, 0));
        slot.0 += 1;
        slot.1 = slot.1.saturating_add(e.size_logical);
    }
    let mut extensions: Vec<ExtensionStat> = ext_map
        .into_iter()
        .map(|(extension, (file_count, total_bytes))| ExtensionStat {
            extension,
            file_count,
            total_bytes,
            percent: (total_bytes as f64 / total_drive_bytes * 100.0).min(100.0),
        })
        .collect();
    extensions.sort_unstable_by(|a, b| b.total_bytes.cmp(&a.total_bytes));
    extensions.truncate(20);

    // User profile breakdown (Desktop, Downloads, Documents, Videos, Pictures, AppData, etc.)
    let profile_breakdown = build_profile_breakdown(entries, total_drive_bytes);

    // Build treemap rooted at drive root (depth capped at 3 for instant render & zoom)
    let treemap = build_treemap(snapshot, entries, None, 3);

    DriveAnalysis {
        snapshot: snapshot.clone(),
        top_folders,
        top_files,
        extensions,
        profile_breakdown,
        treemap,
    }
}

fn build_profile_breakdown(entries: &[FileEntry], total_drive_bytes: f64) -> Vec<FolderSizeItem> {
    let profile_dir = dirs::home_dir()
        .map(|p| p.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if profile_dir.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for e in entries {
        if !e.is_dir {
            continue;
        }
        let pl = e.path.to_lowercase();
        if let Some(rest) = pl.strip_prefix(&profile_dir) {
            let trimmed = rest.trim_start_matches(['\\', '/']);
            if !trimmed.is_empty() && !trimmed.contains(['\\', '/']) && e.size_logical > 0 {
                out.push(FolderSizeItem {
                    path: e.path.clone(),
                    name: e.name.clone(),
                    size_logical: e.size_logical,
                    size_allocated: e.size_allocated,
                    file_count: 0,
                    percent_of_drive: (e.size_logical as f64 / total_drive_bytes * 100.0).min(100.0),
                });
            }
        }
    }
    out.sort_unstable_by(|a, b| b.size_logical.cmp(&a.size_logical));
    out.truncate(15);
    out
}

pub fn build_treemap(
    snapshot: &SnapshotMeta,
    entries: &[FileEntry],
    focus_path: Option<&str>,
    max_depth: usize,
) -> TreemapNode {
    let mut children_map: HashMap<u64, Vec<&FileEntry>> = HashMap::new();
    let mut root_entry: Option<&FileEntry> = None;

    let focus_norm = focus_path
        .map(|p| p.trim_end_matches(['\\', '/']).to_lowercase())
        .filter(|s| !s.is_empty());

    for e in entries {
        children_map.entry(e.parent_id).or_default().push(e);
        if let Some(ref f) = focus_norm {
            if e.path.trim_end_matches(['\\', '/']).to_lowercase() == *f {
                root_entry = Some(e);
            }
        } else if e.parent_id == 0 {
            root_entry = Some(e);
        }
    }

    let Some(root) = root_entry else {
        return TreemapNode {
            name: snapshot.drive.clone(),
            path: format!("{}\\", snapshot.drive),
            size: snapshot.total_logical_bytes,
            is_dir: true,
            file_count: snapshot.total_files,
            children: Vec::new(),
        };
    };

    build_treemap_rec(root, &children_map, max_depth)
}

fn build_treemap_rec(
    node: &FileEntry,
    children_map: &HashMap<u64, Vec<&FileEntry>>,
    depth_left: usize,
) -> TreemapNode {
    let mut kids: Vec<TreemapNode> = Vec::new();
    let mut direct_files = 0u64;

    if node.is_dir && depth_left > 0 {
        if let Some(raw_kids) = children_map.get(&node.id) {
            let mut sorted: Vec<&FileEntry> = raw_kids
                .iter()
                .copied()
                .filter(|e| e.size_logical > 0 && !e.is_hardlink_dup)
                .collect();
            direct_files = sorted.iter().filter(|e| !e.is_dir).count() as u64;
            sorted.sort_unstable_by(|a, b| b.size_logical.cmp(&a.size_logical));

            // Keep top 24 children per level; group tail into "(lainnya)" for snappy UI rendering
            let mut other_size = 0u64;
            for (i, child) in sorted.into_iter().enumerate() {
                if i < 24 {
                    kids.push(build_treemap_rec(child, children_map, depth_left - 1));
                } else {
                    other_size = other_size.saturating_add(child.size_logical);
                }
            }
            if other_size > 0 {
                kids.push(TreemapNode {
                    name: "(lainnya)".to_string(),
                    path: node.path.clone(),
                    size: other_size,
                    is_dir: false,
                    file_count: 0,
                    children: Vec::new(),
                });
            }
        }
    }

    TreemapNode {
        name: node.name.clone(),
        path: node.path.clone(),
        size: node.size_logical,
        is_dir: node.is_dir,
        file_count: direct_files,
        children: kids,
    }
}

pub fn find_stale_files(entries: &[FileEntry], days: u32, limit: usize) -> Vec<FileSizeItem> {
    let cutoff = Utc::now().timestamp() - (days as i64 * 86_400);
    let mut items: Vec<&FileEntry> = entries
        .iter()
        .filter(|e| {
            !e.is_dir
                && !e.is_hardlink_dup
                && e.size_logical >= 1024 * 1024
                && ((e.accessed_utc > 0 && e.accessed_utc < cutoff)
                    || (e.accessed_utc == 0 && e.modified_utc > 0 && e.modified_utc < cutoff))
        })
        .collect();
    items.sort_unstable_by(|a, b| b.size_logical.cmp(&a.size_logical));
    items
        .into_iter()
        .take(limit)
        .map(|f| FileSizeItem {
            path: f.path.clone(),
            name: f.name.clone(),
            extension: f.extension.clone(),
            size_logical: f.size_logical,
            size_allocated: f.size_allocated,
            modified_utc: f.modified_utc,
            accessed_utc: f.accessed_utc,
            percent_of_drive: 0.0,
        })
        .collect()
}

pub fn find_duplicates(
    entries: &[FileEntry],
    folder_filter: Option<&str>,
    min_size_bytes: u64,
    max_groups: usize,
) -> Vec<DuplicateGroup> {
    let filter_lower = folder_filter
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());

    // Step 1: group candidates by exact size
    let mut by_size: HashMap<u64, Vec<&FileEntry>> = HashMap::new();
    for e in entries {
        if e.is_dir || e.is_hardlink_dup || e.size_logical < min_size_bytes {
            continue;
        }
        if let Some(ref f) = filter_lower {
            if !e.path.to_lowercase().starts_with(f) {
                continue;
            }
        }
        by_size.entry(e.size_logical).or_default().push(e);
    }

    // Step 2: partial hash (first 64 KB + last 64 KB) to eliminate non-duplicates quickly
    let mut by_partial: HashMap<(u64, [u8; 32]), Vec<String>> = HashMap::new();
    for (sz, group) in by_size {
        if group.len() < 2 {
            continue;
        }
        for e in group {
            if let Some(h) = partial_hash(&e.path, sz) {
                by_partial.entry((sz, h)).or_default().push(e.path.clone());
            }
        }
    }

    // Step 3: full BLAKE3 hash only on partial-hash collisions
    let mut groups: Vec<DuplicateGroup> = Vec::new();
    for ((sz, _), paths) in by_partial {
        if paths.len() < 2 {
            continue;
        }
        let mut by_full: HashMap<String, Vec<String>> = HashMap::new();
        for p in paths {
            if let Some(fh) = full_hash(&p) {
                by_full.entry(fh).or_default().push(p);
            }
        }
        for (hash, files) in by_full {
            if files.len() >= 2 {
                let wasted = sz.saturating_mul((files.len() - 1) as u64);
                groups.push(DuplicateGroup {
                    hash,
                    file_size: sz,
                    wasted_bytes: wasted,
                    files,
                });
            }
        }
    }

    groups.sort_unstable_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));
    groups.truncate(max_groups);
    groups
}

fn partial_hash(path: &str, size: u64) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let chunk = 65_536usize;
    let mut buf = vec![0u8; chunk.min(size as usize)];
    let n = f.read(&mut buf).ok()?;
    hasher.update(&buf[..n]);
    if size > (chunk as u64) * 2 {
        let _ = f.seek(SeekFrom::End(-(chunk as i64)));
        let n2 = f.read(&mut buf).ok()?;
        hasher.update(&buf[..n2]);
    }
    Some(*hasher.finalize().as_bytes())
}

fn full_hash(path: &str) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().to_hex().to_string())
}

pub fn diff_snapshots(
    old_meta: &SnapshotMeta,
    old_entries: &[FileEntry],
    new_meta: &SnapshotMeta,
    new_entries: &[FileEntry],
) -> SnapshotDiffResult {
    let mut old_map: HashMap<String, (u64, bool)> = HashMap::with_capacity(old_entries.len());
    for e in old_entries {
        if e.size_logical >= 1024 * 1024 {
            old_map.insert(e.path.to_lowercase(), (e.size_logical, e.is_dir));
        }
    }

    let mut items: Vec<SnapshotDiffItem> = Vec::new();
    let mut seen_new: HashMap<String, bool> = HashMap::with_capacity(new_entries.len());

    for e in new_entries {
        if e.size_logical < 1024 * 1024 {
            continue;
        }
        let key = e.path.to_lowercase();
        seen_new.insert(key.clone(), true);
        match old_map.get(&key) {
            Some(&(old_sz, _)) => {
                let delta = e.size_logical as i64 - old_sz as i64;
                if delta.unsigned_abs() >= 5 * 1024 * 1024 {
                    items.push(SnapshotDiffItem {
                        path: e.path.clone(),
                        is_dir: e.is_dir,
                        old_bytes: old_sz,
                        new_bytes: e.size_logical,
                        delta_bytes: delta,
                        status: if delta > 0 { "grown" } else { "shrunk" }.to_string(),
                    });
                }
            }
            None => {
                if e.size_logical >= 5 * 1024 * 1024 {
                    items.push(SnapshotDiffItem {
                        path: e.path.clone(),
                        is_dir: e.is_dir,
                        old_bytes: 0,
                        new_bytes: e.size_logical,
                        delta_bytes: e.size_logical as i64,
                        status: "new".to_string(),
                    });
                }
            }
        }
    }

    for (key, (old_sz, is_dir)) in old_map {
        if !seen_new.contains_key(&key) && old_sz >= 5 * 1024 * 1024 {
            items.push(SnapshotDiffItem {
                path: key,
                is_dir,
                old_bytes: old_sz,
                new_bytes: 0,
                delta_bytes: -(old_sz as i64),
                status: "removed".to_string(),
            });
        }
    }

    items.sort_unstable_by(|a, b| b.delta_bytes.unsigned_abs().cmp(&a.delta_bytes.unsigned_abs()));
    items.truncate(120);

    SnapshotDiffResult {
        old_snapshot: old_meta.clone(),
        new_snapshot: new_meta.clone(),
        delta_total_bytes: new_meta.total_logical_bytes as i64 - old_meta.total_logical_bytes as i64,
        items,
    }
}
