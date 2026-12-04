-- CarniGest · Migración 2: registros fiscales VERI*FACTU
-- Cada documento (ticket, factura o abono) genera un registro de facturación
-- encadenado con la huella SHA-256 definida por la AEAT.

CREATE TABLE IF NOT EXISTS fiscal_records (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_id INTEGER NOT NULL UNIQUE REFERENCES sales(id),
    record_type TEXT NOT NULL CHECK (record_type IN ('ALTA', 'ANULACION')),
    id_emisor TEXT NOT NULL,
    num_serie TEXT NOT NULL,
    fecha_expedicion TEXT NOT NULL,
    tipo_factura TEXT NOT NULL,
    cuota_total_cents INTEGER NOT NULL,
    importe_total_cents INTEGER NOT NULL,
    huella_anterior TEXT NOT NULL,
    huella TEXT NOT NULL,
    fecha_hora_gen TEXT NOT NULL,
    qr_url TEXT NOT NULL,
    xml TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_fiscal_records_serie ON fiscal_records(num_serie);
CREATE INDEX IF NOT EXISTS idx_fiscal_records_created ON fiscal_records(created_at);

CREATE TRIGGER IF NOT EXISTS trg_fiscal_records_no_update
BEFORE UPDATE ON fiscal_records
BEGIN
    SELECT RAISE(ABORT, 'Registro fiscal inmutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_fiscal_records_no_delete
BEFORE DELETE ON fiscal_records
BEGIN
    SELECT RAISE(ABORT, 'Registro fiscal inmutable');
END;

-- Estado de envío por registro (la tabla de registros permanece inmutable).
CREATE TABLE IF NOT EXISTS verifactu_record_status (
    record_id INTEGER PRIMARY KEY REFERENCES fiscal_records(id),
    status TEXT NOT NULL,
    code TEXT,
    message TEXT,
    csv TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS verifactu_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    record_count INTEGER NOT NULL,
    status TEXT NOT NULL,
    csv TEXT,
    response_xml TEXT,
    error TEXT
);

CREATE INDEX IF NOT EXISTS idx_verifactu_attempts_created ON verifactu_attempts(created_at);
