// Única puerta entre la interfaz y el núcleo Rust (regla de oro nº 1).
// El frontend nunca accede a SQLite ni al sistema de archivos.

const internals = window.__TAURI_INTERNALS__;
const legacy = window.__TAURI__;

export class ApiError extends Error {
  constructor(message, code = "error") {
    super(message);
    this.name = "ApiError";
    this.code = code;
  }
}

function invoke(command, args = {}) {
  if (internals?.invoke) {
    return internals.invoke(command, args);
  }
  if (legacy?.core?.invoke) {
    return legacy.core.invoke(command, args);
  }
  return Promise.reject(
    new ApiError("No se pudo conectar con el núcleo de la aplicación.", "bridge"),
  );
}

function normalizeError(error) {
  if (error instanceof ApiError) return error;
  if (error && typeof error === "object") {
    const message = error.message || error.error || JSON.stringify(error);
    return new ApiError(message, error.code || "error");
  }
  const text = String(error ?? "");
  // Errores internos de Tauri: se evita mostrar detalles técnicos al usuario.
  if (text.includes("SQLITE") || text.includes("panicked")) {
    return new ApiError("Se ha producido un error interno. Inténtalo de nuevo.", "internal");
  }
  return new ApiError(text || "Se ha producido un error inesperado.", "error");
}

export async function call(command, args = {}) {
  try {
    return await invoke(command, args);
  } catch (error) {
    const normalized = normalizeError(error);
    if (normalized.code === "database" || normalized.code === "internal") {
      console.error(`[${command}]`, error);
    }
    throw normalized;
  }
}

