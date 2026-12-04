//! Compras, recepción de mercancía y creación de lotes.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{LotOrigin, Purchase, PurchaseInput, PurchaseLine, Session};
use crate::services::money;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseFilter {
    pub supplier_id: Option<i64>,
    pub status: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

pub fn list(conn: &Connection, filter: &PurchaseFilter) -> AppResult<Vec<Purchase>> {
    let mut sql = String::from(
        "SELECT p.id, p.supplier_id, s.name, p.doc_number, p.purchase_date, p.status,
                p.total_cents, p.vat_total_cents, p.re_total_cents, p.paid, p.payment_method,
                p.notes, u.username, p.created_at, p.received_at
         FROM purchases p
         JOIN suppliers s ON s.id = p.supplier_id
         JOIN users u ON u.id = p.user_id
         WHERE 1 = 1",
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(supplier) = filter.supplier_id {
        sql.push_str(" AND p.supplier_id = ?");
        args.push(Box::new(supplier));
    }
    if let Some(status) = filter.status.as_deref().filter(|s| !s.is_empty() && *s != "ALL") {
        sql.push_str(" AND p.status = ?");
        args.push(Box::new(status.to_string()));
    }
    if let Some(from) = filter.from.as_deref().filter(|s| !s.is_empty()) {
        sql.push_str(" AND p.purchase_date >= ?");
        args.push(Box::new(from.to_string()));
    }
    if let Some(to) = filter.to.as_deref().filter(|s| !s.is_empty()) {
        sql.push_str(" AND p.purchase_date <= ?");
        args.push(Box::new(to.to_string()));
    }
    sql.push_str(" ORDER BY p.purchase_date DESC, p.id DESC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        Ok(Purchase {
            id: r.get(0)?,
            supplier_id: r.get(1)?,
            supplier_name: r.get(2)?,
            doc_number: r.get(3)?,
            purchase_date: r.get(4)?,
            status: r.get(5)?,
            total_cents: r.get(6)?,
            vat_total_cents: r.get(7)?,
            re_total_cents: r.get(8)?,
            paid: r.get::<_, i64>(9)? == 1,
            payment_method: r.get(10)?,
            notes: r.get(11)?,
            user_name: r.get(12)?,
            created_at: r.get(13)?,
            received_at: r.get(14)?,
            lines: Vec::new(),
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Purchase> {
    let mut purchase = list(
        conn,
        &PurchaseFilter {
            status: Some("ALL".into()),
            ..Default::default()
        },
    )?
    .into_iter()
    .find(|p| p.id == id)
    .ok_or(AppError::NotFound)?;
    purchase.lines = lines_for(conn, id)?;
    Ok(purchase)
}

fn lines_for(conn: &Connection, purchase_id: i64) -> AppResult<Vec<PurchaseLine>> {
    let mut stmt = conn.prepare(
        "SELECT pl.id, pl.purchase_id, pl.product_id, pr.name, pr.sale_mode, pl.qty,
                pl.unit_cost_cents, pl.vat_bps, pl.re_bps, pl.line_total_cents, pl.lot_code,
                pl.expiry_date, pl.origin_json, pl.lot_id
         FROM purchase_lines pl JOIN products pr ON pr.id = pl.product_id
         WHERE pl.purchase_id = ?1 ORDER BY pl.id",
    )?;
    let rows = stmt.query_map([purchase_id], |r| {
        let origin_json: Option<String> = r.get(12)?;
        let origin = origin_json
            .as_deref()
            .and_then(|s| serde_json::from_str::<LotOrigin>(s).ok())
            .unwrap_or_default();
        Ok(PurchaseLine {
            id: r.get(0)?,
            purchase_id: r.get(1)?,
            product_id: r.get(2)?,
            product_name: r.get(3)?,
            sale_mode: r.get(4)?,
            qty: r.get(5)?,
            unit_cost_cents: r.get(6)?,
            vat_bps: r.get(7)?,
            re_bps: r.get(8)?,
            line_total_cents: r.get(9)?,
            lot_code: r.get(10)?,
            expiry_date: r.get(11)?,
            origin,
            lot_id: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn line_net(product_mode: &str, qty: i64, unit_cost: i64) -> i64 {
    if product_mode == "WEIGHT" {
        money::line_total_weight(unit_cost, qty)
    } else {
        money::line_total_unit(unit_cost, qty)
    }
}

struct PreparedLine {
    product_id: i64,
    sale_mode: String,
    qty: i64,
    unit_cost: i64,
    vat_bps: i64,
    re_bps: i64,
    net: i64,
    vat: i64,
    re: i64,
    lot_code: Option<String>,
    expiry: Option<String>,
    origin: LotOrigin,
}

fn prepare_lines(conn: &Connection, input: &PurchaseInput) -> AppResult<Vec<PreparedLine>> {
    if input.lines.is_empty() {
        return Err(AppError::validation("La compra no tiene líneas."));
    }
    let re_mode = db::get_setting_or(conn, "vat_regime", "GENERAL") == "RE";
    let mut out = Vec::new();
    for line in &input.lines {
        if line.qty <= 0 {
            return Err(AppError::validation(
                "Las cantidades de la compra deben ser mayores que cero.",
            ));
        }
        if line.unit_cost_cents < 0 {
            return Err(AppError::validation("El coste no puede ser negativo."));
        }
        let (mode, track, shelf, name): (String, i64, Option<i64>, String) = conn
            .query_row(
                "SELECT sale_mode, track_lots, shelf_life_days, name FROM products WHERE id = ?1 AND active = 1",
                [line.product_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| {
                AppError::validation("Hay un producto inactivo o inexistente en la compra.")
            })?;
        if track == 1 {
            let has_code = line
                .lot_code
                .as_deref()
                .map(str::trim)
                .is_some_and(|c| !c.is_empty());
            if !has_code {
                return Err(AppError::validation(format!(
                    "El producto «{name}» exige código de lote."
                )));
            }
        }
        let net = line_net(&mode, line.qty, line.unit_cost_cents);
        let vat = money::round_half_up_div(net as i128 * line.vat_bps as i128, 10_000) as i64;
        let re_bps = if re_mode { line.re_bps.unwrap_or(0) } else { 0 };
        let re = money::round_half_up_div(net as i128 * re_bps as i128, 10_000) as i64;
        let expiry = line.expiry_date.clone().filter(|d| !d.is_empty()).or_else(|| {
            shelf.filter(|d| *d > 0).map(|days| {
                (chrono::Local::now() + chrono::Duration::days(days))
                    .format("%Y-%m-%d")
                    .to_string()
            })
        });
        out.push(PreparedLine {
            product_id: line.product_id,
            sale_mode: mode,
            qty: line.qty,
            unit_cost: line.unit_cost_cents,
            vat_bps: line.vat_bps,
            re_bps,
            net,
            vat,
            re,
            lot_code: line
                .lot_code
                .as_deref()
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(|c| c.to_string()),
            expiry,
            origin: line.origin.clone().unwrap_or_default(),
        });
    }
    Ok(out)
}

/// Cálculo previo de la compra sin escribir nada.
pub fn preview(conn: &Connection, input: &PurchaseInput) -> AppResult<serde_json::Value> {
    validate_header(conn, input)?;
    let prepared = prepare_lines(conn, input)?;
    let mut net_total = 0i64;
    let mut vat_total = 0i64;
    let mut re_total = 0i64;
    let mut lines = Vec::new();
    for line in &prepared {
        net_total += line.net;
        vat_total += line.vat;
        re_total += line.re;
        lines.push(serde_json::json!({
            "productId": line.product_id,
            "qty": line.qty,
            "saleMode": line.sale_mode,
            "unitCostCents": line.unit_cost,
            "netCents": line.net,
            "vatCents": line.vat,
            "reCents": line.re,
        }));
    }
    Ok(serde_json::json!({
        "lines": lines,
        "netTotalCents": net_total,
        "vatTotalCents": vat_total,
        "reTotalCents": re_total,
        "totalCents": net_total + vat_total + re_total,
    }))
}

/// Crea una compra en borrador (aún no afecta al stock).
pub fn create(conn: &Connection, session: &Session, input: &PurchaseInput) -> AppResult<i64> {
    validate_header(conn, input)?;
    let prepared = prepare_lines(conn, input)?;
    let now = db::now_iso();
    conn.execute(
        "INSERT INTO purchases (supplier_id, doc_number, purchase_date, status, total_cents,
            vat_total_cents, re_total_cents, paid, payment_method, notes, user_id, created_at)
         VALUES (?1, ?2, ?3, 'DRAFT', 0, 0, 0, ?4, ?5, ?6, ?7, ?8)",
        params![
            input.supplier_id,
            input.doc_number.trim(),
            input.purchase_date,
            input.paid as i64,
            input.payment_method,
            input.notes.as_deref().map(str::trim),
            session.user_id,
            now
        ],
    )?;
    let purchase_id = conn.last_insert_rowid();
    insert_lines(conn, purchase_id, &prepared)?;

    // Totales provisionales para poder mostrarlos en el borrador.
    let net: i64 = prepared.iter().map(|l| l.net).sum();
    let vat: i64 = prepared.iter().map(|l| l.vat).sum();
    let re: i64 = prepared.iter().map(|l| l.re).sum();
    conn.execute(
        "UPDATE purchases SET total_cents = ?1, vat_total_cents = ?2, re_total_cents = ?3 WHERE id = ?4",
        params![net + vat + re, vat, re, purchase_id],
    )?;
    db::audit(
        conn,
        Some(session),
        "PURCHASE_CREATED",
        Some("purchase"),
        Some(&purchase_id.to_string()),
        Some(input.doc_number.trim()),
    )?;
    Ok(purchase_id)
}

fn validate_header(conn: &Connection, input: &PurchaseInput) -> AppResult<()> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM suppliers WHERE id = ?1 AND active = 1",
        [input.supplier_id],
        |r| r.get(0),
    )?;
    if exists == 0 {
        return Err(AppError::validation("El proveedor seleccionado no está activo."));
    }
    if input.purchase_date.trim().len() != 10 {
        return Err(AppError::validation("La fecha de la compra no es válida."));
    }
    Ok(())
}

fn insert_lines(conn: &Connection, purchase_id: i64, lines: &[PreparedLine]) -> AppResult<()> {
    for line in lines {
        let origin_json = serde_json::to_string(&line.origin).ok();
        conn.execute(
            "INSERT INTO purchase_lines (purchase_id, product_id, qty, unit_cost_cents, vat_bps,
                re_bps, line_total_cents, lot_code, expiry_date, origin_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                purchase_id,
                line.product_id,
                line.qty,
                line.unit_cost,
                line.vat_bps,
                line.re_bps,
                line.net,
                line.lot_code,
                line.expiry,
                origin_json
            ],
        )?;
    }
    Ok(())
}

/// Modifica una compra en borrador.
pub fn update(conn: &Connection, session: &Session, id: i64, input: &PurchaseInput) -> AppResult<()> {
    let status: String = conn
        .query_row("SELECT status FROM purchases WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or(AppError::NotFound)?;
    if status != "DRAFT" {
        return Err(AppError::Message(
            "Una compra recibida no se puede modificar. Anúlala y crea otra.".into(),
        ));
    }
    validate_header(conn, input)?;
    let prepared = prepare_lines(conn, input)?;
    conn.execute(
        "UPDATE purchases SET supplier_id = ?1, doc_number = ?2, purchase_date = ?3, paid = ?4,
            payment_method = ?5, notes = ?6 WHERE id = ?7",
        params![
            input.supplier_id,
            input.doc_number.trim(),
            input.purchase_date,
            input.paid as i64,
            input.payment_method,
            input.notes.as_deref().map(str::trim),
            id
        ],
    )?;
    conn.execute("DELETE FROM purchase_lines WHERE purchase_id = ?1", [id])?;
    insert_lines(conn, id, &prepared)?;
    db::audit(
        conn,
        Some(session),
        "PURCHASE_UPDATED",
        Some("purchase"),
        Some(&id.to_string()),
        None,
    )?;
    Ok(())
}

/// Confirma la recepción: crea lotes, suma stock, registra movimientos y
/// actualiza el coste del producto (RF-CMP-03).
pub fn receive(conn: &Connection, session: &Session, id: i64) -> AppResult<Purchase> {
    let status: String = conn
        .query_row("SELECT status FROM purchases WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or(AppError::NotFound)?;
    if status != "DRAFT" {
        return Err(AppError::Message(
            "Esta compra ya está recibida o anulada.".into(),
        ));
    }
    let lines = lines_for(conn, id)?;
    if lines.is_empty() {
        return Err(AppError::validation("La compra no tiene líneas."));
    }
    let now = db::now_iso();
    let today = db::today();
    let mut total_net = 0i64;
    let mut total_vat = 0i64;
    let mut total_re = 0i64;

    for (index, line) in lines.iter().enumerate() {
        let net = line.line_total_cents;
        let vat = money::round_half_up_div(net as i128 * line.vat_bps as i128, 10_000) as i64;
        let re = money::round_half_up_div(net as i128 * line.re_bps as i128, 10_000) as i64;
        total_net += net;
        total_vat += vat;
        total_re += re;

        let track: i64 = conn.query_row(
            "SELECT track_lots FROM products WHERE id = ?1",
            [line.product_id],
            |r| r.get(0),
        )?;

        let mut lot_id: Option<i64> = None;
        if track == 1 {
            let code = line
                .lot_code
                .clone()
                .unwrap_or_else(|| format!("L{id}-{:02}", index + 1));
            let origin = &line.origin;
            conn.execute(
                "INSERT INTO lots (product_id, supplier_id, purchase_id, purchase_line_id, code,
                    received_at, expiry_date, qty_initial, qty_remaining, cost_cents,
                    birth_country, rearing_country, slaughter_country, slaughterhouse_no,
                    cutting_plant_no, slaughter_date, packing_date, created_at)
                 VALUES (?1, (SELECT supplier_id FROM purchases WHERE id = ?2), ?2, ?3, ?4, ?5, ?6,
                    ?7, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    line.product_id,
                    id,
                    line.id,
                    code,
                    today,
                    line.expiry_date,
                    line.qty,
                    line.unit_cost_cents,
                    origin.birth_country,
                    origin.rearing_country,
                    origin.slaughter_country,
                    origin.slaughterhouse_no,
                    origin.cutting_plant_no,
                    origin.slaughter_date,
                    origin.packing_date,
                    now
                ],
            )?;
            lot_id = Some(conn.last_insert_rowid());
            conn.execute(
                "UPDATE purchase_lines SET lot_id = ?1 WHERE id = ?2",
                params![lot_id, line.id],
            )?;
        }

        conn.execute(
            "UPDATE products SET stock_qty = stock_qty + ?1, cost_cents = ?2, updated_at = ?3 WHERE id = ?4",
            params![line.qty, line.unit_cost_cents, now, line.product_id],
        )?;
        conn.execute(
            "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, ref_id, created_at)
             VALUES (?1, ?2, ?3, 'PURCHASE', ?4, 'Recepción de compra', 'PURCHASE', ?5, ?6)",
            params![line.product_id, lot_id, session.user_id, line.qty, id, now],
        )?;
    }

    let total = total_net + total_vat + total_re;
    conn.execute(
        "UPDATE purchases SET status = 'RECEIVED', total_cents = ?1, vat_total_cents = ?2,
            re_total_cents = ?3, received_at = ?4 WHERE id = ?5",
        params![total, total_vat, total_re, now, id],
    )?;

    db::audit(
        conn,
        Some(session),
        "PURCHASE_RECEIVED",
        Some("purchase"),
        Some(&id.to_string()),
        Some(&money::format_cents(total)),
    )?;

    get(conn, id)
}

/// Anula una compra recibida solo si ningún lote se ha consumido (RF-CMP-04).
pub fn void(conn: &Connection, session: &Session, id: i64) -> AppResult<()> {
    let status: String = conn
        .query_row("SELECT status FROM purchases WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or(AppError::NotFound)?;
    if status != "RECEIVED" {
        return Err(AppError::Message(
            "Solo se pueden anular compras recibidas.".into(),
        ));
    }

    let consumed: i64 = conn.query_row(
        "SELECT COUNT(*) FROM lots l WHERE l.purchase_id = ?1 AND (
            l.qty_remaining <> l.qty_initial
            OR EXISTS (SELECT 1 FROM sale_line_lots sll WHERE sll.lot_id = l.id)
         )",
        [id],
        |r| r.get(0),
    )?;
    if consumed > 0 {
        return Err(AppError::Message(
            "No se puede anular: parte de la mercancía de esta compra ya se ha vendido o consumido."
                .into(),
        ));
    }

    let lines = lines_for(conn, id)?;
    let now = db::now_iso();
    for line in &lines {
        conn.execute(
            "UPDATE products SET stock_qty = stock_qty - ?1, updated_at = ?2 WHERE id = ?3",
            params![line.qty, now, line.product_id],
        )?;
        conn.execute(
            "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, ref_id, created_at)
             VALUES (?1, ?2, ?3, 'ADJUSTMENT', ?4, 'Anulación de compra', 'PURCHASE_VOID', ?5, ?6)",
            params![line.product_id, line.lot_id, session.user_id, -line.qty, id, now],
        )?;
    }
    conn.execute(
        "UPDATE lots SET qty_remaining = 0 WHERE purchase_id = ?1",
        [id],
    )?;
    conn.execute(
        "UPDATE purchases SET status = 'VOID', voided_at = ?1 WHERE id = ?2",
        params![now, id],
    )?;
    db::audit(
        conn,
        Some(session),
        "PURCHASE_VOIDED",
        Some("purchase"),
        Some(&id.to_string()),
        None,
    )?;
    Ok(())
}
