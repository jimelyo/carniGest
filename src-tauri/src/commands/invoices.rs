use tauri::State;

use crate::error::AppResult;
use crate::models::SaleResult;
use crate::services::invoices::{
    self, ConvertibleTicket, InvoiceDetail, InvoiceDraft, InvoiceDraftInput, InvoiceFilter,
    InvoiceRow,
};
use crate::state::AppState;

#[tauri::command]
pub fn list_invoices(
    state: State<AppState>,
    filter: Option<InvoiceFilter>,
) -> AppResult<Vec<InvoiceRow>> {
    state.require_management()?;
    state.with_conn(|conn| invoices::list_invoices(conn, &filter.unwrap_or(InvoiceFilter {
        from: None,
        to: None,
        search: None,
    })))
}

#[tauri::command]
pub fn get_invoice(state: State<AppState>, id: i64) -> AppResult<InvoiceDetail> {
    state.require_management()?;
    state.with_conn(|conn| invoices::invoice_detail(conn, id))
}

#[tauri::command]
pub fn list_invoice_drafts(state: State<AppState>) -> AppResult<Vec<InvoiceDraft>> {
    state.require_management()?;
    state.with_conn(invoices::list_drafts)
}

#[tauri::command]
pub fn save_invoice_draft(
    state: State<AppState>,
    input: InvoiceDraftInput,
) -> AppResult<InvoiceDraft> {
    let session = state.require_management()?;
    state.with_tx(|tx| invoices::save_draft(tx, &session, &input))
}

#[tauri::command]
pub fn delete_invoice_draft(state: State<AppState>, id: i64) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_tx(|tx| invoices::delete_draft(tx, &session, id))
}

#[tauri::command]
pub fn issue_invoice_draft(state: State<AppState>, id: i64) -> AppResult<SaleResult> {
    let session = state.require_management()?;
    state.with_tx(|tx| invoices::issue_draft(tx, &session, id))
}

#[tauri::command]
pub fn convertible_tickets(
    state: State<AppState>,
    date: Option<String>,
) -> AppResult<Vec<ConvertibleTicket>> {
    state.require_management()?;
    state.with_conn(|conn| invoices::list_convertible_tickets(conn, date.as_deref()))
}

