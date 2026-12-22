// src-tauri/src/cache_rules.rs
use crate::models::{
    CacheAuditItem, CacheAuditReport, CacheRule, CleanPreview, CleanPreviewItem, CleanResult,
    RulesFile,
};
use crate::settings::external_rules_path;
use crate::win_utils::{
    empty_recycle_bin, expand_env_vars, find_running_process, is_protected_system_path,
    move_to_trash,
};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use wildmatch::WildMatch;

const EMBEDDED_RULES_JSON: &str = include_str!("../../rules.json");

pub fn load_rules() -> (RulesFile, String) {
    let ext_path = external_rules_path();
    if ext_path.exists() {
        if let Ok(raw) = fs::read_to_string(&ext_path) {
            if let Ok(parsed) = serde_json::from_str::<RulesFile>(&raw) {
                return (parsed, "external".to_string());
            }
        }
    }
    let parsed: RulesFile =
        serde_json::from_str(EMBEDDED_RULES_JSON).expect("embedded rules.json must be valid");
    (parsed, "embedded".to_string())
}

pub fn expand_rule_paths(rule: &CacheRule) -> Vec<PathBuf> {
    let raw_list: &[String] = if cfg!(windows) {
        &rule.paths
    } else {
        &rule.linux_paths
    };

    let mut resolved = Vec::new();
    for raw in raw_list {
        let expanded = expand_env_vars(raw);
        if expanded.contains('*') {
            resolve_wildcard_path(&expanded, &mut resolved);
        } else {
            resolved.push(PathBuf::from(expanded));
        }
    }
    resolved
}

fn resolve_wildcard_path(pattern: &str, out: &mut Vec<PathBuf>) {
    let sep = if cfg!(windows) { '\\' } else { '/' };
    let parts: Vec<&str> = pattern.split(sep).collect();
    let Some(star_idx) = parts.iter().position(|p| p.contains('*')) else {
        out.push(PathBuf::from(pattern));
        return;
    };

    let base_str = if star_idx == 0 {
        String::from(sep)
    } else {
        let mut s = parts[..star_idx].join(&sep.to_string());
        if cfg!(windows) && s.ends_with(':') {
            s.push('\\');
        }
        s
    };
    let base = Path::new(&base_str);
    if !base.exists() {
        return;
    }

    let seg_match = WildMatch::new(&parts[star_idx].to_lowercase());
    let suffix = parts[star_idx + 1..].join(&sep.to_string());

    if let Ok(rd) = fs::read_dir(base) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if seg_match.matches(&name) {
                let candidate = if suffix.is_empty() {
                    entry.path()
                } else {
                    entry.path().join(&suffix)
                };
                if candidate.to_string_lossy().contains('*') {
                    resolve_wildcard_path(&candidate.to_string_lossy(), out);
                } else if candidate.exists() {
                    out.push(candidate);
                }
            }
        }
    }
}

fn compile_patterns(pattern: &Option<String>) -> Vec<WildMatch> {
    let Some(raw) = pattern.as_deref() else {
        return Vec::new();
    };
    raw.split(';')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .map(|s| WildMatch::new(&s))
        .collect()
}

fn matches_pattern(name: &str, patterns: &[WildMatch]) -> bool {
    if patterns.is_empty() {
        return true;
    }
    let lower = name.to_lowercase();
    patterns.iter().any(|wm| wm.matches(&lower))
}

pub fn measure_path(path: &Path, patterns: &[WildMatch]) -> (u64, u64, bool) {
    if !path.exists() {
        return (0, 0, false);
    }
    if path.is_file() {
        return match fs::metadata(path) {
            Ok(m) => (m.len(), 1, false),
            Err(e) => (0, 0, e.kind() == std::io::ErrorKind::PermissionDenied),
        };
    }

    let mut total = 0u64;
    let mut count = 0u64;
    let mut denied = false;
    let is_root_dir = true;

    for item in WalkDir::new(path).follow_links(false) {
        match item {
            Ok(entry) => {
                if !entry.file_type().is_file() {
                    continue;
                }
                if !patterns.is_empty() {
                    let fname = entry.file_name().to_string_lossy();
                    if !matches_pattern(&fname, patterns) {
                        continue;
                    }
                }
                if let Ok(m) = entry.metadata() {
                    total = total.saturating_add(m.len());
                    count += 1;
                }
            }
            Err(e) => {
                if let Some(ioe) = e.io_error() {
                    if ioe.kind() == std::io::ErrorKind::PermissionDenied && is_root_dir {
                        denied = true;
                    }
                }
            }
        }
    }
    (total, count, denied)
}

