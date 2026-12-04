//! Comandos del sistema: arranque, sesión, configuración, usuarios, auditoría,
//! copias de seguridad y exportaciones.

use std::collections::HashMap;

use tauri::State;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{AppInfo, AuditEntry, BackupInfo, NewUserInput, Session, UpdateUserInput};
use crate::services::{auth, backup, settings, setup, users};
use crate::state::AppState;

#[tauri::command]
pub fn needs_setup(state: State<'_, AppState>) -> AppResult<bool> {
    state.with_conn(|conn| Ok(!setup::is_complete(conn)))
}

#[tauri::command]
pub fn complete_setup(state: State<'_, AppState>, input: setup::SetupInput) -> AppResult<Session> {
    let session = state.with_tx(|tx| setup::complete_setup(tx, &input))?;
    state.set_session(Some(session.clone()));
    Ok(session)
}

#[tauri::command]
pub fn login(state: State<'_, AppState>, username: String, secret: String) -> AppResult<Session> {
    let session = state.with_tx(|tx| auth::login(tx, &username, &secret))?;
    state.set_session(Some(session.clone()));
    Ok(session)
}

#[tauri::command]
pub fn logout(state: State<'_, AppState>) -> AppResult<()> {
    if let Some(session) = state.session() {
        state.with_conn(|conn| {
            db::audit(conn, Some(&session), "LOGOUT", Some("user"), Some(&session.username), None)
        })?;
    }
    state.set_session(None);
    Ok(())
}

#[tauri::command]
pub fn current_session(state: State<'_, AppState>) -> Option<Session> {
    state.session()
}

#[tauri::command]
pub fn change_secret(
    state: State<'_, AppState>,
    current: String,
    new_secret: String,
    kind: String,
) -> AppResult<()> {
    let session = state.require_session()?;
    state.with_conn(|conn| auth::change_own_secret(conn, &session, &current, &new_secret, &kind))
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppResult<AppInfo> {
    state.with_conn(|conn| {
        Ok(AppInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            business_name: settings::business_name(conn),
            db_path: state.db_path.display().to_string(),
            data_dir: state.data_dir.display().to_string(),
            setup_complete: setup::is_complete(conn),
            session: state.session(),
        })
    })
}

/// Cambio rápido de cajero con PIN sin cerrar la caja (RF-AUT-07).
#[tauri::command]
pub fn switch_user_by_pin(state: State<'_, AppState>, pin: String) -> AppResult<Session> {
    let session = state.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, username, full_name, role, secret_hash, nav_sections FROM users
             WHERE active = 1 AND secret_kind = 'PIN'",
        )?;
        let rows: Vec<(i64, String, String, String, String, String)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for (id, username, full_name, role, hash, nav_raw) in rows {
            if auth::verify_secret(&hash, pin.trim()) {
                let Some(role) = crate::models::Role::parse(&role) else { continue };
                let session = Session {
                    user_id: id,
                    username,
                    full_name,
                    role,
                    nav_sections: crate::models::parse_nav_sections(&nav_raw, role),
                };
                db::audit(conn, Some(&session), "QUICK_SWITCH", Some("user"), Some(&session.username), None)?;
                return Ok(session);
            }
        }
        Err(AppError::Message("PIN no válido.".into()))
    })?;
    state.set_session(Some(session.clone()));
    Ok(session)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<HashMap<String, String>> {
    state.require_session()?;
    state.with_conn(|conn| settings::all(conn))
}

#[tauri::command]
pub fn update_settings(
    state: State<'_, AppState>,
    patch: HashMap<String, String>,
) -> AppResult<HashMap<String, String>> {
    let session = state.require_admin()?;
    state.with_conn(|conn| settings::update(conn, &session, &patch))
}

#[tauri::command]
pub fn list_users(state: State<'_, AppState>) -> AppResult<Vec<crate::models::User>> {
    state.require_admin()?;
    state.with_conn(|conn| users::list(conn))
}

