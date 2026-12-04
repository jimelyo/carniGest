//! Catálogo: categorías, productos, búsqueda y CSV.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use rusqlite::{params, params_from_iter, Connection, OptionalExtension, ToSql};
use serde::{Deserialize, Serialize};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Category, CategoryInput, Product, ProductInput, Session};
use crate::services::{money, validation};

pub const ALLERGENS: &[(&str, &str)] = &[
    ("gluten", "Gluten"),
    ("crustaceos", "Crustáceos"),
    ("huevos", "Huevos"),
    ("pescado", "Pescado"),
    ("cacahuetes", "Cacahuetes"),
    ("soja", "Soja"),
    ("lacteos", "Leche y lactosa"),
    ("frutos_secos", "Frutos de cáscara"),
    ("apio", "Apio"),
    ("mostaza", "Mostaza"),
    ("sesamo", "Sésamo"),
    ("sulfitos", "Sulfitos"),
    ("altramuces", "Altramuces"),
    ("moluscos", "Moluscos"),
];

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductFilter {
    pub search: Option<String>,
    pub category_id: Option<i64>,
    pub status: Option<String>,
    #[serde(default)]
    pub low_stock: bool,
    #[serde(default)]
    pub favorites: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub created: i64,
    pub updated: i64,
    pub skipped: i64,
    pub errors: Vec<String>,
}

// ---------------------------------------------------------------------------
// Categorías
// ---------------------------------------------------------------------------

pub fn list_categories(conn: &Connection) -> AppResult<Vec<Category>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, c.sort_order, c.color, c.active,
                (SELECT COUNT(*) FROM products p WHERE p.category_id = c.id)
         FROM categories c ORDER BY c.sort_order, c.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Category {
            id: r.get(0)?,
            name: r.get(1)?,
            sort_order: r.get(2)?,
            color: r.get(3)?,
            active: r.get::<_, i64>(4)? == 1,
            product_count: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn delete_category(conn: &Connection, session: &Session, id: i64) -> AppResult<()> {
    let products: i64 = conn.query_row(
        "SELECT COUNT(*) FROM products WHERE category_id = ?1",
        [id],
        |r| r.get(0),
    )?;
    if products > 0 {
        return Err(AppError::Message(format!(
            "No se puede eliminar la categoría: tiene {products} producto(s). Reasígnalos o desactívala."
        )));
    }
    let changed = conn.execute("DELETE FROM categories WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    db::audit(
        conn,
        Some(session),
        "CATEGORY_DELETED",
        Some("category"),
        Some(&id.to_string()),
        None,
    )?;
    Ok(())
}

pub fn save_category(
    conn: &Connection,
    session: &Session,
    input: &CategoryInput,
) -> AppResult<Category> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::validation("El nombre de la categoría es obligatorio."));
    }
    let duplicate: i64 = conn.query_row(
        "SELECT COUNT(*) FROM categories WHERE name = ?1 COLLATE NOCASE AND id <> COALESCE(?2, -1)",
        params![name, input.id],
        |r| r.get(0),
    )?;
    if duplicate > 0 {
        return Err(AppError::validation("Ya existe una categoría con ese nombre."));
    }
    let color = input
        .color
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());

    let id = match input.id {
        Some(id) => {
            conn.execute(
                "UPDATE categories SET name = ?1, sort_order = ?2, color = ?3, active = ?4 WHERE id = ?5",
                params![name, input.sort_order, color, input.active as i64, id],
            )?;
            db::audit(
                conn,
                Some(session),
                "CATEGORY_UPDATED",
                Some("category"),
                Some(&id.to_string()),
                Some(name),
            )?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO categories (name, sort_order, color, active) VALUES (?1, ?2, ?3, ?4)",
                params![name, input.sort_order, color, input.active as i64],
            )?;
            let id = conn.last_insert_rowid();
            db::audit(
                conn,
                Some(session),
                "CATEGORY_CREATED",
                Some("category"),
                Some(&id.to_string()),
                Some(name),
            )?;
            id
        }
    };
    Ok(Category {
        id,
        name: name.to_string(),
        sort_order: input.sort_order,
        color: color.map(|c| c.to_string()),
        active: input.active,
        product_count: conn.query_row(
            "SELECT COUNT(*) FROM products WHERE category_id = ?1",
            [id],
            |r| r.get(0),
        )?,
    })
}

// ---------------------------------------------------------------------------
// Productos
// ---------------------------------------------------------------------------

