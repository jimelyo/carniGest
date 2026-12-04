//! Punto de venta, documentos (ticket/factura/abono), FEFO y cobros.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{
    DocumentChainCheck, ParkedSale, PaymentInput, PreviewLine, PreviewResult, Sale, SaleInput,
    SaleLineInput, SaleLineLot, SaleLineView, SalePaymentView, SaleResult, SaleTax, Session,
};
use crate::services::{cash, documents, money, validation};

#[derive(Debug, Clone)]
struct CalcLine {
    product_id: i64,
    product_name: String,
    sale_mode: String,
    qty: i64,
    unit_price: i64,
    discount_bps: i64,
    vat_bps: i64,
    gross: i64,
    discount: i64,
    net: i64,
    base: i64,
    vat: i64,
    stock_qty: i64,
    track_lots: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditNoteInput {
    pub sale_id: i64,
    pub lines: Vec<CreditNoteLine>,
    pub method: String,
    pub reason: Option<String>,
    /// PIN de un encargado o administrador cuando el abono lo emite un cajero.
    #[serde(default)]
    pub supervisor_pin: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditNoteLine {
    pub sale_line_id: i64,
    pub qty: i64,
}

struct ProductData {
    name: String,
    sale_mode: String,
    price: i64,
    vat: i64,
    stock: i64,
    track_lots: bool,
    active: bool,
}

fn load_product(conn: &Connection, id: i64) -> AppResult<ProductData> {
    conn.query_row(
        "SELECT name, sale_mode, price_cents, vat_bps, stock_qty, track_lots, active FROM products WHERE id = ?1",
        [id],
        |r| {
            Ok(ProductData {
                name: r.get(0)?,
                sale_mode: r.get(1)?,
                price: r.get(2)?,
                vat: r.get(3)?,
                stock: r.get(4)?,
                track_lots: r.get::<_, i64>(5)? == 1,
                active: r.get::<_, i64>(6)? == 1,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::validation("El producto no existe."))
}

fn discount_limit_bps(conn: &Connection, session: &Session) -> i64 {
    if session.role == crate::models::Role::Cajero {
        db::get_i64_setting(conn, "cashier_discount_limit_bps", 1000)
    } else {
        10_000
    }
}

fn compute_lines(
    conn: &Connection,
    session: &Session,
    inputs: &[SaleLineInput],
) -> AppResult<Vec<CalcLine>> {
    if inputs.is_empty() {
        return Err(AppError::validation("La venta no tiene líneas."));
    }
    let limit = discount_limit_bps(conn, session);
    let mut out = Vec::new();
    for input in inputs {
        if input.qty <= 0 {
            return Err(AppError::validation("Las cantidades deben ser mayores que cero."));
        }
        if input.discount_bps < 0 || input.discount_bps > 10_000 {
            return Err(AppError::validation("El descuento no es válido."));
        }
        if input.discount_bps > limit {
            return Err(AppError::Message(format!(
                "El descuento máximo que puedes aplicar es del {} %.",
                limit as f64 / 100.0
            )));
        }
        let product = load_product(conn, input.product_id)?;
        if !product.active {
            return Err(AppError::Message(format!(
                "El producto «{}» está desactivado y no se puede vender.",
                product.name
            )));
        }
        if product.sale_mode == "WEIGHT" && input.qty > 1_000_000 {
            return Err(AppError::validation("El peso introducido es demasiado alto."));
        }
        if product.sale_mode == "UNIT" && input.qty > 100_000 {
            return Err(AppError::validation("La cantidad introducida es demasiado alta."));
        }
        let price = match input.unit_price_cents {
            Some(price) => {
                if session.role == crate::models::Role::Cajero {
                    return Err(AppError::Forbidden);
                }
                price
            }
            None => product.price,
        };
        if price < 0 {
            return Err(AppError::validation("El precio no puede ser negativo."));
        }
        let gross = if product.sale_mode == "WEIGHT" {
            money::line_total_weight(price, input.qty)
        } else {
            money::line_total_unit(price, input.qty)
        };
        let discount = money::discount_amount(gross, input.discount_bps);
        let net = gross - discount;
        out.push(CalcLine {
            product_id: input.product_id,
            product_name: product.name,
            sale_mode: product.sale_mode,
            qty: input.qty,
            unit_price: price,
            discount_bps: input.discount_bps,
            vat_bps: product.vat,
            gross,
            discount,
            net,
            base: 0,
            vat: 0,
            stock_qty: product.stock,
            track_lots: product.track_lots,
        });
    }
    Ok(out)
}

/// Agrupa por tipo de IVA (RN-05) y reparte base/cuota por línea.
fn assign_vat(lines: &mut [CalcLine]) -> Vec<SaleTax> {
    let mut groups: BTreeMap<i64, i64> = BTreeMap::new();
    for line in lines.iter() {
        *groups.entry(line.vat_bps).or_insert(0) += line.net;
    }
    let mut taxes = Vec::new();
    for (bps, group_total) in groups.iter() {
        let (base_total, vat_total) = money::vat_split(*group_total, *bps);
        taxes.push(SaleTax {
            vat_bps: *bps,
            base_cents: base_total,
            vat_cents: vat_total,
        });
        let indices: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.vat_bps == *bps)
            .map(|(i, _)| i)
            .collect();
        let mut assigned_base = 0i64;
        let mut assigned_vat = 0i64;
        for (position, idx) in indices.iter().enumerate() {
            let line = &mut lines[*idx];
            if position + 1 == indices.len() || *group_total == 0 {
                line.base = base_total - assigned_base;
                line.vat = vat_total - assigned_vat;
            } else {
                line.base = money::round_half_up_div(
                    base_total as i128 * line.net as i128,
                    *group_total as i128,
                ) as i64;
                line.vat = money::round_half_up_div(
                    vat_total as i128 * line.net as i128,
                    *group_total as i128,
                ) as i64;
            }
            assigned_base += line.base;
            assigned_vat += line.vat;
        }
    }
    taxes
}

fn expired_qty(conn: &Connection, product_id: i64) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(qty_remaining), 0) FROM lots
         WHERE product_id = ?1 AND qty_remaining > 0 AND expiry_date IS NOT NULL AND expiry_date < date('now','localtime')",
        [product_id],
        |r| r.get(0),
    )?)
}