#[tauri::command]
pub fn create_user(state: State<'_, AppState>, input: NewUserInput) -> AppResult<crate::models::User> {
    let session = state.require_admin()?;
    state.with_conn(|conn| users::create(conn, &session, &input))
}

#[tauri::command]
pub fn update_user(state: State<'_, AppState>, input: UpdateUserInput) -> AppResult<()> {
    let session = state.require_admin()?;
    state.with_conn(|conn| users::update(conn, &session, &input))
}

#[tauri::command]
pub fn reset_user_secret(
    state: State<'_, AppState>,
    user_id: i64,
    secret: String,
    kind: String,
) -> AppResult<()> {
    let session = state.require_admin()?;
    state.with_conn(|conn| users::reset_secret(conn, &session, user_id, &secret, &kind))
}

#[tauri::command]
pub fn cashier_options(state: State<'_, AppState>) -> AppResult<Vec<users::CashierOption>> {
    state.require_session()?;
    state.with_conn(|conn| users::cashier_options(conn))
}

#[tauri::command]
pub fn list_vat_rates(state: State<'_, AppState>) -> AppResult<Vec<crate::models::VatRate>> {
    state.require_session()?;
    state.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT bps, label, re_bps, active FROM vat_rates ORDER BY bps",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(crate::models::VatRate {
                bps: r.get(0)?,
                label: r.get(1)?,
                re_bps: r.get(2)?,
                active: r.get::<_, i64>(3)? == 1,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

#[tauri::command]
pub fn list_payment_methods(
    state: State<'_, AppState>,
) -> AppResult<Vec<crate::models::PaymentMethodOption>> {
    state.require_session()?;
    state.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT code, active, sort_order FROM payment_methods ORDER BY sort_order, code",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(crate::models::PaymentMethodOption {
                code: r.get(0)?,
                active: r.get::<_, i64>(1)? == 1,
                sort_order: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

#[tauri::command]
pub fn save_vat_rate(
    state: State<'_, AppState>,
    bps: i64,
    label: String,
    re_bps: i64,
    active: bool,
) -> AppResult<()> {
    let session = state.require_admin()?;
    if !(0..=10_000).contains(&bps) || re_bps < 0 || label.trim().is_empty() {
        return Err(AppError::validation("El tipo de IVA no es válido."));
    }
    state.with_conn(|conn| {
        conn.execute(
            "INSERT INTO vat_rates (bps, label, re_bps, active) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(bps) DO UPDATE SET label = excluded.label, re_bps = excluded.re_bps, active = excluded.active",
            rusqlite::params![bps, label.trim(), re_bps, active as i64],
        )?;
        db::audit(
            conn,
            Some(&session),
            "VAT_RATE_UPDATED",
            Some("vat_rate"),
            Some(&bps.to_string()),
            Some(label.trim()),
        )
    })
}

#[tauri::command]
pub fn set_payment_method_active(
    state: State<'_, AppState>,
    code: String,
    active: bool,
) -> AppResult<()> {
    let session = state.require_admin()?;
    state.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE payment_methods SET active = ?1 WHERE code = ?2",
            rusqlite::params![active as i64, code],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound);
        }
        db::audit(
            conn,
            Some(&session),
            "PAYMENT_METHOD_UPDATED",
            Some("payment_method"),
            Some(&code),
            Some(if active { "activa" } else { "inactiva" }),
        )
    })
}

#[tauri::command]
pub fn add_vat_rate(
    state: State<'_, AppState>,
    bps: i64,
    label: String,
    re_bps: i64,
) -> AppResult<()> {
    let session = state.require_admin()?;
    if !(0..=10_000).contains(&bps) || re_bps < 0 || label.trim().is_empty() {
        return Err(AppError::validation("El tipo de IVA no es válido."));
    }
    state.with_conn(|conn| {
        conn.execute(
            "INSERT OR REPLACE INTO vat_rates (bps, label, re_bps, active) VALUES (?1, ?2, ?3, 1)",
            rusqlite::params![bps, label.trim(), re_bps],
        )?;
        db::audit(
            conn,
            Some(&session),
            "VAT_RATE_CREATED",
            Some("vat_rate"),
            Some(&bps.to_string()),
            Some(label.trim()),
        )
    })
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub username: Option<String>,
    pub action: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: i64,
}

