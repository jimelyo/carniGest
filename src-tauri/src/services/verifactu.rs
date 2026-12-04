//! VERI*FACTU: registros de facturación, huella encadenada, código QR y envío
//! a la AEAT según el Real Decreto 1007/2023 y la Orden HAC/1177/2024.
//!
//! La huella se calcula con el algoritmo oficial (SHA-256 sobre los campos
//! separados por `&`, en mayúsculas). El XML sigue los esquemas
//! `SuministroLR.xsd` y `SuministroInformacion.xsd` de la AEAT.

use std::time::Duration;

use chrono::{Local, SecondsFormat};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Role, Sale, Session};

const NS_INFO: &str = "https://www2.agenciatributaria.gob.es/static_files/common/internet/dep/aplicaciones/es/aeat/tike/cont/ws/SuministroInformacion.xsd";
const NS_LR: &str = "https://www2.agenciatributaria.gob.es/static_files/common/internet/dep/aplicaciones/es/aeat/tike/cont/ws/SuministroLR.xsd";
const NS_SOAP: &str = "http://schemas.xmlsoap.org/soap/envelope/";

const QR_TEST: &str = "https://prewww2.aeat.es/wlpl/TIKE-CONT/ValidarQR";
const QR_PROD: &str = "https://www2.agenciatributaria.gob.es/wlpl/TIKE-CONT/ValidarQR";
const SUBMIT_TEST: &str = "https://prewww1.aeat.es/wlpl/TIKE-CONT/ws/SistemaFacturacion/VerifactuSOAP";
const SUBMIT_PROD: &str =
    "https://www1.agenciatributaria.gob.es/wlpl/TIKE-CONT/ws/SistemaFacturacion/VerifactuSOAP";

