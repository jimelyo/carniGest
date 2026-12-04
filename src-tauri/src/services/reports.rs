//! Informes y panel de inicio. Todos los importes se agregan desde los datos
//! almacenados en céntimos; los cálculos derivados se hacen en Rust.

use rusqlite::{params, Connection};
use serde_json::json;

use crate::db;
use crate::error::AppResult;
use crate::models::{Dashboard, DashboardDay};
use crate::services::{cash, money, stock};

const SALES_IN_RANGE: &str =
    "FROM sales s WHERE substr(s.created_at, 1, 10) BETWEEN ?1 AND ?2";

pub fn dashboard(conn: &Connection) -> AppResult<Dashboard> {
    let today = db::today();
    let (today_total, today_tickets): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(total_cents), 0),
                COALESCE(SUM(CASE WHEN doc_type = 'TICKET' THEN 1 ELSE 0 END), 0)
         FROM sales WHERE substr(created_at, 1, 10) = ?1",
        [&today],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let average = if today_tickets > 0 {
        today_total / today_tickets
    } else {
        0
    };
    let cash_state = cash::current(conn)?;
    let low_stock: i64 = conn.query_row(
        "SELECT COUNT(*) FROM products WHERE active = 1 AND stock_qty <= min_stock",
        [],
        |r| r.get(0),
    )?;
    let alert_days = db::get_i64_setting(conn, "expiry_alert_days", 3);
    let expiring: i64 = conn.query_row(
        "SELECT COUNT(*) FROM lots WHERE qty_remaining > 0 AND expiry_date IS NOT NULL
           AND expiry_date >= date('now','localtime')
           AND expiry_date <= date('now','localtime', ?1)",
        [format!("+{alert_days} days")],
        |r| r.get(0),
    )?;
    let expired: i64 = conn.query_row(
        "SELECT COUNT(*) FROM lots WHERE qty_remaining > 0 AND expiry_date IS NOT NULL
           AND expiry_date < date('now','localtime')",
        [],
        |r| r.get(0),
    )?;

    let mut week = Vec::new();
    for offset in (0..7).rev() {
        let date = (chrono::Local::now() - chrono::Duration::days(offset))
            .format("%Y-%m-%d")
            .to_string();
        let (total, tickets): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(total_cents), 0),
                    COALESCE(SUM(CASE WHEN doc_type = 'TICKET' THEN 1 ELSE 0 END), 0)
             FROM sales WHERE substr(created_at, 1, 10) = ?1",
            [&date],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        week.push(DashboardDay {
            date,
            total_cents: total,
            tickets,
        });
    }

    let from = (chrono::Local::now() - chrono::Duration::days(30))
        .format("%Y-%m-%d")
        .to_string();
    let mut stmt = conn.prepare(
        "SELECT sl.product_id, sl.product_name, sl.sale_mode, SUM(sl.qty), SUM(sl.line_total_cents)
         FROM sale_lines sl JOIN sales s ON s.id = sl.sale_id
         WHERE substr(s.created_at, 1, 10) >= ?1
         GROUP BY sl.product_id ORDER BY SUM(sl.line_total_cents) DESC LIMIT 5",
    )?;
    let top_products = stmt
        .query_map([from], |r| {
            Ok(json!({
                "productId": r.get::<_, i64>(0)?,
                "name": r.get::<_, String>(1)?,
                "saleMode": r.get::<_, String>(2)?,
                "qty": r.get::<_, i64>(3)?,
                "totalCents": r.get::<_, i64>(4)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Dashboard {
        business_name: crate::services::settings::business_name(conn),
        today_total_cents: today_total,
        today_ticket_count: today_tickets,
        today_average_cents: average,
        cash_open: cash_state.is_some(),
        cash_opened_at: cash_state.map(|s| s.opened_at),
        low_stock_count: low_stock,
        expiring_count: expiring,
        expired_count: expired,
        week,
        top_products,
    })
}

pub fn sales_summary(conn: &Connection, from: &str, to: &str, group: &str) -> AppResult<Vec<serde_json::Value>> {
    let period = match group {
        "week" => "strftime('%Y-W%W', s.created_at)",
        "month" => "substr(s.created_at, 1, 7)",
        _ => "substr(s.created_at, 1, 10)",
    };
    let sql = format!(
        "SELECT {period} AS periodo, COALESCE(SUM(s.total_cents), 0),
                COALESCE(SUM(CASE WHEN s.doc_type = 'TICKET' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN s.doc_type = 'INVOICE' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN s.doc_type = 'CREDIT_NOTE' THEN 1 ELSE 0 END), 0)
         {SALES_IN_RANGE} GROUP BY periodo ORDER BY periodo"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([from, to], |r| {
        let total: i64 = r.get(1)?;
        let tickets: i64 = r.get(2)?;
        Ok(json!({
            "period": r.get::<_, String>(0)?,
            "totalCents": total,
            "tickets": tickets,
            "invoices": r.get::<_, i64>(3)?,
            "creditNotes": r.get::<_, i64>(4)?,
            "averageCents": if tickets > 0 { total / tickets } else { 0 },
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn sales_by_product(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<serde_json::Value>> {
    let sql = format!(
        "SELECT sl.product_id, sl.product_name, sl.sale_mode, COALESCE(SUM(sl.qty), 0),
                COALESCE(SUM(sl.line_total_cents), 0), COALESCE(SUM(sl.vat_base_cents), 0)
         FROM sale_lines sl JOIN sales s ON s.id = sl.sale_id
         WHERE substr(s.created_at, 1, 10) BETWEEN ?1 AND ?2
         GROUP BY sl.product_id ORDER BY SUM(sl.line_total_cents) DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([from, to], |r| {
        Ok(json!({
            "productId": r.get::<_, i64>(0)?,
            "name": r.get::<_, String>(1)?,
            "saleMode": r.get::<_, String>(2)?,
            "qty": r.get::<_, i64>(3)?,
            "totalCents": r.get::<_, i64>(4)?,
            "netCents": r.get::<_, i64>(5)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn sales_by_category(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<serde_json::Value>> {
    let sql = format!(
        "SELECT COALESCE(c.name, 'Sin categoría'), COALESCE(SUM(sl.qty), 0),
                COALESCE(SUM(sl.line_total_cents), 0)
         FROM sale_lines sl
         JOIN sales s ON s.id = sl.sale_id
         JOIN products p ON p.id = sl.product_id
         LEFT JOIN categories c ON c.id = p.category_id
         WHERE substr(s.created_at, 1, 10) BETWEEN ?1 AND ?2
         GROUP BY c.id ORDER BY SUM(sl.line_total_cents) DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([from, to], |r| {
        Ok(json!({
            "category": r.get::<_, String>(0)?,
            "qty": r.get::<_, i64>(1)?,
            "totalCents": r.get::<_, i64>(2)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn sales_by_payment(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT sp.method, COALESCE(SUM(sp.amount_cents), 0), COUNT(DISTINCT sp.sale_id)
         FROM sale_payments sp JOIN sales s ON s.id = sp.sale_id
         WHERE substr(s.created_at, 1, 10) BETWEEN ?1 AND ?2
         GROUP BY sp.method ORDER BY SUM(sp.amount_cents) DESC",
    )?;
    let rows = stmt.query_map([from, to], |r| {
        Ok(json!({
            "method": r.get::<_, String>(0)?,
            "amountCents": r.get::<_, i64>(1)?,
            "count": r.get::<_, i64>(2)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Resumen de IVA repercutido y soportado (informativo, RF-INF-04).
pub fn vat_summary(conn: &Connection, from: &str, to: &str) -> AppResult<serde_json::Value> {
    let mut output_stmt = conn.prepare(
        "SELECT sl.vat_bps, COALESCE(SUM(sl.vat_base_cents), 0), COALESCE(SUM(sl.vat_amount_cents), 0)
         FROM sale_lines sl JOIN sales s ON s.id = sl.sale_id
         WHERE substr(s.created_at, 1, 10) BETWEEN ?1 AND ?2
         GROUP BY sl.vat_bps ORDER BY sl.vat_bps",
    )?;
    let outputs: Vec<serde_json::Value> = output_stmt
        .query_map([from, to], |r| {
            Ok(json!({
                "vatBps": r.get::<_, i64>(0)?,
                "baseCents": r.get::<_, i64>(1)?,
                "vatCents": r.get::<_, i64>(2)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut purchase_stmt = conn.prepare(
        "SELECT pl.vat_bps, COALESCE(SUM(pl.line_total_cents), 0)
         FROM purchase_lines pl JOIN purchases p ON p.id = pl.purchase_id
         WHERE p.status = 'RECEIVED' AND p.purchase_date BETWEEN ?1 AND ?2
         GROUP BY pl.vat_bps ORDER BY pl.vat_bps",
    )?;
    let purchases: Vec<(i64, i64)> = purchase_stmt
        .query_map([from, to], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;

    let mut expense_stmt = conn.prepare(
        "SELECT vat_bps, COALESCE(SUM(vat_amount_cents), 0) FROM expenses
         WHERE expense_date BETWEEN ?1 AND ?2 GROUP BY vat_bps ORDER BY vat_bps",
    )?;
    let expenses: Vec<(i64, i64)> = expense_stmt
        .query_map([from, to], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;

    let mut inputs: std::collections::BTreeMap<i64, (i64, i64)> = std::collections::BTreeMap::new();
    for (bps, base) in purchases {
        let vat = money::round_half_up_div(base as i128 * bps as i128, 10_000) as i64;
        let entry = inputs.entry(bps).or_insert((0, 0));
        entry.0 += base;
        entry.1 += vat;
    }
    for (bps, vat) in expenses {
        let entry = inputs.entry(bps).or_insert((0, 0));
        let base = if bps > 0 {
            money::round_half_up_div(vat as i128 * 10_000, bps as i128) as i64
        } else {
            vat
        };
        entry.0 += base;
        entry.1 += vat;
    }
    let inputs: Vec<serde_json::Value> = inputs
        .into_iter()
        .map(|(bps, (base, vat))| {
            json!({ "vatBps": bps, "baseCents": base, "vatCents": vat })
        })
        .collect();

    let total_output: i64 = outputs
        .iter()
        .map(|v| v["vatCents"].as_i64().unwrap_or(0))
        .sum();
    let total_input: i64 = inputs
        .iter()
        .map(|v| v["vatCents"].as_i64().unwrap_or(0))
        .sum();

    Ok(json!({
        "outputs": outputs,
        "inputs": inputs,
        "totalOutputCents": total_output,
        "totalInputCents": total_input,
        "balanceCents": total_output - total_input,
        "from": from,
        "to": to,
    }))
}

/// Margen bruto por producto y global (solo ADMIN).
pub fn margin(conn: &Connection, from: &str, to: &str) -> AppResult<serde_json::Value> {
    let sql = format!(
        "SELECT sl.product_id, sl.product_name, sl.sale_mode,
                COALESCE(SUM(sl.vat_base_cents), 0), COALESCE(SUM(sl.qty), 0)
         FROM sale_lines sl JOIN sales s ON s.id = sl.sale_id
         WHERE substr(s.created_at, 1, 10) BETWEEN ?1 AND ?2
         GROUP BY sl.product_id ORDER BY 4 DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(i64, String, String, i64, i64)> = stmt
        .query_map([from, to], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let mut products = Vec::new();
    let mut total_revenue = 0i64;
    let mut total_cost = 0i64;
    for (product_id, name, mode, revenue, qty) in rows {
        let cost_unit: i64 = conn.query_row(
            "SELECT cost_cents FROM products WHERE id = ?1",
            [product_id],
            |r| r.get(0),
        )?;
        let cost = if mode == "WEIGHT" {
            money::round_half_up_div(cost_unit as i128 * qty as i128, 1000) as i64
        } else {
            cost_unit * qty
        };
        total_revenue += revenue;
        total_cost += cost;
        let margin = revenue - cost;
        products.push(json!({
            "productId": product_id,
            "name": name,
            "saleMode": mode,
            "revenueCents": revenue,
            "costCents": cost,
            "marginCents": margin,
            "marginBps": if revenue > 0 {
                money::round_half_up_div(margin as i128 * 10_000, revenue as i128)
            } else { 0 },
        }));
    }
    Ok(json!({
        "products": products,
        "totalRevenueCents": total_revenue,
        "totalCostCents": total_cost,
        "totalMarginCents": total_revenue - total_cost,
        "marginBps": if total_revenue > 0 {
            money::round_half_up_div((total_revenue - total_cost) as i128 * 10_000, total_revenue as i128)
        } else { 0 },
    }))
}

pub fn waste_report(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT COALESCE(m.reason, 'Sin motivo'), COUNT(*), COALESCE(SUM(-m.qty_delta), 0)
         FROM stock_movements m
         WHERE m.kind = 'WASTE' AND substr(m.created_at, 1, 10) BETWEEN ?1 AND ?2
         GROUP BY m.reason ORDER BY 3 DESC",
    )?;
    let rows = stmt.query_map([from, to], |r| {
        Ok(json!({
            "reason": r.get::<_, String>(0)?,
            "count": r.get::<_, i64>(1)?,
            "qty": r.get::<_, i64>(2)?,
        }))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn stock_report(conn: &Connection) -> AppResult<serde_json::Value> {
    let rows = stock::list_stock(
        conn,
        &stock::StockFilter {
            include_inactive: false,
            ..Default::default()
        },
    )?;
    let valuation = stock::valuation(conn)?;
    let total_units: i64 = rows.iter().map(|r| r.stock_qty).sum();
    Ok(json!({
        "rows": rows,
        "totalProducts": rows.len(),
        "totalUnits": total_units,
        "costCents": valuation["costCents"],
        "retailCents": valuation["retailCents"],
    }))
}

pub fn day_range_default() -> (String, String) {
    let today = db::today();
    (today.clone(), today)
}

pub fn current_quarter_range() -> (String, String) {
    use chrono::Datelike;
    let now = chrono::Local::now();
    let quarter = (now.month0() / 3) + 1;
    let start_month = (quarter - 1) * 3 + 1;
    let start = chrono::NaiveDate::from_ymd_opt(now.year(), start_month, 1).unwrap_or(now.date_naive());
    let end = if quarter == 4 {
        chrono::NaiveDate::from_ymd_opt(now.year(), 12, 31).unwrap_or(now.date_naive())
    } else {
        chrono::NaiveDate::from_ymd_opt(now.year(), start_month + 3, 1)
            .map(|d| d - chrono::Duration::days(1))
            .unwrap_or(now.date_naive())
    };
    (
        start.format("%Y-%m-%d").to_string(),
        end.format("%Y-%m-%d").to_string(),
    )
}

pub fn tickets_between(conn: &Connection, from: &str, to: &str) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM sales WHERE doc_type IN ('TICKET','INVOICE') AND substr(created_at,1,10) BETWEEN ?1 AND ?2",
        params![from, to],
        |r| r.get(0),
    )?)
}