pub fn audit_caches() -> CacheAuditReport {
    let (rules_file, rules_source) = load_rules();
    // Snapshot running process names once instead of rescanning per rule
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let running_procs: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_string())
        .collect();

    let mut items = Vec::with_capacity(rules_file.rules.len());
    let mut total_safe = 0u64;
    let mut total_caution = 0u64;
    let mut total_never = 0u64;

    for rule in rules_file.rules {
        let paths = expand_rule_paths(&rule);
        let patterns = compile_patterns(&rule.pattern);

        let mut size_bytes = 0u64;
        let mut file_count = 0u64;
        let mut exists = false;
        let mut access_denied = false;
        let mut resolved_strs = Vec::new();

        for p in paths {
            if p.exists() {
                exists = true;
                resolved_strs.push(p.to_string_lossy().to_string());
                let (sz, cnt, den) = measure_path(&p, &patterns);
                size_bytes = size_bytes.saturating_add(sz);
                file_count = file_count.saturating_add(cnt);
                if den {
                    access_denied = true;
                }
            }
        }

        let locked_process = if rule.process_names.is_empty() {
            None
        } else {
            let targets: Vec<String> = rule.process_names.iter().map(|n| n.to_lowercase()).collect();
            running_procs
                .iter()
                .find(|rp| targets.contains(&rp.to_lowercase()))
                .cloned()
        };

        match rule.safety.as_str() {
            "safe" => total_safe = total_safe.saturating_add(size_bytes),
            "caution" => total_caution = total_caution.saturating_add(size_bytes),
            _ => total_never = total_never.saturating_add(size_bytes),
        }

        items.push(CacheAuditItem {
            rule,
            resolved_paths: resolved_strs,
            size_bytes,
            file_count,
            exists,
            locked_process,
            access_denied,
        });
    }

    // Largest first inside each safety priority group
    items.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "safe" => 0,
            "caution" => 1,
            _ => 2,
        };
        rank(&a.rule.safety)
            .cmp(&rank(&b.rule.safety))
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });

    CacheAuditReport {
        scanned_utc: Utc::now().timestamp(),
        total_safe_bytes: total_safe,
        total_caution_bytes: total_caution,
        total_never_bytes: total_never,
        rules_source,
        items,
    }
}

pub fn preview_clean(rule_id: &str) -> Result<CleanPreview, String> {
    let (rules_file, _) = load_rules();
    let rule = rules_file
        .rules
        .into_iter()
        .find(|r| r.id == rule_id)
        .ok_or_else(|| format!("Rule not found: {rule_id}"))?;

    if rule.safety == "never" || rule.method == "dism" || rule.method == "info_official" {
        return Err("Kategori ini tidak boleh dihapus langsung oleh DiskSentry. Gunakan metode resmi Windows.".to_string());
    }

    let locked_process = find_running_process(&rule.process_names);
    let mut warnings = Vec::new();
    if let Some(ref proc_name) = locked_process {
        warnings.push(format!(
            "Aplikasi '{proc_name}' sedang berjalan. Tutup aplikasi tersebut terlebih dahulu sebelum membersihkan."
        ));
    }
    if rule.safety == "caution" {
        warnings.push(rule.note_id.clone());
    }

    let paths = expand_rule_paths(&rule);
    let patterns = compile_patterns(&rule.pattern);
    let mut sample_files = Vec::new();
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;
    let mut truncated = false;

    for p in paths {
        if !p.exists() {
            continue;
        }
        if p.is_file() {
            if let Ok(m) = fs::metadata(&p) {
                total_files += 1;
                total_bytes = total_bytes.saturating_add(m.len());
                if sample_files.len() < 150 {
                    sample_files.push(CleanPreviewItem {
                        path: p.to_string_lossy().to_string(),
                        size_bytes: m.len(),
                    });
                }
            }
            continue;
        }
        for entry in WalkDir::new(&p).follow_links(false).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            if !patterns.is_empty() && !matches_pattern(&entry.file_name().to_string_lossy(), &patterns) {
                continue;
            }
            if let Ok(m) = entry.metadata() {
                total_files += 1;
                total_bytes = total_bytes.saturating_add(m.len());
                if sample_files.len() < 150 {
                    sample_files.push(CleanPreviewItem {
                        path: entry.path().to_string_lossy().to_string(),
                        size_bytes: m.len(),
                    });
                } else {
                    truncated = true;
                }
            }
        }
    }

    Ok(CleanPreview {
        rule_id: rule.id,
        total_files,
        total_bytes,
        sample_files,
        truncated,
        locked_process,
        warnings,
    })
}