const PRODUCT_SELECT: &str = "SELECT p.id, p.internal_code, p.barcode, p.name, p.category_id, c.name,
        p.sale_mode, p.price_cents, p.cost_cents, p.vat_bps, p.min_stock, p.allergens,
        p.track_lots, p.shelf_life_days, p.default_supplier_id, s.name, p.favorite, p.stock_qty, p.active
     FROM products p
     LEFT JOIN categories c ON c.id = p.category_id
     LEFT JOIN suppliers s ON s.id = p.default_supplier_id";

fn map_product(r: &rusqlite::Row<'_>) -> rusqlite::Result<Product> {
    let price: i64 = r.get(7)?;
    let cost: i64 = r.get(8)?;
    let vat: i64 = r.get(9)?;
    Ok(Product {
        id: r.get(0)?,
        internal_code: r.get(1)?,
        barcode: r.get(2)?,
        name: r.get(3)?,
        category_id: r.get(4)?,
        category_name: r.get(5)?,
        sale_mode: r.get(6)?,
        price_cents: price,
        cost_cents: cost,
        vat_bps: vat,
        min_stock: r.get(10)?,
        allergens: r.get(11)?,
        track_lots: r.get::<_, i64>(12)? == 1,
        shelf_life_days: r.get(13)?,
        default_supplier_id: r.get(14)?,
        supplier_name: r.get(15)?,
        favorite: r.get::<_, i64>(16)? == 1,
        stock_qty: r.get(17)?,
        active: r.get::<_, i64>(18)? == 1,
        margin_bps: money::margin_bps(price, cost, vat),
    })
}

pub fn list_products(conn: &Connection, filter: &ProductFilter) -> AppResult<Vec<Product>> {
    let mut sql = String::from(PRODUCT_SELECT);
    sql.push_str(" WHERE 1 = 1");
    let mut args: Vec<Box<dyn ToSql>> = Vec::new();

    if let Some(search) = filter.search.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        sql.push_str(" AND (p.search_name LIKE ? OR p.internal_code LIKE ? OR p.barcode = ?)");
        let needle = format!("%{}%", db::normalize_text(search));
        args.push(Box::new(needle.clone()));
        args.push(Box::new(needle));
        args.push(Box::new(search.to_string()));
    }
    if let Some(category) = filter.category_id {
        sql.push_str(" AND p.category_id = ?");
        args.push(Box::new(category));
    }
    match filter.status.as_deref() {
        Some("inactive") => sql.push_str(" AND p.active = 0"),
        Some("all") => {}
        _ => sql.push_str(" AND p.active = 1"),
    }
    if filter.low_stock {
        sql.push_str(" AND p.stock_qty <= p.min_stock");
    }
    if filter.favorites {
        sql.push_str(" AND p.favorite = 1");
    }
    sql.push_str(" ORDER BY p.name COLLATE NOCASE");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args.iter()), map_product)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_product(conn: &Connection, id: i64) -> AppResult<Product> {
    conn.query_row(&format!("{PRODUCT_SELECT} WHERE p.id = ?1"), [id], map_product)
        .optional()?
        .ok_or(AppError::NotFound)
}

/// Búsqueda rápida para el TPV: nombre, código o código de barras exacto.
pub fn pos_products(conn: &Connection) -> AppResult<Vec<Product>> {
    let sql = format!("{PRODUCT_SELECT} WHERE p.active = 1 ORDER BY p.favorite DESC, p.name COLLATE NOCASE");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], map_product)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn validate_allergens(raw: &str) -> AppResult<String> {
    let mut out = Vec::new();
    for token in raw.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let normalized = db::normalize_text(token);
        if !ALLERGENS.iter().any(|(code, _)| *code == normalized) {
            return Err(AppError::validation(format!(
                "Alérgeno no reconocido: «{token}»."
            )));
        }
        if !out.contains(&normalized) {
            out.push(normalized);
        }
    }
    Ok(out.join(","))
}

