use serde::{Deserialize, Serialize};
use std::fmt;

// ---------------------------------------------------------------------------
// Roles y sesión
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Encargado,
    Cajero,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "ADMIN",
            Role::Encargado => "ENCARGADO",
            Role::Cajero => "CAJERO",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "ADMIN" => Some(Role::Admin),
            "ENCARGADO" => Some(Role::Encargado),
            "CAJERO" => Some(Role::Cajero),
            _ => None,
        }
    }

    pub fn can_manage_catalog(self) -> bool {
        matches!(self, Role::Admin | Role::Encargado)
    }

    pub fn is_admin(self) -> bool {
        matches!(self, Role::Admin)
    }

    pub fn sees_profit(self) -> bool {
        matches!(self, Role::Admin)
    }
}

/// Módulos de navegación que se pueden asignar a un usuario.
pub const NAV_SECTIONS: &[&str] = &[
    "dashboard",
    "pos",
    "cash",
    "products",
    "stock",
    "purchases",
    "suppliers",
    "customers",
    "invoices",
    "expenses",
    "reports",
    "traceability",
    "users",
    "settings",
    "audit",
    "backup",
    "verifactu",
];

/// Módulos que solo puede ver un ADMIN, aunque se intenten asignar.
pub const ADMIN_ONLY_SECTIONS: &[&str] = &["users", "settings"];

