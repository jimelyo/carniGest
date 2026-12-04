//! Stock: existencias, ajustes, mermas, inventario y lotes.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Lot, LotOrigin, Session, StockMovement, StockRow};

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockFilter {
    pub search: Option<String>,
    pub category_id: Option<i64>,
    #[serde(default)]
    pub low_stock: bool,
    #[serde(default)]
    pub include_inactive: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryCount {
    pub product_id: i64,
    pub counted_qty: i64,
}

pub fn list_stock(conn: &Connection, filter: &StockFilter) -> AppResult<Vec<StockRow>> {
    let mut sql = String::from(
        "SELECT p.id, p.internal_code, p.name, c.name, p.sale_mode, p.stock_qty, p.min_stock,
                p.cost_cents,
                CASE WHEN p.sale_mode = 'WEIGHT'
                     THEN p.stock_qty * p.cost_cents / 1000
                     ELSE p.stock_qty * p.cost_cents END,
                p.active
         FROM products p LEFT JOIN categories c ON c.id = p.category_id
         WHERE 1 = 1",
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if !filter.include_inactive {
        sql.push_str(" AND p.active = 1");
    }
    if let Some(term) = filter.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        sql.push_str(" AND (p.search_name LIKE ? OR p.internal_code LIKE ? OR p.barcode = ?)");
        let needle = format!("%{}%", db::normalize_text(term));
        args.push(Box::new(needle.clone()));
        args.push(Box::new(needle));
        args.push(Box::new(term.to_string()));
    }
    if let Some(category) = filter.category_id {
        sql.push_str(" AND p.category_id = ?");
        args.push(Box::new(category));
    }
    if filter.low_stock {
        sql.push_str(" AND p.stock_qty <= p.min_stock");
    }
    sql.push_str(" ORDER BY p.name COLLATE NOCASE");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        let stock: i64 = r.get(5)?;
        let min: i64 = r.get(6)?;
        Ok(StockRow {
            product_id: r.get(0)?,
            internal_code: r.get(1)?,
            name: r.get(2)?,
            category_name: r.get(3)?,
            sale_mode: r.get(4)?,
            stock_qty: stock,
            min_stock: min,
            cost_cents: r.get(7)?,
            value_cents: r.get(8)?,
            low: stock <= min,
            active: r.get::<_, i64>(9)? == 1,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn low_stock(conn: &Connection) -> AppResult<Vec<StockRow>> {
    list_stock(
        conn,
        &StockFilter {
            low_stock: true,
            ..Default::default()
        },
    )
}

pub fn valuation(conn: &Connection) -> AppResult<serde_json::Value> {
    let (cost, retail): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN sale_mode = 'WEIGHT'
                    THEN stock_qty * cost_cents / 1000 ELSE stock_qty * cost_cents END), 0),
                COALESCE(SUM(CASE WHEN sale_mode = 'WEIGHT'
                    THEN stock_qty * price_cents / 1000 ELSE stock_qty * price_cents END), 0)
         FROM products WHERE active = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(serde_json::json!({ "costCents": cost, "retailCents": retail }))
}

/// Ajuste manual de stock con motivo obligatorio (RF-STK-03).
pub fn adjust(
    conn: &Connection,
    session: &Session,
    product_id: i64,
    new_qty: i64,
    reason: &str,
) -> AppResult<StockMovement> {
    if reason.trim().is_empty() {
        return Err(AppError::validation("Indica el motivo del ajuste."));
    }
    if !(-1_000_000..=100_000_000).contains(&new_qty) {
        return Err(AppError::validation("La cantidad indicada no es válida."));
    }
    let (current, name): (i64, String) = conn
        .query_row(
            "SELECT stock_qty, name FROM products WHERE id = ?1",
            [product_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(AppError::NotFound)?;
    let delta = new_qty - current;
    if delta == 0 {
        return Err(AppError::Message(
            "La cantidad introducida coincide con el stock actual.".into(),
        ));
    }
    let now = db::now_iso();
    conn.execute(
        "UPDATE products SET stock_qty = ?1, updated_at = ?2 WHERE id = ?3",
        params![new_qty, now, product_id],
    )?;
    conn.execute(
        "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, created_at)
         VALUES (?1, NULL, ?2, 'ADJUSTMENT', ?3, ?4, 'MANUAL', ?5)",
        params![product_id, session.user_id, delta, reason.trim(), now],
    )?;
    let id = conn.last_insert_rowid();
    db::audit(
        conn,
        Some(session),
        "STOCK_ADJUSTED",
        Some("product"),
        Some(&product_id.to_string()),
        Some(&format!(
            "{name}: {current} -> {new_qty} ({})",
            reason.trim()
        )),
    )?;
    Ok(StockMovement {
        id,
        product_id,
        product_name: name,
        lot_code: None,
        user_name: Some(session.username.clone()),
        kind: "ADJUSTMENT".into(),
        qty_delta: delta,
        reason: Some(reason.trim().to_string()),
        ref_type: Some("MANUAL".into()),
        ref_id: None,
        created_at: now,
    })
}

/// Merma con motivo (RF-STK-04). Descuenta del lote indicado o del stock.
pub fn waste(
    conn: &Connection,
    session: &Session,
    product_id: i64,
    qty: i64,
    reason: &str,
    lot_id: Option<i64>,
) -> AppResult<()> {
    if qty <= 0 {
        return Err(AppError::validation("La cantidad de la merma debe ser mayor que cero."));
    }
    if reason.trim().is_empty() {
        return Err(AppError::validation("Indica el motivo de la merma."));
    }
    let name: String = conn
        .query_row("SELECT name FROM products WHERE id = ?1", [product_id], |r| r.get(0))
        .optional()?
        .ok_or(AppError::NotFound)?;
    let now = db::now_iso();

    if let Some(lot_id) = lot_id {
        let (remaining, lot_code, lot_product): (i64, String, i64) = conn
            .query_row(
                "SELECT qty_remaining, code, product_id FROM lots WHERE id = ?1",
                [lot_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        if lot_product != product_id {
            return Err(AppError::validation("El lote no pertenece a ese producto."));
        }
        let deducted = qty.min(remaining);
        conn.execute(
            "UPDATE lots SET qty_remaining = qty_remaining - ?1 WHERE id = ?2",
            params![deducted, lot_id],
        )?;
        conn.execute(
            "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, created_at)
             VALUES (?1, ?2, ?3, 'WASTE', ?4, ?5, 'WASTE', ?6)",
            params![product_id, lot_id, session.user_id, -qty, reason.trim(), now],
        )?;
        let _ = lot_code;
    } else {
        conn.execute(
            "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, created_at)
             VALUES (?1, NULL, ?2, 'WASTE', ?3, ?4, 'WASTE', ?5)",
            params![product_id, session.user_id, -qty, reason.trim(), now],
        )?;
    }

    conn.execute(
        "UPDATE products SET stock_qty = stock_qty - ?1, updated_at = ?2 WHERE id = ?3",
        params![qty, now, product_id],
    )?;
    db::audit(
        conn,
        Some(session),
        "WASTE_RECORDED",
        Some("product"),
        Some(&product_id.to_string()),
        Some(&format!("{name}: {qty} ({})", reason.trim())),
    )?;
    Ok(())
}

pub fn movements(conn: &Connection, product_id: Option<i64>, limit: i64) -> AppResult<Vec<StockMovement>> {
    let mut sql = String::from(
        "SELECT m.id, m.product_id, p.name, l.code, u.username, m.kind, m.qty_delta, m.reason,
                m.ref_type, m.ref_id, m.created_at
         FROM stock_movements m
         JOIN products p ON p.id = m.product_id
         LEFT JOIN lots l ON l.id = m.lot_id
         LEFT JOIN users u ON u.id = m.user_id
         WHERE 1 = 1",
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(pid) = product_id {
        sql.push_str(" AND m.product_id = ?");
        args.push(Box::new(pid));
    }
    sql.push_str(" ORDER BY m.id DESC LIMIT ?");
    args.push(Box::new(limit.clamp(1, 1000)));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        Ok(StockMovement {
            id: r.get(0)?,
            product_id: r.get(1)?,
            product_name: r.get(2)?,
            lot_code: r.get(3)?,
            user_name: r.get(4)?,
            kind: r.get(5)?,
            qty_delta: r.get(6)?,
            reason: r.get(7)?,
            ref_type: r.get(8)?,
            ref_id: r.get(9)?,
            created_at: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Hoja de recuento para inventario físico (RF-STK-07).
pub fn inventory_sheet(conn: &Connection, category_id: Option<i64>) -> AppResult<Vec<StockRow>> {
    let filter = StockFilter {
        category_id,
        ..Default::default()
    };
    list_stock(conn, &filter)
}

pub fn confirm_inventory(
    conn: &Connection,
    session: &Session,
    counts: &[InventoryCount],
) -> AppResult<i64> {
    let now = db::now_iso();
    let mut adjusted = 0i64;
    for count in counts {
        if count.counted_qty < 0 {
            return Err(AppError::validation("Las cantidades contadas no pueden ser negativas."));
        }
        let current: Option<i64> = conn
            .query_row(
                "SELECT stock_qty FROM products WHERE id = ?1",
                [count.product_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(current) = current else { continue };
        let delta = count.counted_qty - current;
        if delta == 0 {
            continue;
        }
        conn.execute(
            "UPDATE products SET stock_qty = ?1, updated_at = ?2 WHERE id = ?3",
            params![count.counted_qty, now, count.product_id],
        )?;
        conn.execute(
            "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, created_at)
             VALUES (?1, NULL, ?2, 'INVENTORY', ?3, 'Inventario físico', 'INVENTORY', ?4)",
            params![count.product_id, session.user_id, delta, now],
        )?;
        adjusted += 1;
    }
    db::audit(
        conn,
        Some(session),
        "INVENTORY_CONFIRMED",
        Some("inventory"),
        None,
        Some(&format!("{adjusted} productos ajustados")),
    )?;
    Ok(adjusted)
}

pub fn list_lots(conn: &Connection, product_id: Option<i64>, available_only: bool) -> AppResult<Vec<Lot>> {
    let mut sql = String::from(
        "SELECT l.id, l.product_id, p.name, l.code, l.supplier_id, s.name, l.purchase_id,
                l.received_at, l.expiry_date, l.qty_initial, l.qty_remaining, l.cost_cents,
                l.birth_country, l.rearing_country, l.slaughter_country, l.slaughterhouse_no,
                l.cutting_plant_no, l.slaughter_date, l.packing_date
         FROM lots l
         JOIN products p ON p.id = l.product_id
         LEFT JOIN suppliers s ON s.id = l.supplier_id
         WHERE 1 = 1",
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(pid) = product_id {
        sql.push_str(" AND l.product_id = ?");
        args.push(Box::new(pid));
    }
    if available_only {
        sql.push_str(" AND l.qty_remaining > 0");
    }
    sql.push_str(" ORDER BY (l.expiry_date IS NULL), l.expiry_date, l.received_at, l.id");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        Ok(Lot {
            id: r.get(0)?,
            product_id: r.get(1)?,
            product_name: r.get(2)?,
            code: r.get(3)?,
            supplier_id: r.get(4)?,
            supplier_name: r.get(5)?,
            purchase_id: r.get(6)?,
            received_at: r.get(7)?,
            expiry_date: r.get(8)?,
            qty_initial: r.get(9)?,
            qty_remaining: r.get(10)?,
            cost_cents: r.get(11)?,
            origin: LotOrigin {
                birth_country: r.get(12)?,
                rearing_country: r.get(13)?,
                slaughter_country: r.get(14)?,
                slaughterhouse_no: r.get(15)?,
                cutting_plant_no: r.get(16)?,
                slaughter_date: r.get(17)?,
                packing_date: r.get(18)?,
            },
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Lotes que caducan en los próximos N días o ya caducados (RF-STK-06, RN-17).
pub fn expiring_lots(conn: &Connection, days: i64) -> AppResult<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT l.id, l.code, p.id, p.name, l.expiry_date, l.qty_remaining,
                CAST(julianday(l.expiry_date) - julianday('now', 'localtime') AS INTEGER) AS days_left
         FROM lots l JOIN products p ON p.id = l.product_id
         WHERE l.qty_remaining > 0 AND l.expiry_date IS NOT NULL
           AND l.expiry_date <= date('now', 'localtime', ?1)
         ORDER BY l.expiry_date",
    )?;
    let modifier = format!("+{days} days");
    let rows = stmt.query_map([modifier], |r| {
        Ok(serde_json::json!({
            "lotId": r.get::<_, i64>(0)?,
            "code": r.get::<_, String>(1)?,
            "productId": r.get::<_, i64>(2)?,
            "productName": r.get::<_, String>(3)?,
            "expiryDate": r.get::<_, String>(4)?,
            "qtyRemaining": r.get::<_, i64>(5)?,
            "daysLeft": r.get::<_, Option<i64>>(6)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
