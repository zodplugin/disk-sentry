// src-tauri/src/index_store.rs
use crate::models::{AppSettings, FileEntry, SnapshotMeta};
use crate::scanner::ScanOutput;
use crate::settings::index_db_path;
use chrono::{Local, Utc};
use rusqlite::{params, Connection};
use std::path::Path;

pub struct IndexStore {
    db_path: std::path::PathBuf,
}

impl IndexStore {
    pub fn open(settings: &AppSettings) -> Result<Self, String> {
        let db_path = index_db_path(settings);
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("Failed to open SQLite index: {e}"))?;
        // WAL mode guarantees snapshot integrity on cancel/crash (PRD §7 / §11)
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS snapshots (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 drive TEXT NOT NULL,
                 created_utc INTEGER NOT NULL,
                 created_local TEXT NOT NULL,
                 method TEXT NOT NULL,
                 total_files INTEGER NOT NULL,
                 total_dirs INTEGER NOT NULL,
                 total_logical_bytes INTEGER NOT NULL,
                 total_allocated_bytes INTEGER NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 is_partial INTEGER NOT NULL DEFAULT 0,
                 notice TEXT
             );
             CREATE TABLE IF NOT EXISTS entries (
                 snapshot_id INTEGER NOT NULL,
                 entry_id INTEGER NOT NULL,
                 parent_id INTEGER NOT NULL,
                 name TEXT NOT NULL,
                 path TEXT NOT NULL,
                 size_logical INTEGER NOT NULL,
                 size_allocated INTEGER NOT NULL,
                 modified_utc INTEGER NOT NULL,
                 accessed_utc INTEGER NOT NULL,
                 is_dir INTEGER NOT NULL,
                 is_hardlink_dup INTEGER NOT NULL,
                 extension TEXT NOT NULL,
                 FOREIGN KEY(snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE
             );
             CREATE INDEX IF NOT EXISTS idx_entries_snap ON entries(snapshot_id);
             CREATE INDEX IF NOT EXISTS idx_entries_snap_dir ON entries(snapshot_id, is_dir);",
        )
        .map_err(|e| format!("Failed to initialize SQLite schema: {e}"))?;

