-- =====================================================================
-- CarniGest — Esquema de base de datos (SQLite, migración 1)
-- Todo el dinero en céntimos enteros (i64); las cantidades de peso en gramos.
-- Los registros fiscales y de auditoría son inmutables (triggers).
-- =====================================================================

CREATE TABLE IF NOT EXISTS settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS users (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  username        TEXT NOT NULL COLLATE NOCASE UNIQUE,
  full_name       TEXT NOT NULL DEFAULT '',
  role            TEXT NOT NULL CHECK (role IN ('ADMIN','ENCARGADO','CAJERO')),
  secret_hash     TEXT NOT NULL,
  secret_kind     TEXT NOT NULL DEFAULT 'PASSWORD' CHECK (secret_kind IN ('PASSWORD','PIN')),
  active          INTEGER NOT NULL DEFAULT 1,
  failed_attempts INTEGER NOT NULL DEFAULT 0,
  locked_until    INTEGER,
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS categories (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT NOT NULL UNIQUE,
  sort_order INTEGER NOT NULL DEFAULT 0,
  color      TEXT,
  active     INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS suppliers (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  name        TEXT NOT NULL,
  nif         TEXT,
  phone       TEXT,
  email       TEXT,
  address     TEXT,
  city        TEXT,
  postal_code TEXT,
  province    TEXT,
  notes       TEXT,
  active      INTEGER NOT NULL DEFAULT 1,
  created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS products (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  internal_code       TEXT NOT NULL UNIQUE,
  barcode             TEXT,
  name                TEXT NOT NULL,
  search_name         TEXT NOT NULL,
  category_id         INTEGER REFERENCES categories(id),
  sale_mode           TEXT NOT NULL CHECK (sale_mode IN ('WEIGHT','UNIT')),
  price_cents         INTEGER NOT NULL CHECK (price_cents >= 0),
  cost_cents          INTEGER NOT NULL DEFAULT 0,
  vat_bps             INTEGER NOT NULL DEFAULT 1000,
  min_stock           INTEGER NOT NULL DEFAULT 0,
  allergens           TEXT NOT NULL DEFAULT '',
  track_lots          INTEGER NOT NULL DEFAULT 0,
  shelf_life_days     INTEGER,
  default_supplier_id INTEGER REFERENCES suppliers(id),
  favorite            INTEGER NOT NULL DEFAULT 0,
  stock_qty           INTEGER NOT NULL DEFAULT 0,
  active              INTEGER NOT NULL DEFAULT 1,
  created_at          TEXT NOT NULL,
  updated_at          TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_products_search ON products(search_name);
CREATE INDEX IF NOT EXISTS idx_products_barcode ON products(barcode);
CREATE INDEX IF NOT EXISTS idx_products_active ON products(active, favorite);
CREATE INDEX IF NOT EXISTS idx_products_category ON products(category_id);

CREATE TABLE IF NOT EXISTS purchases (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  supplier_id     INTEGER NOT NULL REFERENCES suppliers(id),
  doc_number      TEXT NOT NULL DEFAULT '',
  purchase_date   TEXT NOT NULL,
  status          TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','RECEIVED','VOID')),
  total_cents     INTEGER NOT NULL DEFAULT 0,
  vat_total_cents INTEGER NOT NULL DEFAULT 0,
  re_total_cents  INTEGER NOT NULL DEFAULT 0,
  paid            INTEGER NOT NULL DEFAULT 0,
  payment_method  TEXT,
  notes           TEXT,
  user_id         INTEGER NOT NULL REFERENCES users(id),
  created_at      TEXT NOT NULL,
  received_at     TEXT,
  voided_at       TEXT
);

CREATE TABLE IF NOT EXISTS purchase_lines (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  purchase_id      INTEGER NOT NULL REFERENCES purchases(id),
  product_id       INTEGER NOT NULL REFERENCES products(id),
  qty              INTEGER NOT NULL CHECK (qty > 0),
  unit_cost_cents  INTEGER NOT NULL CHECK (unit_cost_cents >= 0),
  vat_bps          INTEGER NOT NULL DEFAULT 0,
  re_bps           INTEGER NOT NULL DEFAULT 0,
  line_total_cents INTEGER NOT NULL DEFAULT 0,
  lot_code         TEXT,
  expiry_date      TEXT,
  origin_json      TEXT,
  lot_id           INTEGER
);

CREATE INDEX IF NOT EXISTS idx_purchase_lines_purchase ON purchase_lines(purchase_id);

CREATE TABLE IF NOT EXISTS lots (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  product_id        INTEGER NOT NULL REFERENCES products(id),
  supplier_id       INTEGER REFERENCES suppliers(id),
  purchase_id       INTEGER REFERENCES purchases(id),
  purchase_line_id  INTEGER REFERENCES purchase_lines(id),
  code              TEXT NOT NULL,
  received_at       TEXT NOT NULL,
  expiry_date       TEXT,
  qty_initial       INTEGER NOT NULL,
  qty_remaining     INTEGER NOT NULL,
  cost_cents        INTEGER NOT NULL DEFAULT 0,
  birth_country     TEXT,
  rearing_country   TEXT,
  slaughter_country TEXT,
  slaughterhouse_no TEXT,
  cutting_plant_no  TEXT,
  slaughter_date    TEXT,
  packing_date      TEXT,
  created_at        TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_lots_product ON lots(product_id, expiry_date);
CREATE INDEX IF NOT EXISTS idx_lots_code ON lots(code);
CREATE INDEX IF NOT EXISTS idx_lots_purchase ON lots(purchase_id);

CREATE TABLE IF NOT EXISTS stock_movements (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  product_id INTEGER NOT NULL REFERENCES products(id),
  lot_id     INTEGER REFERENCES lots(id),
  user_id    INTEGER REFERENCES users(id),
  kind       TEXT NOT NULL CHECK (kind IN ('PURCHASE','SALE','RETURN','ADJUSTMENT','WASTE','INVENTORY','OPENING')),
  qty_delta  INTEGER NOT NULL,
  reason     TEXT,
  ref_type   TEXT,
  ref_id     INTEGER,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_stock_mov_product ON stock_movements(product_id, id);
CREATE INDEX IF NOT EXISTS idx_stock_mov_created ON stock_movements(created_at);

CREATE TABLE IF NOT EXISTS customers (
  id                 INTEGER PRIMARY KEY AUTOINCREMENT,
  name               TEXT NOT NULL,
  nif                TEXT,
  phone              TEXT,
  email              TEXT,
  address            TEXT,
  city               TEXT,
  postal_code        TEXT,
  province           TEXT,
  notes              TEXT,
  rgpd_consent       INTEGER NOT NULL DEFAULT 0,
  rgpd_consent_date  TEXT,
  credit_limit_cents INTEGER NOT NULL DEFAULT 0,
  balance_cents      INTEGER NOT NULL DEFAULT 0,
  active             INTEGER NOT NULL DEFAULT 1,
  anonymized_at      TEXT,
  created_at         TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_customers_name ON customers(name);

CREATE TABLE IF NOT EXISTS customer_ledger (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  customer_id  INTEGER NOT NULL REFERENCES customers(id),
  kind         TEXT NOT NULL CHECK (kind IN ('SALE','PAYMENT','ADJUSTMENT','REFUND')),
  amount_cents INTEGER NOT NULL,
  sale_id      INTEGER REFERENCES sales(id),
  method       TEXT,
  notes        TEXT,
  user_id      INTEGER REFERENCES users(id),
  created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ledger_customer ON customer_ledger(customer_id, id);

CREATE TABLE IF NOT EXISTS cash_sessions (
  id                 INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id            INTEGER NOT NULL REFERENCES users(id),
  opened_at          TEXT NOT NULL,
  opening_float_cents INTEGER NOT NULL,
  closed_at          TEXT,
  counted_cents      INTEGER,
  expected_cents     INTEGER,
  difference_cents   INTEGER,
  status             TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','CLOSED')),
  notes              TEXT
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_cash_one_open ON cash_sessions(status) WHERE status = 'OPEN';

CREATE TABLE IF NOT EXISTS cash_movements (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  session_id   INTEGER NOT NULL REFERENCES cash_sessions(id),
  user_id      INTEGER NOT NULL REFERENCES users(id),
  kind         TEXT NOT NULL CHECK (kind IN ('IN','OUT')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  reason       TEXT NOT NULL,
  created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cash_mov_session ON cash_movements(session_id, id);

CREATE TABLE IF NOT EXISTS sales (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  doc_type          TEXT NOT NULL CHECK (doc_type IN ('TICKET','INVOICE','CREDIT_NOTE')),
  series            TEXT NOT NULL,
  number            INTEGER NOT NULL,
  full_number       TEXT NOT NULL UNIQUE,
  customer_id       INTEGER REFERENCES customers(id),
  customer_name     TEXT,
  customer_nif      TEXT,
  customer_address  TEXT,
  customer_city     TEXT,
  customer_postal   TEXT,
  customer_province TEXT,
  user_id           INTEGER NOT NULL REFERENCES users(id),
  cash_session_id   INTEGER REFERENCES cash_sessions(id),
  original_sale_id  INTEGER REFERENCES sales(id),
  base_total_cents  INTEGER NOT NULL DEFAULT 0,
  vat_total_cents   INTEGER NOT NULL DEFAULT 0,
  total_cents       INTEGER NOT NULL DEFAULT 0,
  notes             TEXT,
  hash              TEXT NOT NULL,
  prev_hash         TEXT NOT NULL,
  created_at        TEXT NOT NULL,
  UNIQUE (series, number)
);

CREATE INDEX IF NOT EXISTS idx_sales_created ON sales(created_at);
CREATE INDEX IF NOT EXISTS idx_sales_customer ON sales(customer_id);
CREATE INDEX IF NOT EXISTS idx_sales_type ON sales(doc_type);

CREATE TABLE IF NOT EXISTS sale_lines (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  sale_id          INTEGER NOT NULL REFERENCES sales(id),
  product_id       INTEGER NOT NULL REFERENCES products(id),
  product_name     TEXT NOT NULL,
  sale_mode        TEXT NOT NULL,
  qty              INTEGER NOT NULL,
  unit_price_cents INTEGER NOT NULL,
  discount_bps     INTEGER NOT NULL DEFAULT 0,
  vat_bps          INTEGER NOT NULL,
  line_total_cents INTEGER NOT NULL,
  vat_base_cents   INTEGER NOT NULL,
  vat_amount_cents INTEGER NOT NULL,
  original_line_id INTEGER REFERENCES sale_lines(id)
);

CREATE INDEX IF NOT EXISTS idx_sale_lines_sale ON sale_lines(sale_id);
CREATE INDEX IF NOT EXISTS idx_sale_lines_product ON sale_lines(product_id);

CREATE TABLE IF NOT EXISTS sale_line_lots (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  sale_line_id INTEGER NOT NULL REFERENCES sale_lines(id),
  lot_id       INTEGER REFERENCES lots(id),
  lot_code     TEXT,
  qty          INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sale_line_lots_line ON sale_line_lots(sale_line_id);
CREATE INDEX IF NOT EXISTS idx_sale_line_lots_lot ON sale_line_lots(lot_id);

CREATE TABLE IF NOT EXISTS sale_payments (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  sale_id      INTEGER NOT NULL REFERENCES sales(id),
  method       TEXT NOT NULL,
  amount_cents INTEGER NOT NULL,
  created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sale_payments_sale ON sale_payments(sale_id);

CREATE TABLE IF NOT EXISTS parked_sales (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id     INTEGER NOT NULL REFERENCES users(id),
  label       TEXT NOT NULL,
  payload     TEXT NOT NULL,
  total_cents INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS expenses (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  expense_date     TEXT NOT NULL,
  concept          TEXT NOT NULL,
  category         TEXT NOT NULL,
  amount_cents     INTEGER NOT NULL,
  vat_bps          INTEGER NOT NULL DEFAULT 0,
  vat_amount_cents INTEGER NOT NULL DEFAULT 0,
  supplier_id      INTEGER REFERENCES suppliers(id),
  payment_method   TEXT,
  cash_movement_id INTEGER REFERENCES cash_movements(id),
  notes            TEXT,
  user_id          INTEGER NOT NULL REFERENCES users(id),
  created_at       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_expenses_date ON expenses(expense_date);

CREATE TABLE IF NOT EXISTS audit_logs (
  id        INTEGER PRIMARY KEY AUTOINCREMENT,
  at        TEXT NOT NULL,
  user_id   INTEGER,
  username  TEXT NOT NULL DEFAULT '',
  action    TEXT NOT NULL,
  entity    TEXT,
  entity_id TEXT,
  details   TEXT
);

CREATE INDEX IF NOT EXISTS idx_audit_at ON audit_logs(at);

CREATE TABLE IF NOT EXISTS counters (
  series     TEXT PRIMARY KEY,
  next_value INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS vat_rates (
  bps     INTEGER PRIMARY KEY,
  label   TEXT NOT NULL,
  re_bps  INTEGER NOT NULL DEFAULT 0,
  active  INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS payment_methods (
  code       TEXT PRIMARY KEY,
  active     INTEGER NOT NULL DEFAULT 1,
  sort_order INTEGER NOT NULL DEFAULT 0
);

-- ---------------------------------------------------------------------
-- Datos iniciales
-- ---------------------------------------------------------------------
INSERT OR IGNORE INTO counters (series, next_value) VALUES ('T', 1), ('F', 1), ('R', 1);
INSERT OR IGNORE INTO vat_rates (bps, label, re_bps, active) VALUES
  (0,    'Exento',           0,   1),
  (400,  'Superreducido 4%', 50,  1),
  (1000, 'Reducido 10%',     140, 1),
  (2100, 'General 21%',      520, 1);
INSERT OR IGNORE INTO payment_methods (code, active, sort_order) VALUES
  ('CASH', 1, 1), ('CARD', 1, 2), ('BIZUM', 1, 3);

-- ---------------------------------------------------------------------
-- Inmutabilidad (RN-11): documentos emitidos, movimientos y auditoría
-- ---------------------------------------------------------------------
CREATE TRIGGER IF NOT EXISTS trg_sales_no_update BEFORE UPDATE ON sales
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_sales_no_delete BEFORE DELETE ON sales
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_lines_no_update BEFORE UPDATE ON sale_lines
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_lines_no_delete BEFORE DELETE ON sale_lines
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_line_lots_no_update BEFORE UPDATE ON sale_line_lots
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_line_lots_no_delete BEFORE DELETE ON sale_line_lots
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_payments_no_update BEFORE UPDATE ON sale_payments
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_payments_no_delete BEFORE DELETE ON sale_payments
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_stock_no_update BEFORE UPDATE ON stock_movements
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_stock_no_delete BEFORE DELETE ON stock_movements
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_ledger_no_update BEFORE UPDATE ON customer_ledger
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_ledger_no_delete BEFORE DELETE ON customer_ledger
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_audit_no_update BEFORE UPDATE ON audit_logs
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_audit_no_delete BEFORE DELETE ON audit_logs
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_cash_no_delete BEFORE DELETE ON cash_sessions
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_cash_no_update_closed BEFORE UPDATE ON cash_sessions
WHEN OLD.status = 'CLOSED'
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_cash_mov_no_update BEFORE UPDATE ON cash_movements
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_cash_mov_no_delete BEFORE DELETE ON cash_movements
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_purchases_no_delete BEFORE DELETE ON purchases
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_purchases_no_update_received BEFORE UPDATE ON purchases
WHEN OLD.status = 'RECEIVED' AND NEW.status <> 'VOID'
BEGIN SELECT RAISE(ABORT, 'Una compra recibida no se puede modificar'); END;

CREATE TRIGGER IF NOT EXISTS trg_purchase_lines_no_delete BEFORE DELETE ON purchase_lines
WHEN (SELECT status FROM purchases WHERE id = OLD.purchase_id) <> 'DRAFT'
BEGIN SELECT RAISE(ABORT, 'Registro inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_purchase_lines_no_update BEFORE UPDATE ON purchase_lines
WHEN (SELECT status FROM purchases WHERE id = OLD.purchase_id) <> 'DRAFT'
BEGIN SELECT RAISE(ABORT, 'Una compra recibida no se puede modificar'); END;