pub fn role_nav_sections(role: Role) -> Vec<String> {
    match role {
        Role::Admin => NAV_SECTIONS.iter().map(|s| s.to_string()).collect(),
        Role::Encargado => [
            "dashboard",
            "pos",
            "cash",
            "products",
            "stock",
            "purchases",
            "suppliers",
            "customers",
            "invoices",
            "expenses",
            "reports",
            "traceability",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect(),
        Role::Cajero => ["dashboard", "pos", "cash", "stock", "customers", "traceability"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    }
}

/// Normaliza la lista de módulos de un usuario según su rol.
/// El ADMIN conserva todos los módulos; un usuario normal nunca recibe
/// `users` ni `settings`, y siempre mantiene al menos el panel de inicio.
pub fn normalize_nav_sections(role: Role, requested: Option<&[String]>) -> Vec<String> {
    if role == Role::Admin {
        return role_nav_sections(role);
    }
    let allowed = role_nav_sections(role);
    let mut sections: Vec<String> = requested
        .unwrap_or(&[])
        .iter()
        .filter(|s| allowed.iter().any(|a| a == *s))
        .cloned()
        .collect();
    sections.retain(|s| !ADMIN_ONLY_SECTIONS.contains(&s.as_str()));
    sections.sort();
    sections.dedup();
    if !sections.iter().any(|s| s == "dashboard") {
        sections.insert(0, "dashboard".to_string());
    }
    sections
}

pub fn parse_nav_sections(raw: &str, role: Role) -> Vec<String> {
    let parsed: Vec<String> = serde_json::from_str(raw).unwrap_or_default();
    if parsed.is_empty() {
        role_nav_sections(role)
    } else {
        normalize_nav_sections(role, Some(&parsed))
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl Serialize for Role {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Role {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Role::parse(&s).ok_or_else(|| serde::de::Error::custom("Rol no válido"))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub user_id: i64,
    pub username: String,
    pub full_name: String,
    pub role: Role,
    #[serde(default)]
    pub nav_sections: Vec<String>,
}

// ---------------------------------------------------------------------------
// Usuarios
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: i64,
    pub username: String,
    pub full_name: String,
    pub role: Role,
    pub secret_kind: String,
    pub active: bool,
    pub created_at: String,
    pub nav_sections: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewUserInput {
    pub username: String,
    pub full_name: String,
    pub role: Role,
    pub secret: String,
    pub secret_kind: String,
    #[serde(default)]
    pub nav_sections: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserInput {
    pub id: i64,
    pub full_name: String,
    pub role: Role,
    pub active: bool,
    #[serde(default)]
    pub nav_sections: Option<Vec<String>>,
}

// ---------------------------------------------------------------------------
// Catálogo
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
    pub color: Option<String>,
    pub active: bool,
    pub product_count: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInput {
    pub id: Option<i64>,
    pub name: String,
    pub sort_order: i64,
    pub color: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: i64,
    pub internal_code: String,
    pub barcode: Option<String>,
    pub name: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub sale_mode: String,
    pub price_cents: i64,
    pub cost_cents: i64,
    pub vat_bps: i64,
    pub min_stock: i64,
    pub allergens: String,
    pub track_lots: bool,
    pub shelf_life_days: Option<i64>,
    pub default_supplier_id: Option<i64>,
    pub supplier_name: Option<String>,
    pub favorite: bool,
    pub stock_qty: i64,
    pub active: bool,
    pub margin_bps: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductInput {
    pub id: Option<i64>,
    pub internal_code: String,
    pub barcode: Option<String>,
    pub name: String,
    pub category_id: Option<i64>,
    pub sale_mode: String,
    pub price_cents: i64,
    pub cost_cents: i64,
    pub vat_bps: i64,
    pub min_stock: i64,
    pub allergens: String,
    pub track_lots: bool,
    pub shelf_life_days: Option<i64>,
    pub default_supplier_id: Option<i64>,
    pub favorite: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Supplier {
    pub id: i64,
    pub name: String,
    pub nif: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub province: Option<String>,
    pub notes: Option<String>,
    pub active: bool,
    pub purchase_count: i64,
    pub total_purchased_cents: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierInput {
    pub id: Option<i64>,
    pub name: String,
    pub nif: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub province: Option<String>,
    pub notes: Option<String>,
    pub active: bool,
}

// ---------------------------------------------------------------------------
// Compras y lotes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LotOrigin {
    pub birth_country: Option<String>,
    pub rearing_country: Option<String>,
    pub slaughter_country: Option<String>,
    pub slaughterhouse_no: Option<String>,
    pub cutting_plant_no: Option<String>,
    pub slaughter_date: Option<String>,
    pub packing_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lot {
    pub id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub code: String,
    pub supplier_id: Option<i64>,
    pub supplier_name: Option<String>,
    pub purchase_id: Option<i64>,
    pub received_at: String,
    pub expiry_date: Option<String>,
    pub qty_initial: i64,
    pub qty_remaining: i64,
    pub cost_cents: i64,
    pub origin: LotOrigin,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseLine {
    pub id: i64,
    pub purchase_id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub sale_mode: String,
    pub qty: i64,
    pub unit_cost_cents: i64,
    pub vat_bps: i64,
    pub re_bps: i64,
    pub line_total_cents: i64,
    pub lot_code: Option<String>,
    pub expiry_date: Option<String>,
    pub origin: LotOrigin,
    pub lot_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Purchase {
    pub id: i64,
    pub supplier_id: i64,
    pub supplier_name: String,
    pub doc_number: String,
    pub purchase_date: String,
    pub status: String,
    pub total_cents: i64,
    pub vat_total_cents: i64,
    pub re_total_cents: i64,
    pub paid: bool,
    pub payment_method: Option<String>,
    pub notes: Option<String>,
    pub user_name: String,
    pub created_at: String,
    pub received_at: Option<String>,
    pub lines: Vec<PurchaseLine>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseLineInput {
    pub product_id: i64,
    pub qty: i64,
    pub unit_cost_cents: i64,
    pub vat_bps: i64,
    pub re_bps: Option<i64>,
    pub lot_code: Option<String>,
    pub expiry_date: Option<String>,
    pub origin: Option<LotOrigin>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseInput {
    pub supplier_id: i64,
    pub doc_number: String,
    pub purchase_date: String,
    pub notes: Option<String>,
    pub paid: bool,
    pub payment_method: Option<String>,
    pub lines: Vec<PurchaseLineInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockRow {
    pub product_id: i64,
    pub internal_code: String,
    pub name: String,
    pub category_name: Option<String>,
    pub sale_mode: String,
    pub stock_qty: i64,
    pub min_stock: i64,
    pub cost_cents: i64,
    pub value_cents: i64,
    pub low: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMovement {
    pub id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub lot_code: Option<String>,
    pub user_name: Option<String>,
    pub kind: String,
    pub qty_delta: i64,
    pub reason: Option<String>,
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// Clientes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    pub id: i64,
    pub name: String,
    pub nif: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub province: Option<String>,
    pub notes: Option<String>,
    pub rgpd_consent: bool,
    pub rgpd_consent_date: Option<String>,
    pub credit_limit_cents: i64,
    pub balance_cents: i64,
    pub active: bool,
    pub anonymized_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerInput {
    pub id: Option<i64>,
    pub name: String,
    pub nif: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub province: Option<String>,
    pub notes: Option<String>,
    pub rgpd_consent: bool,
    pub credit_limit_cents: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEntry {
    pub id: i64,
    pub kind: String,
    pub amount_cents: i64,
    pub method: Option<String>,
    pub notes: Option<String>,
    pub sale_id: Option<i64>,
    pub created_at: String,
    pub user_name: Option<String>,
}

// ---------------------------------------------------------------------------
// Caja
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashMovement {
    pub id: i64,
    pub kind: String,
    pub amount_cents: i64,
    pub reason: String,
    pub created_at: String,
    pub user_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashSession {
    pub id: i64,
    pub user_id: i64,
    pub user_name: String,
    pub opened_at: String,
    pub opening_float_cents: i64,
    pub closed_at: Option<String>,
    pub counted_cents: Option<i64>,
    pub expected_cents: Option<i64>,
    pub difference_cents: Option<i64>,
    pub status: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VatTotal {
    pub vat_bps: i64,
    pub base_cents: i64,
    pub vat_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodTotal {
    pub method: String,
    pub amount_cents: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashStatus {
    pub open: bool,
    pub session: Option<CashSession>,
    pub expected_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZReport {
    pub session: CashSession,
    pub total_cents: i64,
    pub ticket_count: i64,
    pub invoice_count: i64,
    pub credit_note_count: i64,
    pub sales_by_method: Vec<MethodTotal>,
    pub vat_breakdown: Vec<VatTotal>,
    pub movements: Vec<CashMovement>,
    pub cash_in_cents: i64,
    pub cash_out_cents: i64,
    pub expected_cash_cents: i64,
    pub difference_cents: Option<i64>,
}

// ---------------------------------------------------------------------------
// Ventas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleLineInput {
    pub product_id: i64,
    pub qty: i64,
    #[serde(default)]
    pub discount_bps: i64,
    /// Solo para operaciones internas (conversión de ticket); un CAJERO no puede usarlo.
    #[serde(default)]
    pub unit_price_cents: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentInput {
    pub method: String,
    /// En efectivo: importe entregado por el cliente (el cambio se calcula en Rust).
    /// En el resto de formas de pago: importe exacto.
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleInput {
    #[serde(default)]
    pub doc_type: Option<String>,
    pub customer_id: Option<i64>,
    pub notes: Option<String>,
    pub lines: Vec<SaleLineInput>,
    #[serde(default)]
    pub payments: Vec<PaymentInput>,
    #[serde(default)]
    pub allow_expired: bool,
    #[serde(default)]
    pub allow_negative: bool,
    #[serde(default)]
    pub invoice_requested: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleTax {
    pub vat_bps: i64,
    pub base_cents: i64,
    pub vat_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleLineLot {
    pub lot_id: Option<i64>,
    pub lot_code: String,
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleLineView {
    pub id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub sale_mode: String,
    pub qty: i64,
    pub unit_price_cents: i64,
    pub discount_bps: i64,
    pub vat_bps: i64,
    pub line_total_cents: i64,
    pub vat_base_cents: i64,
    pub vat_amount_cents: i64,
    pub lots: Vec<SaleLineLot>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalePaymentView {
    pub method: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sale {
    pub id: i64,
    pub doc_type: String,
    pub series: String,
    pub number: i64,
    pub full_number: String,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub customer_nif: Option<String>,
    pub customer_address: Option<String>,
    pub customer_city: Option<String>,
    pub customer_postal_code: Option<String>,
    pub customer_province: Option<String>,
    pub user_name: String,
    pub cash_session_id: Option<i64>,
    pub original_sale_id: Option<i64>,
    pub original_full_number: Option<String>,
    pub base_total_cents: i64,
    pub vat_total_cents: i64,
    pub total_cents: i64,
    pub notes: Option<String>,
    pub hash: String,
    pub prev_hash: String,
    pub created_at: String,
    pub lines: Vec<SaleLineView>,
    pub payments: Vec<SalePaymentView>,
    pub taxes: Vec<SaleTax>,
    pub change_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewLine {
    pub product_id: i64,
    pub product_name: String,
    pub sale_mode: String,
    pub qty: i64,
    pub unit_price_cents: i64,
    pub discount_bps: i64,
    pub discount_cents: i64,
    pub vat_bps: i64,
    pub line_total_cents: i64,
    pub vat_base_cents: i64,
    pub vat_amount_cents: i64,
    pub stock_qty: i64,
    pub stock_after: i64,
    pub insufficient_stock: bool,
    pub has_expired_lot: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub lines: Vec<PreviewLine>,
    pub taxes: Vec<SaleTax>,
    pub base_total_cents: i64,
    pub vat_total_cents: i64,
    pub total_cents: i64,
    pub total_units: i64,
    pub discount_limit_bps: i64,
    pub warnings: Vec<String>,
    pub change_cents: i64,
    pub cash_due_cents: i64,
    pub non_cash_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleResult {
    pub sale: Sale,
    pub change_cents: i64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParkedSale {
    pub id: i64,
    pub label: String,
    pub total_cents: i64,
    pub created_at: String,
    pub user_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentChainCheck {
    pub total_documents: i64,
    pub broken_at: Option<i64>,
    pub broken_reference: Option<String>,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Gastos, informes, auditoría, copias
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Expense {
    pub id: i64,
    pub expense_date: String,
    pub concept: String,
    pub category: String,
    pub amount_cents: i64,
    pub vat_bps: i64,
    pub vat_amount_cents: i64,
    pub supplier_id: Option<i64>,
    pub supplier_name: Option<String>,
    pub payment_method: Option<String>,
    pub cash_movement_id: Option<i64>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseInput {
    pub id: Option<i64>,
    pub expense_date: String,
    pub concept: String,
    pub category: String,
    pub amount_cents: i64,
    pub vat_bps: i64,
    pub supplier_id: Option<i64>,
    pub payment_method: Option<String>,
    pub pay_from_cash: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: i64,
    pub at: String,
    pub user_id: Option<i64>,
    pub username: String,
    pub action: String,
    pub entity: Option<String>,
    pub entity_id: Option<String>,
    pub details: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardDay {
    pub date: String,
    pub total_cents: i64,
    pub tickets: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub business_name: String,
    pub today_total_cents: i64,
    pub today_ticket_count: i64,
    pub today_average_cents: i64,
    pub cash_open: bool,
    pub cash_opened_at: Option<String>,
    pub low_stock_count: i64,
    pub expiring_count: i64,
    pub expired_count: i64,
    pub week: Vec<DashboardDay>,
    pub top_products: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VatRate {
    pub bps: i64,
    pub label: String,
    pub re_bps: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMethodOption {
    pub code: String,
    pub active: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub business_name: String,
    pub db_path: String,
    pub data_dir: String,
    pub setup_complete: bool,
    pub session: Option<Session>,
}
