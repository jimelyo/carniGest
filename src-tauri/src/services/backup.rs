//! Copias de seguridad consistentes con `VACUUM INTO` (RF-BCK-*).

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::BackupInfo;

fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

pub fn create(conn: &Connection, dir: &Path, prefix: &str) -> AppResult<BackupInfo> {
    std::fs::create_dir_all(dir)?;
    let mut target = dir.join(format!("{prefix}-{}.db", timestamp()));
    let mut attempt = 1;
    while target.exists() {
        target = dir.join(format!("{prefix}-{}-{attempt}.db", timestamp()));
        attempt += 1;
    }
    let target_str = target
        .to_str()
        .ok_or_else(|| AppError::Internal("Ruta de copia no válida".into()))?;
    conn.execute("VACUUM INTO ?1", [target_str])?;
    let metadata = std::fs::metadata(&target)?;
    Ok(BackupInfo {
        file_name: target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string(),
        path: target.display().to_string(),
        size_bytes: metadata.len(),
        modified_at: chrono::DateTime::<chrono::Local>::from(
            metadata.modified().unwrap_or(std::time::SystemTime::now()),
        )
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string(),
    })
}

/// Copia automática y limpieza de las N más antiguas.
pub fn auto(conn: &Connection, dir: &Path, keep: i64) -> AppResult<BackupInfo> {
    let info = create(conn, dir, "carnigest-auto")?;
    prune(dir, keep)?;
    Ok(info)
}

pub fn prune(dir: &Path, keep: i64) -> AppResult<()> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("carnigest-auto-") && n.ends_with(".db"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    let keep = keep.max(1) as usize;
    if files.len() > keep {
        for old in &files[..files.len() - keep] {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(())
}

pub fn list(dir: &Path) -> AppResult<Vec<BackupInfo>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("db") {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        out.push(BackupInfo {
            file_name: path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string(),
            path: path.display().to_string(),
            size_bytes: metadata.len(),
            modified_at: chrono::DateTime::<chrono::Local>::from(
                metadata.modified().unwrap_or(std::time::SystemTime::now()),
            )
            .format("%Y-%m-%dT%H:%M:%S")
            .to_string(),
        });
    }
    out.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
    Ok(out)
}

/// Comprueba que el fichero es una base de datos CarniGest válida.
pub fn validate(path: &Path) -> AppResult<()> {
    if !path.exists() {
        return Err(AppError::Message("El archivo de copia no existe.".into()));
    }
    let conn = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|_| AppError::Message("El archivo seleccionado no es una base de datos válida.".into()))?;
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|_| AppError::Message("La copia está dañada o no es válida.".into()))?;
    if integrity != "ok" {
        return Err(AppError::Message(
            "La copia está dañada y no se puede restaurar.".into(),
        ));
    }
    let has_sales: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'sales'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has_sales == 0 {
        return Err(AppError::Message(
            "El archivo no parece una copia de CarniGest.".into(),
        ));
    }
    Ok(())
}

pub fn mark_backup_done(conn: &Connection) -> AppResult<()> {
    db::set_setting(conn, "last_backup_at", &db::now_iso())?;
    Ok(())
}

/// Días desde la última copia externa (aviso a los 7 días, RF-BCK-04).
pub fn days_since_last_backup(conn: &Connection) -> Option<i64> {
    let last = db::get_setting(conn, "last_backup_at")?;
    if last.is_empty() {
        return None;
    }
    let parsed = chrono::NaiveDateTime::parse_from_str(&last, "%Y-%m-%dT%H:%M:%S").ok()?;
    Some((chrono::Local::now().naive_local() - parsed).num_days())
}

pub fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|iter| {
            iter.flatten()
                .filter_map(|e| e.metadata().ok())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}
