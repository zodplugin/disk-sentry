// src-tauri/src/settings.rs
use crate::models::AppSettings;
use std::fs;
use std::path::PathBuf;

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn dir_is_writable(dir: &PathBuf) -> bool {
    if !dir.exists() {
        return false;
    }
    let test_file = dir.join(".disksentry_write_test");
    match fs::write(&test_file, b"ok") {
        Ok(_) => {
            let _ = fs::remove_file(&test_file);
            true
        }
        Err(_) => false,
    }
}

pub fn app_data_dir(portable: bool) -> PathBuf {
    let exe_d = exe_dir();
    if portable && dir_is_writable(&exe_d) {
        return exe_d;
    }
    if let Some(local) = dirs::data_local_dir() {
        let dir = local.join("DiskSentry");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    exe_d
}

pub fn settings_path() -> PathBuf {
    let exe_d = exe_dir();
    let beside_exe = exe_d.join("settings.json");
    if beside_exe.exists() || dir_is_writable(&exe_d) {
        return beside_exe;
    }
    app_data_dir(false).join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
            return parsed;
        }
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write settings.json: {e}"))
}

pub fn index_db_path(settings: &AppSettings) -> PathBuf {
    let dir = app_data_dir(settings.portable_mode);
    let _ = fs::create_dir_all(&dir);
    dir.join("disksentry_index.sqlite")
}

pub fn battery_history_path(settings: &AppSettings) -> PathBuf {
    app_data_dir(settings.portable_mode).join("battery_history.json")
}

pub fn calibration_state_path(settings: &AppSettings) -> PathBuf {
    app_data_dir(settings.portable_mode).join("calibration_state.json")
}

pub fn chkdsk_history_path(settings: &AppSettings) -> PathBuf {
    app_data_dir(settings.portable_mode).join("chkdsk_history.json")
}

pub fn driver_progress_path(settings: &AppSettings) -> PathBuf {
    app_data_dir(settings.portable_mode).join("driver_progress.json")
}

pub fn action_log_path(settings: &AppSettings) -> PathBuf {
    app_data_dir(settings.portable_mode).join("action_log.json")
}

pub fn sensor_history_path(settings: &AppSettings) -> PathBuf {
    app_data_dir(settings.portable_mode).join("sensor_history.json")
}

pub fn external_rules_path() -> PathBuf {
    exe_dir().join("rules.json")
}
