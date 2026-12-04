//! Proveedores.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Session, Supplier, SupplierInput};
use crate::services::validation;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierPeriod {
    pub supplier_id: i64,
    pub purchases_cents: i64,
    pub purchase_count: i64,
    pub pending_cents: i64,
}

pub fn list(conn: &Connection, search: Option<&str>) -> AppResult<Vec<Supplier>> {
    let mut sql = String::from(
        "SELECT s.id, s.name, s.nif, s.phone, s.email, s.address, s.city, s.postal_code,
                s.province, s.notes, s.active,
                (SELECT COUNT(*) FROM purchases p WHERE p.supplier_id = s.id AND p.status = 'RECEIVED'),
                (SELECT COALESCE(SUM(p.total_cents), 0) FROM purchases p WHERE p.supplier_id = s.id AND p.status = 'RECEIVED')
         FROM suppliers s WHERE 1 = 1",
    );
    let mut args: Vec<String> = Vec::new();
    let needle = search.map(|s| s.trim()).filter(|s| !s.is_empty());
    if let Some(term) = needle {
        sql.push_str(" AND (s.name LIKE ?1 OR s.nif LIKE ?1 OR s.phone LIKE ?1)");
        args.push(format!("%{term}%"));
    }
    sql.push_str(" ORDER BY s.active DESC, s.name COLLATE NOCASE");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        Ok(Supplier {
            id: r.get(0)?,
            name: r.get(1)?,
            nif: r.get(2)?,
            phone: r.get(3)?,
            email: r.get(4)?,
            address: r.get(5)?,
            city: r.get(6)?,
            postal_code: r.get(7)?,
            province: r.get(8)?,
            notes: r.get(9)?,
            active: r.get::<_, i64>(10)? == 1,
            purchase_count: r.get(11)?,
            total_purchased_cents: r.get(12)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Supplier> {
    let suppliers = list(conn, None)?;
    suppliers
        .into_iter()
        .find(|s| s.id == id)
        .ok_or(AppError::NotFound)
}

pub fn save(conn: &Connection, session: &Session, input: &SupplierInput) -> AppResult<Supplier> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::validation("El nombre del proveedor es obligatorio."));
    }
    if let Some(nif) = input.nif.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        if !validation::validate_spanish_id(nif) {
            return Err(AppError::validation("El NIF/CIF del proveedor no es válido."));
        }
    }
    if let Some(email) = input.email.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
        if !validation::validate_email(email) {
            return Err(AppError::validation("El correo del proveedor no es válido."));
        }
    }

    let id = match input.id {
        Some(id) => {
            let changed = conn.execute(
                "UPDATE suppliers SET name = ?1, nif = ?2, phone = ?3, email = ?4, address = ?5,
                    city = ?6, postal_code = ?7, province = ?8, notes = ?9, active = ?10 WHERE id = ?11",
                params![
                    name,
                    input.nif.as_deref().map(str::trim),
                    input.phone.as_deref().map(str::trim),
                    input.email.as_deref().map(str::trim),
                    input.address.as_deref().map(str::trim),
                    input.city.as_deref().map(str::trim),
                    input.postal_code.as_deref().map(str::trim),
                    input.province.as_deref().map(str::trim),
                    input.notes.as_deref().map(str::trim),
                    input.active as i64,
                    id
                ],
            )?;
            if changed == 0 {
                return Err(AppError::NotFound);
            }
            db::audit(
                conn,
                Some(session),
                "SUPPLIER_UPDATED",
                Some("supplier"),
                Some(&id.to_string()),
                Some(name),
            )?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO suppliers (name, nif, phone, email, address, city, postal_code, province, notes, active, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    name,
                    input.nif.as_deref().map(str::trim),
                    input.phone.as_deref().map(str::trim),
                    input.email.as_deref().map(str::trim),
                    input.address.as_deref().map(str::trim),
                    input.city.as_deref().map(str::trim),
                    input.postal_code.as_deref().map(str::trim),
                    input.province.as_deref().map(str::trim),
                    input.notes.as_deref().map(str::trim),
                    input.active as i64,
                    db::now_iso()
                ],
            )?;
            let id = conn.last_insert_rowid();
            db::audit(
                conn,
                Some(session),
                "SUPPLIER_CREATED",
                Some("supplier"),
                Some(&id.to_string()),
                Some(name),
            )?;
            id
        }
    };
    get(conn, id)
}

/// Historial de compras del proveedor y total por periodo.
pub fn period_summary(conn: &Connection, supplier_id: i64, from: &str, to: &str) -> AppResult<SupplierPeriod> {
    let (purchases_cents, purchase_count): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(total_cents), 0), COUNT(*) FROM purchases
         WHERE supplier_id = ?1 AND status = 'RECEIVED' AND purchase_date BETWEEN ?2 AND ?3",
        params![supplier_id, from, to],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let pending: i64 = conn.query_row(
        "SELECT COALESCE(SUM(total_cents), 0) FROM purchases
         WHERE supplier_id = ?1 AND status = 'RECEIVED' AND paid = 0",
        [supplier_id],
        |r| r.get(0),
    )?;
    Ok(SupplierPeriod {
        supplier_id,
        purchases_cents,
        purchase_count,
        pending_cents: pending,
    })
}

/// Compras pendientes de pago (cuentas por pagar).
pub fn pending_payments(conn: &Connection) -> AppResult<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.doc_number, p.purchase_date, s.name, p.total_cents
         FROM purchases p JOIN suppliers s ON s.id = p.supplier_id
         WHERE p.status = 'RECEIVED' AND p.paid = 0
         ORDER BY p.purchase_date DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(serde_json::json!({
            "id": r.get::<_, i64>(0)?,
            "docNumber": r.get::<_, String>(1)?,
            "purchaseDate": r.get::<_, String>(2)?,
            "supplierName": r.get::<_, String>(3)?,
            "totalCents": r.get::<_, i64>(4)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn mark_paid(conn: &Connection, session: &Session, purchase_id: i64, paid: bool) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE purchases SET paid = ?1 WHERE id = ?2 AND status = 'RECEIVED'",
        params![paid as i64, purchase_id],
    )?;
    if changed == 0 {
        return Err(AppError::Message(
            "Solo se pueden marcar como pagadas las compras recibidas.".into(),
        ));
    }
    db::audit(
        conn,
        Some(session),
        "PURCHASE_PAYMENT_STATUS",
        Some("purchase"),
        Some(&purchase_id.to_string()),
        Some(if paid { "pagada" } else { "pendiente" }),
    )?;
    Ok(())
}

pub fn find_by_name(conn: &Connection, name: &str) -> AppResult<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM suppliers WHERE name = ?1 COLLATE NOCASE",
            [name],
            |r| r.get(0),
        )
        .optional()?)
}
