mod commands;
mod db;
mod error;
mod logging;
mod models;
mod services;
mod state;

#[cfg(test)]
mod flow_tests;

pub use error::{AppError, AppResult};

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::Manager;

use state::AppState;

static EXIT_HANDLED: AtomicBool = AtomicBool::new(false);

/// Utilidad de desarrollo: crea una instalación de demostración en la carpeta de
/// datos real. Solo existe en compilaciones debug; nunca en la versión release.
#[cfg(debug_assertions)]
pub fn dev_seed_demo() {
    use std::path::PathBuf;

    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("es.carnigest.desktop");
    std::fs::create_dir_all(&dir).expect("no se pudo crear la carpeta de datos");
    let db_path = dir.join("carnigest.db");
    let mut conn = db::open(&db_path).expect("no se pudo abrir la base de datos");
    db::migrate(&mut conn).expect("no se pudo migrar");
    db::ensure_defaults(&conn).expect("no se pudo preparar la configuración");

    if !services::setup::is_complete(&conn) {
        let input = services::setup::SetupInput {
            business_name: "Carnicería La Amiga".into(),
            legal_name: "Carnicería La Amiga S.L.".into(),
            nif: "B12345674".into(),
            address: "Calle Mayor 14".into(),
            postal_code: "41701".into(),
            city: "Dos Hermanas".into(),
            province: "Sevilla".into(),
            phone: "955 123 456".into(),
            email: "hola@carniceriamiga.es".into(),
            vat_regime: "GENERAL".into(),
            theme: "green".into(),
            admin_username: "admin".into(),
            admin_full_name: "Amira García".into(),
            admin_secret: "admin123".into(),
            admin_secret_kind: "PASSWORD".into(),
            demo_data: true,
        };
        let tx = conn.transaction().expect("transacción");
        services::setup::complete_setup(&tx, &input).expect("no se pudo configurar la demo");
        tx.commit().expect("commit");
    }
    db::checkpoint(&conn);
    println!("Demostración creada en {}", db_path.display());
    println!("Usuario: admin · Contraseña: admin123");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let state = AppState::new(app.handle())?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Sistema y sesión
            commands::system::needs_setup,
            commands::system::complete_setup,
            commands::system::login,
            commands::system::logout,
            commands::system::current_session,
            commands::system::change_secret,
            commands::system::app_info,
            commands::system::switch_user_by_pin,
            commands::system::get_settings,
            commands::updater::check_update,
            commands::updater::install_update,
            commands::system::update_settings,
            commands::system::list_users,
            commands::system::create_user,
            commands::system::update_user,
            commands::system::reset_user_secret,
            commands::system::cashier_options,
            commands::system::list_vat_rates,
            commands::system::list_payment_methods,
            commands::system::save_vat_rate,
            commands::system::add_vat_rate,
            commands::system::set_payment_method_active,
            commands::system::list_audit,
            commands::system::backup_now,
            commands::system::list_backups,
            commands::system::restore_backup,
            commands::system::reset_all_data,
            commands::system::backup_status,
            commands::system::export_csv,
            commands::system::pick_save_file,
            commands::system::pick_open_file,
            commands::system::pick_folder,
            // Catálogo
            commands::catalog::list_categories,
            commands::catalog::save_category,
            commands::catalog::delete_category,
            commands::catalog::list_products,
            commands::catalog::get_product,
            commands::catalog::save_product,
            commands::catalog::set_product_active,
            commands::catalog::set_product_favorite,
            commands::catalog::compute_margin,
            commands::catalog::pos_products,
            commands::catalog::export_products_csv,
            commands::catalog::import_products_csv,
            // Proveedores y compras
            commands::catalog::list_suppliers,
            commands::catalog::save_supplier,
            commands::catalog::supplier_summary,
            commands::catalog::pending_purchases,
            commands::catalog::mark_purchase_paid,
            commands::catalog::list_purchases,
            commands::catalog::get_purchase,
            commands::catalog::create_purchase,
            commands::catalog::preview_purchase,
            commands::catalog::update_purchase,
            commands::catalog::receive_purchase,
            commands::catalog::void_purchase,
            // TPV y caja
            commands::pos::preview_sale,
            commands::pos::create_sale,
            commands::pos::credit_note,
            commands::pos::convert_ticket_to_invoice,
            commands::pos::get_sale,
            commands::pos::last_sale,
            commands::pos::find_sale_by_number,
            commands::pos::sales_of_day,
            commands::pos::verify_document_chain,
            commands::pos::park_sale,
            commands::pos::parked_sales,
            commands::pos::resume_parked,
            commands::pos::delete_parked,
            commands::pos::cash_status,
            commands::pos::open_cash,
            commands::pos::close_cash,
            commands::pos::cash_movements,
            commands::pos::add_cash_movement,
            commands::pos::cash_closures,
            commands::pos::z_report,
            // Stock
            commands::inventory::list_stock,
            commands::inventory::low_stock,
            commands::inventory::stock_valuation,
            commands::inventory::adjust_stock,
            commands::inventory::register_waste,
            commands::inventory::stock_movements,
            commands::inventory::inventory_sheet,
            commands::inventory::confirm_inventory,
            commands::inventory::list_lots,
            commands::inventory::expiring_lots,
            // Clientes
            commands::inventory::list_customers,
            commands::inventory::get_customer,
            commands::inventory::save_customer,
            commands::inventory::set_credit_limit,
            commands::inventory::customer_ledger,
            commands::inventory::register_customer_payment,
            commands::inventory::anonymize_customer,
            commands::inventory::customer_purchases,
            commands::inventory::receivables,
            commands::inventory::export_customer_data,
            // Gastos
            commands::inventory::list_expenses,
            commands::inventory::save_expense,
            commands::inventory::delete_expense,
            // Informes
            commands::inventory::dashboard,
            commands::inventory::report_sales,
            commands::inventory::report_products,
            commands::inventory::report_categories,
            commands::inventory::report_payments,
            commands::inventory::report_vat,
            commands::inventory::report_margin,
            commands::inventory::report_waste,
            commands::inventory::report_stock,
            commands::inventory::report_payables,
            // Trazabilidad
            commands::inventory::trace_forward,
            commands::inventory::trace_backward,
            commands::inventory::search_lots,
            // Veri*Factu
            commands::verifactu::verifactu_status,
            commands::verifactu::verifactu_settings,
            commands::verifactu::verifactu_save_settings,
            commands::verifactu::verifactu_records,
            commands::verifactu::verifactu_qr_svg,
            commands::verifactu::verifactu_xml,
            commands::verifactu::verifactu_send,
            commands::verifactu::verifactu_export_xml,
            commands::verifactu::verifactu_verify_chain,
            // Facturación
            commands::invoices::list_invoices,
            commands::invoices::get_invoice,
            commands::invoices::list_invoice_drafts,
            commands::invoices::save_invoice_draft,
            commands::invoices::delete_invoice_draft,
            commands::invoices::issue_invoice_draft,
            commands::invoices::convertible_tickets,
        ]);

    let app = builder
        .build(tauri::generate_context!())
        .expect("No se pudo iniciar CarniGest");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::ExitRequested { .. } = event {
            on_exit(app_handle);
        }
    });
}

/// Cierre ordenado: copia automática (si está activada) y checkpoint del WAL.
fn on_exit(app: &tauri::AppHandle) {
    if EXIT_HANDLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let auto = state
        .with_conn(|conn| Ok(db::get_bool_setting(conn, "auto_backup_on_exit", true)))
        .unwrap_or(false);
    if auto {
        let keep = state
            .with_conn(|conn| Ok(db::get_i64_setting(conn, "backups_to_keep", 10)))
            .unwrap_or(10);
        if let Err(e) = state.with_conn(|conn| services::backup::auto(conn, &state.backups_dir, keep)) {
            tracing::warn!("No se pudo crear la copia automática al salir: {e}");
        }
    }
    state.close_database();
    tracing::info!("CarniGest cerrado correctamente");
}
