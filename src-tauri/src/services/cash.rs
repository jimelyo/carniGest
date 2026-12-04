//! Caja: apertura, movimientos, arqueo y cierre (Z).

use rusqlite::{params, Connection, OptionalExtension};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{
    CashMovement, CashSession, CashStatus, MethodTotal, Session, VatTotal, ZReport,
};
use crate::services::money;

fn map_session(r: &rusqlite::Row<'_>) -> rusqlite::Result<CashSession> {
    Ok(CashSession {
        id: r.get(0)?,
        user_id: r.get(1)?,
        user_name: r.get(2)?,
        opened_at: r.get(3)?,
        opening_float_cents: r.get(4)?,
        closed_at: r.get(5)?,
        counted_cents: r.get(6)?,
        expected_cents: r.get(7)?,
        difference_cents: r.get(8)?,
        status: r.get(9)?,
        notes: r.get(10)?,
    })
}

const SESSION_SELECT: &str = "SELECT cs.id, cs.user_id, u.username, cs.opened_at, cs.opening_float_cents,
        cs.closed_at, cs.counted_cents, cs.expected_cents, cs.difference_cents, cs.status, cs.notes
     FROM cash_sessions cs JOIN users u ON u.id = cs.user_id";

pub fn current(conn: &Connection) -> AppResult<Option<CashSession>> {
    Ok(conn
        .query_row(
            &format!("{SESSION_SELECT} WHERE cs.status = 'OPEN'"),
            [],
            map_session,
        )
        .optional()?)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<CashSession> {
    conn.query_row(&format!("{SESSION_SELECT} WHERE cs.id = ?1"), [id], map_session)
        .optional()?
        .ok_or(AppError::NotFound)
}

pub fn expected_cash(conn: &Connection, session_id: i64) -> AppResult<i64> {
    let opening: i64 = conn.query_row(
        "SELECT opening_float_cents FROM cash_sessions WHERE id = ?1",
        [session_id],
        |r| r.get(0),
    )?;
    let cash_sales: i64 = conn.query_row(
        "SELECT COALESCE(SUM(sp.amount_cents), 0) FROM sale_payments sp
         JOIN sales s ON s.id = sp.sale_id
         WHERE s.cash_session_id = ?1 AND sp.method = 'CASH'",
        [session_id],
        |r| r.get(0),
    )?;
    let manual_in: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM cash_movements WHERE session_id = ?1 AND kind = 'IN'",
        [session_id],
        |r| r.get(0),
    )?;
    let manual_out: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM cash_movements WHERE session_id = ?1 AND kind = 'OUT'",
        [session_id],
        |r| r.get(0),
    )?;
    Ok(opening + cash_sales + manual_in - manual_out)
}

pub fn status(conn: &Connection) -> AppResult<CashStatus> {
    let session = current(conn)?;
    let expected = match &session {
        Some(s) => expected_cash(conn, s.id)?,
        None => 0,
    };
    Ok(CashStatus {
        open: session.is_some(),
        session,
        expected_cents: expected,
    })
}

pub fn open(conn: &Connection, session: &Session, opening_float_cents: i64) -> AppResult<CashSession> {
    if opening_float_cents < 0 {
        return Err(AppError::validation("El fondo inicial no puede ser negativo."));
    }
    if current(conn)?.is_some() {
        return Err(AppError::Message("Ya hay una caja abierta.".into()));
    }
    conn.execute(
        "INSERT INTO cash_sessions (user_id, opened_at, opening_float_cents, status)
         VALUES (?1, ?2, ?3, 'OPEN')",
        params![session.user_id, db::now_iso(), opening_float_cents],
    )?;
    let id = conn.last_insert_rowid();
    db::audit(
        conn,
        Some(session),
        "CASH_OPENED",
        Some("cash_session"),
        Some(&id.to_string()),
        Some(&money::format_cents(opening_float_cents)),
    )?;
    get(conn, id)
}

pub fn add_movement(
    conn: &Connection,
    session: &Session,
    kind: &str,
    amount_cents: i64,
    reason: &str,
) -> AppResult<CashMovement> {
    if !matches!(kind, "IN" | "OUT") {
        return Err(AppError::validation("Tipo de movimiento no válido."));
    }
    if amount_cents <= 0 {
        return Err(AppError::validation("El importe debe ser mayor que cero."));
    }
    if reason.trim().is_empty() {
        return Err(AppError::validation("Indica el motivo del movimiento."));
    }
    let cash = current(conn)?.ok_or_else(|| {
        AppError::Message("No hay ninguna caja abierta.".into())
    })?;
    let now = db::now_iso();
    conn.execute(
        "INSERT INTO cash_movements (session_id, user_id, kind, amount_cents, reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![cash.id, session.user_id, kind, amount_cents, reason.trim(), now],
    )?;
    let id = conn.last_insert_rowid();
    db::audit(
        conn,
        Some(session),
        "CASH_MOVEMENT",
        Some("cash_session"),
        Some(&cash.id.to_string()),
        Some(&format!(
            "{kind} {} · {}",
            money::format_cents(amount_cents),
            reason.trim()
        )),
    )?;
    Ok(CashMovement {
        id,
        kind: kind.to_string(),
        amount_cents,
        reason: reason.trim().to_string(),
        created_at: now,
        user_name: session.username.clone(),
    })
}