// ---------------------------------------------------------------------------
// Ajustes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifactuSettings {
    pub enabled: bool,
    pub environment: String,
    pub nif: String,
    pub business_name: String,
    pub cert_path: String,
    pub cert_type: String,
    pub software_nif: String,
    pub software_name: String,
    pub software_id: String,
    pub software_version: String,
    pub install_id: String,
    pub declaration_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifactuSettingsInput {
    pub enabled: bool,
    pub environment: String,
    pub nif: String,
    pub cert_path: String,
    pub cert_type: String,
    pub software_nif: String,
    pub software_name: String,
    pub software_id: String,
    pub software_version: String,
    #[serde(default)]
    pub accept_declaration: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiscalRecord {
    pub id: i64,
    pub sale_id: i64,
    pub num_serie: String,
    pub fecha_expedicion: String,
    pub tipo_factura: String,
    pub cuota_total_cents: i64,
    pub importe_total_cents: i64,
    pub huella: String,
    pub huella_anterior: String,
    pub fecha_hora_gen: String,
    pub qr_url: String,
    pub status: String,
    pub status_code: Option<String>,
    pub status_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifactuStatus {
    pub enabled: bool,
    pub environment: String,
    pub nif: String,
    pub total: i64,
    pub pending: i64,
    pub accepted: i64,
    pub rejected: i64,
    pub last_send_at: String,
    pub wait_seconds: i64,
    pub declaration_at: String,
    pub install_id: String,
    pub last_attempt: Option<AttemptInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptInfo {
    pub created_at: String,
    pub status: String,
    pub csv: Option<String>,
    pub record_count: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainCheck {
    pub ok: bool,
    pub total: i64,
    pub broken_at: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendLine {
    pub num_serie: String,
    pub status: String,
    pub code: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendResult {
    pub status: String,
    pub csv: Option<String>,
    pub message: String,
    pub accepted: i64,
    pub rejected: i64,
    pub lines: Vec<SendLine>,
}

fn setting(conn: &Connection, key: &str, default: &str) -> String {
    db::get_setting_or(conn, key, default)
}

pub fn ensure_install_id(conn: &Connection) -> AppResult<String> {
    let existing = db::get_setting(conn, "verifactu_install_id").unwrap_or_default();
    if !existing.is_empty() {
        return Ok(existing);
    }
    let id = format!("CG-{:08X}{:08X}", rand::random::<u32>(), rand::random::<u32>());
    db::set_setting(conn, "verifactu_install_id", &id)?;
    Ok(id)
}

pub fn load_settings(conn: &Connection) -> AppResult<VerifactuSettings> {
    let configured_nif = setting(conn, "verifactu_nif", "");
    let nif = if configured_nif.is_empty() {
        setting(conn, "nif", "")
    } else {
        configured_nif
    };
    Ok(VerifactuSettings {
        enabled: db::get_bool_setting(conn, "verifactu_enabled", true),
        environment: setting(conn, "verifactu_environment", "test"),
        nif,
        business_name: setting(conn, "business_name", ""),
        cert_path: setting(conn, "verifactu_cert_path", ""),
        cert_type: setting(conn, "verifactu_cert_type", "personal"),
        software_nif: setting(conn, "verifactu_software_nif", ""),
        software_name: setting(conn, "verifactu_software_name", "CarniGest"),
        software_id: setting(conn, "verifactu_software_id", "CG"),
        software_version: setting(conn, "verifactu_software_version", "1.0.0"),
        install_id: setting(conn, "verifactu_install_id", ""),
        declaration_at: setting(conn, "verifactu_declaration_at", ""),
    })
}

pub fn save_settings(
    conn: &Connection,
    session: &Session,
    input: &VerifactuSettingsInput,
) -> AppResult<VerifactuSettings> {
    if !["test", "production"].contains(&input.environment.as_str()) {
        return Err(AppError::Message("Entorno de Veri*Factu no válido.".into()));
    }
    if !["personal", "entity"].contains(&input.cert_type.as_str()) {
        return Err(AppError::Message("Tipo de certificado no válido.".into()));
    }
    let nif = input.nif.trim().to_uppercase();
    if !nif.is_empty() {
        if !crate::services::validation::validate_spanish_id(&nif) {
            return Err(AppError::Message(
                "El NIF de Veri*Factu no es válido.".into(),
            ));
        }
    }
    let software_id = input.software_id.trim();
    if software_id.is_empty() || software_id.len() > 2 {
        return Err(AppError::Message(
            "El identificador del sistema informático debe tener 1 o 2 caracteres.".into(),
        ));
    }
    let declaration = setting(conn, "verifactu_declaration_at", "");
    if input.enabled && declaration.is_empty() && !input.accept_declaration {
        return Err(AppError::Message(
            "Debes aceptar la declaración responsable de Veri*Factu antes de activarlo.".into(),
        ));
    }
    let issued: i64 =
        conn.query_row("SELECT COUNT(*) FROM fiscal_records", [], |r| r.get(0))?;
    if issued > 0 {
        if !input.enabled {
            return Err(AppError::Message(
                "Ya hay registros Veri*Factu: no puedes desactivar el sistema.".into(),
            ));
        }
        let current_env = setting(conn, "verifactu_environment", "test");
        if current_env != input.environment {
            return Err(AppError::Message(
                "No puedes cambiar de entorno con registros ya emitidos. Instala la aplicación en un equipo limpio para pasar a producción.".into(),
            ));
        }
    }
    let values = [
        ("verifactu_enabled", if input.enabled { "1" } else { "0" }),
        ("verifactu_environment", input.environment.as_str()),
        ("verifactu_nif", &nif),
        ("verifactu_cert_path", input.cert_path.trim()),
        ("verifactu_cert_type", input.cert_type.as_str()),
        ("verifactu_software_nif", input.software_nif.trim()),
        ("verifactu_software_name", input.software_name.trim()),
        ("verifactu_software_id", software_id),
        ("verifactu_software_version", input.software_version.trim()),
    ];
    for (key, value) in values {
        db::set_setting(conn, key, value)?;
    }
    if input.accept_declaration && declaration.is_empty() {
        db::set_setting(conn, "verifactu_declaration_at", &db::now_iso())?;
    }
    ensure_install_id(conn)?;
    db::audit(
        conn,
        Some(session),
        "VERIFACTU_SETTINGS",
        Some("settings"),
        None,
        Some(&format!(
            "activado={} · entorno={} · certificado={}",
            input.enabled, input.environment, input.cert_path
        )),
    )?;
    load_settings(conn)
}

// ---------------------------------------------------------------------------
// Huella y QR
// ---------------------------------------------------------------------------

fn strip_spaces(value: &str) -> String {
    value.replace(' ', "")
}

/// Huella oficial de un registro de alta (AEAT, SHA-256 en mayúsculas).
#[allow(clippy::too_many_arguments)]
pub fn hash_alta(
    id_emisor: &str,
    num_serie: &str,
    fecha_expedicion: &str,
    tipo_factura: &str,
    cuota_total: &str,
    importe_total: &str,
    huella_anterior: &str,
    fecha_hora_gen: &str,
) -> String {
    let payload = format!(
        "IDEmisorFactura={}&NumSerieFactura={}&FechaExpedicionFactura={}&TipoFactura={}&CuotaTotal={}&ImporteTotal={}&Huella={}&FechaHoraHusoGenRegistro={}",
        strip_spaces(id_emisor),
        strip_spaces(num_serie),
        strip_spaces(fecha_expedicion),
        strip_spaces(tipo_factura),
        strip_spaces(cuota_total),
        strip_spaces(importe_total),
        strip_spaces(huella_anterior),
        strip_spaces(fecha_hora_gen),
    );
    let digest = Sha256::digest(payload.as_bytes());
    hex::encode_upper(digest)
}

/// Huella de un registro de anulación.
pub fn hash_anulacion(
    id_emisor_anulada: &str,
    num_serie_anulada: &str,
    fecha_anulada: &str,
    huella_anterior: &str,
    fecha_hora_gen: &str,
) -> String {
    let payload = format!(
        "IDEmisorFacturaAnulada={}&NumSerieFacturaAnulada={}&FechaExpedicionFacturaAnulada={}&Huella={}&FechaHoraHusoGenRegistro={}",
        strip_spaces(id_emisor_anulada),
        strip_spaces(num_serie_anulada),
        strip_spaces(fecha_anulada),
        strip_spaces(huella_anterior),
        strip_spaces(fecha_hora_gen),
    );
    let digest = Sha256::digest(payload.as_bytes());
    hex::encode_upper(digest)
}

fn url_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// URL del servicio de cotejo que se codifica en el QR de la factura.
pub fn qr_url(nif: &str, num_serie: &str, fecha: &str, importe: &str, environment: &str) -> String {
    let base = if environment == "production" { QR_PROD } else { QR_TEST };
    format!(
        "{base}?nif={}&numserie={}&fecha={}&importe={}",
        url_encode(nif),
        url_encode(num_serie),
        url_encode(fecha),
        url_encode(importe)
    )
}

pub fn qr_svg(conn: &Connection, sale_id: i64) -> AppResult<String> {
    let url: String = conn
        .query_row(
            "SELECT qr_url FROM fiscal_records WHERE sale_id = ?1",
            [sale_id],
            |r| r.get(0),
        )
        .map_err(|_| {
            AppError::Message("Este documento no tiene registro Veri*Factu.".into())
        })?;
    let code = qrcode::QrCode::new(url.as_bytes())
        .map_err(|e| AppError::Internal(format!("No se pudo generar el QR: {e}")))?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(180, 180)
        .dark_color(qrcode::render::svg::Color("#000000"))
        .light_color(qrcode::render::svg::Color("#FFFFFF"))
        .build())
}

// ---------------------------------------------------------------------------
// Utilidades de formato
// ---------------------------------------------------------------------------

fn format_amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn format_rate(bps: i64) -> String {
    let whole = bps / 100;
    let frac = bps % 100;
    if frac == 0 {
        whole.to_string()
    } else if frac % 10 == 0 {
        format!("{whole}.{}", frac / 10)
    } else {
        format!("{whole}.{frac:02}")
    }
}

fn ddmmyyyy(iso: &str) -> String {
    let date = iso.get(0..10).unwrap_or(iso);
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() == 3 {
        format!("{}-{}-{}", parts[2], parts[1], parts[0])
    } else {
        date.to_string()
    }
}

fn truncate(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn el(name: &str, value: &str) -> String {
    format!("<sum1:{name}>{}</sum1:{name}>", escape_xml(value))
}


// ---------------------------------------------------------------------------
// Registro de facturación
// ---------------------------------------------------------------------------

struct Previous {
    id_emisor: String,
    num_serie: String,
    fecha: String,
    huella: String,
}

fn previous(conn: &Connection) -> AppResult<Option<Previous>> {
    conn.query_row(
        "SELECT id_emisor, num_serie, fecha_expedicion, huella
         FROM fiscal_records ORDER BY id DESC LIMIT 1",
        [],
        |r| {
            Ok(Previous {
                id_emisor: r.get(0)?,
                num_serie: r.get(1)?,
                fecha: r.get(2)?,
                huella: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(AppError::from)
}

struct OriginalRef {
    num_serie: String,
    fecha: String,
    doc_type: String,
}

fn original_ref(conn: &Connection, sale: &Sale) -> AppResult<Option<OriginalRef>> {
    let Some(id) = sale.original_sale_id else {
        return Ok(None);
    };
    conn.query_row(
        "SELECT full_number, created_at, doc_type FROM sales WHERE id = ?1",
        [id],
        |r| {
            let full: String = r.get(0)?;
            let created: String = r.get(1)?;
            let doc_type: String = r.get(2)?;
            Ok(OriginalRef {
                num_serie: full,
                fecha: ddmmyyyy(&created),
                doc_type,
            })
        },
    )
    .optional()
    .map_err(AppError::from)
}

fn tipo_factura(sale: &Sale, original: Option<&OriginalRef>) -> &'static str {
    match sale.doc_type.as_str() {
        "INVOICE" => "F1",
        "CREDIT_NOTE" => match original.map(|o| o.doc_type.as_str()) {
            Some("INVOICE") => "R1",
            _ => "R5",
        },
        _ => "F2",
    }
}

fn descripcion(sale: &Sale) -> String {
    let label = match sale.doc_type.as_str() {
        "INVOICE" => "Factura",
        "CREDIT_NOTE" => "Abono",
        _ => "Ticket",
    };
    let mut text = format!("{label} {}", sale.full_number);
    if let Some(origin) = &sale.original_full_number {
        text.push_str(&format!(" de {origin}"));
    }
    text
}

fn build_xml(
    settings: &VerifactuSettings,
    sale: &Sale,
    original: Option<&OriginalRef>,
    prev: Option<&Previous>,
    fecha: &str,
    timestamp: &str,
    huella: &str,
) -> String {
    let nif = settings.nif.clone();
    let emisor_name = if settings.business_name.is_empty() {
        "Mi Carnicería".to_string()
    } else {
        settings.business_name.clone()
    };
    let tipo = tipo_factura(sale, original);
    let cuota = format_amount(sale.vat_total_cents);
    let importe = format_amount(sale.total_cents);

    let mut xml = String::new();
    xml.push_str(&format!(
        "<sum1:RegistroAlta xmlns:sum1=\"{NS_INFO}\">"
    ));
    xml.push_str(&el("IDVersion", "1.0"));
    xml.push_str("<sum1:IDFactura>");
    xml.push_str(&el("IDEmisorFactura", &nif));
    xml.push_str(&el("NumSerieFactura", &sale.full_number));
    xml.push_str(&el("FechaExpedicionFactura", fecha));
    xml.push_str("</sum1:IDFactura>");
    xml.push_str(&el("NombreRazonEmisor", &truncate(&emisor_name, 120)));
    xml.push_str(&el("TipoFactura", tipo));
    if sale.doc_type == "CREDIT_NOTE" {
        xml.push_str(&el("TipoRectificativa", "I"));
        if let Some(origin) = original {
            xml.push_str("<sum1:FacturasRectificadas>");
            xml.push_str("<sum1:IDFacturaRectificada>");
            xml.push_str(&el("IDEmisorFactura", &nif));
            xml.push_str(&el("NumSerieFactura", &origin.num_serie));
            xml.push_str(&el("FechaExpedicionFactura", &origin.fecha));
            xml.push_str("</sum1:IDFacturaRectificada>");
            xml.push_str("</sum1:FacturasRectificadas>");
            xml.push_str("<sum1:ImporteRectificacion>");
            xml.push_str(&el("BaseRectificada", &format_amount(sale.base_total_cents)));
            xml.push_str(&el("CuotaRectificada", &cuota));
            xml.push_str("</sum1:ImporteRectificacion>");
        }
    }
    xml.push_str(&el("DescripcionOperacion", &truncate(&descripcion(sale), 500)));
    if sale.customer_nif.is_some() && sale.customer_name.is_some() {
        xml.push_str("<sum1:Destinatarios><sum1:IDDestinatario>");
        xml.push_str(&el(
            "NombreRazon",
            &truncate(sale.customer_name.as_deref().unwrap_or(""), 120),
        ));
        xml.push_str(&el("NIF", sale.customer_nif.as_deref().unwrap_or("")));
        xml.push_str("</sum1:IDDestinatario></sum1:Destinatarios>");
    } else if sale.doc_type != "INVOICE" {
        xml.push_str(&el("FacturaSinIdentifDestinatarioArt61d", "S"));
    }
    xml.push_str("<sum1:Desglose>");
    if sale.taxes.is_empty() {
        xml.push_str("<sum1:DetalleDesglose>");
        xml.push_str(&el("Impuesto", "01"));
        xml.push_str(&el("ClaveRegimen", "01"));
        xml.push_str(&el("CalificacionOperacion", "S1"));
        xml.push_str(&el("TipoImpositivo", "0"));
        xml.push_str(&el("BaseImponibleOimporteNoSujeto", &format_amount(sale.base_total_cents)));
        xml.push_str(&el("CuotaRepercutida", "0.00"));
        xml.push_str("</sum1:DetalleDesglose>");
    } else {
        for tax in &sale.taxes {
            xml.push_str("<sum1:DetalleDesglose>");
            xml.push_str(&el("Impuesto", "01"));
            xml.push_str(&el("ClaveRegimen", "01"));
            xml.push_str(&el("CalificacionOperacion", "S1"));
            xml.push_str(&el("TipoImpositivo", &format_rate(tax.vat_bps)));
            xml.push_str(&el(
                "BaseImponibleOimporteNoSujeto",
                &format_amount(tax.base_cents),
            ));
            xml.push_str(&el("CuotaRepercutida", &format_amount(tax.vat_cents)));
            xml.push_str("</sum1:DetalleDesglose>");
        }
    }
    xml.push_str("</sum1:Desglose>");
    xml.push_str(&el("CuotaTotal", &cuota));
    xml.push_str(&el("ImporteTotal", &importe));
    xml.push_str("<sum1:Encadenamiento>");
    match prev {
        Some(previous) => {
            xml.push_str("<sum1:RegistroAnterior>");
            xml.push_str(&el("IDEmisorFactura", &previous.id_emisor));
            xml.push_str(&el("NumSerieFactura", &previous.num_serie));
            xml.push_str(&el("FechaExpedicionFactura", &previous.fecha));
            xml.push_str(&el("Huella", &previous.huella));
            xml.push_str("</sum1:RegistroAnterior>");
        }
        None => xml.push_str(&el("PrimerRegistro", "S")),
    }
    xml.push_str("</sum1:Encadenamiento>");
    xml.push_str("<sum1:SistemaInformatico>");
    let producer_nif = if settings.software_nif.is_empty() {
        nif.clone()
    } else {
        settings.software_nif.clone()
    };
    xml.push_str(&el("NombreRazon", &truncate(&emisor_name, 120)));
    xml.push_str(&el("NIF", &producer_nif));
    xml.push_str(&el("NombreSistemaInformatico", &settings.software_name));
    xml.push_str(&el("IdSistemaInformatico", &settings.software_id));
    xml.push_str(&el("Version", &settings.software_version));
    xml.push_str(&el("NumeroInstalacion", &settings.install_id));
    xml.push_str(&el("TipoUsoPosibleSoloVerifactu", "S"));
    xml.push_str(&el("TipoUsoPosibleMultiOT", "N"));
    xml.push_str(&el("IndicadorMultiplesOT", "N"));
    xml.push_str("</sum1:SistemaInformatico>");
    xml.push_str(&el("FechaHoraHusoGenRegistro", timestamp));
    xml.push_str(&el("TipoHuella", "01"));
    xml.push_str(&el("Huella", huella));
    xml.push_str("</sum1:RegistroAlta>");
    xml
}

pub fn register_sale(conn: &Connection, sale: &Sale) -> AppResult<()> {
    if !db::get_bool_setting(conn, "verifactu_enabled", true) {
        return Ok(());
    }
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM fiscal_records WHERE sale_id = ?1)",
            [sale.id],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if exists {
        return Ok(());
    }
    let settings = load_settings(conn)?;
    let nif = if settings.nif.is_empty() {
        db::get_setting_or(conn, "nif", "")
    } else {
        settings.nif.clone()
    };
    if nif.trim().is_empty() {
        return Err(AppError::Message(
            "Para emitir documentos Veri*Factu configura el NIF del negocio.".into(),
        ));
    }
    let settings = VerifactuSettings {
        nif: nif.clone(),
        install_id: ensure_install_id(conn)?,
        business_name: if settings.business_name.is_empty() {
            db::get_setting_or(conn, "business_name", "Mi Carnicería")
        } else {
            settings.business_name
        },
        ..settings
    };
    let prev = previous(conn)?;
    let original = original_ref(conn, sale)?;
    let fecha = ddmmyyyy(&sale.created_at);
    let timestamp = Local::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let tipo = tipo_factura(sale, original.as_ref());
    let cuota = format_amount(sale.vat_total_cents);
    let importe = format_amount(sale.total_cents);
    let huella_anterior = prev.as_ref().map(|p| p.huella.clone()).unwrap_or_default();
    let huella = hash_alta(
        &nif,
        &sale.full_number,
        &fecha,
        tipo,
        &cuota,
        &importe,
        &huella_anterior,
        &timestamp,
    );
    let xml = build_xml(
        &settings,
        sale,
        original.as_ref(),
        prev.as_ref(),
        &fecha,
        &timestamp,
        &huella,
    );
    let qr = qr_url(
        &nif,
        &sale.full_number,
        &fecha,
        &importe,
        &settings.environment,
    );
    conn.execute(
        "INSERT INTO fiscal_records
         (sale_id, record_type, id_emisor, num_serie, fecha_expedicion, tipo_factura,
          cuota_total_cents, importe_total_cents, huella_anterior, huella,
          fecha_hora_gen, qr_url, xml, created_at)
         VALUES (?1, 'ALTA', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            sale.id,
            nif,
            sale.full_number,
            fecha,
            tipo,
            sale.vat_total_cents,
            sale.total_cents,
            huella_anterior,
            huella,
            timestamp,
            qr,
            xml,
            db::now_iso()
        ],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Consultas
// ---------------------------------------------------------------------------

pub fn list(conn: &Connection, limit: i64) -> AppResult<Vec<FiscalRecord>> {
    let mut stmt = conn.prepare(
        "SELECT fr.id, fr.sale_id, fr.num_serie, fr.fecha_expedicion, fr.tipo_factura,
                fr.cuota_total_cents, fr.importe_total_cents, fr.huella, fr.huella_anterior,
                fr.fecha_hora_gen, fr.qr_url, COALESCE(s.status, 'PENDIENTE'),
                s.code, s.message
         FROM fiscal_records fr
         LEFT JOIN verifactu_record_status s ON s.record_id = fr.id
         ORDER BY fr.id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit.clamp(1, 500)], |r| {
        Ok(FiscalRecord {
            id: r.get(0)?,
            sale_id: r.get(1)?,
            num_serie: r.get(2)?,
            fecha_expedicion: r.get(3)?,
            tipo_factura: r.get(4)?,
            cuota_total_cents: r.get(5)?,
            importe_total_cents: r.get(6)?,
            huella: r.get(7)?,
            huella_anterior: r.get(8)?,
            fecha_hora_gen: r.get(9)?,
            qr_url: r.get(10)?,
            status: r.get(11)?,
            status_code: r.get(12)?,
            status_message: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn status(conn: &Connection) -> AppResult<VerifactuStatus> {
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM fiscal_records", [], |r| r.get(0))?;
    let pending: i64 = conn.query_row(
        "SELECT COUNT(*) FROM fiscal_records fr
         WHERE NOT EXISTS (SELECT 1 FROM verifactu_record_status s
                           WHERE s.record_id = fr.id AND s.status IN ('ACEPTADO','ACEPTADO_CON_ERRORES'))",
        [],
        |r| r.get(0),
    )?;
    let accepted: i64 = conn.query_row(
        "SELECT COUNT(*) FROM verifactu_record_status WHERE status IN ('ACEPTADO','ACEPTADO_CON_ERRORES')",
        [],
        |r| r.get(0),
    )?;
    let rejected: i64 = conn.query_row(
        "SELECT COUNT(*) FROM verifactu_record_status WHERE status IN ('RECHAZADO','ERROR')",
        [],
        |r| r.get(0),
    )?;
    let last_attempt = conn
        .query_row(
            "SELECT created_at, status, csv, record_count, error
             FROM verifactu_attempts ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok(AttemptInfo {
                    created_at: r.get(0)?,
                    status: r.get(1)?,
                    csv: r.get(2)?,
                    record_count: r.get(3)?,
                    error: r.get(4)?,
                })
            },
        )
        .optional()?;
    let mut settings = load_settings(conn)?;
    if settings.nif.is_empty() {
        settings.nif = db::get_setting_or(conn, "nif", "");
    }
    Ok(VerifactuStatus {
        enabled: settings.enabled,
        environment: settings.environment,
        nif: settings.nif,
        total,
        pending,
        accepted,
        rejected,
        last_send_at: setting(conn, "verifactu_last_send_at", ""),
        wait_seconds: db::get_i64_setting(conn, "verifactu_wait_seconds", 60),
        declaration_at: settings.declaration_at,
        install_id: settings.install_id,
        last_attempt,
    })
}

pub fn xml_for_sale(conn: &Connection, sale_id: i64) -> AppResult<String> {
    conn.query_row(
        "SELECT xml FROM fiscal_records WHERE sale_id = ?1",
        [sale_id],
        |r| r.get(0),
    )
    .map_err(|_| AppError::Message("Este documento no tiene registro Veri*Factu.".into()))
}

pub fn verify_chain(conn: &Connection) -> AppResult<ChainCheck> {
    let mut stmt = conn.prepare(
        "SELECT id, id_emisor, num_serie, fecha_expedicion, tipo_factura,
                cuota_total_cents, importe_total_cents, huella_anterior, huella,
                fecha_hora_gen
         FROM fiscal_records ORDER BY id ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, i64>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, String>(8)?,
            r.get::<_, String>(9)?,
        ))
    })?;
    let mut total = 0i64;
    let mut previous = String::new();
    for row in rows {
        let (id, nif, num_serie, fecha, tipo, cuota, importe, huella_anterior, huella, timestamp) =
            row?;
        total += 1;
        if huella_anterior != previous {
            return Ok(ChainCheck {
                ok: false,
                total,
                broken_at: Some(num_serie),
                message: format!("El registro {id} no enlaza con el anterior."),
            });
        }
        let expected = hash_alta(
            &nif,
            &num_serie,
            &fecha,
            &tipo,
            &format_amount(cuota),
            &format_amount(importe),
            &huella_anterior,
            &timestamp,
        );
        if expected != huella {
            return Ok(ChainCheck {
                ok: false,
                total,
                broken_at: Some(num_serie),
                message: format!("La huella del registro {id} no es válida."),
            });
        }
        previous = huella;
    }
    Ok(ChainCheck {
        ok: true,
        total,
        broken_at: None,
        message: "La cadena fiscal Veri*Factu es correcta.".into(),
    })
}

fn envelope(settings: &VerifactuSettings, fragments: &[String]) -> String {
    let nif = settings.nif.trim();
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(&format!(
        "<soapenv:Envelope xmlns:soapenv=\"{NS_SOAP}\" xmlns:sum=\"{NS_LR}\" xmlns:sum1=\"{NS_INFO}\">"
    ));
    xml.push_str("<soapenv:Header/><soapenv:Body>");
    xml.push_str("<sum:RegFactuSistemaFacturacion>");
    xml.push_str("<sum:Cabecera><sum1:ObligadoEmision>");
    xml.push_str(&el(
        "NombreRazon",
        if settings.business_name.is_empty() {
            "Mi Carnicería"
        } else {
            &settings.business_name
        },
    ));
    xml.push_str(&el("NIF", nif));
    xml.push_str("</sum1:ObligadoEmision></sum:Cabecera>");
    for fragment in fragments {
        xml.push_str("<sum:RegistroFactura>");
        xml.push_str(fragment);
        xml.push_str("</sum:RegistroFactura>");
    }
    xml.push_str("</sum:RegFactuSistemaFacturacion>");
    xml.push_str("</soapenv:Body></soapenv:Envelope>");
    xml
}

pub fn export_xml(conn: &Connection, path: &str) -> AppResult<i64> {
    let settings = load_settings(conn)?;
    if settings.nif.trim().is_empty() {
        return Err(AppError::Message("Configura el NIF de Veri*Factu.".into()));
    }
    let mut stmt = conn.prepare("SELECT xml FROM fiscal_records ORDER BY id ASC")?;
    let fragments: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let xml = envelope(&settings, &fragments);
    std::fs::write(path, xml)?;
    Ok(fragments.len() as i64)
}

// ---------------------------------------------------------------------------
// Envío a la AEAT
// ---------------------------------------------------------------------------

fn find_elements(xml: &str, name: &str) -> Vec<String> {
    let bytes = xml.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == b'/' {
            i += 1;
            continue;
        }
        let name_start = i;
        while i < bytes.len()
            && bytes[i] != b'>'
            && bytes[i] != b' '
            && bytes[i] != b'/'
            && bytes[i] != b'\t'
            && bytes[i] != b'\r'
            && bytes[i] != b'\n'
        {
            i += 1;
        }
        let raw = &xml[name_start..i];
        let local = raw.rsplit(':').next().unwrap_or(raw);
        while i < bytes.len() && bytes[i] != b'>' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        i += 1;
        if local != name {
            continue;
        }
        let text_start = i;
        while i < bytes.len() && bytes[i] != b'<' {
            i += 1;
        }
        let text = xml[text_start..i].trim();
        if !text.is_empty() {
            out.push(text.to_string());
        }
    }
    out
}

fn response_url(settings: &VerifactuSettings) -> &'static str {
    if settings.environment == "production" {
        if settings.cert_type == "entity" {
            "https://www10.agenciatributaria.gob.es/wlpl/TIKE-CONT/ws/SistemaFacturacion/VerifactuSOAP"
        } else {
            SUBMIT_PROD
        }
    } else if settings.cert_type == "entity" {
        "https://prewww10.aeat.es/wlpl/TIKE-CONT/ws/SistemaFacturacion/VerifactuSOAP"
    } else {
        SUBMIT_TEST
    }
}

fn pending_records(conn: &Connection) -> AppResult<Vec<(i64, String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT fr.id, fr.num_serie, fr.xml
         FROM fiscal_records fr
         WHERE NOT EXISTS (
             SELECT 1 FROM verifactu_record_status s
             WHERE s.record_id = fr.id AND s.status IN ('ACEPTADO','ACEPTADO_CON_ERRORES')
         )
         ORDER BY fr.id ASC LIMIT 1000",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn send_pending(
    conn: &Connection,
    session: &Session,
    cert_password: Option<&str>,
) -> AppResult<SendResult> {
    if session.role != Role::Admin {
        return Err(AppError::Forbidden);
    }
    let settings = load_settings(conn)?;
    if !settings.enabled {
        return Err(AppError::Message("Veri*Factu está desactivado.".into()));
    }
    if settings.declaration_at.is_empty() {
        return Err(AppError::Message(
            "Acepta la declaración responsable de Veri*Factu antes de enviar registros.".into(),
        ));
    }
    if settings.nif.trim().is_empty() {
        return Err(AppError::Message("Configura el NIF de Veri*Factu.".into()));
    }
    let pending = pending_records(conn)?;
    if pending.is_empty() {
        return Ok(SendResult {
            status: "SinPendientes".into(),
            csv: None,
            message: "No hay registros pendientes de envío.".into(),
            accepted: 0,
            rejected: 0,
            lines: Vec::new(),
        });
    }
    // Control de flujo: 60 s entre envíos (salvo lote completo de 1000).
    if pending.len() < 1000 {
        let last = setting(conn, "verifactu_last_send_at", "");
        if !last.is_empty() {
            if let Ok(last_dt) = chrono::NaiveDateTime::parse_from_str(&last, "%Y-%m-%dT%H:%M:%S") {
                let elapsed = (Local::now().naive_local() - last_dt).num_seconds();
                let wait = db::get_i64_setting(conn, "verifactu_wait_seconds", 60);
                if elapsed >= 0 && elapsed < wait {
                    return Err(AppError::Message(format!(
                        "La AEAT limita la frecuencia de envío. Espera {} segundos.",
                        wait - elapsed
                    )));
                }
            }
        }
    }
    if settings.cert_path.trim().is_empty() {
        return Err(AppError::Message(
            "Selecciona el certificado digital (.p12/.pfx) en la configuración de Veri*Factu."
                .into(),
        ));
    }
    let cert_bytes = std::fs::read(settings.cert_path.trim()).map_err(|e| {
        AppError::Message(format!("No se pudo leer el certificado digital: {e}"))
    })?;
    let identity = reqwest::Identity::from_pkcs12_der(
        &cert_bytes,
        cert_password.unwrap_or(""),
    )
    .map_err(|e| {
        AppError::Message(format!(
            "Certificado no válido o contraseña incorrecta: {e}"
        ))
    })?;
    let client = reqwest::blocking::Client::builder()
        .identity(identity)
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| AppError::Internal(format!("No se pudo crear el cliente HTTPS: {e}")))?;
    let fragments: Vec<String> = pending.iter().map(|(_, _, xml)| xml.clone()).collect();
    let body = envelope(&settings, &fragments);
    let response = client
        .post(response_url(&settings))
        .header("Content-Type", "text/xml; charset=\"UTF-8\"")
        .header("SOAPAction", "")
        .body(body)
        .send()
        .map_err(|e| {
            AppError::Message(format!(
                "No se pudo conectar con la AEAT (¿certificado o conexión?): {e}"
            ))
        })?;
    let http_status = response.status();
    let text = response
        .text()
        .map_err(|e| AppError::Message(format!("Respuesta de la AEAT ilegible: {e}")))?;
    if let Some(fault) = find_elements(&text, "faultstring").into_iter().next() {
        return Err(AppError::Message(format!("La AEAT rechazó el envío: {fault}")));
    }
    if !http_status.is_success() && find_elements(&text, "EstadoEnvio").is_empty() {
        return Err(AppError::Message(format!(
            "La AEAT devolvió HTTP {http_status}: {}",
            text.chars().take(300).collect::<String>()
        )));
    }
    let estado = find_elements(&text, "EstadoEnvio")
        .into_iter()
        .next()
        .unwrap_or_else(|| "Incorrecto".into());
    let csv = find_elements(&text, "CSV").into_iter().next();
    let wait = find_elements(&text, "TiempoEsperaEnvio")
        .into_iter()
        .next()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(60);

    // Respuesta línea a línea (si existe).
    let mut lines = Vec::new();
    let mut accepted = 0i64;
    let mut rejected = 0i64;
    for block in text.split("<RespuestaLinea").skip(1) {
        let num = find_elements(block, "NumSerieFactura")
            .into_iter()
            .next()
            .or_else(|| find_elements(block, "NumSerieFacturaAnulada").into_iter().next());
        let Some(num) = num else { continue };
        let status = find_elements(block, "EstadoRegistro")
            .into_iter()
            .next()
            .unwrap_or_else(|| "Incorrecto".into());
        let code = find_elements(block, "CodigoErrorRegistro").into_iter().next();
        let message = find_elements(block, "DescripcionErrorRegistro")
            .into_iter()
            .next();
        if status == "Correcto" || status == "AceptadoConErrores" {
            accepted += 1;
        } else {
            rejected += 1;
        }
        lines.push(SendLine {
            num_serie: num,
            status,
            code,
            message,
        });
    }
    if lines.is_empty() {
        if estado == "Correcto" || estado == "ParcialmenteCorrecto" {
            accepted = pending.len() as i64;
        } else {
            rejected = pending.len() as i64;
        }
    }

    // Persistencia del intento y de los estados (tabla mutable de estado).
    let tx = conn.unchecked_transaction()?;
    let attempt_status = if rejected == 0 && estado != "Incorrecto" {
        "CORRECTO"
    } else if accepted > 0 {
        "PARCIAL"
    } else {
        "INCORRECTO"
    };
    tx.execute(
        "INSERT INTO verifactu_attempts
         (created_at, record_count, status, csv, response_xml, error)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
        params![db::now_iso(), pending.len() as i64, attempt_status, csv.as_deref(), text],
    )?;
    let now = db::now_iso();
    for (id, num, _) in &pending {
        let line = lines.iter().find(|l| &l.num_serie == num);
        let (status, code, message) = match line {
            Some(line) => {
                let mapped = match line.status.as_str() {
                    "Correcto" => "ACEPTADO",
                    "AceptadoConErrores" => "ACEPTADO_CON_ERRORES",
                    _ => "RECHAZADO",
                };
                (
                    mapped.to_string(),
                    line.code.clone(),
                    line.message.clone(),
                )
            }
            None => {
                if estado == "Correcto" || estado == "ParcialmenteCorrecto" {
                    ("ACEPTADO".to_string(), None, None)
                } else {
                    ("ERROR".to_string(), None, Some(estado.clone()))
                }
            }
        };
        tx.execute(
            "INSERT INTO verifactu_record_status
             (record_id, status, code, message, csv, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(record_id) DO UPDATE SET
               status = excluded.status, code = excluded.code,
               message = excluded.message, csv = excluded.csv,
               updated_at = excluded.updated_at",
            params![id, status, code, message, csv.as_deref(), &now],
        )?;
    }
    tx.execute(
        "INSERT INTO settings (key, value) VALUES ('verifactu_last_send_at', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&now],
    )?;
    db::set_setting(&tx, "verifactu_wait_seconds", &wait.to_string())?;
    tx.commit()?;
    db::audit(
        conn,
        Some(session),
        "VERIFACTU_SEND",
        Some("fiscal_records"),
        None,
        Some(&format!(
            "{estado} · {} registros · CSV {}",
            pending.len(),
            csv.as_deref().unwrap_or("—")
        )),
    )?;

    Ok(SendResult {
        status: estado,
        csv,
        message: if rejected == 0 {
            format!("Envío correcto: {accepted} registros aceptados.")
        } else {
            format!("{accepted} aceptados y {rejected} rechazados. Revisa el detalle.")
        },
        accepted,
        rejected,
        lines,
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huella_vector_oficial_aeat() {
        let huella = hash_alta(
            "89890001K",
            "12345678/G33",
            "01-01-2024",
            "F1",
            "12.35",
            "123.45",
            "",
            "2024-01-01T19:20:30+01:00",
        );
        assert_eq!(
            huella,
            "3C464DAF61ACB827C65FDA19F352A4E3BDC2C640E9E9FC4CC058073F38F12F60"
        );
    }

    #[test]
    fn huella_ignora_espacios() {
        let a = hash_alta(
            "89890001K",
            "12345678 /G33",
            "01-01-2024",
            "F1",
            "12.35",
            "123.45",
            "",
            "2024-01-01T19:20:30+01:00",
        );
        let b = hash_alta(
            "89890001K",
            "12345678/G33",
            "01-01-2024",
            "F1",
            "12.35",
            "123.45",
            "",
            "2024-01-01T19:20:30+01:00",
        );
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn qr_contiene_los_cuatro_parametros() {
        let url = qr_url(
            "B12345674",
            "T-000001",
            "03-12-2026",
            "9.45",
            "test",
        );
        assert!(url.starts_with("https://prewww2.aeat.es/wlpl/TIKE-CONT/ValidarQR?"));
        assert!(url.contains("nif=B12345674"));
        assert!(url.contains("numserie=T-000001"));
        assert!(url.contains("fecha=03-12-2026"));
        assert!(url.contains("importe=9.45"));
    }

    #[test]
    fn formato_importes_y_tipos() {
        assert_eq!(format_amount(945), "9.45");
        assert_eq!(format_amount(-945), "-9.45");
        assert_eq!(format_amount(100), "1.00");
        assert_eq!(format_rate(1000), "10");
        assert_eq!(format_rate(2100), "21");
        assert_eq!(format_rate(520), "5.2");
    }
}