fn has_expired_lot(conn: &Connection, product_id: i64) -> AppResult<bool> {
    Ok(expired_qty(conn, product_id)? > 0)
}

fn stock_aggregate(lines: &[CalcLine]) -> HashMap<i64, i64> {
    let mut map = HashMap::new();
    for line in lines {
        *map.entry(line.product_id).or_insert(0) += line.qty;
    }
    map
}

/// Cálculo previo de totales sin escribir nada (RF-TPV-05).
pub fn preview(conn: &Connection, session: &Session, input: &SaleInput) -> AppResult<PreviewResult> {
    let mut lines = compute_lines(conn, session, &input.lines)?;
    let taxes = assign_vat(&mut lines);
    let total: i64 = lines.iter().map(|l| l.net).sum();
    let base_total: i64 = lines.iter().map(|l| l.base).sum();
    let vat_total: i64 = lines.iter().map(|l| l.vat).sum();
    let block = db::get_setting_or(conn, "allow_negative_stock", "warn") == "block";
    let mut warnings = Vec::new();

    let mut aggregates = stock_aggregate(&lines);
    let mut preview_lines = Vec::new();
    for line in &lines {
        let stock_after = line.stock_qty - aggregates.remove(&line.product_id).unwrap_or(line.qty);
        let insufficient = stock_after < 0;
        let expired = has_expired_lot(conn, line.product_id)?;
        if insufficient {
            if block && !input.allow_negative {
                return Err(AppError::Message(format!(
                    "Stock insuficiente de «{}». Quedan {} y se intentan vender {}.",
                    line.product_name,
                    if line.sale_mode == "WEIGHT" {
                        money::format_weight(line.stock_qty)
                    } else {
                        format!("{} ud.", line.stock_qty)
                    },
                    if line.sale_mode == "WEIGHT" {
                        money::format_weight(line.qty)
                    } else {
                        format!("{} ud.", line.qty)
                    }
                )));
            }
            warnings.push(format!("Stock insuficiente de «{}»", line.product_name));
        }
        if expired {
            warnings.push(format!("«{}» tiene lotes caducados", line.product_name));
        }
        preview_lines.push(PreviewLine {
            product_id: line.product_id,
            product_name: line.product_name.clone(),
            sale_mode: line.sale_mode.clone(),
            qty: line.qty,
            unit_price_cents: line.unit_price,
            discount_bps: line.discount_bps,
            discount_cents: line.discount,
            vat_bps: line.vat_bps,
            line_total_cents: line.net,
            vat_base_cents: line.base,
            vat_amount_cents: line.vat,
            stock_qty: line.stock_qty,
            stock_after,
            insufficient_stock: insufficient,
            has_expired_lot: expired,
        });
    }
    let total_units = lines
        .iter()
        .filter(|l| l.sale_mode == "UNIT")
        .map(|l| l.qty)
        .sum();

    // Resumen orientativo del cobro (el importe definitivo lo calcula create_sale).
    let mut non_cash_cents = 0i64;
    let mut cash_tendered = 0i64;
    for payment in &input.payments {
        if payment.method == "CASH" {
            cash_tendered += payment.amount_cents.max(0);
        } else {
            non_cash_cents += payment.amount_cents.max(0);
        }
    }
    let cash_due_cents = (total - non_cash_cents).max(0);
    let change_cents = (cash_tendered - cash_due_cents).max(0);

    Ok(PreviewResult {
        lines: preview_lines,
        taxes,
        base_total_cents: base_total,
        vat_total_cents: vat_total,
        total_cents: total,
        total_units,
        discount_limit_bps: discount_limit_bps(conn, session),
        warnings,
        change_cents,
        cash_due_cents,
        non_cash_cents,
    })
}

fn normalize_payments(total: i64, payments: &[PaymentInput]) -> AppResult<(Vec<(String, i64)>, i64)> {
    let mut non_cash = 0i64;
    let mut cash_tendered: Option<i64> = None;
    for payment in payments {
        if payment.amount_cents < 0 {
            return Err(AppError::validation("Los importes de pago no pueden ser negativos."));
        }
        if payment.method == "CASH" {
            cash_tendered = Some(payment.amount_cents);
        } else if payment.amount_cents > 0 {
            non_cash += payment.amount_cents;
        }
    }
    if non_cash > total {
        return Err(AppError::Message(
            "La suma de los pagos que no son en efectivo supera el total de la venta.".into(),
        ));
    }
    let cash_due = total - non_cash;
    let mut result = Vec::new();
    for payment in payments {
        if payment.method != "CASH" && payment.amount_cents > 0 {
            result.push((payment.method.clone(), payment.amount_cents));
        }
    }
    let mut change = 0i64;
    if cash_due > 0 {
        let tendered = cash_tendered.unwrap_or(cash_due);
        if tendered < cash_due {
            return Err(AppError::Message(format!(
                "El efectivo entregado ({}) no cubre la parte en efectivo ({}).",
                money::format_cents(tendered),
                money::format_cents(cash_due)
            )));
        }
        change = tendered - cash_due;
        result.push(("CASH".to_string(), cash_due));
    }
    if result.is_empty() {
        result.push(("CASH".to_string(), 0));
    }
    Ok((result, change))
}