pub fn movements(conn: &Connection, session_id: i64) -> AppResult<Vec<CashMovement>> {
    let mut stmt = conn.prepare(
        "SELECT cm.id, cm.kind, cm.amount_cents, cm.reason, cm.created_at, u.username
         FROM cash_movements cm JOIN users u ON u.id = cm.user_id
         WHERE cm.session_id = ?1 ORDER BY cm.id",
    )?;
    let rows = stmt.query_map([session_id], |r| {
        Ok(CashMovement {
            id: r.get(0)?,
            kind: r.get(1)?,
            amount_cents: r.get(2)?,
            reason: r.get(3)?,
            created_at: r.get(4)?,
            user_name: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Cierra la caja con arqueo (RF-CAJ-03). Un cierre no se puede reabrir.
pub fn close(
    conn: &Connection,
    session: &Session,
    counted_cents: i64,
    notes: Option<&str>,
) -> AppResult<ZReport> {
    if counted_cents < 0 {
        return Err(AppError::validation("El efectivo contado no puede ser negativo."));
    }
    let cash = current(conn)?.ok_or_else(|| {
        AppError::Message("No hay ninguna caja abierta que cerrar.".into())
    })?;
    let expected = expected_cash(conn, cash.id)?;
    let difference = counted_cents - expected;
    let now = db::now_iso();
    conn.execute(
        "UPDATE cash_sessions SET closed_at = ?1, counted_cents = ?2, expected_cents = ?3,
            difference_cents = ?4, status = 'CLOSED', notes = ?5 WHERE id = ?6",
        params![now, counted_cents, expected, difference, notes, cash.id],
    )?;
    db::audit(
        conn,
        Some(session),
        "CASH_CLOSED",
        Some("cash_session"),
        Some(&cash.id.to_string()),
        Some(&format!(
            "esperado {} · contado {} · diferencia {}",
            money::format_cents(expected),
            money::format_cents(counted_cents),
            money::format_cents(difference)
        )),
    )?;
    z_report(conn, cash.id)
}

pub fn closures(conn: &Connection, limit: i64) -> AppResult<Vec<CashSession>> {
    let mut stmt = conn.prepare(&format!(
        "{SESSION_SELECT} WHERE cs.status = 'CLOSED' ORDER BY cs.closed_at DESC LIMIT ?1"
    ))?;
    let rows = stmt.query_map([limit.clamp(1, 200)], map_session)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn z_report(conn: &Connection, session_id: i64) -> AppResult<ZReport> {
    let cash = get(conn, session_id)?;
    let (ticket_count, invoice_count, credit_count, total): (i64, i64, i64, i64) = conn.query_row(
        "SELECT
            COALESCE(SUM(CASE WHEN doc_type = 'TICKET' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN doc_type = 'INVOICE' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN doc_type = 'CREDIT_NOTE' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(total_cents), 0)
         FROM sales WHERE cash_session_id = ?1",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;

    let mut method_stmt = conn.prepare(
        "SELECT sp.method, COALESCE(SUM(sp.amount_cents), 0), COUNT(*)
         FROM sale_payments sp JOIN sales s ON s.id = sp.sale_id
         WHERE s.cash_session_id = ?1 GROUP BY sp.method ORDER BY sp.method",
    )?;
    let sales_by_method = method_stmt
        .query_map([session_id], |r| {
            Ok(MethodTotal {
                method: r.get(0)?,
                amount_cents: r.get(1)?,
                count: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut vat_stmt = conn.prepare(
        "SELECT sl.vat_bps, COALESCE(SUM(sl.vat_base_cents), 0), COALESCE(SUM(sl.vat_amount_cents), 0)
         FROM sale_lines sl JOIN sales s ON s.id = sl.sale_id
         WHERE s.cash_session_id = ?1 GROUP BY sl.vat_bps ORDER BY sl.vat_bps",
    )?;
    let vat_breakdown = vat_stmt
        .query_map([session_id], |r| {
            Ok(VatTotal {
                vat_bps: r.get(0)?,
                base_cents: r.get(1)?,
                vat_cents: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let movements = movements(conn, session_id)?;
    let cash_in: i64 = movements
        .iter()
        .filter(|m| m.kind == "IN")
        .map(|m| m.amount_cents)
        .sum();
    let cash_out: i64 = movements
        .iter()
        .filter(|m| m.kind == "OUT")
        .map(|m| m.amount_cents)
        .sum();
    let expected = expected_cash(conn, session_id)?;

    Ok(ZReport {
        session: cash.clone(),
        total_cents: total,
        ticket_count,
        invoice_count,
        credit_note_count: credit_count,
        sales_by_method,
        vat_breakdown,
        movements,
        cash_in_cents: cash_in,
        cash_out_cents: cash_out,
        expected_cash_cents: expected,
        difference_cents: cash.difference_cents,
    })
}
