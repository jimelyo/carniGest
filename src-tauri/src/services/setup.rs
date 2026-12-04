//! Asistente de primer arranque (RF-CFG-01) y datos de ejemplo.

use rusqlite::{params, Connection};
use serde::Deserialize;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Role, Session};
use crate::services::{auth, validation};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupInput {
    pub business_name: String,
    pub legal_name: String,
    pub nif: String,
    pub address: String,
    pub postal_code: String,
    pub city: String,
    pub province: String,
    pub phone: String,
    pub email: String,
    pub vat_regime: String,
    pub theme: String,
    pub admin_username: String,
    pub admin_full_name: String,
    pub admin_secret: String,
    pub admin_secret_kind: String,
    #[serde(default)]
    pub demo_data: bool,
}

pub fn is_complete(conn: &Connection) -> bool {
    db::get_bool_setting(conn, "setup_complete", false)
}

/// Datos fijos de la instalación de demostración (solo pruebas internas).
#[cfg(test)]
pub fn demo_input() -> SetupInput {
    SetupInput {
        business_name: "Carnicería La Amiga".into(),
        legal_name: "Carnicería La Amiga S.L.".into(),
        nif: "B12345674".into(),
        address: "Calle Mayor 14".into(),
        postal_code: "41701".into(),
        city: "Dos Hermanas".into(),
        province: "Sevilla".into(),
        phone: "955 123 456".into(),
        email: "hola@carniceriamiga.es".into(),
        vat_regime: "GENERAL".into(),
        theme: "green".into(),
        admin_username: "demo".into(),
        admin_full_name: "Usuario de demostración".into(),
        admin_secret: "demo123".into(),
        admin_secret_kind: "PASSWORD".into(),
        demo_data: true,
    }
}

/// Crea una instalación completa de demostración (solo pruebas internas).
#[cfg(test)]
pub fn start_demo(conn: &Connection) -> AppResult<Session> {
    if is_complete(conn) {
        return Err(AppError::Message(
            "La aplicación ya está configurada; el modo demostración solo está disponible en el primer arranque."
                .into(),
        ));
    }
    complete_setup(conn, &demo_input())
}

pub fn complete_setup(conn: &Connection, input: &SetupInput) -> AppResult<Session> {
    if is_complete(conn) {
        return Err(AppError::Message(
            "La aplicación ya está configurada.".into(),
        ));
    }

    let legal_name = input.legal_name.trim();
    if legal_name.is_empty() {
        return Err(AppError::validation("Indica el nombre o la razón social."));
    }
    if !validation::validate_spanish_id(&input.nif) {
        return Err(AppError::validation(
            "El NIF/CIF del negocio no es válido. Revísalo.",
        ));
    }
    if input.address.trim().is_empty() || input.city.trim().is_empty() {
        return Err(AppError::validation("Indica la dirección y el municipio."));
    }
    if !validation::validate_postal_code(&input.postal_code) {
        return Err(AppError::validation("El código postal debe tener 5 dígitos."));
    }
    if !validation::validate_email(&input.email) {
        return Err(AppError::validation("El correo electrónico no es válido."));
    }
    if !matches!(input.vat_regime.as_str(), "GENERAL" | "RE") {
        return Err(AppError::validation("Régimen de IVA no válido."));
    }
    if !matches!(input.theme.as_str(), "green" | "blue" | "red") {
        return Err(AppError::validation("Color principal no válido."));
    }
    let username = input.admin_username.trim();
    if username.chars().count() < 3 {
        return Err(AppError::validation(
            "El nombre de usuario debe tener al menos 3 caracteres.",
        ));
    }
    auth::validate_secret_format(&input.admin_secret_kind, &input.admin_secret)?;

    let business_name = if input.business_name.trim().is_empty() {
        "Mi Carnicería"
    } else {
        input.business_name.trim()
    };

    let now = db::now_iso();

    // 1) Datos del negocio y preferencias.
    for (key, value) in [
        ("setup_complete", "1"),
        ("business_name", business_name),
        ("legal_name", legal_name),
        ("nif", input.nif.trim().to_uppercase().as_str()),
        ("address", input.address.trim()),
        ("postal_code", input.postal_code.trim()),
        ("city", input.city.trim()),
        ("province", input.province.trim()),
        ("phone", input.phone.trim()),
        ("email", input.email.trim()),
        ("vat_regime", input.vat_regime.as_str()),
        ("theme", input.theme.as_str()),
        ("demo_data", if input.demo_data { "1" } else { "0" }),
    ] {
        db::set_setting(conn, key, value)?;
    }

    // 2) Usuario administrador.
    let hash = auth::hash_secret(&input.admin_secret)?;
    let admin_sections = crate::models::role_nav_sections(Role::Admin);
    let admin_nav = serde_json::to_string(&admin_sections).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "INSERT INTO users (username, full_name, role, secret_hash, secret_kind, active, created_at, updated_at, nav_sections)
         VALUES (?1, ?2, 'ADMIN', ?3, ?4, 1, ?5, ?5, ?6)",
        params![
            username,
            input.admin_full_name.trim(),
            hash,
            input.admin_secret_kind,
            now,
            admin_nav
        ],
    )?;
    let user_id = conn.last_insert_rowid();

    // 3) Categorías de ejemplo (Anexo D).
    let categories: &[(&str, i64, &str)] = &[
        ("Vacuno", 10, "#8D3B3B"),
        ("Porcino", 20, "#B4685A"),
        ("Pollo y aves", 30, "#C9A227"),
        ("Cordero", 40, "#6B8E4E"),
        ("Charcutería", 50, "#A0522D"),
        ("Quesos y lácteos", 60, "#D9A93A"),
        ("Conservas y aceitunas", 70, "#556B2F"),
        ("Bebidas", 80, "#2E5A8A"),
        ("Otros", 90, "#52606D"),
    ];
    for (name, order, color) in categories {
        conn.execute(
            "INSERT OR IGNORE INTO categories (name, sort_order, color, active) VALUES (?1, ?2, ?3, 1)",
            params![name, order, color],
        )?;
    }

    if input.demo_data {
        seed_demo_data(conn, user_id)?;
    }

    db::audit(
        conn,
        None,
        "SETUP_COMPLETED",
        Some("settings"),
        None,
        Some(&format!("Usuario administrador: {username}")),
    )?;

    Ok(Session {
        user_id,
        username: username.to_string(),
        full_name: input.admin_full_name.trim().to_string(),
        role: Role::Admin,
        nav_sections: admin_sections,
    })
}