fn default_limit() -> i64 {
    200
}

#[tauri::command]
pub fn list_audit(state: State<'_, AppState>, filter: AuditFilter) -> AppResult<Vec<AuditEntry>> {
    state.require_admin()?;
    state.with_conn(|conn| {
        let mut sql = String::from(
            "SELECT id, at, user_id, username, action, entity, entity_id, details
             FROM audit_logs WHERE 1 = 1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(from) = filter.from.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND substr(at, 1, 10) >= ?");
            args.push(Box::new(from.to_string()));
        }
        if let Some(to) = filter.to.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND substr(at, 1, 10) <= ?");
            args.push(Box::new(to.to_string()));
        }
        if let Some(username) = filter.username.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND username LIKE ?");
            args.push(Box::new(format!("%{username}%")));
        }
        if let Some(action) = filter.action.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND action = ?");
            args.push(Box::new(action.to_string()));
        }
        sql.push_str(" ORDER BY id DESC LIMIT ?");
        args.push(Box::new(filter.limit.clamp(1, 2000)));
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
            Ok(AuditEntry {
                id: r.get(0)?,
                at: r.get(1)?,
                user_id: r.get(2)?,
                username: r.get(3)?,
                action: r.get(4)?,
                entity: r.get(5)?,
                entity_id: r.get(6)?,
                details: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

#[tauri::command]
pub fn backup_now(state: State<'_, AppState>, directory: Option<String>) -> AppResult<BackupInfo> {
    let session = state.require_admin()?;
    let dir = directory
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| state.backups_dir.clone());
    let info = state.with_conn(|conn| backup::create(conn, &dir, "carnigest-manual"))?;
    // Registrar la copia también dentro de la base de datos.
    state.with_conn(|conn| {
        backup::mark_backup_done(conn)?;
        db::audit(
            conn,
            Some(&session),
            "BACKUP_CREATED",
            Some("backup"),
            Some(&info.file_name),
            Some(&info.path),
        )
    })?;
    Ok(info)
}

#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> AppResult<Vec<BackupInfo>> {
    state.require_admin()?;
    backup::list(&state.backups_dir)
}

#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, path: String) -> AppResult<()> {
    let session = state.require_admin()?;
    let source = std::path::PathBuf::from(&path);
    backup::validate(&source)?;
    // Copia de seguridad del estado actual antes de restaurar.
    let safety = state.with_conn(|conn| backup::create(conn, &state.backups_dir, "carnigest-pre-restore"))?;
    state.replace_database(&source)?;
    state.set_session(None);
    state.with_conn(|conn| {
        db::audit(
            conn,
            Some(&session),
            "BACKUP_RESTORED",
            Some("backup"),
            Some(&source.display().to_string()),
            Some(&format!("Copia previa: {}", safety.file_name)),
        )
    })?;
    Ok(())
}

#[tauri::command]
pub fn reset_all_data(state: State<'_, AppState>) -> AppResult<()> {
    let session = state.require_admin()?;
    let temp = state.data_dir.join("reset-all.tmp.db");
    state.with_conn(|conn| {
        crate::services::maintenance::create_reset_copy(conn, &temp)
    })?;
    state.replace_database(&temp)?;
    for suffix in ["", "-wal", "-shm"] {
        let path = if suffix.is_empty() {
            temp.clone()
        } else {
            std::path::PathBuf::from(format!("{}{}", temp.display(), suffix))
        };
        let _ = std::fs::remove_file(path);
    }
    state.with_conn(|conn| {
        db::audit(
            conn,
            Some(&session),
            "DATA_RESET",
            Some("settings"),
            None,
            Some("Datos de negocio restablecidos; usuarios y configuración conservados"),
        )
    })?;
    Ok(())
}

