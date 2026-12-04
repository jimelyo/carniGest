//! Clientes, cuenta corriente (fiado) y cobros.

use rusqlite::{params, Connection, OptionalExtension};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Customer, CustomerInput, LedgerEntry, Session};
use crate::services::{money, validation};

pub fn list(conn: &Connection, search: Option<&str>, only_debt: bool) -> AppResult<Vec<Customer>> {
    let mut sql = String::from(
        "SELECT id, name, nif, phone, email, address, city, postal_code, province, notes,
                rgpd_consent, rgpd_consent_date, credit_limit_cents, balance_cents, active,
                anonymized_at, created_at
         FROM customers WHERE 1 = 1",
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(term) = search.map(str::trim).filter(|s| !s.is_empty()) {
        sql.push_str(" AND (name LIKE ? OR nif LIKE ? OR phone LIKE ?)");
        let needle = format!("%{term}%");
        args.push(Box::new(needle.clone()));
        args.push(Box::new(needle.clone()));
        args.push(Box::new(needle));
    }
    if only_debt {
        sql.push_str(" AND balance_cents > 0");
    }
    sql.push_str(" ORDER BY active DESC, name COLLATE NOCASE");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), map_customer)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn map_customer(r: &rusqlite::Row<'_>) -> rusqlite::Result<Customer> {
    Ok(Customer {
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
        rgpd_consent: r.get::<_, i64>(10)? == 1,
        rgpd_consent_date: r.get(11)?,
        credit_limit_cents: r.get(12)?,
        balance_cents: r.get(13)?,
        active: r.get::<_, i64>(14)? == 1,
        anonymized_at: r.get(15)?,
        created_at: r.get(16)?,
    })
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Customer> {
    conn.query_row(
        "SELECT id, name, nif, phone, email, address, city, postal_code, province, notes,
                rgpd_consent, rgpd_consent_date, credit_limit_cents, balance_cents, active,
                anonymized_at, created_at
         FROM customers WHERE id = ?1",
        [id],
        map_customer,
    )
    .optional()?
    .ok_or(AppError::NotFound)
}

pub fn save(conn: &Connection, session: &Session, input: &CustomerInput) -> AppResult<Customer> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::validation("El nombre del cliente es obligatorio."));
    }
    if let Some(nif) = input.nif.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        if !validation::validate_spanish_id(nif) {
            return Err(AppError::validation("El NIF del cliente no es válido."));
        }
    }
    if let Some(email) = input.email.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
        if !validation::validate_email(email) {
            return Err(AppError::validation("El correo del cliente no es válido."));
        }
    }
    if input.credit_limit_cents < 0 {
        return Err(AppError::validation("El límite de crédito no puede ser negativo."));
    }
    let now = db::now_iso();
    let today = db::today();

    let id = match input.id {
        Some(id) => {
            let (anonymized, consent): (Option<String>, i64) = conn
                .query_row(
                    "SELECT anonymized_at, rgpd_consent FROM customers WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or(AppError::NotFound)?;
            if anonymized.is_some() {
                return Err(AppError::Message(
                    "Este cliente está anonimizado y no se puede modificar.".into(),
                ));
            }
            let consent_date: Option<String> = if input.rgpd_consent {
                if consent == 0 {
                    Some(today.clone())
                } else {
                    conn.query_row(
                        "SELECT rgpd_consent_date FROM customers WHERE id = ?1",
                        [id],
                        |r| r.get(0),
                    )?
                }
            } else {
                None
            };
            conn.execute(
                "UPDATE customers SET name = ?1, nif = ?2, phone = ?3, email = ?4, address = ?5,
                    city = ?6, postal_code = ?7, province = ?8, notes = ?9, rgpd_consent = ?10,
                    rgpd_consent_date = ?11, credit_limit_cents = ?12, active = ?13 WHERE id = ?14",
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
                    input.rgpd_consent as i64,
                    consent_date,
                    input.credit_limit_cents,
                    input.active as i64,
                    id
                ],
            )?;
            db::audit(
                conn,
                Some(session),
                "CUSTOMER_UPDATED",
                Some("customer"),
                Some(&id.to_string()),
                Some(name),
            )?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO customers (name, nif, phone, email, address, city, postal_code, province,
                    notes, rgpd_consent, rgpd_consent_date, credit_limit_cents, balance_cents, active, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, ?13, ?14)",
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
                    input.rgpd_consent as i64,
                    if input.rgpd_consent { Some(today) } else { None },
                    input.credit_limit_cents,
                    input.active as i64,
                    now
                ],
            )?;
            let id = conn.last_insert_rowid();
            db::audit(
                conn,
                Some(session),
                "CUSTOMER_CREATED",
                Some("customer"),
                Some(&id.to_string()),
                Some(name),
            )?;
            id
        }
    };
    get(conn, id)
}

