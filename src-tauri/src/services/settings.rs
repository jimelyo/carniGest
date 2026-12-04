//! Configuración del negocio (clave/valor) con validación en backend.

use std::collections::HashMap;

use rusqlite::Connection;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::Session;
use crate::services::validation;

pub const EDITABLE_KEYS: &[&str] = &[
    "business_name",
    "legal_name",
    "nif",
    "address",
    "postal_code",
    "city",
    "province",
    "phone",
    "email",
    "vat_regime",
    "theme",
    "allow_negative_stock",
    "expiry_alert_days",
    "cashier_discount_limit_bps",
    "ticket_footer",
    "ticket_copies",
    "ticket_font_family",
    "ticket_font_size",
    "ticket_bold",
    "invoice_numbering",
    "printer_name",
    "ean_prefix",
    "auto_backup_on_close",
    "auto_backup_on_exit",
    "backups_to_keep",
    "font_scale",
    "inactivity_minutes",
];

pub fn all(conn: &Connection) -> AppResult<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings ORDER BY key")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut map = HashMap::new();
    for row in rows {
        let (k, v) = row?;
        map.insert(k, v);
    }
    Ok(map)
}

pub fn business_name(conn: &Connection) -> String {
    match db::get_setting(conn, "business_name") {
        Some(v) if !v.trim().is_empty() => v,
        _ => "Mi Carnicería".to_string(),
    }
}

pub fn vat_regime(conn: &Connection) -> String {
    db::get_setting_or(conn, "vat_regime", "GENERAL")
}

pub fn validate_patch(patch: &HashMap<String, String>) -> AppResult<()> {
    for key in patch.keys() {
        if !EDITABLE_KEYS.contains(&key.as_str()) {
            return Err(AppError::validation(format!(
                "El ajuste «{key}» no es modificable."
            )));
        }
    }

    if let Some(v) = patch.get("theme") {
        if !matches!(v.as_str(), "green" | "blue" | "red") {
            return Err(AppError::validation("Color principal no válido."));
        }
    }
    if let Some(v) = patch.get("vat_regime") {
        if !matches!(v.as_str(), "GENERAL" | "RE") {
            return Err(AppError::validation("Régimen de IVA no válido."));
        }
    }
    if let Some(v) = patch.get("ticket_font_family") {
        if !matches!(v.as_str(), "mono" | "sans" | "serif" | "arial" | "courier") {
            return Err(AppError::validation("Tipo de letra del ticket no válido."));
        }
    }
    if let Some(v) = patch.get("ticket_font_size") {
        let size: f64 = v
            .trim()
            .replace(',', ".")
            .parse()
            .map_err(|_| AppError::validation("Tamaño de letra del ticket no válido."))?;
        if !(7.0..=18.0).contains(&size) {
            return Err(AppError::validation(
                "El tamaño de letra del ticket debe estar entre 7 y 18 pt.",
            ));
        }
    }
    if let Some(v) = patch.get("ticket_bold") {
        if !matches!(v.as_str(), "0" | "1") {
            return Err(AppError::validation("Valor de letra gruesa no válido."));
        }
    }
    if let Some(v) = patch.get("invoice_numbering") {
        if !matches!(v.as_str(), "SEQUENTIAL" | "YEAR" | "MONTH" | "DATE") {
            return Err(AppError::validation(
                "Tipo de numeración de factura no válido.",
            ));
        }
    }
    if let Some(v) = patch.get("allow_negative_stock") {
        if !matches!(v.as_str(), "warn" | "block") {
            return Err(AppError::validation("Política de stock no válida."));
        }
    }
    if let Some(v) = patch.get("font_scale") {
        if !matches!(v.as_str(), "normal" | "large") {
            return Err(AppError::validation("Tamaño de letra no válido."));
        }
    }
    if let Some(v) = patch.get("nif") {
        if !v.trim().is_empty() && !validation::validate_spanish_id(v) {
            return Err(AppError::validation("El NIF/CIF no es válido."));
        }
    }
    if let Some(v) = patch.get("postal_code") {
        if !v.trim().is_empty() && !validation::validate_postal_code(v) {
            return Err(AppError::validation(
                "El código postal debe tener 5 dígitos.",
            ));
        }
    }
    if let Some(v) = patch.get("email") {
        if !validation::validate_email(v) {
            return Err(AppError::validation("El correo electrónico no es válido."));
        }
    }
    for (key, min, max) in [
        ("expiry_alert_days", 0_i64, 365_i64),
        ("cashier_discount_limit_bps", 0, 10_000),
        ("ticket_copies", 1, 5),
        ("backups_to_keep", 1, 100),
        ("inactivity_minutes", 0, 240),
    ] {
        if let Some(v) = patch.get(key) {
            let parsed: i64 = v
                .trim()
                .parse()
                .map_err(|_| AppError::validation(format!("El valor de «{key}» no es un número.")))?;
            if parsed < min || parsed > max {
                return Err(AppError::validation(format!(
                    "El valor de «{key}» debe estar entre {min} y {max}."
                )));
            }
        }
    }
    if let Some(v) = patch.get("ean_prefix") {
        if !(v.len() == 2 || v.len() == 3) || !v.chars().all(|c| c.is_ascii_digit()) {
            return Err(AppError::validation(
                "El prefijo de balanza debe tener 2 o 3 dígitos.",
            ));
        }
    }
    Ok(())
}

pub fn update(
    conn: &Connection,
    session: &Session,
    patch: &HashMap<String, String>,
) -> AppResult<HashMap<String, String>> {
    validate_patch(patch)?;
    for (k, v) in patch {
        db::set_setting(conn, k, v.trim())?;
    }
    let details = serde_json::to_string(patch).ok();
    db::audit(
        conn,
        Some(session),
        "SETTINGS_UPDATED",
        Some("settings"),
        None,
        details.as_deref(),
    )?;
    all(conn)
}
