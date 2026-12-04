//! Comandos del TPV y de caja.

use tauri::State;

use crate::db;
use crate::error::AppResult;
use crate::models::{
    CashMovement, CashSession, CashStatus, DocumentChainCheck, ParkedSale, PreviewResult, Sale,
    SaleInput, SaleResult, ZReport,
};
use crate::services::{backup, cash, sales};
use crate::state::AppState;

#[tauri::command]
pub fn preview_sale(state: State<'_, AppState>, input: SaleInput) -> AppResult<PreviewResult> {
    let session = state.require_session()?;
    state.with_conn(|conn| sales::preview(conn, &session, &input))
}

#[tauri::command]
pub fn create_sale(state: State<'_, AppState>, input: SaleInput) -> AppResult<SaleResult> {
    let session = state.require_session()?;
    state.with_tx(|tx| sales::create(tx, &session, &input))
}

#[tauri::command]
pub fn credit_note(
    state: State<'_, AppState>,
    input: sales::CreditNoteInput,
) -> AppResult<SaleResult> {
    let session = state.require_session()?;
    state.with_tx(|tx| sales::credit_note(tx, &session, &input))
}

#[tauri::command]
pub fn convert_ticket_to_invoice(
    state: State<'_, AppState>,
    sale_id: i64,
    customer_id: i64,
) -> AppResult<SaleResult> {
    let session = state.require_management()?;
    state.with_tx(|tx| sales::convert_to_invoice(tx, &session, sale_id, customer_id))
}

#[tauri::command]
pub fn get_sale(state: State<'_, AppState>, id: i64) -> AppResult<Sale> {
    state.require_session()?;
    state.with_conn(|conn| sales::get(conn, id))
}

#[tauri::command]
pub fn find_sale_by_number(state: State<'_, AppState>, full_number: String) -> AppResult<Sale> {
    state.require_session()?;
    state.with_conn(|conn| sales::find_by_number(conn, &full_number))
}

#[tauri::command]
pub fn last_sale(state: State<'_, AppState>) -> AppResult<Option<Sale>> {
    state.require_session()?;
    state.with_conn(|conn| sales::last_sale(conn))
}

#[tauri::command]
pub fn sales_of_day(state: State<'_, AppState>, date: Option<String>) -> AppResult<Vec<Sale>> {
    state.require_session()?;
    let date = date.filter(|d| !d.is_empty()).unwrap_or_else(db::today);
    state.with_conn(|conn| sales::sales_of_day(conn, &date))
}

#[tauri::command]
pub fn verify_document_chain(state: State<'_, AppState>) -> AppResult<DocumentChainCheck> {
    state.require_session()?;
    state.with_conn(|conn| sales::verify_chain(conn))
}

#[tauri::command]
pub fn park_sale(
    state: State<'_, AppState>,
    label: String,
    payload: serde_json::Value,
    total_cents: i64,
) -> AppResult<()> {
    let session = state.require_session()?;
    state.with_conn(|conn| sales::park(conn, &session, &label, &payload, total_cents))
}

#[tauri::command]
pub fn parked_sales(state: State<'_, AppState>) -> AppResult<Vec<ParkedSale>> {
    state.require_session()?;
    state.with_conn(|conn| sales::parked(conn))
}

#[tauri::command]
pub fn resume_parked(state: State<'_, AppState>, id: i64) -> AppResult<serde_json::Value> {
    state.require_session()?;
    state.with_tx(|tx| sales::resume_parked(tx, id))
}

#[tauri::command]
pub fn delete_parked(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let session = state.require_session()?;
    state.with_conn(|conn| sales::delete_parked(conn, &session, id))
}

// ---------------------------------------------------------------------------
// Caja
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn cash_status(state: State<'_, AppState>) -> AppResult<CashStatus> {
    state.require_session()?;
    state.with_conn(|conn| cash::status(conn))
}

#[tauri::command]
pub fn open_cash(state: State<'_, AppState>, opening_float_cents: i64) -> AppResult<CashSession> {
    let session = state.require_session()?;
    state.with_conn(|conn| cash::open(conn, &session, opening_float_cents))
}

#[tauri::command]
pub fn close_cash(
    state: State<'_, AppState>,
    counted_cents: i64,
    notes: Option<String>,
) -> AppResult<ZReport> {
    let session = state.require_session()?;
    let report = state.with_tx(|tx| cash::close(tx, &session, counted_cents, notes.as_deref()))?;

    // Copia automática al cerrar caja (RF-BCK-02).
    let auto = state.with_conn(|conn| Ok(db::get_bool_setting(conn, "auto_backup_on_close", true)))?;
    if auto {
        let keep = state.with_conn(|conn| Ok(db::get_i64_setting(conn, "backups_to_keep", 10)))?;
        if let Err(e) = state.with_conn(|conn| backup::auto(conn, &state.backups_dir, keep)) {
            tracing::warn!("No se pudo hacer la copia automática: {e}");
        }
    }
    Ok(report)
}

#[tauri::command]
pub fn cash_movements(state: State<'_, AppState>, session_id: i64) -> AppResult<Vec<CashMovement>> {
    state.require_session()?;
    state.with_conn(|conn| cash::movements(conn, session_id))
}

#[tauri::command]
pub fn add_cash_movement(
    state: State<'_, AppState>,
    kind: String,
    amount_cents: i64,
    reason: String,
) -> AppResult<CashMovement> {
    let session = state.require_session()?;
    state.with_tx(|tx| cash::add_movement(tx, &session, &kind, amount_cents, &reason))
}

#[tauri::command]
pub fn cash_closures(state: State<'_, AppState>) -> AppResult<Vec<CashSession>> {
    state.require_session()?;
    state.with_conn(|conn| cash::closures(conn, 50))
}

#[tauri::command]
pub fn z_report(state: State<'_, AppState>, session_id: i64) -> AppResult<ZReport> {
    state.require_session()?;
    state.with_conn(|conn| cash::z_report(conn, session_id))
}
