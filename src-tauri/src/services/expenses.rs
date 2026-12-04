//! Gastos del negocio.

use rusqlite::{params, Connection, OptionalExtension};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Expense, ExpenseInput, Session};
use crate::services::money;

pub const EXPENSE_CATEGORIES: &[&str] = &[
    "alquiler",
    "suministros",
    "nominas",
    "mantenimiento",
    "otros",
];

pub fn list(
    conn: &Connection,
    from: Option<&str>,
    to: Option<&str>,
    category: Option<&str>,
) -> AppResult<Vec<Expense>> {
    let mut sql = String::from(
        "SELECT e.id, e.expense_date, e.concept, e.category, e.amount_cents, e.vat_bps,
                e.vat_amount_cents, e.supplier_id, s.name, e.payment_method, e.cash_movement_id,
                e.notes, e.created_at
         FROM expenses e LEFT JOIN suppliers s ON s.id = e.supplier_id WHERE 1 = 1",
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(from) = from.filter(|s| !s.is_empty()) {
        sql.push_str(" AND e.expense_date >= ?");
        args.push(Box::new(from.to_string()));
    }
    if let Some(to) = to.filter(|s| !s.is_empty()) {
        sql.push_str(" AND e.expense_date <= ?");
        args.push(Box::new(to.to_string()));
    }
    if let Some(category) = category.filter(|s| !s.is_empty() && *s != "all") {
        sql.push_str(" AND e.category = ?");
        args.push(Box::new(category.to_string()));
    }
    sql.push_str(" ORDER BY e.expense_date DESC, e.id DESC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        Ok(Expense {
            id: r.get(0)?,
            expense_date: r.get(1)?,
            concept: r.get(2)?,
            category: r.get(3)?,
            amount_cents: r.get(4)?,
            vat_bps: r.get(5)?,
            vat_amount_cents: r.get(6)?,
            supplier_id: r.get(7)?,
            supplier_name: r.get(8)?,
            payment_method: r.get(9)?,
            cash_movement_id: r.get(10)?,
            notes: r.get(11)?,
            created_at: r.get(12)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn save(conn: &Connection, session: &Session, input: &ExpenseInput) -> AppResult<i64> {
    if input.concept.trim().is_empty() {
        return Err(AppError::validation("Indica el concepto del gasto."));
    }
    if input.amount_cents <= 0 {
        return Err(AppError::validation("El importe del gasto debe ser mayor que cero."));
    }
    if !EXPENSE_CATEGORIES.contains(&input.category.as_str()) {
        return Err(AppError::validation("Categoría de gasto no válida."));
    }
    if input.expense_date.trim().len() != 10 {
        return Err(AppError::validation("La fecha del gasto no es válida."));
    }
    let vat_ok: i64 = conn.query_row(
        "SELECT COUNT(*) FROM vat_rates WHERE bps = ?1 AND active = 1",
        [input.vat_bps],
        |r| r.get(0),
    )?;
    if vat_ok == 0 {
        return Err(AppError::validation("El tipo de IVA no está activo."));
    }
    let vat_amount = money::round_half_up_div(
        input.amount_cents as i128 * input.vat_bps as i128,
        10_000 + input.vat_bps as i128,
    ) as i64;

    let now = db::now_iso();
    if let Some(id) = input.id {
        let existing: Option<Option<i64>> = conn
            .query_row(
                "SELECT cash_movement_id FROM expenses WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(cash_movement) = existing else {
            return Err(AppError::NotFound);
        };
        if cash_movement.is_some() {
            return Err(AppError::Message(
                "Este gasto se pagó desde caja y no se puede modificar. Elimínalo y créalo de nuevo si hace falta."
                    .into(),
            ));
        }
        conn.execute(
            "UPDATE expenses SET expense_date = ?1, concept = ?2, category = ?3, amount_cents = ?4,
                vat_bps = ?5, vat_amount_cents = ?6, supplier_id = ?7, payment_method = ?8, notes = ?9
             WHERE id = ?10",
            params![
                input.expense_date,
                input.concept.trim(),
                input.category,
                input.amount_cents,
                input.vat_bps,
                vat_amount,
                input.supplier_id,
                input.payment_method,
                input.notes.as_deref().map(str::trim),
                id
            ],
        )?;
        db::audit(
            conn,
            Some(session),
            "EXPENSE_UPDATED",
            Some("expense"),
            Some(&id.to_string()),
            Some(&money::format_cents(input.amount_cents)),
        )?;
        return Ok(id);
    }

    let mut cash_movement_id: Option<i64> = None;
    if input.pay_from_cash {
        let cash = crate::services::cash::current(conn)?.ok_or_else(|| {
            AppError::Message("Para pagar desde caja debes tener la caja abierta.".into())
        })?;
        conn.execute(
            "INSERT INTO cash_movements (session_id, user_id, kind, amount_cents, reason, created_at)
             VALUES (?1, ?2, 'OUT', ?3, ?4, ?5)",
            params![
                cash.id,
                session.user_id,
                input.amount_cents,
                format!("Gasto: {}", input.concept.trim()),
                now
            ],
        )?;
        cash_movement_id = Some(conn.last_insert_rowid());
    }

    conn.execute(
        "INSERT INTO expenses (expense_date, concept, category, amount_cents, vat_bps,
            vat_amount_cents, supplier_id, payment_method, cash_movement_id, notes, user_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            input.expense_date,
            input.concept.trim(),
            input.category,
            input.amount_cents,
            input.vat_bps,
            vat_amount,
            input.supplier_id,
            input.payment_method,
            cash_movement_id,
            input.notes.as_deref().map(str::trim),
            session.user_id,
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    db::audit(
        conn,
        Some(session),
        "EXPENSE_CREATED",
        Some("expense"),
        Some(&id.to_string()),
        Some(&format!(
            "{} · {}",
            input.concept.trim(),
            money::format_cents(input.amount_cents)
        )),
    )?;
    Ok(id)
}

pub fn delete(conn: &Connection, session: &Session, id: i64) -> AppResult<()> {
    let cash_movement: Option<Option<i64>> = conn
        .query_row(
            "SELECT cash_movement_id FROM expenses WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(cash_movement) = cash_movement else {
        return Err(AppError::NotFound);
    };
    if cash_movement.is_some() {
        return Err(AppError::Message(
            "No se puede eliminar un gasto pagado desde caja porque su movimiento de caja es inmutable."
                .into(),
        ));
    }
    conn.execute("DELETE FROM expenses WHERE id = ?1", [id])?;
    db::audit(
        conn,
        Some(session),
        "EXPENSE_DELETED",
        Some("expense"),
        Some(&id.to_string()),
        None,
    )?;
    Ok(())
}
