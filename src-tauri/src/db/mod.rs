use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Local;
use rusqlite::{Connection, TransactionBehavior};
use unicode_normalization::UnicodeNormalization;

use crate::error::{AppError, AppResult};
use crate::models::Session;

pub mod schema_version {
    pub const CURRENT: i64 = 4;
}

/// Abre la base de datos con la configuración exigida (WAL, FK, busy timeout).
pub fn open(path: &Path) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_millis(5000))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "wal_autocheckpoint", 1000)?;
    let _mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
    Ok(conn)
}

/// Aplica las migraciones embebidas de forma transaccional.
pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 1 {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
        tracing::info!("Migración 1 aplicada: esquema inicial creado");
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 2 {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema_v2.sql"))?;
        tx.pragma_update(None, "user_version", 2)?;
        tx.commit()?;
        tracing::info!("Migración 2 aplicada: registros fiscales VERI*FACTU");
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 3 {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema_v3.sql"))?;
        tx.pragma_update(None, "user_version", 3)?;
        tx.commit()?;
        tracing::info!("Migración 3 aplicada: borradores de factura");
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 4 {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema_v4.sql"))?;
        tx.pragma_update(None, "user_version", 4)?;
        tx.commit()?;
        tracing::info!("Migración 4 aplicada: permisos por módulo y formas de pago");
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > schema_version::CURRENT {
        return Err(AppError::Message(
            "La base de datos pertenece a una versión más reciente de CarniGest. Actualiza la aplicación."
                .into(),
        ));
    }
    Ok(())
}

/// Cierra la base de datos de forma ordenada (checkpoint WAL).
pub fn checkpoint(conn: &Connection) {
    if let Err(e) = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);") {
        tracing::warn!("No se pudo hacer checkpoint del WAL: {e}");
    }
}

pub fn now_iso() -> String {
    // Hora local sin desfase, para que los filtros por fecha sean directos.
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

/// Minúsculas sin tildes y con espacios normalizados, para búsquedas.
pub fn normalize_text(input: &str) -> String {
    let lowered = input.trim().to_lowercase();
    let stripped: String = lowered
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect();
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        [key],
        |r| r.get::<_, String>(0),
    )
    .ok()
}

pub fn get_setting_or(conn: &Connection, key: &str, default: &str) -> String {
    get_setting(conn, key).filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string())
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

pub fn get_bool_setting(conn: &Connection, key: &str, default: bool) -> bool {
    match get_setting(conn, key).as_deref() {
        Some("1") | Some("true") | Some("si") | Some("sí") => true,
        Some("0") | Some("false") | Some("no") => false,
        _ => default,
    }
}

pub fn get_i64_setting(conn: &Connection, key: &str, default: i64) -> i64 {
    get_setting(conn, key)
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(default)
}

pub fn ensure_defaults(conn: &Connection) -> AppResult<()> {
    let defaults: &[(&str, &str)] = &[
        ("setup_complete", "0"),
        ("business_name", ""),
        ("legal_name", ""),
        ("nif", ""),
        ("address", ""),
        ("postal_code", ""),
        ("city", ""),
        ("province", ""),
        ("phone", ""),
        ("email", ""),
        ("vat_regime", "GENERAL"),
        ("theme", "green"),
        ("allow_negative_stock", "warn"),
        ("expiry_alert_days", "3"),
        ("cashier_discount_limit_bps", "1000"),
        ("ticket_footer", "Gracias por su compra"),
        ("ticket_copies", "1"),
        ("ticket_font_family", "mono"),
        ("ticket_font_size", "10.5"),
        ("ticket_bold", "0"),
        ("invoice_numbering", "SEQUENTIAL"),
        ("printer_name", ""),
        ("ean_prefix", "22"),
        ("auto_backup_on_close", "1"),
        ("auto_backup_on_exit", "1"),
        ("backups_to_keep", "10"),
        ("last_external_backup", ""),
        ("font_scale", "normal"),
        ("inactivity_minutes", "0"),
        ("demo_data", "0"),
        ("last_backup_at", ""),
        ("verifactu_enabled", "1"),
        ("verifactu_environment", "test"),
        ("verifactu_cert_path", ""),
        ("verifactu_cert_type", "personal"),
        ("verifactu_nif", ""),
        ("verifactu_software_name", "CarniGest"),
        ("verifactu_software_nif", ""),
        ("verifactu_software_id", "CG"),
        ("verifactu_software_version", "1.0.0"),
        ("verifactu_install_id", ""),
        ("verifactu_last_send_at", ""),
        ("verifactu_wait_seconds", "60"),
        ("verifactu_declaration_at", ""),
    ];
    for (k, v) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
            rusqlite::params![k, v],
        )?;
    }
    Ok(())
}

/// Registro de auditoría (inmutable por trigger). Debe ejecutarse en la misma
/// transacción que la acción auditada.
pub fn audit(
    conn: &Connection,
    session: Option<&Session>,
    action: &str,
    entity: Option<&str>,
    entity_id: Option<&str>,
    details: Option<&str>,
) -> AppResult<()> {
    let at = now_iso();
    let (user_id, username) = match session {
        Some(s) => (Some(s.user_id), s.username.clone()),
        None => (None, String::new()),
    };
    conn.execute(
        "INSERT INTO audit_logs (at, user_id, username, action, entity, entity_id, details)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![at, user_id, username, action, entity, entity_id, details],
    )?;
    Ok(())
}

/// Reserva el siguiente número correlativo de una serie. Debe llamarse dentro
/// de la transacción `BEGIN IMMEDIATE` que guarda el documento.
pub fn take_number(conn: &Connection, series: &str) -> AppResult<i64> {
    conn.execute(
        "INSERT OR IGNORE INTO counters (series, next_value) VALUES (?1, 1)",
        [series],
    )?;
    let next: i64 = conn
        .query_row(
            "SELECT next_value FROM counters WHERE series = ?1",
            [series],
            |r| r.get(0),
        )
        .map_err(|_| AppError::Internal(format!("Serie desconocida: {series}")))?;
    conn.execute(
        "UPDATE counters SET next_value = next_value + 1 WHERE series = ?1",
        [series],
    )?;
    Ok(next)
}

pub fn format_number(series: &str, number: i64) -> String {
    format!("{series}-{number:06}")
}

/// Directorio de datos de la aplicación (RNF-13).
pub fn data_dir(app: &tauri::AppHandle) -> AppResult<PathBuf> {
    use tauri::Manager;
    app.path()
        .app_data_dir()
        .map_err(|e| AppError::Internal(format!("No se pudo resolver el directorio de datos: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_tildes_y_mayusculas() {
        assert_eq!(normalize_text("Jamón Ibérico"), "jamon iberico");
        assert_eq!(normalize_text("  CHULETÓN   de Ternera "), "chuleton de ternera");
        assert_eq!(normalize_text("Año"), "ano");
    }

    #[test]
    fn abre_y_migra_en_memoria() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(include_str!("schema.sql")).unwrap();
        // Los datos iniciales están presentes.
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM counters", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3);
    }
}
