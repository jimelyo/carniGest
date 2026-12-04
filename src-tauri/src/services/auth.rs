//! Autenticación con Argon2id, bloqueo tras intentos fallidos y auditoría.

use argon2::password_hash::{rand_core::OsRng, PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Role, Session};

/// Hash Argon2id con sal aleatoria (RF-AUT-06).
pub fn hash_secret(secret: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default().hash_password(secret.as_bytes(), &salt)?;
    Ok(hash.to_string())
}

pub fn verify_secret(hash: &str, secret: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(secret.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// PIN: 4 a 8 dígitos. Contraseña: mínimo 6 caracteres.
pub fn validate_secret_format(kind: &str, secret: &str) -> AppResult<()> {
    match kind {
        "PIN" => {
            if secret.len() < 4 || secret.len() > 8 || !secret.chars().all(|c| c.is_ascii_digit()) {
                return Err(AppError::validation(
                    "El PIN debe tener entre 4 y 8 dígitos.",
                ));
            }
        }
        _ => {
            if secret.chars().count() < 6 {
                return Err(AppError::validation(
                    "La contraseña debe tener al menos 6 caracteres.",
                ));
            }
        }
    }
    Ok(())
}

/// Inicia sesión. Bloquea 60 segundos tras 5 intentos fallidos (RF-AUT-05).
pub fn login(conn: &Connection, username: &str, secret: &str) -> AppResult<Session> {
    let username = username.trim();
    if username.is_empty() || secret.is_empty() {
        return Err(AppError::validation("Introduce tu usuario y tu contraseña."));
    }

    let row = conn
        .query_row(
            "SELECT id, username, full_name, role, secret_hash, active, failed_attempts, locked_until, nav_sections
             FROM users WHERE username = ?1 COLLATE NOCASE",
            [username],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                    r.get::<_, String>(8)?,
                ))
            },
        )
        .optional()?;

    let Some((id, uname, full_name, role_str, hash, active, attempts, locked_until, nav_raw)) = row
    else {
        db::audit(
            conn,
            None,
            "LOGIN_FAILED",
            Some("user"),
            Some(username),
            Some("Usuario inexistente"),
        )?;
        return Err(AppError::Message(
            "Usuario o contraseña incorrectos.".into(),
        ));
    };

    let now = Utc::now().timestamp();
    if let Some(until) = locked_until {
        if until > now {
            let secs = until - now;
            return Err(AppError::Message(format!(
                "Demasiados intentos fallidos. Espera {secs} segundos antes de volver a intentarlo."
            )));
        }
    }

    if active == 0 {
        return Err(AppError::Message(
            "Este usuario está desactivado. Contacta con el administrador.".into(),
        ));
    }

    if !verify_secret(&hash, secret) {
        let attempts = attempts + 1;
        if attempts >= 5 {
            // Se mantiene el contador a 0 y se aplica el bloqueo de 60 s.
            conn.execute(
                "UPDATE users SET failed_attempts = 0, locked_until = ?1, updated_at = ?2 WHERE id = ?3",
                params![now + 60, db::now_iso(), id],
            )?;
            db::audit(
                conn,
                None,
                "LOGIN_FAILED",
                Some("user"),
                Some(&uname),
                Some("Bloqueo de 60 segundos por 5 intentos fallidos"),
            )?;
            return Err(AppError::Message(
                "Demasiados intentos fallidos. La cuenta estará bloqueada 60 segundos.".into(),
            ));
        }
        conn.execute(
            "UPDATE users SET failed_attempts = ?1, updated_at = ?2 WHERE id = ?3",
            params![attempts, db::now_iso(), id],
        )?;
        db::audit(
            conn,
            None,
            "LOGIN_FAILED",
            Some("user"),
            Some(&uname),
            Some(&format!("Intento fallido {attempts} de 5")),
        )?;
        return Err(AppError::Message(
            "Usuario o contraseña incorrectos.".into(),
        ));
    }

    let role = Role::parse(&role_str).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;

    conn.execute(
        "UPDATE users SET failed_attempts = 0, locked_until = NULL WHERE id = ?1",
        [id],
    )?;

    let session = Session {
        user_id: id,
        username: uname.clone(),
        full_name,
        role,
        nav_sections: crate::models::parse_nav_sections(&nav_raw, role),
    };
    db::audit(
        conn,
        Some(&session),
        "LOGIN_OK",
        Some("user"),
        Some(&uname),
        None,
    )?;
    Ok(session)
}

pub fn change_own_secret(
    conn: &Connection,
    session: &Session,
    current: &str,
    new_secret: &str,
    kind: &str,
) -> AppResult<()> {
    validate_secret_format(kind, new_secret)?;
    let hash: String = conn.query_row(
        "SELECT secret_hash FROM users WHERE id = ?1",
        [session.user_id],
        |r| r.get(0),
    )?;
    if !verify_secret(&hash, current) {
        return Err(AppError::Message(
            "La contraseña actual no es correcta.".into(),
        ));
    }
    let new_hash = hash_secret(new_secret)?;
    conn.execute(
        "UPDATE users SET secret_hash = ?1, secret_kind = ?2, updated_at = ?3 WHERE id = ?4",
        params![new_hash, kind, db::now_iso(), session.user_id],
    )?;
    db::audit(
        conn,
        Some(session),
        "SECRET_CHANGED",
        Some("user"),
        Some(&session.username),
        None,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_verifica_y_no_expone_el_secreto() {
        let h = hash_secret("secreto-123").unwrap();
        assert!(verify_secret(&h, "secreto-123"));
        assert!(!verify_secret(&h, "otro"));
        assert!(!h.contains("secreto-123"));
        assert!(h.starts_with("$argon2id$"));
    }

    #[test]
    fn formato_de_pin_y_contrasena() {
        assert!(validate_secret_format("PIN", "1234").is_ok());
        assert!(validate_secret_format("PIN", "123").is_err());
        assert!(validate_secret_format("PIN", "123456789").is_err());
        assert!(validate_secret_format("PIN", "12a4").is_err());
        assert!(validate_secret_format("PASSWORD", "123456").is_ok());
        assert!(validate_secret_format("PASSWORD", "12345").is_err());
    }
}
