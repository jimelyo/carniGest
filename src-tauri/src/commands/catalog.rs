//! Comandos de catálogo, proveedores y compras.

use tauri::State;

use crate::error::AppResult;
use crate::models::{
    Category, CategoryInput, Product, ProductInput, Purchase, PurchaseInput, Session, Supplier,
    SupplierInput,
};
use crate::services::{catalog, purchases, suppliers};
use crate::state::AppState;

// ---------------------------------------------------------------------------
// Categorías
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_categories(state: State<'_, AppState>) -> AppResult<Vec<Category>> {
    state.require_session()?;
    state.with_conn(|conn| catalog::list_categories(conn))
}

#[tauri::command]
pub fn save_category(state: State<'_, AppState>, input: CategoryInput) -> AppResult<Category> {
    let session = state.require_management()?;
    state.with_conn(|conn| catalog::save_category(conn, &session, &input))
}

#[tauri::command]
pub fn delete_category(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_tx(|tx| catalog::delete_category(tx, &session, id))
}

// ---------------------------------------------------------------------------
// Productos
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_products(
    state: State<'_, AppState>,
    filter: catalog::ProductFilter,
) -> AppResult<Vec<Product>> {
    state.require_session()?;
    state.with_conn(|conn| catalog::list_products(conn, &filter))
}

#[tauri::command]
pub fn get_product(state: State<'_, AppState>, id: i64) -> AppResult<Product> {
    state.require_session()?;
    state.with_conn(|conn| catalog::get_product(conn, id))
}

#[tauri::command]
pub fn save_product(state: State<'_, AppState>, input: ProductInput) -> AppResult<Product> {
    let session = state.require_management()?;
    state.with_conn(|conn| catalog::save_product(conn, &session, &input))
}

#[tauri::command]
pub fn set_product_active(
    state: State<'_, AppState>,
    product_id: i64,
    active: bool,
) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_conn(|conn| catalog::set_product_active(conn, &session, product_id, active))
}

#[tauri::command]
pub fn set_product_favorite(
    state: State<'_, AppState>,
    product_id: i64,
    favorite: bool,
) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_conn(|conn| catalog::set_favorite(conn, &session, product_id, favorite))
}

/// Margen informativo calculado en Rust para el formulario de producto.
#[tauri::command]
pub fn compute_margin(
    state: State<'_, AppState>,
    price_cents: i64,
    cost_cents: i64,
    vat_bps: i64,
) -> AppResult<Option<i64>> {
    state.require_session()?;
    Ok(crate::services::money::margin_bps(price_cents, cost_cents, vat_bps))
}

#[tauri::command]
pub fn pos_products(state: State<'_, AppState>) -> AppResult<Vec<Product>> {
    state.require_session()?;
    state.with_conn(|conn| catalog::pos_products(conn))
}

#[tauri::command]
pub fn export_products_csv(state: State<'_, AppState>, path: String) -> AppResult<i64> {
    let session = state.require_management()?;
    let count = state.with_conn(|conn| {
        catalog::export_products_csv(conn, std::path::Path::new(&path))
    })?;
    state.with_conn(|conn| {
        crate::db::audit(
            conn,
            Some(&session),
            "PRODUCTS_EXPORTED",
            Some("product"),
            None,
            Some(&format!("{count} productos")),
        )
    })?;
    Ok(count)
}

#[tauri::command]
pub fn import_products_csv(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<catalog::ImportResult> {
    let session = state.require_management()?;
    state.with_tx(|tx| catalog::import_products_csv(tx, &session, std::path::Path::new(&path)))
}

// ---------------------------------------------------------------------------
// Proveedores
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_suppliers(state: State<'_, AppState>, search: Option<String>) -> AppResult<Vec<Supplier>> {
    state.require_management()?;
    state.with_conn(|conn| suppliers::list(conn, search.as_deref()))
}

#[tauri::command]
pub fn save_supplier(state: State<'_, AppState>, input: SupplierInput) -> AppResult<Supplier> {
    let session = state.require_management()?;
    state.with_conn(|conn| suppliers::save(conn, &session, &input))
}

#[tauri::command]
pub fn supplier_summary(
    state: State<'_, AppState>,
    supplier_id: i64,
    from: String,
    to: String,
) -> AppResult<suppliers::SupplierPeriod> {
    state.require_management()?;
    state.with_conn(|conn| suppliers::period_summary(conn, supplier_id, &from, &to))
}

#[tauri::command]
pub fn pending_purchases(state: State<'_, AppState>) -> AppResult<Vec<serde_json::Value>> {
    state.require_management()?;
    state.with_conn(|conn| suppliers::pending_payments(conn))
}

#[tauri::command]
pub fn mark_purchase_paid(
    state: State<'_, AppState>,
    purchase_id: i64,
    paid: bool,
) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_tx(|tx| suppliers::mark_paid(tx, &session, purchase_id, paid))
}

// ---------------------------------------------------------------------------
// Compras
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_purchases(
    state: State<'_, AppState>,
    filter: purchases::PurchaseFilter,
) -> AppResult<Vec<Purchase>> {
    state.require_management()?;
    state.with_conn(|conn| purchases::list(conn, &filter))
}

#[tauri::command]
pub fn get_purchase(state: State<'_, AppState>, id: i64) -> AppResult<Purchase> {
    state.require_management()?;
    state.with_conn(|conn| purchases::get(conn, id))
}

#[tauri::command]
pub fn preview_purchase(
    state: State<'_, AppState>,
    input: PurchaseInput,
) -> AppResult<serde_json::Value> {
    state.require_management()?;
    state.with_conn(|conn| purchases::preview(conn, &input))
}

#[tauri::command]
pub fn create_purchase(state: State<'_, AppState>, input: PurchaseInput) -> AppResult<i64> {
    let session = state.require_management()?;
    state.with_tx(|tx| purchases::create(tx, &session, &input))
}

#[tauri::command]
pub fn update_purchase(
    state: State<'_, AppState>,
    id: i64,
    input: PurchaseInput,
) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_tx(|tx| purchases::update(tx, &session, id, &input))
}

#[tauri::command]
pub fn receive_purchase(state: State<'_, AppState>, id: i64) -> AppResult<Purchase> {
    let session: Session = state.require_management()?;
    state.with_tx(|tx| purchases::receive(tx, &session, id))
}

#[tauri::command]
pub fn void_purchase(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let session = state.require_management()?;
    state.with_tx(|tx| purchases::void(tx, &session, id))
}
