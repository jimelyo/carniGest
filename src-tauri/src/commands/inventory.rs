//! Comandos de stock, clientes, gastos, informes y trazabilidad.

use tauri::State;

use crate::error::AppResult;
use crate::models::{
    Customer, CustomerInput, Expense, ExpenseInput, Lot, Session, StockMovement, StockRow,
};
use crate::services::{customers, expenses, reports, stock, suppliers, traceability};
use crate::state::AppState;

// ---------------------------------------------------------------------------
// Stock y lotes
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_stock(state: State<'_, AppState>, filter: stock::StockFilter) -> AppResult<Vec<StockRow>> {
    state.require_session()?;
    state.with_conn(|conn| stock::list_stock(conn, &filter))
}

#[tauri::command]
pub fn low_stock(state: State<'_, AppState>) -> AppResult<Vec<StockRow>> {
    state.require_session()?;
    state.with_conn(|conn| stock::low_stock(conn))
}

#[tauri::command]
pub fn stock_valuation(state: State<'_, AppState>) -> AppResult<serde_json::Value> {
    state.require_session()?;
    state.with_conn(|conn| stock::valuation(conn))
}

#[tauri::command]
pub fn adjust_stock(
    state: State<'_, AppState>,
    product_id: i64,
    new_qty: i64,
    reason: String,
) -> AppResult<StockMovement> {
    let session = state.require_management()?;
    state.with_tx(|tx| stock::adjust(tx, &session, product_id, new_qty, &reason))
}

#[tauri::command]
pub fn register_waste(
    state: State<'_, AppState>,
    product_id: i64,
    qty: i64,
    reason: String,
    lot_id: Option<i64>,
) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_tx(|tx| stock::waste(tx, &session, product_id, qty, &reason, lot_id))
}

#[tauri::command]
pub fn stock_movements(
    state: State<'_, AppState>,
    product_id: Option<i64>,
    limit: Option<i64>,
) -> AppResult<Vec<StockMovement>> {
    state.require_session()?;
    state.with_conn(|conn| stock::movements(conn, product_id, limit.unwrap_or(200)))
}

#[tauri::command]
pub fn inventory_sheet(
    state: State<'_, AppState>,
    category_id: Option<i64>,
) -> AppResult<Vec<StockRow>> {
    state.require_session()?;
    state.with_conn(|conn| stock::inventory_sheet(conn, category_id))
}

#[tauri::command]
pub fn confirm_inventory(
    state: State<'_, AppState>,
    counts: Vec<stock::InventoryCount>,
) -> AppResult<i64> {
    let session = state.require_management()?;
    state.with_tx(|tx| stock::confirm_inventory(tx, &session, &counts))
}

#[tauri::command]
pub fn list_lots(
    state: State<'_, AppState>,
    product_id: Option<i64>,
    available_only: Option<bool>,
) -> AppResult<Vec<Lot>> {
    state.require_session()?;
    state.with_conn(|conn| stock::list_lots(conn, product_id, available_only.unwrap_or(false)))
}

#[tauri::command]
pub fn expiring_lots(
    state: State<'_, AppState>,
    days: Option<i64>,
) -> AppResult<Vec<serde_json::Value>> {
    state.require_session()?;
    let days = match days {
        Some(d) => d,
        None => state.with_conn(|conn| Ok(crate::db::get_i64_setting(conn, "expiry_alert_days", 3)))?,
    };
    state.with_conn(|conn| stock::expiring_lots(conn, days))
}

// ---------------------------------------------------------------------------
// Clientes
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_customers(
    state: State<'_, AppState>,
    search: Option<String>,
    only_debt: Option<bool>,
) -> AppResult<Vec<Customer>> {
    state.require_session()?;
    state.with_conn(|conn| customers::list(conn, search.as_deref(), only_debt.unwrap_or(false)))
}

#[tauri::command]
pub fn get_customer(state: State<'_, AppState>, id: i64) -> AppResult<Customer> {
    state.require_session()?;
    state.with_conn(|conn| customers::get(conn, id))
}

#[tauri::command]
pub fn save_customer(state: State<'_, AppState>, input: CustomerInput) -> AppResult<Customer> {
    let session = state.require_session()?;
    state.with_tx(|tx| {
        let mut input = input;
        if !session.role.is_admin() {
            // Solo el ADMIN puede fijar el límite de crédito.
            input.credit_limit_cents = match input.id {
                Some(id) => customers::get(tx, id)?.credit_limit_cents,
                None => 0,
            };
        }
        customers::save(tx, &session, &input)
    })
}

#[tauri::command]
pub fn set_credit_limit(
    state: State<'_, AppState>,
    customer_id: i64,
    limit_cents: i64,
) -> AppResult<()> {
    let session = state.require_admin()?;
    state.with_tx(|tx| customers::set_credit_limit(tx, &session, customer_id, limit_cents))
}

#[tauri::command]
pub fn customer_ledger(
    state: State<'_, AppState>,
    customer_id: i64,
) -> AppResult<Vec<crate::models::LedgerEntry>> {
    state.require_session()?;
    state.with_conn(|conn| customers::ledger(conn, customer_id))
}

