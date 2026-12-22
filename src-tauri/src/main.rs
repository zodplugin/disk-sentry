// src-tauri/src/main.rs
// Prevents an extra console window on Windows release builds while preserving CLI flags.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().collect();
        let has_cli = args.iter().any(|a| {
            matches!(
                a.as_str(),
                "--help" | "-h" | "--scan" | "--export-html" | "--export-csv" | "--audit-cache"
            )
        });
        if has_cli {
            unsafe {
                use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
    disksentry_lib::run();
}