pub fn set_credit_limit(
    conn: &Connection,
    session: &Session,
    customer_id: i64,
    limit_cents: i64,
) -> AppResult<()> {
    if limit_cents < 0 {
        return Err(AppError::validation("El límite no puede ser negativo."));
    }
    let customer = get(conn, customer_id)?;
    if limit_cents < customer.balance_cents {
        return Err(AppError::Message(
            "El límite no puede ser inferior al saldo pendiente actual.".into(),
        ));
    }
    conn.execute(
        "UPDATE customers SET credit_limit_cents = ?1 WHERE id = ?2",
        params![limit_cents, customer_id],
    )?;
    db::audit(
        conn,
        Some(session),
        "CUSTOMER_CREDIT_LIMIT",
        Some("customer"),
        Some(&customer_id.to_string()),
        Some(&money::format_cents(limit_cents)),
    )?;
    Ok(())
}

pub fn ledger(conn: &Connection, customer_id: i64) -> AppResult<Vec<LedgerEntry>> {
    let mut stmt = conn.prepare(
        "SELECT cl.id, cl.kind, cl.amount_cents, cl.method, cl.notes, cl.sale_id, cl.created_at, u.username
         FROM customer_ledger cl LEFT JOIN users u ON u.id = cl.user_id
         WHERE cl.customer_id = ?1 ORDER BY cl.id DESC",
    )?;
    let rows = stmt.query_map([customer_id], |r| {
        Ok(LedgerEntry {
            id: r.get(0)?,
            kind: r.get(1)?,
            amount_cents: r.get(2)?,
            method: r.get(3)?,
            notes: r.get(4)?,
            sale_id: r.get(5)?,
            created_at: r.get(6)?,
            user_name: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Registra un cobro de la cuenta del cliente. En efectivo exige caja abierta
/// y anota la entrada en caja.
pub fn register_payment(
    conn: &Connection,
    session: &Session,
    customer_id: i64,
    amount_cents: i64,
    method: &str,
    notes: Option<&str>,
) -> AppResult<Customer> {
    if amount_cents <= 0 {
        return Err(AppError::validation("El importe del cobro debe ser mayor que cero."));
    }
    let customer = get(conn, customer_id)?;
    if amount_cents > customer.balance_cents {
        return Err(AppError::validation(
            "El importe supera el saldo pendiente del cliente.",
        ));
    }
    let now = db::now_iso();
    let mut cash_movement: Option<i64> = None;
    if method == "CASH" {
        let open_session: Option<i64> = conn
            .query_row(
                "SELECT id FROM cash_sessions WHERE status = 'OPEN'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let Some(session_id) = open_session else {
            return Err(AppError::Message(
                "Para cobrar en efectivo debes abrir la caja.".into(),
            ));
        };
        conn.execute(
            "INSERT INTO cash_movements (session_id, user_id, kind, amount_cents, reason, created_at)
             VALUES (?1, ?2, 'IN', ?3, ?4, ?5)",
            params![
                session_id,
                session.user_id,
                amount_cents,
                format!("Cobro de cliente: {}", customer.name),
                now
            ],
        )?;
        cash_movement = Some(conn.last_insert_rowid());
    }
    let _ = cash_movement;

    conn.execute(
        "INSERT INTO customer_ledger (customer_id, kind, amount_cents, method, notes, user_id, created_at)
         VALUES (?1, 'PAYMENT', ?2, ?3, ?4, ?5, ?6)",
        params![customer_id, -amount_cents, method, notes, session.user_id, now],
    )?;
    conn.execute(
        "UPDATE customers SET balance_cents = balance_cents - ?1 WHERE id = ?2",
        params![amount_cents, customer_id],
    )?;
    db::audit(
        conn,
        Some(session),
        "CUSTOMER_PAYMENT",
        Some("customer"),
        Some(&customer_id.to_string()),
        Some(&format!("{} · {method}", money::format_cents(amount_cents))),
    )?;
    get(conn, customer_id)
}

/// Anonimiza los datos personales conservando los documentos fiscales (RGPD).
pub fn anonymize(conn: &Connection, session: &Session, customer_id: i64) -> AppResult<()> {
    let customer = get(conn, customer_id)?;
    if customer.balance_cents != 0 {
        return Err(AppError::Message(
            "No se puede anonimizar un cliente con saldo pendiente. Cobra o ajusta la deuda primero."
                .into(),
        ));
    }
    if customer.anonymized_at.is_some() {
        return Err(AppError::Message("El cliente ya está anonimizado.".into()));
    }
    conn.execute(
        "UPDATE customers SET name = ?1, nif = NULL, phone = NULL, email = NULL, address = NULL,
            city = NULL, postal_code = NULL, province = NULL, notes = NULL, rgpd_consent = 0,
            rgpd_consent_date = NULL, anonymized_at = ?2, active = 0 WHERE id = ?3",
        params![
            format!("Cliente anonimizado #{}", customer.id),
            db::now_iso(),
            customer_id
        ],
    )?;
    db::audit(
        conn,
        Some(session),
        "CUSTOMER_ANONYMIZED",
        Some("customer"),
        Some(&customer_id.to_string()),
        None,
    )?;
    Ok(())
}

pub fn purchases(conn: &Connection, customer_id: i64) -> AppResult<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT id, full_number, doc_type, created_at, total_cents FROM sales
         WHERE customer_id = ?1 ORDER BY id DESC LIMIT 500",
    )?;
    let rows = stmt.query_map([customer_id], |r| {
        Ok(serde_json::json!({
            "id": r.get::<_, i64>(0)?,
            "fullNumber": r.get::<_, String>(1)?,
            "docType": r.get::<_, String>(2)?,
            "createdAt": r.get::<_, String>(3)?,
            "totalCents": r.get::<_, i64>(4)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Exporta todos los datos de un cliente en JSON (derecho de acceso RGPD).
pub fn export_json(conn: &Connection, customer_id: i64) -> AppResult<String> {
    let customer = get(conn, customer_id)?;
    let ledger = ledger(conn, customer_id)?;
    let purchases = purchases(conn, customer_id)?;
    let value = serde_json::json!({
        "exportedAt": db::now_iso(),
        "format": "CarniGest customer data v1",
        "customer": customer,
        "ledger": ledger,
        "purchases": purchases,
    });
    Ok(serde_json::to_string_pretty(&value)?)
}

/// Cuentas por cobrar ordenadas por saldo.
pub fn receivables(conn: &Connection) -> AppResult<Vec<Customer>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, nif, phone, email, address, city, postal_code, province, notes,
                rgpd_consent, rgpd_consent_date, credit_limit_cents, balance_cents, active,
                anonymized_at, created_at
         FROM customers WHERE balance_cents > 0 ORDER BY balance_cents DESC",
    )?;
    let rows = stmt.query_map([], map_customer)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