#[tauri::command]
pub fn register_customer_payment(
    state: State<'_, AppState>,
    customer_id: i64,
    amount_cents: i64,
    method: String,
    notes: Option<String>,
) -> AppResult<Customer> {
    let session: Session = state.require_session()?;
    state.with_tx(|tx| {
        customers::register_payment(tx, &session, customer_id, amount_cents, &method, notes.as_deref())
    })
}

#[tauri::command]
pub fn anonymize_customer(state: State<'_, AppState>, customer_id: i64) -> AppResult<()> {
    let session = state.require_admin()?;
    state.with_tx(|tx| customers::anonymize(tx, &session, customer_id))
}

#[tauri::command]
pub fn customer_purchases(
    state: State<'_, AppState>,
    customer_id: i64,
) -> AppResult<Vec<serde_json::Value>> {
    state.require_session()?;
    state.with_conn(|conn| customers::purchases(conn, customer_id))
}

#[tauri::command]
pub fn export_customer_data(
    state: State<'_, AppState>,
    path: String,
    customer_id: i64,
) -> AppResult<()> {
    let session = state.require_admin()?;
    let json = state.with_conn(|conn| customers::export_json(conn, customer_id))?;
    std::fs::write(&path, json.as_bytes())?;
    state.with_conn(|conn| {
        crate::db::audit(
            conn,
            Some(&session),
            "CUSTOMER_EXPORTED",
            Some("customer"),
            Some(&customer_id.to_string()),
            Some(&path),
        )
    })?;
    Ok(())
}

#[tauri::command]
pub fn receivables(state: State<'_, AppState>) -> AppResult<Vec<Customer>> {
    state.require_session()?;
    state.with_conn(|conn| customers::receivables(conn))
}

// ---------------------------------------------------------------------------
// Gastos
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_expenses(
    state: State<'_, AppState>,
    from: Option<String>,
    to: Option<String>,
    category: Option<String>,
) -> AppResult<Vec<Expense>> {
    state.require_management()?;
    state.with_conn(|conn| expenses::list(conn, from.as_deref(), to.as_deref(), category.as_deref()))
}

#[tauri::command]
pub fn save_expense(state: State<'_, AppState>, input: ExpenseInput) -> AppResult<i64> {
    let session = state.require_management()?;
    state.with_tx(|tx| expenses::save(tx, &session, &input))
}

#[tauri::command]
pub fn delete_expense(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_tx(|tx| expenses::delete(tx, &session, id))
}

// ---------------------------------------------------------------------------
// Informes
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn dashboard(state: State<'_, AppState>) -> AppResult<crate::models::Dashboard> {
    state.require_session()?;
    state.with_conn(|conn| reports::dashboard(conn))
}

#[tauri::command]
pub fn report_sales(
    state: State<'_, AppState>,
    from: String,
    to: String,
    group: String,
) -> AppResult<Vec<serde_json::Value>> {
    state.require_management()?;
    state.with_conn(|conn| reports::sales_summary(conn, &from, &to, &group))
}

#[tauri::command]
pub fn report_products(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<Vec<serde_json::Value>> {
    state.require_management()?;
    state.with_conn(|conn| reports::sales_by_product(conn, &from, &to))
}

#[tauri::command]
pub fn report_categories(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<Vec<serde_json::Value>> {
    state.require_management()?;
    state.with_conn(|conn| reports::sales_by_category(conn, &from, &to))
}

#[tauri::command]
pub fn report_payments(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<Vec<serde_json::Value>> {
    state.require_management()?;
    state.with_conn(|conn| reports::sales_by_payment(conn, &from, &to))
}

#[tauri::command]
pub fn report_vat(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<serde_json::Value> {
    state.require_management()?;
    state.with_conn(|conn| reports::vat_summary(conn, &from, &to))
}

#[tauri::command]
pub fn report_margin(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<serde_json::Value> {
    state.require_admin()?;
    state.with_conn(|conn| reports::margin(conn, &from, &to))
}

#[tauri::command]
pub fn report_waste(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<Vec<serde_json::Value>> {
    state.require_management()?;
    state.with_conn(|conn| reports::waste_report(conn, &from, &to))
}

#[tauri::command]
pub fn report_stock(state: State<'_, AppState>) -> AppResult<serde_json::Value> {
    state.require_management()?;
    state.with_conn(|conn| reports::stock_report(conn))
}

#[tauri::command]
pub fn report_payables(state: State<'_, AppState>) -> AppResult<Vec<serde_json::Value>> {
    state.require_management()?;
    state.with_conn(|conn| suppliers::pending_payments(conn))
}

// ---------------------------------------------------------------------------
// Trazabilidad
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn trace_forward(state: State<'_, AppState>, lot_id: i64) -> AppResult<serde_json::Value> {
    state.require_session()?;
    state.with_conn(|conn| traceability::forward(conn, lot_id))
}

#[tauri::command]
pub fn trace_backward(state: State<'_, AppState>, sale_id: i64) -> AppResult<serde_json::Value> {
    state.require_session()?;
    state.with_conn(|conn| traceability::backward(conn, sale_id))
}

#[tauri::command]
pub fn search_lots(state: State<'_, AppState>, term: String) -> AppResult<Vec<serde_json::Value>> {
    state.require_session()?;
    state.with_conn(|conn| traceability::search_lots(conn, &term))
}

