//! Mantenimiento: restablecer los datos de negocio conservando usuarios y configuración.

use std::path::Path;

use rusqlite::Connection;

use crate::db;
use crate::error::{AppError, AppResult};

/// Crea una base de datos nueva y limpia copiando de la actual:
/// - todos los usuarios, incluidos los bloqueados (activo = 0);
/// - la configuración del negocio (settings);
/// - las categorías y las formas de pago configuradas.
///
/// No se copian productos, ventas, compras, stock, clientes, proveedores,
/// gastos, caja, auditoría ni registros fiscales.
pub fn create_reset_copy(source: &Connection, path: &Path) -> AppResult<()> {
    for suffix in ["", "-wal", "-shm"] {
        let p = if suffix.is_empty() {
            path.to_path_buf()
        } else {
            std::path::PathBuf::from(format!("{}{}", path.display(), suffix))
        };
        if p.exists() {
            std::fs::remove_file(&p)?;
        }
    }

    let mut fresh = db::open(path)?;
    db::migrate(&mut fresh)?;
    db::ensure_defaults(&fresh)?;

    // Configuración del negocio.
    {
        let mut stmt = source.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (key, value) = row?;
            db::set_setting(&fresh, &key, &value)?;
        }
    }

    // Categorías.
    {
        let mut stmt = source
            .prepare("SELECT id, name, sort_order, color, active FROM categories ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;
        for row in rows {
            let (id, name, sort_order, color, active) = row?;
            fresh.execute(
                "INSERT OR REPLACE INTO categories (id, name, sort_order, color, active)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![id, name, sort_order, color, active],
            )?;
        }
    }

    // Formas de pago configuradas.
    {
        let mut stmt = source.prepare("SELECT code, active, sort_order FROM payment_methods")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (code, active, sort_order) = row?;
            fresh.execute(
                "INSERT OR REPLACE INTO payment_methods (code, active, sort_order)
                 VALUES (?1, ?2, ?3)",
                rusqlite::params![code, active, sort_order],
            )?;
        }
    }

    // Usuarios (se conservan todos, también los desactivados/bloqueados).
    {
        let mut stmt = source.prepare(
            "SELECT id, username, full_name, role, secret_hash, secret_kind, active,
                    failed_attempts, locked_until, created_at, updated_at, nav_sections
             FROM users ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<i64>>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, String>(11)?,
            ))
        })?;
        for row in rows {
            let (
                id,
                username,
                full_name,
                role,
                hash,
                kind,
                active,
                attempts,
                locked,
                created,
                updated,
                nav,
            ) = row?;
            fresh.execute(
                "INSERT INTO users
                 (id, username, full_name, role, secret_hash, secret_kind, active,
                  failed_attempts, locked_until, created_at, updated_at, nav_sections)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                rusqlite::params![
                    id, username, full_name, role, hash, kind, active, attempts, locked, created,
                    updated, nav
                ],
            )?;
        }
    }

    let admin_count: i64 = fresh.query_row(
        "SELECT COUNT(*) FROM users WHERE role = 'ADMIN' AND active = 1",
        [],
        |r| r.get(0),
    )?;
    if admin_count == 0 {
        return Err(AppError::Message(
            "No se puede restablecer: no quedaría ningún administrador activo.".into(),
        ));
    }

    db::checkpoint(&fresh);
    Ok(())
}