pub fn execute_clean(rule_id: &str) -> Result<CleanResult, String> {
    let (rules_file, _) = load_rules();
    let rule = rules_file
        .rules
        .into_iter()
        .find(|r| r.id == rule_id)
        .ok_or_else(|| format!("Rule not found: {rule_id}"))?;

    // Hard safety guard — WinSxS, hiberfil.sys, pagefile.sys can NEVER be cleaned directly
    if rule.safety == "never" || rule.method == "dism" || rule.method == "info_official" {
        return Err("Ditolak: kategori ini dilindungi dan hanya boleh ditangani melalui metode resmi sistem.".to_string());
    }

    // Browser / app closed guard per PRD Table 6
    if let Some(proc_name) = find_running_process(&rule.process_names) {
        return Err(format!(
            "Dibatalkan: '{proc_name}' masih terbuka. Tutup aplikasi tersebut terlebih dahulu lalu coba lagi."
        ));
    }

    if rule.method == "recycle_bin" {
        let preview = preview_clean(rule_id)?;
        empty_recycle_bin()?;
        return Ok(CleanResult {
            rule_id: rule.id,
            deleted_count: preview.total_files,
            skipped_count: 0,
            freed_bytes: preview.total_bytes,
            errors: Vec::new(),
        });
    }

    let paths = expand_rule_paths(&rule);
    let patterns = compile_patterns(&rule.pattern);
    let mut deleted_count = 0usize;
    let mut skipped_count = 0usize;
    let mut freed_bytes = 0u64;
    let mut errors = Vec::new();

    for p in paths {
        if !p.exists() {
            continue;
        }
        let p_str = p.to_string_lossy().to_string();
        if is_protected_system_path(&p_str) {
            skipped_count += 1;
            continue;
        }

        let targets: Vec<PathBuf> = if p.is_file() {
            vec![p]
        } else {
            WalkDir::new(&p)
                .follow_links(false)
                .into_iter()
                .flatten()
                .filter(|e| e.file_type().is_file())
                .filter(|e| {
                    patterns.is_empty()
                        || matches_pattern(&e.file_name().to_string_lossy(), &patterns)
                })
                .map(|e| e.into_path())
                .collect()
        };

        for target in targets {
            let t_str = target.to_string_lossy().to_string();
            if is_protected_system_path(&t_str) {
                skipped_count += 1;
                continue;
            }
            let sz = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
            // Per PRD §6.2 & §7: prefer Recycle Bin whenever possible
            match move_to_trash(&t_str) {
                Ok(_) => {
                    deleted_count += 1;
                    freed_bytes = freed_bytes.saturating_add(sz);
                }
                Err(e) => {
                    skipped_count += 1;
                    if errors.len() < 15 {
                        errors.push(format!("{t_str}: {e}"));
                    }
                }
            }
        }
    }

    Ok(CleanResult {
        rule_id: rule.id,
        deleted_count,
        skipped_count,
        freed_bytes,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedded_rules_has_at_least_25_categories() {
        let (rf, src) = load_rules();
        assert!(rf.rules.len() >= 25, "Expected >= 25 cache rules, got {}", rf.rules.len());
        assert!(rf.rules.iter().any(|r| r.id == "winsxs" && r.safety == "never"));
        assert!(!src.is_empty());
    }
}
