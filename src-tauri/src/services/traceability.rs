//! Trazabilidad hacia delante y hacia atrás (RF-TRZ-04/05).

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;

use crate::error::{AppError, AppResult};

pub fn forward(conn: &Connection, lot_id: i64) -> AppResult<serde_json::Value> {
    let lot = conn
        .query_row(
            "SELECT l.id, l.code, l.product_id, p.name, l.expiry_date, l.qty_initial, l.qty_remaining,
                    s.name, l.received_at, l.birth_country, l.rearing_country, l.slaughter_country,
                    l.slaughterhouse_no, l.cutting_plant_no, l.slaughter_date, l.packing_date
             FROM lots l JOIN products p ON p.id = l.product_id
             LEFT JOIN suppliers s ON s.id = l.supplier_id WHERE l.id = ?1",
            [lot_id],
            |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "code": r.get::<_, String>(1)?,
                    "productId": r.get::<_, i64>(2)?,
                    "productName": r.get::<_, String>(3)?,
                    "expiryDate": r.get::<_, Option<String>>(4)?,
                    "qtyInitial": r.get::<_, i64>(5)?,
                    "qtyRemaining": r.get::<_, i64>(6)?,
                    "supplierName": r.get::<_, Option<String>>(7)?,
                    "receivedAt": r.get::<_, String>(8)?,
                    "origin": {
                        "birthCountry": r.get::<_, Option<String>>(9)?,
                        "rearingCountry": r.get::<_, Option<String>>(10)?,
                        "slaughterCountry": r.get::<_, Option<String>>(11)?,
                        "slaughterhouseNo": r.get::<_, Option<String>>(12)?,
                        "cuttingPlantNo": r.get::<_, Option<String>>(13)?,
                        "slaughterDate": r.get::<_, Option<String>>(14)?,
                        "packingDate": r.get::<_, Option<String>>(15)?,
                    }
                }))
            },
        )
        .optional()?
        .ok_or(AppError::NotFound)?;

    let mut stmt = conn.prepare(
        "SELECT s.id, s.full_number, s.doc_type, s.created_at, sll.qty, s.total_cents
         FROM sale_line_lots sll
         JOIN sale_lines sl ON sl.id = sll.sale_line_id
         JOIN sales s ON s.id = sl.sale_id
         WHERE sll.lot_id = ?1 ORDER BY s.id DESC",
    )?;
    let sales: Vec<serde_json::Value> = stmt
        .query_map([lot_id], |r| {
            Ok(json!({
                "saleId": r.get::<_, i64>(0)?,
                "fullNumber": r.get::<_, String>(1)?,
                "docType": r.get::<_, String>(2)?,
                "createdAt": r.get::<_, String>(3)?,
                "qty": r.get::<_, i64>(4)?,
                "totalCents": r.get::<_, i64>(5)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(json!({ "lot": lot, "sales": sales }))
}

pub fn backward(conn: &Connection, sale_id: i64) -> AppResult<serde_json::Value> {
    let sale = conn
        .query_row(
            "SELECT id, full_number, doc_type, created_at, total_cents FROM sales WHERE id = ?1",
            [sale_id],
            |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "fullNumber": r.get::<_, String>(1)?,
                    "docType": r.get::<_, String>(2)?,
                    "createdAt": r.get::<_, String>(3)?,
                    "totalCents": r.get::<_, i64>(4)?,
                }))
            },
        )
        .optional()?
        .ok_or(AppError::NotFound)?;

    let mut stmt = conn.prepare(
        "SELECT sl.id, sl.product_name, sl.qty, sl.sale_mode,
                l.id, l.code, l.expiry_date,
                s.name, s.nif, l.birth_country, l.rearing_country, l.slaughter_country,
                l.slaughterhouse_no, l.cutting_plant_no, l.slaughter_date, l.packing_date,
                p.doc_number, p.purchase_date
         FROM sale_lines sl
         LEFT JOIN sale_line_lots sll ON sll.sale_line_id = sl.id
         LEFT JOIN lots l ON l.id = sll.lot_id
         LEFT JOIN suppliers s ON s.id = l.supplier_id
         LEFT JOIN purchases p ON p.id = l.purchase_id
         WHERE sl.sale_id = ?1 ORDER BY sl.id, sll.id",
    )?;
    let lines: Vec<serde_json::Value> = stmt
        .query_map([sale_id], |r| {
            Ok(json!({
                "lineId": r.get::<_, i64>(0)?,
                "productName": r.get::<_, String>(1)?,
                "qty": r.get::<_, i64>(2)?,
                "saleMode": r.get::<_, String>(3)?,
                "lotId": r.get::<_, Option<i64>>(4)?,
                "lotCode": r.get::<_, Option<String>>(5)?,
                "expiryDate": r.get::<_, Option<String>>(6)?,
                "supplierName": r.get::<_, Option<String>>(7)?,
                "supplierNif": r.get::<_, Option<String>>(8)?,
                "origin": {
                    "birthCountry": r.get::<_, Option<String>>(9)?,
                    "rearingCountry": r.get::<_, Option<String>>(10)?,
                    "slaughterCountry": r.get::<_, Option<String>>(11)?,
                    "slaughterhouseNo": r.get::<_, Option<String>>(12)?,
                    "cuttingPlantNo": r.get::<_, Option<String>>(13)?,
                    "slaughterDate": r.get::<_, Option<String>>(14)?,
                    "packingDate": r.get::<_, Option<String>>(15)?,
                },
                "purchaseNumber": r.get::<_, Option<String>>(16)?,
                "purchaseDate": r.get::<_, Option<String>>(17)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(json!({ "sale": sale, "lines": lines }))
}

/// Búsqueda de lotes por código o producto para la pantalla de trazabilidad.
pub fn search_lots(conn: &Connection, term: &str) -> AppResult<Vec<serde_json::Value>> {
    let needle = format!("%{}%", term.trim());
    let mut stmt = conn.prepare(
        "SELECT l.id, l.code, p.name, l.expiry_date, l.qty_remaining
         FROM lots l JOIN products p ON p.id = l.product_id
         WHERE l.code LIKE ?1 OR p.search_name LIKE ?1
         ORDER BY l.received_at DESC LIMIT 100",
    )?;
    let rows = stmt.query_map(params![needle], |r| {
        Ok(json!({
            "lotId": r.get::<_, i64>(0)?,
            "code": r.get::<_, String>(1)?,
            "productName": r.get::<_, String>(2)?,
            "expiryDate": r.get::<_, Option<String>>(3)?,
            "qtyRemaining": r.get::<_, i64>(4)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