// Azúcar para llamadas frecuentes.
export const api = {
  call,
  needsSetup: () => call("needs_setup"),
  completeSetup: (input) => call("complete_setup", { input }),
  login: (username, secret) => call("login", { username, secret }),
  logout: () => call("logout"),
  session: () => call("current_session"),
  changeSecret: (current, newSecret, kind) =>
    call("change_secret", { current, newSecret, kind }),
  appInfo: () => call("app_info"),
  switchByPin: (pin) => call("switch_user_by_pin", { pin }),

  settings: () => call("get_settings"),
  saveSettings: (patch) => call("update_settings", { patch }),
  checkUpdate: () => call("check_update"),
  installUpdate: () => call("install_update"),

  users: () => call("list_users"),
  createUser: (input) => call("create_user", { input }),
  updateUser: (input) => call("update_user", { input }),
  resetUserSecret: (userId, secret, kind) =>
    call("reset_user_secret", { userId, secret, kind }),
  cashierOptions: () => call("cashier_options"),
  vatRates: () => call("list_vat_rates"),
  paymentMethods: () => call("list_payment_methods"),
  saveVatRate: (bps, label, reBps, active) =>
    call("save_vat_rate", { bps, label, reBps, active }),
  addVatRate: (bps, label, reBps) => call("add_vat_rate", { bps, label, reBps }),
  setPaymentMethodActive: (code, active) =>
    call("set_payment_method_active", { code, active }),

  categories: () => call("list_categories"),
  saveCategory: (input) => call("save_category", { input }),
  deleteCategory: (id) => call("delete_category", { id }),
  products: (filter) => call("list_products", { filter }),
  product: (id) => call("get_product", { id }),
  saveProduct: (input) => call("save_product", { input }),
  setProductActive: (productId, active) =>
    call("set_product_active", { productId, active }),
  setProductFavorite: (productId, favorite) =>
    call("set_product_favorite", { productId, favorite }),
  computeMargin: (priceCents, costCents, vatBps) =>
    call("compute_margin", { priceCents, costCents, vatBps }),
  posProducts: () => call("pos_products"),
  importProducts: (path) => call("import_products_csv", { path }),
  exportProducts: (path) => call("export_products_csv", { path }),

  suppliers: (search) => call("list_suppliers", { search }),
  saveSupplier: (input) => call("save_supplier", { input }),
  supplierSummary: (supplierId, from, to) =>
    call("supplier_summary", { supplierId, from, to }),
  pendingPurchases: () => call("pending_purchases"),
  markPurchasePaid: (purchaseId, paid) =>
    call("mark_purchase_paid", { purchaseId, paid }),

  purchases: (filter) => call("list_purchases", { filter }),
  purchase: (id) => call("get_purchase", { id }),
  createPurchase: (input) => call("create_purchase", { input }),
  previewPurchase: (input) => call("preview_purchase", { input }),
  updatePurchase: (id, input) => call("update_purchase", { id, input }),
  receivePurchase: (id) => call("receive_purchase", { id }),
  voidPurchase: (id) => call("void_purchase", { id }),

  previewSale: (input) => call("preview_sale", { input }),
  createSale: (input) => call("create_sale", { input }),
  creditNote: (input) => call("credit_note", { input }),
  convertTicket: (saleId, customerId) =>
    call("convert_ticket_to_invoice", { saleId, customerId }),
  sale: (id) => call("get_sale", { id }),
  lastSale: () => call("last_sale"),
  findSaleByNumber: (fullNumber) => call("find_sale_by_number", { fullNumber }),
  salesOfDay: (date) => call("sales_of_day", { date }),
  verifyChain: () => call("verify_document_chain"),

  invoices: (filter) => call("list_invoices", { filter }),
  invoice: (id) => call("get_invoice", { id }),
  invoiceDrafts: () => call("list_invoice_drafts"),
  saveInvoiceDraft: (input) => call("save_invoice_draft", { input }),
  deleteInvoiceDraft: (id) => call("delete_invoice_draft", { id }),
  issueInvoiceDraft: (id) => call("issue_invoice_draft", { id }),
  convertibleTickets: (date) => call("convertible_tickets", { date }),
  parkSale: (label, payload, totalCents) =>
    call("park_sale", { label, payload, totalCents }),
  parkedSales: () => call("parked_sales"),
  resumeParked: (id) => call("resume_parked", { id }),
  deleteParked: (id) => call("delete_parked", { id }),

  cashStatus: () => call("cash_status"),
  openCash: (openingFloatCents) => call("open_cash", { openingFloatCents }),
  closeCash: (countedCents, notes) => call("close_cash", { countedCents, notes }),
  cashMovements: (sessionId) => call("cash_movements", { sessionId }),
  addCashMovement: (kind, amountCents, reason) =>
    call("add_cash_movement", { kind, amountCents, reason }),
  cashClosures: () => call("cash_closures"),
  zReport: (sessionId) => call("z_report", { sessionId }),

  stock: (filter) => call("list_stock", { filter }),
  lowStock: () => call("low_stock"),
  stockValuation: () => call("stock_valuation"),
  adjustStock: (productId, newQty, reason) =>
    call("adjust_stock", { productId, newQty, reason }),
  registerWaste: (productId, qty, reason, lotId) =>
    call("register_waste", { productId, qty, reason, lotId }),
  stockMovements: (productId, limit) => call("stock_movements", { productId, limit }),
  inventorySheet: (categoryId) => call("inventory_sheet", { categoryId }),
  confirmInventory: (counts) => call("confirm_inventory", { counts }),
  lots: (productId, availableOnly) =>
    call("list_lots", { productId, availableOnly }),
  expiringLots: (days) => call("expiring_lots", { days }),

  customers: (search, onlyDebt) => call("list_customers", { search, onlyDebt }),
  customer: (id) => call("get_customer", { id }),
  saveCustomer: (input) => call("save_customer", { input }),
  setCreditLimit: (customerId, limitCents) =>
    call("set_credit_limit", { customerId, limitCents }),
  customerLedger: (customerId) => call("customer_ledger", { customerId }),
  customerPayment: (customerId, amountCents, method, notes) =>
    call("register_customer_payment", { customerId, amountCents, method, notes }),
  anonymizeCustomer: (customerId) => call("anonymize_customer", { customerId }),
  customerPurchases: (customerId) => call("customer_purchases", { customerId }),
  receivables: () => call("receivables"),
  exportCustomerData: (path, customerId) =>
    call("export_customer_data", { path, customerId }),

  expenses: (from, to, category) => call("list_expenses", { from, to, category }),
  saveExpense: (input) => call("save_expense", { input }),
  deleteExpense: (id) => call("delete_expense", { id }),

  dashboard: () => call("dashboard"),
  reportSales: (from, to, group) => call("report_sales", { from, to, group }),
  reportProducts: (from, to) => call("report_products", { from, to }),
  reportCategories: (from, to) => call("report_categories", { from, to }),
  reportPayments: (from, to) => call("report_payments", { from, to }),
  reportVat: (from, to) => call("report_vat", { from, to }),
  reportMargin: (from, to) => call("report_margin", { from, to }),
  reportWaste: (from, to) => call("report_waste", { from, to }),
  reportStock: () => call("report_stock"),
  reportPayables: () => call("report_payables"),

  traceForward: (lotId) => call("trace_forward", { lotId }),
  traceBackward: (saleId) => call("trace_backward", { saleId }),
  searchLots: (term) => call("search_lots", { term }),

  audit: (filter) => call("list_audit", { filter }),
  backupNow: (directory) => call("backup_now", { directory }),
  backups: () => call("list_backups"),
  restoreBackup: (path) => call("restore_backup", { path }),
  resetAllData: () => call("reset_all_data"),
  backupStatus: () => call("backup_status"),
  exportCsv: (path, headers, rows) => call("export_csv", { path, headers, rows }),

  verifactuStatus: () => call("verifactu_status"),
  verifactuSettings: () => call("verifactu_settings"),
  saveVerifactuSettings: (input) => call("verifactu_save_settings", { input }),
  verifactuRecords: (limit) => call("verifactu_records", { limit }),
  verifactuQr: (saleId) => call("verifactu_qr_svg", { saleId }),
  verifactuXml: (saleId) => call("verifactu_xml", { saleId }),
  verifactuSend: (certPassword) => call("verifactu_send", { certPassword }),
  verifactuExportXml: (path) => call("verifactu_export_xml", { path }),
  verifactuVerifyChain: () => call("verifactu_verify_chain"),

  pickSave: (defaultName, filters) => call("pick_save_file", { defaultName, filters }),
  pickOpen: (filters) => call("pick_open_file", { filters }),
  pickFolder: () => call("pick_folder"),
};