pub fn save_product(
    conn: &Connection,
    session: &Session,
    input: &ProductInput,
) -> AppResult<Product> {
    let code = input.internal_code.trim();
    let name = input.name.trim();
    if code.is_empty() {
        return Err(AppError::validation("El código interno es obligatorio."));
    }
    if name.is_empty() {
        return Err(AppError::validation("El nombre del producto es obligatorio."));
    }
    if !matches!(input.sale_mode.as_str(), "WEIGHT" | "UNIT") {
        return Err(AppError::validation("La forma de venta no es válida."));
    }
    if input.price_cents < 0 || input.cost_cents < 0 {
        return Err(AppError::validation("Los precios no pueden ser negativos."));
    }
    if input.price_cents > 10_000_000 {
        return Err(AppError::validation("El precio introducido es demasiado alto."));
    }
    if input.min_stock < 0 {
        return Err(AppError::validation("El stock mínimo no puede ser negativo."));
    }
    if let Some(days) = input.shelf_life_days {
        if !(0..=3650).contains(&days) {
            return Err(AppError::validation(
                "La vida útil debe estar entre 0 y 3650 días.",
            ));
        }
    }
    let vat_exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM vat_rates WHERE bps = ?1 AND active = 1",
        [input.vat_bps],
        |r| r.get(0),
    )?;
    if vat_exists == 0 {
        return Err(AppError::validation("El tipo de IVA no está activo."));
    }
    if let Some(category) = input.category_id {
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM categories WHERE id = ?1",
            [category],
            |r| r.get(0),
        )?;
        if exists == 0 {
            return Err(AppError::validation("La categoría seleccionada no existe."));
        }
    }
    let allergens = validate_allergens(&input.allergens)?;
    let barcode = input
        .barcode
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(|b| b.to_string());

    let duplicate: i64 = conn.query_row(
        "SELECT COUNT(*) FROM products WHERE internal_code = ?1 COLLATE NOCASE AND id <> COALESCE(?2, -1)",
        params![code, input.id],
        |r| r.get(0),
    )?;
    if duplicate > 0 {
        return Err(AppError::validation(
            "Ya existe un producto con ese código interno.",
        ));
    }
    if let Some(bc) = &barcode {
        let dup: i64 = conn.query_row(
            "SELECT COUNT(*) FROM products WHERE barcode = ?1 AND id <> COALESCE(?2, -1)",
            params![bc, input.id],
            |r| r.get(0),
        )?;
        if dup > 0 {
            return Err(AppError::validation(
                "Ese código de barras ya está asignado a otro producto.",
            ));
        }
    }

    let search_name = db::normalize_text(name);
    let now = db::now_iso();

    let id = match input.id {
        Some(id) => {
            let (old_price, old_mode, stock): (i64, String, i64) = conn
                .query_row(
                    "SELECT price_cents, sale_mode, stock_qty FROM products WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?
                .ok_or(AppError::NotFound)?;
            if old_mode != input.sale_mode && stock != 0 {
                return Err(AppError::Message(
                    "No se puede cambiar la forma de venta de un producto con existencias. Ajusta el stock a cero primero."
                        .into(),
                ));
            }
            conn.execute(
                "UPDATE products SET internal_code = ?1, barcode = ?2, name = ?3, search_name = ?4,
                    category_id = ?5, sale_mode = ?6, price_cents = ?7, cost_cents = ?8, vat_bps = ?9,
                    min_stock = ?10, allergens = ?11, track_lots = ?12, shelf_life_days = ?13,
                    default_supplier_id = ?14, favorite = ?15, active = ?16, updated_at = ?17
                 WHERE id = ?18",
                params![
                    code,
                    barcode,
                    name,
                    search_name,
                    input.category_id,
                    input.sale_mode,
                    input.price_cents,
                    input.cost_cents,
                    input.vat_bps,
                    input.min_stock,
                    allergens,
                    input.track_lots as i64,
                    input.shelf_life_days,
                    input.default_supplier_id,
                    input.favorite as i64,
                    input.active as i64,
                    now,
                    id
                ],
            )?;
            if old_price != input.price_cents {
                db::audit(
                    conn,
                    Some(session),
                    "PRICE_CHANGED",
                    Some("product"),
                    Some(&id.to_string()),
                    Some(&format!(
                        "{code}: {} -> {}",
                        money::format_cents(old_price),
                        money::format_cents(input.price_cents)
                    )),
                )?;
            }
            id
        }
        None => {
            conn.execute(
                "INSERT INTO products (internal_code, barcode, name, search_name, category_id, sale_mode,
                    price_cents, cost_cents, vat_bps, min_stock, allergens, track_lots, shelf_life_days,
                    default_supplier_id, favorite, stock_qty, active, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 0, ?16, ?17, ?17)",
                params![
                    code,
                    barcode,
                    name,
                    search_name,
                    input.category_id,
                    input.sale_mode,
                    input.price_cents,
                    input.cost_cents,
                    input.vat_bps,
                    input.min_stock,
                    allergens,
                    input.track_lots as i64,
                    input.shelf_life_days,
                    input.default_supplier_id,
                    input.favorite as i64,
                    input.active as i64,
                    now
                ],
            )?;
            let id = conn.last_insert_rowid();
            db::audit(
                conn,
                Some(session),
                "PRODUCT_CREATED",
                Some("product"),
                Some(&id.to_string()),
                Some(code),
            )?;
            id
        }
    };
    get_product(conn, id)
}

