// src-tauri/src/search.rs
use crate::models::{FileEntry, SearchQuery, SearchResponse, SearchResultItem};
use std::time::Instant;
use wildmatch::WildMatch;

pub struct CompactEntry {
    pub name_lower: String,
    pub name: String,
    pub path: String,
    pub path_lower: String,
    pub drive_upper: String,
    pub extension: String,
    pub size_logical: u64,
    pub size_allocated: u64,
    pub modified_utc: i64,
    pub is_dir: bool,
}

#[derive(Default)]
pub struct SearchIndex {
    entries: Vec<CompactEntry>,
}

impl SearchIndex {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn remove_path(&mut self, path: &str) {
        let target = path.trim_end_matches(['\\', '/']).to_lowercase();
        let prefix_win = format!("{target}\\");
        let prefix_unix = format!("{target}/");
        self.entries.retain(|e| {
            let p = e.path_lower.trim_end_matches(['\\', '/']);
            p != target && !p.starts_with(&prefix_win) && !p.starts_with(&prefix_unix)
        });
    }

    pub fn replace_drive(&mut self, drive: &str, new_entries: &[FileEntry]) {
        let drive_up = drive.to_uppercase();
        self.entries.retain(|e| e.drive_upper != drive_up);
        self.entries.reserve(new_entries.len());
        for e in new_entries {
            self.entries.push(CompactEntry {
                name_lower: e.name.to_lowercase(),
                name: e.name.clone(),
                path_lower: e.path.to_lowercase(),
                path: e.path.clone(),
                drive_upper: drive_up.clone(),
                extension: e.extension.clone(),
                size_logical: e.size_logical,
                size_allocated: e.size_allocated,
                modified_utc: e.modified_utc,
                is_dir: e.is_dir,
            });
        }
    }

    pub fn query(&self, q: &SearchQuery) -> SearchResponse {
        let start = Instant::now();
        let raw_text = q.text.trim().to_lowercase();
        let has_wildcard = raw_text.contains('*') || raw_text.contains('?');
        let wildcard = if has_wildcard {
            Some(WildMatch::new(&raw_text))
        } else {
            None
        };

        let drive_filter = q
            .drive
            .as_deref()
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
            .map(|s| s.to_uppercase());
        let ext_filter = q
            .extension
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_start_matches('.').to_lowercase());
        let folder_filter = q
            .folder_prefix
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase());
        let limit = q.limit.clamp(1, 500);

        let mut total_matches = 0usize;
        let mut items: Vec<SearchResultItem> = Vec::with_capacity(limit.min(200));

        for e in &self.entries {
            if q.dirs_only && !e.is_dir {
                continue;
            }
            if let Some(ref d) = drive_filter {
                if &e.drive_upper != d {
                    continue;
                }
            }
            if let Some(ref ext) = ext_filter {
                if &e.extension != ext {
                    continue;
                }
            }
            if let Some(min_s) = q.min_size {
                if e.size_logical < min_s {
                    continue;
                }
            }
            if let Some(max_s) = q.max_size {
                if e.size_logical > max_s {
                    continue;
                }
            }
            if let Some(after) = q.modified_after {
                if e.modified_utc < after {
                    continue;
                }
            }
            if let Some(before) = q.modified_before {
                if e.modified_utc > before {
                    continue;
                }
            }
            if let Some(ref prefix) = folder_filter {
                if !e.path_lower.starts_with(prefix) {
                    continue;
                }
            }
            if !raw_text.is_empty() {
                let matched = if let Some(ref wm) = wildcard {
                    wm.matches(&e.name_lower)
                } else {
                    e.name_lower.contains(&raw_text)
                };
                if !matched {
                    continue;
                }
            }

            total_matches += 1;
            if items.len() < limit {
                items.push(SearchResultItem {
                    name: e.name.clone(),
                    path: e.path.clone(),
                    size_logical: e.size_logical,
                    size_allocated: e.size_allocated,
                    modified_utc: e.modified_utc,
                    is_dir: e.is_dir,
                    extension: e.extension.clone(),
                });
            }
        }

        // Sort displayed slice largest-first when no text or short results
        items.sort_by(|a, b| b.size_logical.cmp(&a.size_logical));

        SearchResponse {
            total_matches,
            indexed_entries: self.entries.len(),
            elapsed_us: start.elapsed().as_micros() as u64,
            items,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_instant_search_substring_and_wildcard() {
        let mut idx = SearchIndex::default();
        idx.replace_drive(
            "C:",
            &[
                FileEntry {
                    id: 1,
                    parent_id: 0,
                    name: "report_2026.pdf".into(),
                    path: "C:\\Users\\demo\\report_2026.pdf".into(),
                    size_logical: 1024,
                    size_allocated: 4096,
                    modified_utc: 1700000000,
                    accessed_utc: 1700000000,
                    is_dir: false,
                    is_hardlink_dup: false,
                    extension: "pdf".into(),
                },
                FileEntry {
                    id: 2,
                    parent_id: 0,
                    name: "video.mp4".into(),
                    path: "C:\\Users\\demo\\video.mp4".into(),
                    size_logical: 999999,
                    size_allocated: 1000000,
                    modified_utc: 1700000000,
                    accessed_utc: 1700000000,
                    is_dir: false,
                    is_hardlink_dup: false,
                    extension: "mp4".into(),
                },
            ],
        );

        let res = idx.query(&SearchQuery {
            text: "report*".into(),
            drive: Some("C:".into()),
            extension: None,
            min_size: None,
            max_size: None,
            folder_prefix: None,
            modified_after: None,
            modified_before: None,
            dirs_only: false,
            limit: 50,
        });
        assert_eq!(res.total_matches, 1);
        assert_eq!(res.items[0].name, "report_2026.pdf");

        idx.remove_path("C:\\Users\\demo\\report_2026.pdf");
        let res_after = idx.query(&SearchQuery {
            text: "report*".into(),
            drive: Some("C:".into()),
            extension: None,
            min_size: None,
            max_size: None,
            folder_prefix: None,
            modified_after: None,
            modified_before: None,
            dirs_only: false,
            limit: 50,
        });
        assert_eq!(res_after.total_matches, 0);
    }
}