#[tauri::command]
pub fn backup_status(state: State<'_, AppState>) -> AppResult<serde_json::Value> {
    state.require_admin()?;
    state.with_conn(|conn| {
        Ok(serde_json::json!({
            "lastBackupAt": db::get_setting(conn, "last_backup_at").unwrap_or_default(),
            "daysSince": backup::days_since_last_backup(conn),
            "backupsDir": state.backups_dir.display().to_string(),
            "autoOnClose": db::get_bool_setting(conn, "auto_backup_on_close", true),
            "autoOnExit": db::get_bool_setting(conn, "auto_backup_on_exit", true),
            "keep": db::get_i64_setting(conn, "backups_to_keep", 10),
            "diskBytes": backup::dir_size(&state.backups_dir),
        }))
    })
}

#[tauri::command]
pub fn export_csv(
    state: State<'_, AppState>,
    path: String,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
) -> AppResult<()> {
    let session = state.require_session()?;
    let mut text = String::from("\u{feff}");
    text.push_str(&headers.iter().map(|h| escape_csv(h)).collect::<Vec<_>>().join(";"));
    text.push_str("\r\n");
    for row in &rows {
        text.push_str(&row.iter().map(|c| escape_csv(c)).collect::<Vec<_>>().join(";"));
        text.push_str("\r\n");
    }
    std::fs::write(&path, text.as_bytes())?;
    let file_name = std::path::Path::new(&path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("exportación")
        .to_string();
    state.with_conn(|conn| {
        db::audit(
            conn,
            Some(&session),
            "CSV_EXPORTED",
            Some("file"),
            Some(&file_name),
            Some(&format!("{} filas", rows.len())),
        )
    })?;
    Ok(())
}

fn escape_csv(value: &str) -> String {
    if value.contains(';') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

// ---------------------------------------------------------------------------
// Diálogos nativos (las rutas se eligen en Rust; el frontend nunca toca el disco)
// ---------------------------------------------------------------------------

fn file_dialog(app: &tauri::AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog().file()
}

#[tauri::command]
pub fn pick_save_file(
    app: tauri::AppHandle,
    default_name: String,
    filters: Option<Vec<(String, Vec<String>)>>,
) -> AppResult<Option<String>> {
    let mut builder = file_dialog(&app);
    if !default_name.trim().is_empty() {
        builder = builder.set_file_name(default_name.trim());
    }
    if let Some(filters) = filters {
        for (name, extensions) in filters {
            let refs: Vec<&str> = extensions.iter().map(|e| e.as_str()).collect();
            builder = builder.add_filter(&name, &refs);
        }
    }
    let Some(path) = builder.blocking_save_file() else {
        return Ok(None);
    };
    Ok(path
        .into_path()
        .ok()
        .map(|p| p.display().to_string()))
}

#[tauri::command]
pub fn pick_folder(app: tauri::AppHandle) -> AppResult<Option<String>> {
    let builder = file_dialog(&app);
    let Some(path) = builder.blocking_pick_folder() else {
        return Ok(None);
    };
    Ok(path.into_path().ok().map(|p| p.display().to_string()))
}

#[tauri::command]
pub fn pick_open_file(
    app: tauri::AppHandle,
    filters: Option<Vec<(String, Vec<String>)>>,
) -> AppResult<Option<String>> {
    let mut builder = file_dialog(&app);
    if let Some(filters) = filters {
        for (name, extensions) in filters {
            let refs: Vec<&str> = extensions.iter().map(|e| e.as_str()).collect();
            builder = builder.add_filter(&name, &refs);
        }
    }
    let Some(path) = builder.blocking_pick_file() else {
        return Ok(None);
    };
    Ok(path
        .into_path()
        .ok()
        .map(|p| p.display().to_string()))
}

