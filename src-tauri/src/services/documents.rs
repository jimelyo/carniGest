//! Huella encadenada SHA-256 de los documentos de venta (RF-FAC-04).

use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::error::AppResult;
use crate::models::DocumentChainCheck;

pub const GENESIS: &str = "GENESIS";

pub fn compute_hash(
    prev_hash: &str,
    full_number: &str,
    doc_type: &str,
    total_cents: i64,
    created_at: &str,
) -> String {
    let payload = format!("{prev_hash}|{full_number}|{doc_type}|{total_cents}|{created_at}");
    let digest = Sha256::digest(payload.as_bytes());
    hex::encode(digest)
}

pub fn last_hash(conn: &Connection) -> AppResult<String> {
    let hash: Option<String> = conn
        .query_row("SELECT hash FROM sales ORDER BY id DESC LIMIT 1", [], |r| {
            r.get(0)
        })
        .ok();
    Ok(hash.unwrap_or_else(|| GENESIS.to_string()))
}

/// Verifica toda la cadena de documentos emitidos.
pub fn verify_chain(conn: &Connection) -> AppResult<DocumentChainCheck> {
    let mut stmt = conn.prepare(
        "SELECT id, full_number, doc_type, total_cents, created_at, prev_hash, hash
         FROM sales ORDER BY id",
    )?;
    let mut rows = stmt.query([])?;
    let mut previous = GENESIS.to_string();
    let mut total = 0i64;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let full_number: String = row.get(1)?;
        let doc_type: String = row.get(2)?;
        let total_cents: i64 = row.get(3)?;
        let created_at: String = row.get(4)?;
        let prev_hash: String = row.get(5)?;
        let hash: String = row.get(6)?;
        let expected = compute_hash(&prev_hash, &full_number, &doc_type, total_cents, &created_at);
        if prev_hash != previous || expected != hash {
            return Ok(DocumentChainCheck {
                total_documents: total,
                broken_at: Some(id),
                broken_reference: Some(full_number.clone()),
                message: format!(
                    "Se ha detectado una alteración en el documento {full_number}. La cadena no es válida."
                ),
            });
        }
        previous = hash;
        total += 1;
    }
    Ok(DocumentChainCheck {
        total_documents: total,
        broken_at: None,
        broken_reference: None,
        message: "La cadena de documentos es correcta. No se han detectado alteraciones.".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_determinista_y_sensible() {
        let a = compute_hash(GENESIS, "T-000001", "TICKET", 734, "2026-12-03T10:00:00");
        let b = compute_hash(GENESIS, "T-000001", "TICKET", 734, "2026-12-03T10:00:00");
        let c = compute_hash(GENESIS, "T-000001", "TICKET", 735, "2026-12-03T10:00:00");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), 64);
    }
}
