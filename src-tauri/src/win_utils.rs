// src-tauri/src/win_utils.rs
use crate::models::DriveInfo;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn is_admin() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        use windows_sys::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
    #[cfg(not(windows))]
    {
        unsafe { libc_geteuid() == 0 }
    }
}

#[cfg(not(windows))]
extern "C" {
    #[link_name = "geteuid"]
    fn libc_geteuid() -> u32;
}

pub fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn run_powershell(script: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let output = hidden_command("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .output()
            .map_err(|e| format!("PowerShell launch failed: {e}"))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let out = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if !err.is_empty() { err } else { out });
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = script;
        Err("PowerShell not available on this OS".to_string())
    }
}

pub fn relaunch_as_admin() -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_string_lossy().to_string();
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb: Vec<u16> = OsStr::new("runas").encode_wide().chain(Some(0)).collect();
        let file: Vec<u16> = OsStr::new(&exe_str).encode_wide().chain(Some(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res as isize) <= 32 {
            return Err("UAC prompt was declined or failed to start.".to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Admin relaunch is only supported on Windows.".to_string())
    }
}

pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let p = std::path::Path::new(path);
        if p.is_dir() {
            Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .map_err(|e| e.to_string())?;
        } else {
            Command::new("explorer.exe")
                .arg(format!("/select,{path}"))
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let p = std::path::Path::new(path);
        let dir = if p.is_dir() {
            p
        } else {
            p.parent().unwrap_or(p)
        };
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = path;
        Err("Unsupported OS".to_string())
    }
}

pub fn move_to_trash(path: &str) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("Failed to move to Recycle Bin: {e}"))
}

pub fn empty_recycle_bin() -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::{
            SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
        };
        let hr = SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        );
        // S_OK (0) or E_UNEXPECTED (-2147418113) when already empty
        if hr == 0 || hr == -2147418113 {
            Ok(())
        } else {
            Err(format!("SHEmptyRecycleBin failed (HRESULT {hr:#x})"))
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = dirs::home_dir() {
            let trash_files = home.join(".local/share/Trash/files");
            let trash_info = home.join(".local/share/Trash/info");
            if trash_files.exists() {
                let _ = std::fs::remove_dir_all(&trash_files);
                let _ = std::fs::create_dir_all(&trash_files);
            }
            if trash_info.exists() {
                let _ = std::fs::remove_dir_all(&trash_info);
                let _ = std::fs::create_dir_all(&trash_info);
            }
        }
        Ok(())
    }
}

pub fn list_drives() -> Vec<DriveInfo> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
        };

        let mask = unsafe { GetLogicalDrives() };
        for i in 0..26u32 {
            if (mask & (1 << i)) == 0 {
                continue;
            }
            let ch = (b'A' + i as u8) as char;
            let root = format!("{ch}:\\");
            let root_w: Vec<u16> = OsStr::new(&root).encode_wide().chain(Some(0)).collect();
            let drive_type = unsafe { GetDriveTypeW(root_w.as_ptr()) };
            // 2 = REMOVABLE, 3 = FIXED
            if drive_type != 2 && drive_type != 3 {
                continue;
            }
            let mut free_avail = 0u64;
            let mut total = 0u64;
            let mut total_free = 0u64;
            let ok_space = unsafe {
                GetDiskFreeSpaceExW(root_w.as_ptr(), &mut free_avail, &mut total, &mut total_free)
            };
            if ok_space == 0 || total == 0 {
                continue;
            }
            let mut vol_name = [0u16; 261];
            let mut fs_name = [0u16; 64];
            let mut serial = 0u32;
            let mut max_comp = 0u32;
            let mut flags = 0u32;
            unsafe {
                GetVolumeInformationW(
                    root_w.as_ptr(),
                    vol_name.as_mut_ptr(),
                    vol_name.len() as u32,
                    &mut serial,
                    &mut max_comp,
                    &mut flags,
                    fs_name.as_mut_ptr(),
                    fs_name.len() as u32,
                );
            }
            let label = utf16_to_string(&vol_name);
            let filesystem = utf16_to_string(&fs_name);
            out.push(DriveInfo {
                letter: format!("{ch}:"),
                label: if label.is_empty() {
                    format!("Local Disk ({ch}:)")
                } else {
                    label
                },
                filesystem,
                total_bytes: total,
                free_bytes: total_free,
                used_bytes: total.saturating_sub(total_free),
                is_removable: drive_type == 2,
            });
        }
    }
    #[cfg(not(windows))]
    {
        use sysinfo::Disks;
        let disks = Disks::new_with_refreshed_list();
        for d in disks.list() {
            let mount = d.mount_point().to_string_lossy().to_string();
            let total = d.total_space();
            let free = d.available_space();
            out.push(DriveInfo {
                letter: mount.clone(),
                label: d.name().to_string_lossy().to_string(),
                filesystem: d.file_system().to_string_lossy().to_string(),
                total_bytes: total,
                free_bytes: free,
                used_bytes: total.saturating_sub(free),
                is_removable: d.is_removable(),
            });
        }
    }
    out
}

#[cfg(windows)]
fn utf16_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn find_running_process(names: &[String]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let lower_targets: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    for proc_info in sys.processes().values() {
        let pname = proc_info.name().to_string_lossy().to_lowercase();
        if lower_targets.iter().any(|t| t == &pname) {
            return Some(proc_info.name().to_string_lossy().to_string());
        }
    }
    None
}

pub fn expand_env_vars(input: &str) -> String {
    #[cfg(windows)]
    {
        let mut out = input.to_string();
        for var in ["LOCALAPPDATA", "APPDATA", "USERPROFILE", "PROGRAMDATA", "WINDIR", "TEMP"] {
            let token = format!("%{var}%");
            if out.to_uppercase().contains(&token) {
                if let Ok(val) = std::env::var(var) {
                    // case-insensitive replace
                    let re_lower = out.to_lowercase();
                    let needle = token.to_lowercase();
                    if let Some(pos) = re_lower.find(&needle) {
                        out.replace_range(pos..pos + needle.len(), &val);
                    }
                }
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        if let Some(stripped) = input.strip_prefix("~/") {
            if let Some(home) = dirs::home_dir() {
                return home.join(stripped).to_string_lossy().to_string();
            }
        }
        input.to_string()
    }
}

pub fn is_protected_system_path(path: &str) -> bool {
    let norm = path.replace('/', "\\").to_lowercase();
    let forbidden = [
        "c:\\windows\\winsxs",
        "c:\\windows\\system32",
        "c:\\windows\\syswow64",
        "c:\\windows\\boot",
        "c:\\hiberfil.sys",
        "c:\\pagefile.sys",
        "c:\\swapfile.sys",
        "c:\\bootmgr",
        "c:\\recovery",
        "c:\\system volume information",
    ];
    for f in forbidden {
        if norm == f || norm.starts_with(&format!("{f}\\")) {
            return true;
        }
    }
    false
}
