//! Facturación: listado de facturas, borradores editables, emisión y conversión
//! de tickets en factura. Las facturas emitidas son inmutables; la edición se
//! realiza siempre sobre borradores.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{PaymentInput, SaleLineInput, SaleResult, Session};
use crate::services::{sales, verifactu};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceRow {
    pub id: i64,
    pub full_number: String,
    pub created_at: String,
    pub customer_name: Option<String>,
    pub customer_nif: Option<String>,
    pub base_cents: i64,
    pub vat_cents: i64,
    pub total_cents: i64,
    pub fiscal_status: String,
    pub fiscal_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceDetail {
    pub sale: crate::models::Sale,
    pub fiscal_status: String,
    pub fiscal_code: Option<String>,
    pub fiscal_message: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceDraftInput {
    pub id: Option<i64>,
    pub customer_id: i64,
    pub payment_method: String,
    pub notes: Option<String>,
    pub lines: Vec<SaleLineInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceDraft {
    pub id: i64,
    pub customer_id: i64,
    pub customer_name: String,
    pub payment_method: String,
    pub notes: Option<String>,
    pub lines: Vec<SaleLineInput>,
    pub total_cents: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertibleTicket {
    pub id: i64,
    pub full_number: String,
    pub created_at: String,
    pub total_cents: i64,
    pub customer_name: Option<String>,
}

fn fiscal_info(conn: &Connection, sale_id: i64) -> AppResult<(String, Option<String>, Option<String>)> {
    conn.query_row(
        "SELECT COALESCE(vs.status, CASE WHEN fr.id IS NULL THEN 'SIN_REGISTRO' ELSE 'PENDIENTE' END),
                vs.code, vs.message
         FROM sales s
         LEFT JOIN fiscal_records fr ON fr.sale_id = s.id
         LEFT JOIN verifactu_record_status vs ON vs.record_id = fr.id
         WHERE s.id = ?1",
        [sale_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(AppError::from)
}

pub fn list_invoices(conn: &Connection, filter: &InvoiceFilter) -> AppResult<Vec<InvoiceRow>> {
    let mut sql = String::from(
        "SELECT s.id, s.full_number, s.created_at, s.customer_name, s.customer_nif,
                s.base_total_cents, s.vat_total_cents, s.total_cents,
                COALESCE(vs.status, CASE WHEN fr.id IS NULL THEN 'SIN_REGISTRO' ELSE 'PENDIENTE' END),
                vs.code
         FROM sales s
         LEFT JOIN fiscal_records fr ON fr.sale_id = s.id
         LEFT JOIN verifactu_record_status vs ON vs.record_id = fr.id
         WHERE s.doc_type = 'INVOICE'",
    );
    let mut values: Vec<String> = Vec::new();
    if let Some(from) = filter.from.as_deref().filter(|v| !v.is_empty()) {
        sql.push_str(" AND date(s.created_at) >= ?");
        values.push(from.to_string());
    }
    if let Some(to) = filter.to.as_deref().filter(|v| !v.is_empty()) {
        sql.push_str(" AND date(s.created_at) <= ?");
        values.push(to.to_string());
    }
    if let Some(search) = filter.search.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        sql.push_str(" AND (s.full_number LIKE ? OR s.customer_name LIKE ? OR s.customer_nif LIKE ?)");
        let like = format!("%{search}%");
        values.push(like.clone());
        values.push(like.clone());
        values.push(like);
    }
    sql.push_str(" ORDER BY s.id DESC LIMIT 500");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(values.iter()), |r| {
        Ok(InvoiceRow {
            id: r.get(0)?,
            full_number: r.get(1)?,
            created_at: r.get(2)?,
            customer_name: r.get(3)?,
            customer_nif: r.get(4)?,
            base_cents: r.get(5)?,
            vat_cents: r.get(6)?,
            total_cents: r.get(7)?,
            fiscal_status: r.get(8)?,
            fiscal_code: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn invoice_detail(conn: &Connection, invoice_id: i64) -> AppResult<InvoiceDetail> {
    let sale = sales::get(conn, invoice_id)?;
    if sale.doc_type != "INVOICE" {
        return Err(AppError::Message("El documento no es una factura.".into()));
    }
    let (fiscal_status, fiscal_code, fiscal_message) = fiscal_info(conn, invoice_id)?;
    Ok(InvoiceDetail {
        sale,
        fiscal_status,
        fiscal_code,
        fiscal_message,
    })
}

pub fn list_drafts(conn: &Connection) -> AppResult<Vec<InvoiceDraft>> {
    let mut stmt = conn.prepare(
        "SELECT d.id, d.customer_id, COALESCE(c.name, '—'), d.payment_method, d.notes,
                d.lines_json, d.total_cents, d.updated_at
         FROM invoice_drafts d
         LEFT JOIN customers c ON c.id = d.customer_id
         ORDER BY d.updated_at DESC, d.id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        let lines_json: String = r.get(5)?;
        let lines: Vec<SaleLineInput> = serde_json::from_str(&lines_json).unwrap_or_default();
        Ok(InvoiceDraft {
            id: r.get(0)?,
            customer_id: r.get(1)?,
            customer_name: r.get(2)?,
            payment_method: r.get(3)?,
            notes: r.get(4)?,
            lines,
            total_cents: r.get(6)?,
            updated_at: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_draft(conn: &Connection, draft_id: i64) -> AppResult<InvoiceDraft> {
    let draft = list_drafts(conn)?
        .into_iter()
        .find(|d| d.id == draft_id)
        .ok_or_else(|| AppError::Message("El borrador ya no existe.".into()))?;
    Ok(draft)
}

fn validate_customer(conn: &Connection, customer_id: i64) -> AppResult<()> {
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM customers WHERE id = ?1 AND active = 1)",
            [customer_id],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !exists {
        return Err(AppError::Message("Selecciona un cliente activo.".into()));
    }
    Ok(())
}

fn validate_method(conn: &Connection, code: &str) -> AppResult<()> {
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM payment_methods WHERE code = ?1 AND active = 1)",
            [code],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !exists {
        return Err(AppError::Message("Forma de pago no válida.".into()));
    }
    Ok(())
}

pub fn save_draft(
    conn: &Connection,
    session: &Session,
    input: &InvoiceDraftInput,
) -> AppResult<InvoiceDraft> {
    if input.lines.is_empty() {
        return Err(AppError::Message("Añade al menos una línea a la factura.".into()));
    }
    validate_customer(conn, input.customer_id)?;
    validate_method(conn, &input.payment_method)?;
    let sale_input = crate::models::SaleInput {
        doc_type: Some("INVOICE".into()),
        customer_id: Some(input.customer_id),
        notes: input.notes.clone(),
        lines: input.lines.clone(),
        payments: Vec::new(),
        allow_expired: false,
        allow_negative: false,
        invoice_requested: true,
    };
    let preview = sales::preview(conn, session, &sale_input)?;
    let total = preview.total_cents;
    let json = serde_json::to_string(&input.lines)
        .map_err(|e| AppError::Internal(format!("No se pudo guardar el borrador: {e}")))?;
    let now = db::now_iso();
    if let Some(id) = input.id {
        let changed = conn.execute(
            "UPDATE invoice_drafts
             SET customer_id = ?1, payment_method = ?2, notes = ?3, lines_json = ?4,
                 total_cents = ?5, updated_at = ?6
             WHERE id = ?7",
            params![
                input.customer_id,
                input.payment_method,
                input.notes,
                json,
                total,
                now,
                id
            ],
        )?;
        if changed == 0 {
            return Err(AppError::Message("El borrador ya no existe.".into()));
        }
    } else {
        conn.execute(
            "INSERT INTO invoice_drafts
             (customer_id, payment_method, notes, lines_json, total_cents, created_at, updated_at, created_by)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7)",
            params![
                input.customer_id,
                input.payment_method,
                input.notes,
                json,
                total,
                now,
                session.user_id
            ],
        )?;
    }
    let draft_id = input.id.unwrap_or_else(|| conn.last_insert_rowid());
    db::audit(
        conn,
        Some(session),
        if input.id.is_some() { "INVOICE_DRAFT_UPDATE" } else { "INVOICE_DRAFT_CREATE" },
        Some("invoice_draft"),
        input.id.map(|id| id.to_string()).as_deref(),
        Some(&format!("cliente={} · total={}", input.customer_id, total)),
    )?;
    get_draft(conn, draft_id)
}

pub fn delete_draft(conn: &Connection, session: &Session, draft_id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM invoice_drafts WHERE id = ?1", [draft_id])?;
    db::audit(
        conn,
        Some(session),
        "INVOICE_DRAFT_DELETE",
        Some("invoice_draft"),
        Some(&draft_id.to_string()),
        None,
    )?;
    Ok(())
}

pub fn issue_draft(conn: &Connection, session: &Session, draft_id: i64) -> AppResult<SaleResult> {
    let draft = get_draft(conn, draft_id)?;
    validate_customer(conn, draft.customer_id)?;
    validate_method(conn, &draft.payment_method)?;
    let sale_input = crate::models::SaleInput {
        doc_type: Some("INVOICE".into()),
        customer_id: Some(draft.customer_id),
        notes: draft.notes.clone(),
        lines: draft.lines.clone(),
        payments: vec![PaymentInput {
            method: draft.payment_method.clone(),
            amount_cents: draft.total_cents,
        }],
        allow_expired: false,
        allow_negative: false,
        invoice_requested: true,
    };
    let result = sales::create(conn, session, &sale_input)?;
    conn.execute("DELETE FROM invoice_drafts WHERE id = ?1", [draft_id])?;
    Ok(result)
}

pub fn list_convertible_tickets(
    conn: &Connection,
    date: Option<&str>,
) -> AppResult<Vec<ConvertibleTicket>> {
    let day: String = date
        .filter(|d| !d.is_empty())
        .map(str::to_string)
        .unwrap_or_else(db::today);
    let mut stmt = conn.prepare(
        "SELECT s.id, s.full_number, s.created_at, s.total_cents, s.customer_name
         FROM sales s
         WHERE s.doc_type = 'TICKET' AND date(s.created_at) = ?1
           AND NOT EXISTS (
             SELECT 1 FROM sales i
             WHERE i.original_sale_id = s.id
           )
         ORDER BY s.id DESC",
    )?;
    let rows = stmt.query_map([day.as_str()], |r| {
        Ok(ConvertibleTicket {
            id: r.get(0)?,
            full_number: r.get(1)?,
            created_at: r.get(2)?,
            total_cents: r.get(3)?,
            customer_name: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn convert_ticket(
    conn: &Connection,
    session: &Session,
    sale_id: i64,
    customer_id: i64,
) -> AppResult<SaleResult> {
    validate_customer(conn, customer_id)?;
    let result = sales::convert_to_invoice(conn, session, sale_id, customer_id)?;
    db::audit(
        conn,
        Some(session),
        "TICKET_CONVERTED",
        Some("sale"),
        Some(&result.sale.id.to_string()),
        Some(&format!(
            "{} convertido en {}",
            result
                .sale
                .original_full_number
                .as_deref()
                .unwrap_or("ticket"),
            result.sale.full_number
        )),
    )?;
    Ok(result)
}

/// Comprueba que una factura tiene su registro fiscal (para la interfaz).
pub fn invoice_fiscal_status(conn: &Connection, invoice_id: i64) -> AppResult<String> {
    let status: Option<String> = conn
        .query_row(
            "SELECT vs.status FROM fiscal_records fr
             LEFT JOIN verifactu_record_status vs ON vs.record_id = fr.id
             WHERE fr.sale_id = ?1",
            [invoice_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(status.unwrap_or_else(|| "PENDIENTE".into()))
}

#[allow(dead_code)]
fn _chain_hint(conn: &Connection) -> bool {
    verifactu::verify_chain(conn).map(|c| c.ok).unwrap_or(false)
}