        Ok(Self { db_path })
    }

    pub fn db_size_bytes(&self) -> u64 {
        std::fs::metadata(&self.db_path)
            .map(|m| m.len())
            .unwrap_or(0)
    }

    pub fn db_path_string(&self) -> String {
        self.db_path.to_string_lossy().to_string()
    }

    pub fn save_snapshot(&self, scan: &ScanOutput, settings: &AppSettings) -> Result<SnapshotMeta, String> {
        let mut conn = Connection::open(&self.db_path)
            .map_err(|e| format!("Failed to open SQLite index: {e}"))?;
        let now_utc = Utc::now().timestamp();
        let now_local = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO snapshots (
                drive, created_utc, created_local, method,
                total_files, total_dirs, total_logical_bytes, total_allocated_bytes,
                duration_ms, is_partial, notice
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                scan.drive,
                now_utc,
                now_local,
                scan.method,
                scan.total_files as i64,
                scan.total_dirs as i64,
                scan.total_logical_bytes as i64,
                scan.total_allocated_bytes as i64,
                scan.duration_ms as i64,
                if scan.is_partial { 1 } else { 0 },
                scan.notice,
            ],
        )
        .map_err(|e| e.to_string())?;
        let snap_id = tx.last_insert_rowid();

        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO entries (
                        snapshot_id, entry_id, parent_id, name, path,
                        size_logical, size_allocated, modified_utc, accessed_utc,
                        is_dir, is_hardlink_dup, extension
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(|e| e.to_string())?;

            // Keep index compact: store all directories + files >= 4 KB or top entries if huge
            // so a 1M-file scan stays comfortably inside the 100 MB default index budget.
            let max_entries = 250_000usize;
            if scan.entries.len() <= max_entries {
                for e in &scan.entries {
                    stmt.execute(params![
                        snap_id,
                        e.id as i64,
                        e.parent_id as i64,
                        e.name,
                        e.path,
                        e.size_logical as i64,
                        e.size_allocated as i64,
                        e.modified_utc,
                        e.accessed_utc,
                        if e.is_dir { 1 } else { 0 },
                        if e.is_hardlink_dup { 1 } else { 0 },
                        e.extension,
                    ])
                    .map_err(|e| e.to_string())?;
                }
            } else {
                // Keep all significant directories and files >= 64 KB to respect index budget
                for e in &scan.entries {
                    if (e.is_dir && e.size_logical >= 64 * 1024)
                        || e.parent_id <= 5
                        || e.size_logical >= 64 * 1024
                    {
                        stmt.execute(params![
                            snap_id,
                            e.id as i64,
                            e.parent_id as i64,
                            e.name,
                            e.path,
                            e.size_logical as i64,
                            e.size_allocated as i64,
                            e.modified_utc,
                            e.accessed_utc,
                            if e.is_dir { 1 } else { 0 },
                            if e.is_hardlink_dup { 1 } else { 0 },
                            e.extension,
                        ])
                        .map_err(|e| e.to_string())?;
                    }
                }
            }
        }

        tx.commit().map_err(|e| e.to_string())?;
        self.prune_old_snapshots(settings)?;

        Ok(SnapshotMeta {
            id: snap_id,
            drive: scan.drive.clone(),
            created_utc: now_utc,
            created_local: now_local,
            method: scan.method.clone(),
            total_files: scan.total_files,
            total_dirs: scan.total_dirs,
            total_logical_bytes: scan.total_logical_bytes,
            total_allocated_bytes: scan.total_allocated_bytes,
            duration_ms: scan.duration_ms,
            is_partial: scan.is_partial,
            notice: scan.notice.clone(),
        })
    }

    pub fn prune_old_snapshots(&self, settings: &AppSettings) -> Result<(), String> {
        let conn = Connection::open(&self.db_path).map_err(|e| e.to_string())?;
        let _ = conn.execute("PRAGMA foreign_keys = ON;", []);
        let keep = settings.max_snapshots.max(1);

        // Keep at most `max_snapshots` per drive
        let mut drive_stmt = conn
            .prepare("SELECT DISTINCT drive FROM snapshots")
            .map_err(|e| e.to_string())?;
        let drives: Vec<String> = drive_stmt
            .query_map([], |row| row.get(0))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();

        for d in drives {
            conn.execute(
                "DELETE FROM snapshots WHERE drive = ?1 AND id NOT IN (
                    SELECT id FROM snapshots WHERE drive = ?1 ORDER BY created_utc DESC LIMIT ?2
                )",
                params![d, keep as i64],
            )
            .map_err(|e| e.to_string())?;
        }

        // Enforce index size limit (default 100 MB) by pruning oldest snapshots across all drives
        let max_bytes = settings.max_index_mb.max(10) * 1024 * 1024;
        for _ in 0..10 {
            if self.db_size_bytes() <= max_bytes {
                break;
            }
            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM snapshots", [], |r| r.get(0))
                .unwrap_or(0);
            if count <= 1 {
                break;
            }
            let _ = conn.execute(
                "DELETE FROM snapshots WHERE id = (SELECT id FROM snapshots ORDER BY created_utc ASC LIMIT 1)",
                [],
            );
            let _ = conn.execute_batch("VACUUM;");
        }
        Ok(())
    }

    pub fn list_snapshots(&self, drive: Option<&str>) -> Result<Vec<SnapshotMeta>, String> {
        let conn = Connection::open(&self.db_path).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let sql = if drive.is_some() {
            "SELECT id, drive, created_utc, created_local, method, total_files, total_dirs,
                    total_logical_bytes, total_allocated_bytes, duration_ms, is_partial, notice
             FROM snapshots WHERE UPPER(drive) = UPPER(?1) ORDER BY created_utc DESC"
        } else {
            "SELECT id, drive, created_utc, created_local, method, total_files, total_dirs,
                    total_logical_bytes, total_allocated_bytes, duration_ms, is_partial, notice
             FROM snapshots ORDER BY created_utc DESC"
        };
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let mapper = |r: &rusqlite::Row<'_>| -> rusqlite::Result<SnapshotMeta> {
            Ok(SnapshotMeta {
                id: r.get(0)?,
                drive: r.get(1)?,
                created_utc: r.get(2)?,
                created_local: r.get(3)?,
                method: r.get(4)?,
                total_files: r.get::<_, i64>(5)? as u64,
                total_dirs: r.get::<_, i64>(6)? as u64,
                total_logical_bytes: r.get::<_, i64>(7)? as u64,
                total_allocated_bytes: r.get::<_, i64>(8)? as u64,
                duration_ms: r.get::<_, i64>(9)? as u64,
                is_partial: r.get::<_, i64>(10)? != 0,
                notice: r.get(11)?,
            })
        };
        if let Some(d) = drive {
            for item in stmt.query_map(params![d], mapper).map_err(|e| e.to_string())? {
                if let Ok(s) = item {
                    out.push(s);
                }
            }
        } else {
            for item in stmt.query_map([], mapper).map_err(|e| e.to_string())? {
                if let Ok(s) = item {
                    out.push(s);
                }
            }
        }
        Ok(out)
    }

    pub fn load_snapshot_entries(&self, snapshot_id: i64) -> Result<(SnapshotMeta, Vec<FileEntry>), String> {
        let conn = Connection::open(&self.db_path).map_err(|e| e.to_string())?;
        let meta = conn
            .query_row(
                "SELECT id, drive, created_utc, created_local, method, total_files, total_dirs,
                        total_logical_bytes, total_allocated_bytes, duration_ms, is_partial, notice
                 FROM snapshots WHERE id = ?1",
                params![snapshot_id],
                |r| {
                    Ok(SnapshotMeta {
                        id: r.get(0)?,
                        drive: r.get(1)?,
                        created_utc: r.get(2)?,
                        created_local: r.get(3)?,
                        method: r.get(4)?,
                        total_files: r.get::<_, i64>(5)? as u64,
                        total_dirs: r.get::<_, i64>(6)? as u64,
                        total_logical_bytes: r.get::<_, i64>(7)? as u64,
                        total_allocated_bytes: r.get::<_, i64>(8)? as u64,
                        duration_ms: r.get::<_, i64>(9)? as u64,
                        is_partial: r.get::<_, i64>(10)? != 0,
                        notice: r.get(11)?,
                    })
                },
            )
            .map_err(|e| format!("Snapshot not found: {e}"))?;

        let mut stmt = conn
            .prepare(
                "SELECT entry_id, parent_id, name, path, size_logical, size_allocated,
                        modified_utc, accessed_utc, is_dir, is_hardlink_dup, extension
                 FROM entries WHERE snapshot_id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let entries: Vec<FileEntry> = stmt
            .query_map(params![snapshot_id], |r| {
                Ok(FileEntry {
                    id: r.get::<_, i64>(0)? as u64,
                    parent_id: r.get::<_, i64>(1)? as u64,
                    name: r.get(2)?,
                    path: r.get(3)?,
                    size_logical: r.get::<_, i64>(4)? as u64,
                    size_allocated: r.get::<_, i64>(5)? as u64,
                    modified_utc: r.get(6)?,
                    accessed_utc: r.get(7)?,
                    is_dir: r.get::<_, i64>(8)? != 0,
                    is_hardlink_dup: r.get::<_, i64>(9)? != 0,
                    extension: r.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();

        Ok((meta, entries))
    }

    pub fn remove_entry_path(&self, snapshot_id: i64, path: &str) -> Result<(), String> {
        let conn = Connection::open(&self.db_path).map_err(|e| e.to_string())?;
        let target = path.trim_end_matches(['\\', '/']);
        let prefix_win = format!("{target}\\");
        let prefix_unix = format!("{target}/");

        let (removed_files, removed_dirs, removed_logical, removed_alloc): (i64, i64, i64, i64) = conn
            .query_row(
                "SELECT
                    COALESCE(SUM(CASE WHEN is_dir = 0 AND is_hardlink_dup = 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN is_dir = 1 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN is_dir = 0 AND is_hardlink_dup = 0 THEN size_logical ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN is_dir = 0 AND is_hardlink_dup = 0 THEN size_allocated ELSE 0 END), 0)
                 FROM entries
                 WHERE snapshot_id = ?1
                   AND (
                       LOWER(RTRIM(path, '\\/')) = LOWER(?2)
                       OR LOWER(path) LIKE LOWER(?3) || '%'
                       OR LOWER(path) LIKE LOWER(?4) || '%'
                   )",
                params![snapshot_id, target, prefix_win, prefix_unix],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap_or((0, 0, 0, 0));

        conn.execute(
            "DELETE FROM entries
             WHERE snapshot_id = ?1
               AND (
                   LOWER(RTRIM(path, '\\/')) = LOWER(?2)
                   OR LOWER(path) LIKE LOWER(?3) || '%'
                   OR LOWER(path) LIKE LOWER(?4) || '%'
               )",
            params![snapshot_id, target, prefix_win, prefix_unix],
        )
        .map_err(|e| e.to_string())?;

        if removed_files > 0 || removed_dirs > 0 {
            let _ = conn.execute(
                "UPDATE snapshots
                 SET total_files = MAX(0, total_files - ?1),
                     total_dirs = MAX(0, total_dirs - ?2),
                     total_logical_bytes = MAX(0, total_logical_bytes - ?3),
                     total_allocated_bytes = MAX(0, total_allocated_bytes - ?4)
                 WHERE id = ?5",
                params![removed_files, removed_dirs, removed_logical, removed_alloc, snapshot_id],
            );
        }
        Ok(())
    }

    pub fn delete_index_files(path: &Path) {
        let _ = std::fs::remove_file(path);
        let wal = path.with_extension("sqlite-wal");
        let shm = path.with_extension("sqlite-shm");
        let _ = std::fs::remove_file(wal);
        let _ = std::fs::remove_file(shm);
    }
}