fn ean13(base12: &str) -> String {
    let digits: Vec<i64> = base12
        .chars()
        .filter_map(|c| c.to_digit(10).map(|d| d as i64))
        .collect();
    let mut sum = 0;
    for (i, d) in digits.iter().take(12).enumerate() {
        sum += if i % 2 == 0 { *d } else { *d * 3 };
    }
    let check = (10 - (sum % 10)) % 10;
    format!("{base12}{check}")
}

/// Datos de ejemplo: proveedores, productos con stock inicial y un cliente.
fn seed_demo_data(conn: &Connection, user_id: i64) -> AppResult<()> {
    let now = db::now_iso();
    let today = db::today();

    let suppliers = [
        (
            "Cárnicas Ibéricas S.L.",
            "B12345674",
            "956 123 456",
            "Sierra de Cádiz, 14",
            "Jerez de la Frontera",
            "11405",
        ),
        (
            "Distribuciones El Valle",
            "B87654321",
            "955 987 654",
            "Polígono El Valle, nave 7",
            "Dos Hermanas",
            "41703",
        ),
        (
            "Aves del Guadalquivir",
            "B11223344",
            "954 111 222",
            "Camino de la Vega, 3",
            "Sevilla",
            "41007",
        ),
    ];
    let mut supplier_ids = Vec::new();
    for (name, nif, phone, address, city, cp) in suppliers {
        conn.execute(
            "INSERT INTO suppliers (name, nif, phone, address, city, postal_code, province, active, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'Sevilla', 1, ?7)",
            params![name, nif, phone, address, city, cp, now],
        )?;
        supplier_ids.push(conn.last_insert_rowid());
    }

    // (código, nombre, categoría, modo, pvp, coste, iva, stock, mínimo, lotes, caducidad_días, alérgenos, favorito)
    let products: Vec<(&str, &str, &str, &str, i64, i64, i64, i64, i64, i64, i64, &str, i64)> = vec![
        ("P0001", "Chuletón de ternera", "Vacuno", "WEIGHT", 1890, 1250, 1000, 4800, 1000, 1, 21, "", 1),
        ("P0002", "Solomillo de ternera", "Vacuno", "WEIGHT", 2990, 2100, 1000, 2500, 800, 1, 15, "", 1),
        ("P0003", "Entrecot de vacuno", "Vacuno", "WEIGHT", 1990, 1350, 1000, 3600, 1000, 1, 18, "", 0),
        ("P0004", "Carne picada mixta", "Vacuno", "WEIGHT", 899, 590, 1000, 5000, 2000, 0, 3, "", 1),
        ("P0005", "Lomo de cerdo", "Porcino", "WEIGHT", 990, 650, 1000, 4200, 1000, 0, 12, "", 0),
        ("P0006", "Chuletas de cerdo", "Porcino", "WEIGHT", 750, 480, 1000, 5600, 1500, 0, 12, "", 1),
        ("P0007", "Panceta fresca", "Porcino", "WEIGHT", 650, 400, 1000, 3000, 800, 0, 10, "", 0),
        ("P0008", "Pollo entero", "Pollo y aves", "WEIGHT", 399, 240, 1000, 7000, 2000, 0, 7, "", 1),
        ("P0009", "Pechuga de pollo", "Pollo y aves", "WEIGHT", 699, 430, 1000, 4000, 1500, 0, 7, "", 1),
        ("P0010", "Muslos de pollo", "Pollo y aves", "WEIGHT", 449, 280, 1000, 3500, 1200, 0, 7, "", 0),
        ("P0011", "Cordero lechal", "Cordero", "WEIGHT", 1590, 1100, 1000, 2200, 800, 0, 10, "", 0),
        ("P0012", "Chuletillas de cordero", "Cordero", "WEIGHT", 1890, 1300, 1000, 1800, 600, 1, 12, "", 0),
        ("P0013", "Jamón serrano en lonchas", "Charcutería", "UNIT", 1490, 990, 1000, 40, 10, 0, 60, "sulfitos", 1),
        ("P0014", "Chorizo ibérico", "Charcutería", "UNIT", 1690, 1150, 1000, 25, 8, 0, 90, "sulfitos", 0),
        ("P0015", "Salchichón ibérico", "Charcutería", "UNIT", 1290, 850, 1000, 30, 8, 0, 90, "sulfitos", 0),
        ("P0016", "Queso manchego curado", "Quesos y lácteos", "UNIT", 2190, 1600, 1000, 18, 6, 0, 120, "lacteos", 0),
        ("P0017", "Queso fresco de cabra", "Quesos y lácteos", "UNIT", 450, 300, 1000, 24, 6, 0, 15, "lacteos", 0),
        ("P0018", "Aceitunas aliñadas 500 g", "Conservas y aceitunas", "UNIT", 350, 200, 1000, 36, 10, 0, 180, "", 1),
        ("P0019", "Pimientos asados 400 g", "Conservas y aceitunas", "UNIT", 490, 290, 1000, 20, 6, 0, 120, "", 0),
        ("P0020", "Vino tinto Rioja", "Bebidas", "UNIT", 690, 430, 2100, 48, 12, 0, 0, "sulfitos", 0),
        ("P0021", "Cerveza 33 cl", "Bebidas", "UNIT", 120, 70, 2100, 96, 24, 0, 0, "gluten", 0),
        ("P0022", "Bolsa de plástico", "Otros", "UNIT", 5, 2, 2100, 500, 100, 0, 0, "", 0),
    ];

    for (i, (code, name, cat, mode, price, cost, vat, stock, min_stock, track, shelf, allergens, fav)) in
        products.iter().enumerate()
    {
        let category_id: Option<i64> = conn
            .query_row("SELECT id FROM categories WHERE name = ?1", [cat], |r| r.get(0))
            .ok();
        let barcode = ean13(&format!("841234560{:03}", i + 1));
        let supplier_id = supplier_ids[i % supplier_ids.len()];
        conn.execute(
            "INSERT INTO products (internal_code, barcode, name, search_name, category_id, sale_mode,
                price_cents, cost_cents, vat_bps, min_stock, allergens, track_lots, shelf_life_days,
                default_supplier_id, favorite, stock_qty, active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 1, ?17, ?17)",
            params![
                code,
                barcode,
                name,
                db::normalize_text(name),
                category_id,
                mode,
                price,
                cost,
                vat,
                min_stock,
                allergens,
                track,
                shelf,
                supplier_id,
                fav,
                stock,
                now
            ],
        )?;
        let product_id = conn.last_insert_rowid();

        if *stock > 0 {
            conn.execute(
                "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, created_at)
                 VALUES (?1, NULL, ?2, 'OPENING', ?3, 'Stock inicial de demostración', 'SEED', ?4)",
                params![product_id, user_id, stock, now],
            )?;
        }

        if *track == 1 {
            let lot_code = format!("L-{}{:03}", &today[5..7].replace('-', ""), i + 1);
            let expiry: Option<String> = if *shelf > 0 {
                Some(
                    (chrono::Local::now() + chrono::Duration::days(*shelf))
                        .format("%Y-%m-%d")
                        .to_string(),
                )
            } else {
                None
            };
            conn.execute(
                "INSERT INTO lots (product_id, supplier_id, purchase_id, purchase_line_id, code, received_at,
                    expiry_date, qty_initial, qty_remaining, cost_cents, created_at)
                 VALUES (?1, ?2, NULL, NULL, ?3, ?4, ?5, ?6, ?6, ?7, ?4)",
                params![product_id, supplier_id, lot_code, today, expiry, stock, cost],
            )?;
        }
    }

    // Cliente de ejemplo con crédito.
    conn.execute(
        "INSERT INTO customers (name, nif, phone, address, city, postal_code, province, rgpd_consent,
            rgpd_consent_date, credit_limit_cents, balance_cents, active, created_at)
         VALUES ('Bar La Plaza', 'B12345674', '955 000 111', 'Plaza Mayor, 2', 'Dos Hermanas', '41701', 'Sevilla', 1, ?1, 20000, 0, 1, ?2)",
        params![today, now],
    )?;

    db::set_setting(conn, "demo_data", "1")?;
    Ok(())
}
