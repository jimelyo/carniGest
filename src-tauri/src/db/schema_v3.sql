-- CarniGest · Migración 3: borradores de factura editables
-- Las facturas emitidas siguen siendo inmutables; solo los borradores se editan.

CREATE TABLE IF NOT EXISTS invoice_drafts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    customer_id INTEGER NOT NULL REFERENCES customers(id),
    payment_method TEXT NOT NULL DEFAULT 'CASH',
    notes TEXT,
    lines_json TEXT NOT NULL,
    total_cents INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    created_by INTEGER REFERENCES users(id)
);

CREATE INDEX IF NOT EXISTS idx_invoice_drafts_updated ON invoice_drafts(updated_at);
