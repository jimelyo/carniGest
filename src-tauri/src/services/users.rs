//! Gestión de usuarios (solo ADMIN), con protección del último administrador.

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{
    normalize_nav_sections, parse_nav_sections, NewUserInput, Role, Session, UpdateUserInput, User,
};
use crate::services::auth;

pub fn list(conn: &Connection) -> AppResult<Vec<User>> {
    let mut stmt = conn.prepare(
        "SELECT id, username, full_name, role, secret_kind, active, created_at, nav_sections
         FROM users ORDER BY active DESC, username COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        let role = Role::parse(&r.get::<_, String>(3)?).unwrap_or(Role::Cajero);
        let raw: String = r.get(7)?;
        Ok(User {
            id: r.get(0)?,
            username: r.get(1)?,
            full_name: r.get(2)?,
            role,
            secret_kind: r.get(4)?,
            active: r.get::<_, i64>(5)? == 1,
            created_at: r.get(6)?,
            nav_sections: parse_nav_sections(&raw, role),
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn create(conn: &Connection, session: &Session, input: &NewUserInput) -> AppResult<User> {
    let username = input.username.trim();
    if username.chars().count() < 3 {
        return Err(AppError::validation(
            "El nombre de usuario debe tener al menos 3 caracteres.",
        ));
    }
    auth::validate_secret_format(&input.secret_kind, &input.secret)?;
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM users WHERE username = ?1 COLLATE NOCASE",
        [username],
        |r| r.get(0),
    )?;
    if exists > 0 {
        return Err(AppError::validation(
            "Ya existe un usuario con ese nombre.",
        ));
    }
    let hash = auth::hash_secret(&input.secret)?;
    let now = db::now_iso();
    let nav_sections = normalize_nav_sections(input.role, input.nav_sections.as_deref());
    let nav_json = serde_json::to_string(&nav_sections).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "INSERT INTO users (username, full_name, role, secret_hash, secret_kind, active, created_at, updated_at, nav_sections)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6, ?7)",
        params![
            username,
            input.full_name.trim(),
            input.role.as_str(),
            hash,
            input.secret_kind,
            now,
            nav_json
        ],
    )?;
    let id = conn.last_insert_rowid();
    db::audit(
        conn,
        Some(session),
        "USER_CREATED",
        Some("user"),
        Some(&id.to_string()),
        Some(&format!("{username} ({})", input.role)),
    )?;
    Ok(User {
        id,
        username: username.to_string(),
        full_name: input.full_name.trim().to_string(),
        role: input.role,
        secret_kind: input.secret_kind.clone(),
        active: true,
        created_at: now,
        nav_sections,
    })
}

pub fn update(conn: &Connection, session: &Session, input: &UpdateUserInput) -> AppResult<()> {
    let (current_role, current_nav): (String, String) = conn.query_row(
        "SELECT role, nav_sections FROM users WHERE id = ?1",
        [input.id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let was_admin = current_role == "ADMIN";
    let will_be_admin = input.role == Role::Admin;

    if was_admin && (!will_be_admin || !input.active) {
        let active_admins: i64 = conn.query_row(
            "SELECT COUNT(*) FROM users WHERE role = 'ADMIN' AND active = 1 AND id <> ?1",
            [input.id],
            |r| r.get(0),
        )?;
        if active_admins == 0 {
            return Err(AppError::Message(
                "Debe existir al menos un administrador activo.".into(),
            ));
        }
        if input.id == session.user_id && !input.active {
            return Err(AppError::Message(
                "No puedes desactivar tu propio usuario.".into(),
            ));
        }
    }

    let existing_role = Role::parse(&current_role).unwrap_or(Role::Cajero);
    let existing_sections = parse_nav_sections(&current_nav, existing_role);
    let requested = input
        .nav_sections
        .clone()
        .unwrap_or(existing_sections);
    let nav_sections = normalize_nav_sections(input.role, Some(&requested));
    let nav_json = serde_json::to_string(&nav_sections).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "UPDATE users SET full_name = ?1, role = ?2, active = ?3, updated_at = ?4, nav_sections = ?5 WHERE id = ?6",
        params![
            input.full_name.trim(),
            input.role.as_str(),
            if input.active { 1 } else { 0 },
            db::now_iso(),
            nav_json,
            input.id
        ],
    )?;
    db::audit(
        conn,
        Some(session),
        "USER_UPDATED",
        Some("user"),
        Some(&input.id.to_string()),
        Some(&format!(
            "rol {} · activo {} · {} módulos",
            input.role,
            input.active,
            nav_sections.len()
        )),
    )?;
    Ok(())
}

pub fn reset_secret(
    conn: &Connection,
    session: &Session,
    user_id: i64,
    secret: &str,
    kind: &str,
) -> AppResult<()> {
    auth::validate_secret_format(kind, secret)?;
    let hash = auth::hash_secret(secret)?;
    let changed = conn.execute(
        "UPDATE users SET secret_hash = ?1, secret_kind = ?2, failed_attempts = 0, locked_until = NULL, updated_at = ?3 WHERE id = ?4",
        params![hash, kind, db::now_iso(), user_id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    db::audit(
        conn,
        Some(session),
        "USER_SECRET_RESET",
        Some("user"),
        Some(&user_id.to_string()),
        None,
    )?;
    Ok(())
}

/// Usuarios activos para el cambio rápido de cajero (RF-AUT-07).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashierOption {
    pub id: i64,
    pub username: String,
    pub full_name: String,
    pub role: String,
}

pub fn cashier_options(conn: &Connection) -> AppResult<Vec<CashierOption>> {
    let mut stmt = conn.prepare(
        "SELECT id, username, full_name, role FROM users WHERE active = 1 ORDER BY full_name, username",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CashierOption {
            id: r.get(0)?,
            username: r.get(1)?,
            full_name: r.get(2)?,
            role: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
