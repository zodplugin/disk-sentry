// src-tauri/src/action_log.rs
use crate::models::{ActionLogEntry, AppSettings};
use crate::settings::action_log_path;
use chrono::{Local, Utc};
use std::fs;

pub fn record_action(
    settings: &AppSettings,
    category: &str,
    command: &str,
    result: &str,
    details: &str,
) {
    let path = action_log_path(settings);
    let mut entries: Vec<ActionLogEntry> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    entries.insert(
        0,
        ActionLogEntry {
            timestamp_utc: Utc::now().timestamp(),
            timestamp_local: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            category: category.to_string(),
            command: command.to_string(),
            result: result.to_string(),
            details: details.chars().take(600).collect(),
        },
    );
    entries.truncate(200);

    if let Ok(json) = serde_json::to_string_pretty(&entries) {
        let _ = fs::write(&path, json);
    }
}

pub fn load_action_log(settings: &AppSettings) -> Vec<ActionLogEntry> {
    let path = action_log_path(settings);
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