pub fn set_product_active(
    conn: &Connection,
    session: &Session,
    product_id: i64,
    active: bool,
) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE products SET active = ?1, updated_at = ?2 WHERE id = ?3",
        params![active as i64, db::now_iso(), product_id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    db::audit(
        conn,
        Some(session),
        if active { "PRODUCT_ACTIVATED" } else { "PRODUCT_DEACTIVATED" },
        Some("product"),
        Some(&product_id.to_string()),
        None,
    )?;
    Ok(())
}

pub fn set_favorite(
    conn: &Connection,
    session: &Session,
    product_id: i64,
    favorite: bool,
) -> AppResult<()> {
    conn.execute(
        "UPDATE products SET favorite = ?1, updated_at = ?2 WHERE id = ?3",
        params![favorite as i64, db::now_iso(), product_id],
    )?;
    db::audit(
        conn,
        Some(session),
        "PRODUCT_FAVORITE",
        Some("product"),
        Some(&product_id.to_string()),
        Some(if favorite { "marcado" } else { "desmarcado" }),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// CSV (UTF-8 con BOM, separador «;»)
// ---------------------------------------------------------------------------

const CSV_HEADER: &str = "codigo;codigo_barras;nombre;categoria;modo;precio;coste;iva;stock_minimo;alergenos;lotes;vida_util;proveedor;favorito;activo";

pub fn export_products_csv(conn: &Connection, path: &Path) -> AppResult<i64> {
    let products = list_products(
        conn,
        &ProductFilter {
            status: Some("all".into()),
            ..Default::default()
        },
    )?;
    let mut text = String::from("\u{feff}");
    text.push_str(CSV_HEADER);
    text.push_str("\r\n");
    for p in &products {
        let (price_e, price_d) = split_cents(p.price_cents);
        let (cost_e, cost_d) = split_cents(p.cost_cents);
        let vat = format!("{},{:02}", p.vat_bps / 100, p.vat_bps % 100);
        let row = vec![
            p.internal_code.clone(),
            p.barcode.clone().unwrap_or_default(),
            p.name.clone(),
            p.category_name.clone().unwrap_or_default(),
            if p.sale_mode == "WEIGHT" { "PESO".to_string() } else { "UNIDAD".to_string() },
            format!("{price_e},{price_d:02}"),
            format!("{cost_e},{cost_d:02}"),
            vat,
            p.min_stock.to_string(),
            p.allergens.clone(),
            if p.track_lots { "SI".into() } else { "NO".into() },
            p.shelf_life_days.map(|d| d.to_string()).unwrap_or_default(),
            p.supplier_name.clone().unwrap_or_default(),
            if p.favorite { "SI".into() } else { "NO".into() },
            if p.active { "SI".into() } else { "NO".into() },
        ];
        text.push_str(&row.iter().map(|c| escape_csv(c)).collect::<Vec<_>>().join(";"));
        text.push_str("\r\n");
    }
    let mut file = std::fs::File::create(path)?;
    file.write_all(text.as_bytes())?;
    Ok(products.len() as i64)
}

fn split_cents(cents: i64) -> (i64, i64) {
    (cents / 100, cents % 100)
}

fn escape_csv(value: &str) -> String {
    if value.contains(';') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

pub fn import_products_csv(
    conn: &Connection,
    session: &Session,
    path: &Path,
) -> AppResult<ImportResult> {
    let bytes = std::fs::read(path)?;
    let content = String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes));
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .flexible(true)
        .from_reader(content.as_bytes());

    let mut result = ImportResult {
        created: 0,
        updated: 0,
        skipped: 0,
        errors: Vec::new(),
    };

    for (index, record) in reader.records().enumerate() {
        let line = index + 2;
        let record = match record {
            Ok(r) => r,
            Err(e) => {
                result.errors.push(format!("Línea {line}: {e}"));
                continue;
            }
        };
        let get = |i: usize| record.get(i).unwrap_or("").trim().to_string();
        let code = get(0);
        let name = get(2);
        if code.is_empty() || name.is_empty() {
            result.errors.push(format!("Línea {line}: faltan código o nombre."));
            result.skipped += 1;
            continue;
        }
        let category_id: Option<i64> = if get(3).is_empty() {
            None
        } else {
            conn.query_row(
                "SELECT id FROM categories WHERE name = ?1 COLLATE NOCASE",
                [get(3)],
                |r| r.get(0),
            )
            .optional()?
        };
        let supplier_id: Option<i64> = if get(12).is_empty() {
            None
        } else {
            conn.query_row(
                "SELECT id FROM suppliers WHERE name = ?1 COLLATE NOCASE",
                [get(12)],
                |r| r.get(0),
            )
            .optional()?
        };
        let price = validation::parse_amount_to_cents(&get(5)).unwrap_or(0);
        let cost = validation::parse_amount_to_cents(&get(6)).unwrap_or(0);
        let vat = validation::parse_amount_to_cents(&get(7)).unwrap_or(1000);
        let min_stock = get(8).parse::<i64>().unwrap_or(0);
        let shelf = get(11).parse::<i64>().ok();

        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM products WHERE internal_code = ?1 COLLATE NOCASE",
                [&code],
                |r| r.get(0),
            )
            .optional()?;

        let mode = if get(4).eq_ignore_ascii_case("PESO") || get(4).eq_ignore_ascii_case("WEIGHT") {
            "WEIGHT"
        } else {
            "UNIT"
        };
        let allergens = sanitize_allergens(&get(9));
        let barcode = if get(1).is_empty() { None } else { Some(get(1)) };

        if let Some(id) = existing {
            if code_is_duplicate_barcode(conn, barcode.as_deref(), id)? {
                result.errors.push(format!("Línea {line}: código de barras duplicado."));
                result.skipped += 1;
                continue;
            }
            conn.execute(
                "UPDATE products SET barcode = ?1, name = ?2, search_name = ?3, category_id = ?4,
                    sale_mode = ?5, price_cents = ?6, cost_cents = ?7, vat_bps = ?8, min_stock = ?9,
                    allergens = ?10, track_lots = ?11, shelf_life_days = ?12, default_supplier_id = ?13,
                    favorite = ?14, active = ?15, updated_at = ?16 WHERE id = ?17",
                params![
                    barcode,
                    name,
                    db::normalize_text(&name),
                    category_id,
                    mode,
                    price,
                    cost,
                    vat,
                    min_stock,
                    allergens,
                    truthy(&get(10)),
                    shelf,
                    supplier_id,
                    truthy(&get(13)),
                    if get(14).is_empty() { 1 } else { truthy(&get(14)) },
                    db::now_iso(),
                    id
                ],
            )?;
            result.updated += 1;
        } else {
            conn.execute(
                "INSERT INTO products (internal_code, barcode, name, search_name, category_id, sale_mode,
                    price_cents, cost_cents, vat_bps, min_stock, allergens, track_lots, shelf_life_days,
                    default_supplier_id, favorite, stock_qty, active, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 0, ?16, ?17, ?17)",
                params![
                    code,
                    barcode,
                    name,
                    db::normalize_text(&name),
                    category_id,
                    mode,
                    price,
                    cost,
                    vat,
                    min_stock,
                    allergens,
                    truthy(&get(10)),
                    shelf,
                    supplier_id,
                    truthy(&get(13)),
                    if get(14).is_empty() { 1 } else { truthy(&get(14)) },
                    db::now_iso()
                ],
            )?;
            result.created += 1;
        }
    }

    db::audit(
        conn,
        Some(session),
        "PRODUCTS_IMPORTED",
        Some("product"),
        None,
        Some(&format!(
            "creados {} · actualizados {} · omitidos {}",
            result.created, result.updated, result.skipped
        )),
    )?;
    Ok(result)
}

fn code_is_duplicate_barcode(conn: &Connection, barcode: Option<&str>, id: i64) -> AppResult<bool> {
    let Some(bc) = barcode.filter(|b| !b.is_empty()) else {
        return Ok(false);
    };
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM products WHERE barcode = ?1 AND id <> ?2",
        params![bc, id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn truthy(value: &str) -> i64 {
    if value.eq_ignore_ascii_case("si")
        || value.eq_ignore_ascii_case("sí")
        || value.eq_ignore_ascii_case("true")
        || value == "1"
    {
        1
    } else {
        0
    }
}

fn sanitize_allergens(raw: &str) -> String {
    let allowed: HashMap<&str, &str> = ALLERGENS.iter().copied().collect();
    raw.split(',')
        .map(|s| db::normalize_text(s))
        .filter(|s| allowed.contains_key(s.as_str()))
        .collect::<Vec<_>>()
        .join(",")
}