struct CustomerSnapshot {
    id: Option<i64>,
    name: Option<String>,
    nif: Option<String>,
    address: Option<String>,
    city: Option<String>,
    postal: Option<String>,
    province: Option<String>,
    balance: i64,
    limit: i64,
}

fn load_customer(conn: &Connection, id: Option<i64>) -> AppResult<CustomerSnapshot> {
    let Some(id) = id else {
        return Ok(CustomerSnapshot {
            id: None,
            name: None,
            nif: None,
            address: None,
            city: None,
            postal: None,
            province: None,
            balance: 0,
            limit: 0,
        });
    };
    conn.query_row(
        "SELECT id, name, nif, address, city, postal_code, province, balance_cents, credit_limit_cents
         FROM customers WHERE id = ?1",
        [id],
        |r| {
            Ok(CustomerSnapshot {
                id: Some(r.get(0)?),
                name: r.get(1)?,
                nif: r.get(2)?,
                address: r.get(3)?,
                city: r.get(4)?,
                postal: r.get(5)?,
                province: r.get(6)?,
                balance: r.get(7)?,
                limit: r.get(8)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::validation("El cliente seleccionado no existe."))
}

/// Documento de venta completo con líneas, pagos e IVA.
pub fn get(conn: &Connection, sale_id: i64) -> AppResult<Sale> {
    let sale = conn
        .query_row(
            "SELECT s.id, s.doc_type, s.series, s.number, s.full_number, s.customer_id,
                    s.customer_name, s.customer_nif, s.customer_address, s.customer_city,
                    s.customer_postal, s.customer_province, u.username, s.cash_session_id,
                    s.original_sale_id, o.full_number, s.base_total_cents, s.vat_total_cents,
                    s.total_cents, s.notes, s.hash, s.prev_hash, s.created_at
             FROM sales s
             JOIN users u ON u.id = s.user_id
             LEFT JOIN sales o ON o.id = s.original_sale_id
             WHERE s.id = ?1",
            [sale_id],
            |r| {
                Ok(Sale {
                    id: r.get(0)?,
                    doc_type: r.get(1)?,
                    series: r.get(2)?,
                    number: r.get(3)?,
                    full_number: r.get(4)?,
                    customer_id: r.get(5)?,
                    customer_name: r.get(6)?,
                    customer_nif: r.get(7)?,
                    customer_address: r.get(8)?,
                    customer_city: r.get(9)?,
                    customer_postal_code: r.get(10)?,
                    customer_province: r.get(11)?,
                    user_name: r.get(12)?,
                    cash_session_id: r.get(13)?,
                    original_sale_id: r.get(14)?,
                    original_full_number: r.get(15)?,
                    base_total_cents: r.get(16)?,
                    vat_total_cents: r.get(17)?,
                    total_cents: r.get(18)?,
                    notes: r.get(19)?,
                    hash: r.get(20)?,
                    prev_hash: r.get(21)?,
                    created_at: r.get(22)?,
                    lines: Vec::new(),
                    payments: Vec::new(),
                    taxes: Vec::new(),
                    change_cents: 0,
                })
            },
        )
        .optional()?
        .ok_or(AppError::NotFound)?;
    Ok(hydrate(conn, sale)?)
}

fn hydrate(conn: &Connection, mut sale: Sale) -> AppResult<Sale> {
    sale.lines = lines_for_sale(conn, sale.id)?;
    sale.payments = payments_for_sale(conn, sale.id)?;
    let mut groups: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for line in &sale.lines {
        let entry = groups.entry(line.vat_bps).or_insert((0, 0));
        entry.0 += line.vat_base_cents;
        entry.1 += line.vat_amount_cents;
    }
    sale.taxes = groups
        .into_iter()
        .map(|(vat_bps, (base, vat))| SaleTax {
            vat_bps,
            base_cents: base,
            vat_cents: vat,
        })
        .collect();
    Ok(sale)
}

fn lines_for_sale(conn: &Connection, sale_id: i64) -> AppResult<Vec<SaleLineView>> {
    let mut stmt = conn.prepare(
        "SELECT id, product_id, product_name, sale_mode, qty, unit_price_cents, discount_bps,
                vat_bps, line_total_cents, vat_base_cents, vat_amount_cents
         FROM sale_lines WHERE sale_id = ?1 ORDER BY id",
    )?;
    let mut lines = stmt
        .query_map([sale_id], |r| {
            Ok(SaleLineView {
                id: r.get(0)?,
                product_id: r.get(1)?,
                product_name: r.get(2)?,
                sale_mode: r.get(3)?,
                qty: r.get(4)?,
                unit_price_cents: r.get(5)?,
                discount_bps: r.get(6)?,
                vat_bps: r.get(7)?,
                line_total_cents: r.get(8)?,
                vat_base_cents: r.get(9)?,
                vat_amount_cents: r.get(10)?,
                lots: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    for line in lines.iter_mut() {
        let mut lot_stmt = conn.prepare(
            "SELECT lot_id, lot_code, qty FROM sale_line_lots WHERE sale_line_id = ?1 ORDER BY id",
        )?;
        line.lots = lot_stmt
            .query_map([line.id], |r| {
                Ok(SaleLineLot {
                    lot_id: r.get(0)?,
                    lot_code: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    qty: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }
    Ok(lines)
}

fn payments_for_sale(conn: &Connection, sale_id: i64) -> AppResult<Vec<SalePaymentView>> {
    let mut stmt =
        conn.prepare("SELECT method, amount_cents FROM sale_payments WHERE sale_id = ?1 ORDER BY id")?;
    let rows = stmt.query_map([sale_id], |r| {
        Ok(SalePaymentView {
            method: r.get(0)?,
            amount_cents: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn allocate_lots(
    conn: &Connection,
    product_id: i64,
    qty: i64,
    allow_expired: bool,
) -> AppResult<Vec<(Option<i64>, String, i64)>> {
    let mut sql = String::from(
        "SELECT id, code, qty_remaining FROM lots
         WHERE product_id = ?1 AND qty_remaining > 0",
    );
    if !allow_expired {
        sql.push_str(" AND (expiry_date IS NULL OR expiry_date >= date('now','localtime'))");
    }
    sql.push_str(" ORDER BY (expiry_date IS NULL), expiry_date, received_at, id");
    let mut stmt = conn.prepare(&sql)?;
    let candidates: Vec<(i64, String, i64)> = stmt
        .query_map([product_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let mut remaining = qty;
    let mut allocations = Vec::new();
    for (lot_id, code, available) in candidates {
        if remaining <= 0 {
            break;
        }
        let take = available.min(remaining);
        conn.execute(
            "UPDATE lots SET qty_remaining = qty_remaining - ?1 WHERE id = ?2",
            params![take, lot_id],
        )?;
        allocations.push((Some(lot_id), code, take));
        remaining -= take;
    }
    if remaining > 0 {
        allocations.push((None, String::new(), remaining));
    }
    Ok(allocations)
}

/// Crea la venta dentro de una transacción IMMEDIATE ya abierta.
/// Clave de contador según el tipo de numeración de factura.
/// `SEQUENTIAL` mantiene la serie F global; el resto reinicia por periodo.
pub fn invoice_counter_key(mode: &str, date: &str) -> String {
    let year = date.get(0..4).unwrap_or("0000");
    let month = date.get(5..7).unwrap_or("00");
    let day = date.get(8..10).unwrap_or("00");
    match mode {
        "YEAR" => format!("F:{year}"),
        "MONTH" => format!("F:{year}-{month}"),
        "DATE" => format!("F:{year}-{month}-{day}"),
        _ => "F".to_string(),
    }
}

/// Número visible de la factura según el tipo de numeración configurado.
pub fn invoice_full_number(mode: &str, date: &str, number: i64) -> String {
    let year = date.get(0..4).unwrap_or("0000");
    let month = date.get(5..7).unwrap_or("00");
    let day = date.get(8..10).unwrap_or("00");
    match mode {
        "YEAR" => format!("F-{year}-{number:06}"),
        "MONTH" => format!("F-{year}-{month}-{number:06}"),
        "DATE" => format!("F-{year}{month}{day}-{number:06}"),
        _ => db::format_number("F", number),
    }
}

pub fn create(conn: &Connection, session: &Session, input: &SaleInput) -> AppResult<SaleResult> {
    let cash_session = cash::current(conn)?.ok_or_else(|| {
        AppError::Message("Para vender tienes que abrir la caja.".into())
    })?;
    let mut warnings = Vec::new();
    let mut lines = compute_lines(conn, session, &input.lines)?;
    let taxes = assign_vat(&mut lines);
    let total: i64 = lines.iter().map(|l| l.net).sum();

    let customer = load_customer(conn, input.customer_id)?;
    let requested_invoice =
        input.invoice_requested || input.doc_type.as_deref() == Some("INVOICE");
    let doc_type = if requested_invoice { "INVOICE" } else { "TICKET" };
    if doc_type == "INVOICE" {
        let ok = customer
            .nif
            .as_deref()
            .map(|n| !n.trim().is_empty())
            .unwrap_or(false)
            && customer.address.as_deref().map(|a| !a.trim().is_empty()).unwrap_or(false)
            && customer.city.as_deref().map(|a| !a.trim().is_empty()).unwrap_or(false)
            && customer.postal.as_deref().map(|a| !a.trim().is_empty()).unwrap_or(false);
        if !ok {
            return Err(AppError::Message(
                "Para emitir una factura completa el cliente necesita NIF, dirección, municipio y código postal."
                    .into(),
            ));
        }
    }

    // Comprobación de stock (RN-16).
    let block = db::get_setting_or(conn, "allow_negative_stock", "warn") == "block";
    for (product_id, qty) in stock_aggregate(&lines) {
        let product = load_product(conn, product_id)?;
        if product.stock < qty {
            if block && !input.allow_negative {
                return Err(AppError::Message(format!(
                    "Stock insuficiente de «{}». No se puede vender en modo bloqueo.",
                    product.name
                )));
            }
            warnings.push(format!("Stock insuficiente de «{}»", product.name));
        }
        let expired = expired_qty(conn, product_id)?;
        if expired > 0 {
            if !input.allow_expired && expired >= product.stock && product.stock > 0 {
                return Err(AppError::Message(format!(
                    "«{}» solo tiene lotes caducados. Confirma la venta para continuar.",
                    product.name
                )));
            }
            warnings.push(format!("«{}» tiene lotes caducados", product.name));
        }
    }

    let (payments, change) = normalize_payments(total, &input.payments)?;
    let credit: i64 = payments
        .iter()
        .filter(|(method, _)| method == "CUSTOMER_ACCOUNT")
        .map(|(_, amount)| *amount)
        .sum();
    if credit > 0 {
        if customer.id.is_none() {
            return Err(AppError::validation(
                "Para vender a cuenta del cliente hay que seleccionar un cliente.",
            ));
        }
        if customer.balance + credit > customer.limit {
            return Err(AppError::Message(format!(
                "El cliente supera su límite de crédito. Saldo actual: {} · límite: {}.",
                money::format_cents(customer.balance),
                money::format_cents(customer.limit)
            )));
        }
    }

    let created_at = db::now_iso();
    let (series, number, full_number) = if doc_type == "INVOICE" {
        let mode = db::get_setting_or(conn, "invoice_numbering", "SEQUENTIAL");
        let key = invoice_counter_key(&mode, &created_at);
        let number = db::take_number(conn, &key)?;
        (
            key,
            number,
            invoice_full_number(&mode, &created_at, number),
        )
    } else {
        let number = db::take_number(conn, "T")?;
        ("T".to_string(), number, db::format_number("T", number))
    };
    let prev_hash = documents::last_hash(conn)?;
    let hash = documents::compute_hash(&prev_hash, &full_number, doc_type, total, &created_at);
    let base_total: i64 = lines.iter().map(|l| l.base).sum();
    let vat_total: i64 = lines.iter().map(|l| l.vat).sum();

    conn.execute(
        "INSERT INTO sales (doc_type, series, number, full_number, customer_id, customer_name,
            customer_nif, customer_address, customer_city, customer_postal, customer_province,
            user_id, cash_session_id, original_sale_id, base_total_cents, vat_total_cents,
            total_cents, notes, hash, prev_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, NULL, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        params![
            doc_type,
            series,
            number,
            full_number,
            customer.id,
            customer.name,
            customer.nif,
            customer.address,
            customer.city,
            customer.postal,
            customer.province,
            session.user_id,
            cash_session.id,
            base_total,
            vat_total,
            total,
            input.notes.as_deref().map(str::trim),
            hash,
            prev_hash,
            created_at
        ],
    )?;
    let sale_id = conn.last_insert_rowid();

    for line in &lines {
        conn.execute(
            "INSERT INTO sale_lines (sale_id, product_id, product_name, sale_mode, qty,
                unit_price_cents, discount_bps, vat_bps, line_total_cents, vat_base_cents,
                vat_amount_cents)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                sale_id,
                line.product_id,
                line.product_name,
                line.sale_mode,
                line.qty,
                line.unit_price,
                line.discount_bps,
                line.vat_bps,
                line.net,
                line.base,
                line.vat
            ],
        )?;
        let sale_line_id = conn.last_insert_rowid();

        let allocations = if line.track_lots {
            allocate_lots(conn, line.product_id, line.qty, input.allow_expired)?
        } else {
            vec![(None, String::new(), line.qty)]
        };
        for (lot_id, lot_code, qty) in allocations {
            conn.execute(
                "INSERT INTO sale_line_lots (sale_line_id, lot_id, lot_code, qty) VALUES (?1, ?2, ?3, ?4)",
                params![sale_line_id, lot_id, lot_code, qty],
            )?;
            conn.execute(
                "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, ref_id, created_at)
                 VALUES (?1, ?2, ?3, 'SALE', ?4, 'Venta', 'SALE', ?5, ?6)",
                params![line.product_id, lot_id, session.user_id, -qty, sale_id, created_at],
            )?;
        }
        conn.execute(
            "UPDATE products SET stock_qty = stock_qty - ?1, updated_at = ?2 WHERE id = ?3",
            params![line.qty, created_at, line.product_id],
        )?;
    }

    for (method, amount) in &payments {
        if *amount == 0 && *method == "CASH" {
            continue;
        }
        conn.execute(
            "INSERT INTO sale_payments (sale_id, method, amount_cents, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![sale_id, method, amount, created_at],
        )?;
    }

    if credit > 0 {
        let customer_id = customer.id.unwrap_or_default();
        conn.execute(
            "INSERT INTO customer_ledger (customer_id, kind, amount_cents, sale_id, method, user_id, created_at)
             VALUES (?1, 'SALE', ?2, ?3, 'CUSTOMER_ACCOUNT', ?4, ?5)",
            params![customer_id, credit, sale_id, session.user_id, created_at],
        )?;
        conn.execute(
            "UPDATE customers SET balance_cents = balance_cents + ?1 WHERE id = ?2",
            params![credit, customer_id],
        )?;
    }

    let _ = taxes;
    db::audit(
        conn,
        Some(session),
        "SALE_CREATED",
        Some("sale"),
        Some(&sale_id.to_string()),
        Some(&format!("{full_number} · {}", money::format_cents(total))),
    )?;

    let sale = get(conn, sale_id)?;
    // Registro fiscal VERI*FACTU encadenado (misma transacción que la venta).
    crate::services::verifactu::register_sale(conn, &sale)?;
    Ok(SaleResult {
        sale,
        change_cents: change,
        warnings,
    })
}

/// Abono total o parcial (RF-FAC-05, RN-13).
pub fn credit_note(conn: &Connection, session: &Session, input: &CreditNoteInput) -> AppResult<SaleResult> {
    // Un CAJERO necesita la autorización de un encargado o administrador (sección 3).
    let mut supervisor: Option<String> = None;
    if session.role == crate::models::Role::Cajero {
        let pin = input.supervisor_pin.as_deref().unwrap_or("").trim();
        if pin.is_empty() {
            return Err(AppError::Message(
                "Para emitir un abono necesitas el PIN de un encargado o administrador.".into(),
            ));
        }
        let mut stmt = conn.prepare(
            "SELECT username, secret_hash FROM users
             WHERE active = 1 AND role IN ('ADMIN','ENCARGADO')",
        )?;
        let candidates: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        supervisor = candidates
            .iter()
            .find(|(_, hash)| crate::services::auth::verify_secret(hash, pin))
            .map(|(username, _)| username.clone());
        if supervisor.is_none() {
            return Err(AppError::Message(
                "PIN de encargado no válido. El abono no se ha registrado.".into(),
            ));
        }
    }
    let cash_session = cash::current(conn)?.ok_or_else(|| {
        AppError::Message("Para registrar un abono tienes que abrir la caja.".into())
    })?;
    let original = get(conn, input.sale_id)?;
    if original.doc_type == "CREDIT_NOTE" {
        return Err(AppError::Message(
            "No se puede abonar un abono.".into(),
        ));
    }
    if input.lines.is_empty() {
        return Err(AppError::validation("Selecciona al menos una línea para devolver."));
    }
    if !matches!(input.method.as_str(), "CASH" | "CARD" | "BIZUM" | "TRANSFER" | "CUSTOMER_ACCOUNT") {
        return Err(AppError::validation("Forma de devolución no válida."));
    }

    // Cantidades ya devueltas por abonos anteriores.
    let mut returned: HashMap<i64, i64> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT sl.original_line_id, COALESCE(SUM(-sl.qty), 0)
         FROM sale_lines sl JOIN sales s ON s.id = sl.sale_id
         WHERE s.doc_type = 'CREDIT_NOTE' AND s.original_sale_id = ?1 AND sl.original_line_id IS NOT NULL
         GROUP BY sl.original_line_id",
    )?;
    for row in stmt.query_map([input.sale_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (line_id, qty) = row?;
        returned.insert(line_id, qty);
    }
    drop(stmt);

    struct RefundLine {
        original_line_id: i64,
        product_id: i64,
        product_name: String,
        sale_mode: String,
        qty: i64,
        unit_price: i64,
        discount_bps: i64,
        vat_bps: i64,
        net: i64,
        base: i64,
        vat: i64,
    }

    let mut refunds: Vec<RefundLine> = Vec::new();
    for requested in &input.lines {
        let line = original
            .lines
            .iter()
            .find(|l| l.id == requested.sale_line_id)
            .ok_or_else(|| AppError::validation("La línea no pertenece al documento original."))?;
        if requested.qty <= 0 {
            return Err(AppError::validation("Las cantidades a devolver deben ser mayores que cero."));
        }
        let already = returned.get(&line.id).copied().unwrap_or(0);
        let available = line.qty - already;
        if requested.qty > available {
            return Err(AppError::Message(format!(
                "No puedes devolver más cantidad de la vendida en «{}».",
                line.product_name
            )));
        }
        let gross = if line.sale_mode == "WEIGHT" {
            money::line_total_weight(line.unit_price_cents, requested.qty)
        } else {
            money::line_total_unit(line.unit_price_cents, requested.qty)
        };
        let discount = money::discount_amount(gross, line.discount_bps);
        let net = gross - discount;
        let (base, vat) = money::vat_split(net, line.vat_bps);
        refunds.push(RefundLine {
            original_line_id: line.id,
            product_id: line.product_id,
            product_name: line.product_name.clone(),
            sale_mode: line.sale_mode.clone(),
            qty: requested.qty,
            unit_price: line.unit_price_cents,
            discount_bps: line.discount_bps,
            vat_bps: line.vat_bps,
            net,
            base,
            vat,
        });
    }

    let total_refund: i64 = refunds.iter().map(|l| l.net).sum();
    let base_total: i64 = refunds.iter().map(|l| l.base).sum();
    let vat_total: i64 = refunds.iter().map(|l| l.vat).sum();
    let negative_total = -total_refund;

    let number = db::take_number(conn, "R")?;
    let full_number = db::format_number("R", number);
    let created_at = db::now_iso();
    let prev_hash = documents::last_hash(conn)?;
    let hash = documents::compute_hash(&prev_hash, &full_number, "CREDIT_NOTE", negative_total, &created_at);

    conn.execute(
        "INSERT INTO sales (doc_type, series, number, full_number, customer_id, customer_name,
            customer_nif, customer_address, customer_city, customer_postal, customer_province,
            user_id, cash_session_id, original_sale_id, base_total_cents, vat_total_cents,
            total_cents, notes, hash, prev_hash, created_at)
         VALUES ('CREDIT_NOTE', 'R', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        params![
            number,
            full_number,
            original.customer_id,
            original.customer_name,
            original.customer_nif,
            original.customer_address,
            original.customer_city,
            original.customer_postal_code,
            original.customer_province,
            session.user_id,
            cash_session.id,
            original.id,
            -base_total,
            -vat_total,
            negative_total,
            input.reason.as_deref().map(str::trim),
            hash,
            prev_hash,
            created_at
        ],
    )?;
    let credit_id = conn.last_insert_rowid();

    for refund in &refunds {
        conn.execute(
            "INSERT INTO sale_lines (sale_id, product_id, product_name, sale_mode, qty,
                unit_price_cents, discount_bps, vat_bps, line_total_cents, vat_base_cents,
                vat_amount_cents, original_line_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                credit_id,
                refund.product_id,
                refund.product_name,
                refund.sale_mode,
                -refund.qty,
                refund.unit_price,
                refund.discount_bps,
                refund.vat_bps,
                -refund.net,
                -refund.base,
                -refund.vat,
                refund.original_line_id
            ],
        )?;
        let credit_line_id = conn.last_insert_rowid();

        // Restitución de stock y de lotes concretos.
        conn.execute(
            "UPDATE products SET stock_qty = stock_qty + ?1, updated_at = ?2 WHERE id = ?3",
            params![refund.qty, created_at, refund.product_id],
        )?;
        let mut lot_stmt = conn.prepare(
            "SELECT lot_id, lot_code, qty FROM sale_line_lots WHERE sale_line_id = ?1 ORDER BY id DESC",
        )?;
        let original_lots: Vec<(Option<i64>, Option<String>, i64)> = lot_stmt
            .query_map([refund.original_line_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(lot_stmt);

        let mut pending = refund.qty;
        for (lot_id, lot_code, qty) in original_lots {
            if pending <= 0 {
                break;
            }
            let take = qty.min(pending);
            if let Some(lot_id) = lot_id {
                conn.execute(
                    "UPDATE lots SET qty_remaining = MIN(qty_initial, qty_remaining + ?1) WHERE id = ?2",
                    params![take, lot_id],
                )?;
            }
            conn.execute(
                "INSERT INTO sale_line_lots (sale_line_id, lot_id, lot_code, qty) VALUES (?1, ?2, ?3, ?4)",
                params![credit_line_id, lot_id, lot_code, -take],
            )?;
            conn.execute(
                "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, ref_id, created_at)
                 VALUES (?1, ?2, ?3, 'RETURN', ?4, 'Devolución', 'CREDIT_NOTE', ?5, ?6)",
                params![refund.product_id, lot_id, session.user_id, take, credit_id, created_at],
            )?;
            pending -= take;
        }
        if pending > 0 {
            conn.execute(
                "INSERT INTO sale_line_lots (sale_line_id, lot_id, lot_code, qty) VALUES (?1, NULL, '', ?2)",
                params![credit_line_id, -pending],
            )?;
            conn.execute(
                "INSERT INTO stock_movements (product_id, lot_id, user_id, kind, qty_delta, reason, ref_type, ref_id, created_at)
                 VALUES (?1, NULL, ?2, 'RETURN', ?3, 'Devolución', 'CREDIT_NOTE', ?4, ?5)",
                params![refund.product_id, session.user_id, pending, credit_id, created_at],
            )?;
        }
    }

    conn.execute(
        "INSERT INTO sale_payments (sale_id, method, amount_cents, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![credit_id, input.method, -total_refund, created_at],
    )?;

    // Si la venta original fue a crédito, el abono reduce la deuda del cliente.
    if let Some(customer_id) = original.customer_id {
        let credit_paid: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_cents), 0) FROM sale_payments WHERE sale_id = ?1 AND method = 'CUSTOMER_ACCOUNT'",
            [original.id],
            |r| r.get(0),
        )?;
        if credit_paid > 0 && original.total_cents > 0 {
            let share = (credit_paid as i128 * total_refund as i128 / original.total_cents as i128) as i64;
            if share > 0 {
                conn.execute(
                    "INSERT INTO customer_ledger (customer_id, kind, amount_cents, sale_id, method, user_id, created_at)
                     VALUES (?1, 'REFUND', ?2, ?3, 'CUSTOMER_ACCOUNT', ?4, ?5)",
                    params![customer_id, -share, credit_id, session.user_id, created_at],
                )?;
                conn.execute(
                    "UPDATE customers SET balance_cents = balance_cents - ?1 WHERE id = ?2",
                    params![share, customer_id],
                )?;
            }
        }
    }

    db::audit(
        conn,
        Some(session),
        "CREDIT_NOTE_ISSUED",
        Some("sale"),
        Some(&credit_id.to_string()),
        Some(&format!(
            "{full_number} sobre {} · {}{}",
            original.full_number,
            money::format_cents(negative_total),
            supervisor
                .as_deref()
                .map(|name| format!(" · autorizado por {name}"))
                .unwrap_or_default()
        )),
    )?;

    let sale = get(conn, credit_id)?;
    crate::services::verifactu::register_sale(conn, &sale)?;
    Ok(SaleResult {
        sale,
        change_cents: 0,
        warnings: Vec::new(),
    })
}

/// Convierte un ticket en factura completa mediante abono implícito + factura.
pub fn convert_to_invoice(
    conn: &Connection,
    session: &Session,
    sale_id: i64,
    customer_id: i64,
) -> AppResult<SaleResult> {
    if session.role == crate::models::Role::Cajero {
        return Err(AppError::Forbidden);
    }
    let original = get(conn, sale_id)?;
    if original.doc_type != "TICKET" {
        return Err(AppError::Message(
            "Solo se pueden convertir tickets en factura.".into(),
        ));
    }
    let already = conn.query_row(
        "SELECT COUNT(*) FROM sales WHERE original_sale_id = ?1 AND doc_type = 'CREDIT_NOTE'",
        [sale_id],
        |r| r.get::<_, i64>(0),
    )?;
    if already > 0 {
        return Err(AppError::Message("Este ticket ya se ha convertido en factura.".into()));
    }
    let customer = load_customer(conn, Some(customer_id))?;
    let has_data = customer.nif.as_deref().map(|n| !n.trim().is_empty()).unwrap_or(false)
        && customer.address.as_deref().map(|a| !a.trim().is_empty()).unwrap_or(false)
        && customer.city.as_deref().map(|c| !c.trim().is_empty()).unwrap_or(false)
        && customer.postal.as_deref().map(|p| !p.trim().is_empty()).unwrap_or(false);
    if !has_data {
        return Err(AppError::Message(
            "El cliente necesita NIF, dirección, municipio y código postal para la factura.".into(),
        ));
    }

    let credit_method = original
        .payments
        .iter()
        .find(|p| p.method == "CASH")
        .map(|_| "CASH")
        .unwrap_or("CARD");

    credit_note(
        conn,
        session,
        &CreditNoteInput {
            sale_id,
            lines: original
                .lines
                .iter()
                .map(|l| CreditNoteLine {
                    sale_line_id: l.id,
                    qty: l.qty,
                })
                .collect(),
            method: credit_method.to_string(),
            reason: Some("Conversión a factura completa".into()),
            supervisor_pin: None,
        },
    )?;

    let sale_input = SaleInput {
        doc_type: Some("INVOICE".into()),
        customer_id: Some(customer_id),
        notes: Some(format!("Factura que sustituye al ticket {}", original.full_number)),
        lines: original
            .lines
            .iter()
            .map(|l| SaleLineInput {
                product_id: l.product_id,
                qty: l.qty,
                discount_bps: l.discount_bps,
                unit_price_cents: Some(l.unit_price_cents),
            })
            .collect(),
        payments: original
            .payments
            .iter()
            .map(|p| PaymentInput {
                method: p.method.clone(),
                amount_cents: p.amount_cents,
            })
            .collect(),
        allow_expired: true,
        allow_negative: true,
        invoice_requested: true,
    };
    create(conn, session, &sale_input)
}

/// Busca un documento por su número visible (p. ej. «T-000123»).
pub fn find_by_number(conn: &Connection, full_number: &str) -> AppResult<Sale> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM sales WHERE full_number = ?1 COLLATE NOCASE",
            [full_number.trim()],
            |r| r.get(0),
        )
        .optional()?;
    match id {
        Some(id) => get(conn, id),
        None => Err(AppError::Message(
            "No se ha encontrado ningún documento con ese número.".into(),
        )),
    }
}

pub fn last_sale(conn: &Connection) -> AppResult<Option<Sale>> {    let id: Option<i64> = conn
        .query_row("SELECT id FROM sales ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
        .ok();
    match id {
        Some(id) => Ok(Some(get(conn, id)?)),
        None => Ok(None),
    }
}

/// Documentos del día (RF-TPV-11).
pub fn sales_of_day(conn: &Connection, date: &str) -> AppResult<Vec<Sale>> {
    let mut stmt = conn.prepare(
        "SELECT s.id FROM sales s WHERE substr(s.created_at, 1, 10) = ?1 ORDER BY s.id DESC",
    )?;
    let ids: Vec<i64> = stmt
        .query_map([date], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    let mut out = Vec::new();
    for id in ids {
        out.push(get(conn, id)?);
    }
    Ok(out)
}

pub fn verify_chain(conn: &Connection) -> AppResult<DocumentChainCheck> {
    documents::verify_chain(conn)
}

// ---------------------------------------------------------------------------
// Ventas aparcadas
// ---------------------------------------------------------------------------

pub fn park(
    conn: &Connection,
    session: &Session,
    label: &str,
    payload: &serde_json::Value,
    total_cents: i64,
) -> AppResult<()> {
    if label.trim().is_empty() {
        return Err(AppError::validation("Pon un nombre a la venta aparcada."));
    }
    conn.execute(
        "INSERT INTO parked_sales (user_id, label, payload, total_cents, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            session.user_id,
            label.trim(),
            serde_json::to_string(payload)?,
            total_cents,
            db::now_iso()
        ],
    )?;
    db::audit(
        conn,
        Some(session),
        "SALE_PARKED",
        Some("parked_sale"),
        None,
        Some(label.trim()),
    )?;
    Ok(())
}

pub fn parked(conn: &Connection) -> AppResult<Vec<ParkedSale>> {
    let mut stmt = conn.prepare(
        "SELECT ps.id, ps.label, ps.total_cents, ps.created_at, u.username
         FROM parked_sales ps JOIN users u ON u.id = ps.user_id ORDER BY ps.id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ParkedSale {
            id: r.get(0)?,
            label: r.get(1)?,
            total_cents: r.get(2)?,
            created_at: r.get(3)?,
            user_name: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn resume_parked(conn: &Connection, id: i64) -> AppResult<serde_json::Value> {
    let payload: String = conn
        .query_row("SELECT payload FROM parked_sales WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or(AppError::NotFound)?;
    conn.execute("DELETE FROM parked_sales WHERE id = ?1", [id])?;
    Ok(serde_json::from_str(&payload)?)
}

pub fn parked_total(conn: &Connection, id: i64) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT total_cents FROM parked_sales WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?)
}

pub fn delete_parked(conn: &Connection, session: &Session, id: i64) -> AppResult<()> {
    let changed = conn.execute("DELETE FROM parked_sales WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    db::audit(
        conn,
        Some(session),
        "PARKED_SALE_DELETED",
        Some("parked_sale"),
        Some(&id.to_string()),
        None,
    )?;
    Ok(())
}

/// Valida que un NIF de cliente para factura tenga formato correcto.
pub fn validate_invoice_customer_nif(nif: &str) -> AppResult<()> {
    if !validation::validate_spanish_id(nif) {
        return Err(AppError::validation("El NIF del cliente no es válido."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeracion_de_factura_por_periodo() {
        let date = "2026-12-03T10:00:00";
        assert_eq!(invoice_counter_key("SEQUENTIAL", date), "F");
        assert_eq!(invoice_full_number("SEQUENTIAL", date, 7), "F-000007");
        assert_eq!(invoice_counter_key("YEAR", date), "F:2026");
        assert_eq!(invoice_full_number("YEAR", date, 7), "F-2026-000007");
        assert_eq!(invoice_counter_key("MONTH", date), "F:2026-12");
        assert_eq!(invoice_full_number("MONTH", date, 7), "F-2026-12-000007");
        assert_eq!(invoice_counter_key("DATE", date), "F:2026-12-03");
        assert_eq!(invoice_full_number("DATE", date, 7), "F-20261203-000007");
        // El contador secuencial no reinicia por año.
        assert_eq!(invoice_full_number("SEQUENTIAL", "2027-01-01", 8), "F-000008");
    }

    #[test]
    fn descuadre_de_pagos_no_efectivo() {
        let total = 1000;
        let (payments, change) = normalize_payments(
            total,
            &[
                PaymentInput { method: "CARD".into(), amount_cents: 500 },
                PaymentInput { method: "CASH".into(), amount_cents: 1000 },
            ],
        )
        .unwrap();
        assert_eq!(change, 500);
        assert!(payments.contains(&("CARD".to_string(), 500)));
        assert!(payments.contains(&("CASH".to_string(), 500)));
    }

    #[test]
    fn efectivo_insuficiente_es_error() {
        let result = normalize_payments(
            1000,
            &[PaymentInput { method: "CASH".into(), amount_cents: 700 }],
        );
        assert!(result.is_err());
    }

    #[test]
    fn pagos_no_efectivo_por_encima_del_total() {
        let result = normalize_payments(
            1000,
            &[PaymentInput { method: "CARD".into(), amount_cents: 1200 }],
        );
        assert!(result.is_err());
    }
}
