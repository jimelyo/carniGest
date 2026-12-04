use tauri::State;

use crate::error::AppResult;
use crate::services::verifactu::{
    self, ChainCheck, FiscalRecord, SendResult, VerifactuSettings, VerifactuSettingsInput,
    VerifactuStatus,
};
use crate::state::AppState;

#[tauri::command]
pub fn verifactu_status(state: State<AppState>) -> AppResult<VerifactuStatus> {
    state.require_admin()?;
    state.with_conn(|conn| verifactu::status(conn))
}

#[tauri::command]
pub fn verifactu_settings(state: State<AppState>) -> AppResult<VerifactuSettings> {
    state.require_admin()?;
    state.with_conn(|conn| verifactu::load_settings(conn))
}

#[tauri::command]
pub fn verifactu_save_settings(
    state: State<AppState>,
    input: VerifactuSettingsInput,
) -> AppResult<VerifactuSettings> {
    let session = state.require_admin()?;
    state.with_tx(|tx| verifactu::save_settings(tx, &session, &input))
}

#[tauri::command]
pub fn verifactu_records(state: State<AppState>, limit: Option<i64>) -> AppResult<Vec<FiscalRecord>> {
    state.require_admin()?;
    state.with_conn(|conn| verifactu::list(conn, limit.unwrap_or(200)))
}

#[tauri::command]
pub fn verifactu_qr_svg(state: State<AppState>, sale_id: i64) -> AppResult<String> {
    state.require_session()?;
    state.with_conn(|conn| verifactu::qr_svg(conn, sale_id))
}

#[tauri::command]
pub fn verifactu_xml(state: State<AppState>, sale_id: i64) -> AppResult<String> {
    state.require_admin()?;
    state.with_conn(|conn| verifactu::xml_for_sale(conn, sale_id))
}

#[tauri::command]
pub fn verifactu_send(
    state: State<AppState>,
    cert_password: Option<String>,
) -> AppResult<SendResult> {
    let session = state.require_admin()?;
    state.with_conn(|conn| {
        verifactu::send_pending(conn, &session, cert_password.as_deref())
    })
}

#[tauri::command]
pub fn verifactu_export_xml(state: State<AppState>, path: String) -> AppResult<i64> {
    state.require_admin()?;
    state.with_conn(|conn| verifactu::export_xml(conn, &path))
}

#[tauri::command]
pub fn verifactu_verify_chain(state: State<AppState>) -> AppResult<ChainCheck> {
    state.require_admin()?;
    state.with_conn(|conn| verifactu::verify_chain(conn))
}
