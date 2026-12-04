//! Validaciones de datos españoles (NIF/NIE/CIF, código postal, email).

const NIF_LETTERS: &[u8] = b"TRWAGMYFPDXBNJZSQVHLCKE";
const CIF_LETTERS: &[u8] = b"JABCDEFGHI";

/// Valida NIF (8 dígitos + letra), NIE (X/Y/Z + 7 dígitos + letra) y CIF.
pub fn validate_spanish_id(raw: &str) -> bool {
    let id: String = raw
        .trim()
        .to_uppercase()
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .collect();
    if id.len() != 9 {
        return false;
    }
    let bytes = id.as_bytes();
    let first = bytes[0] as char;

    if first.is_ascii_digit() {
        // NIF: 8 dígitos + letra
        if !bytes[..8].iter().all(|b| b.is_ascii_digit()) {
            return false;
        }
        let number: u32 = id[..8].parse().unwrap_or(0);
        let expected = NIF_LETTERS[(number % 23) as usize] as char;
        return bytes[8] as char == expected;
    }

    if matches!(first, 'X' | 'Y' | 'Z') {
        // NIE
        if !bytes[1..8].iter().all(|b| b.is_ascii_digit()) {
            return false;
        }
        let prefix = match first {
            'X' => 0,
            'Y' => 1,
            _ => 2,
        };
        let number: u32 = format!("{prefix}{}", &id[1..8]).parse().unwrap_or(0);
        let expected = NIF_LETTERS[(number % 23) as usize] as char;
        return bytes[8] as char == expected;
    }

    // CIF: letra + 7 dígitos + control (dígito o letra)
    if !first.is_ascii_alphabetic() {
        return false;
    }
    if !bytes[1..8].iter().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let digits: Vec<u32> = id[1..8].chars().filter_map(|c| c.to_digit(10)).collect();
    let mut sum = 0u32;
    for (i, d) in digits.iter().enumerate() {
        if i % 2 == 0 {
            // posiciones impares (1ª, 3ª, 5ª, 7ª) se duplican
            let doubled = d * 2;
            sum += doubled / 10 + doubled % 10;
        } else {
            sum += d;
        }
    }
    let control = (10 - (sum % 10)) % 10;
    let last = bytes[8] as char;
    if last.is_ascii_digit() {
        last.to_digit(10).unwrap_or(99) == control
    } else {
        CIF_LETTERS[control as usize] as char == last
    }
}

pub fn validate_postal_code(code: &str) -> bool {
    let trimmed = code.trim();
    trimmed.len() == 5 && trimmed.chars().all(|c| c.is_ascii_digit())
}

pub fn validate_email(email: &str) -> bool {
    let e = email.trim();
    if e.is_empty() {
        return true;
    }
    let parts: Vec<&str> = e.split('@').collect();
    parts.len() == 2
        && !parts[0].is_empty()
        && parts[1].contains('.')
        && !parts[1].starts_with('.')
        && !parts[1].ends_with('.')
        && !e.contains(' ')
}

/// Convierte "1.234,56" o "1234.56" a céntimos. Devuelve None si no es válido.
pub fn parse_amount_to_cents(raw: &str) -> Option<i64> {
    let cleaned: String = raw
        .trim()
        .replace('€', "")
        .replace(' ', "")
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let negative = cleaned.starts_with('-');
    let unsigned = cleaned.trim_start_matches('-');
    // El último separador es el decimal; los anteriores son de miles.
    let last_sep = unsigned.rfind([',', '.']);
    let (int_part, dec_part) = match last_sep {
        Some(pos) => {
            let dec = &unsigned[pos + 1..];
            if dec.len() > 2 || dec.is_empty() {
                // Sin decimales explícitos: se interpreta como separador de miles.
                if dec.is_empty() || dec.len() == 3 {
                    (unsigned.replace(['.', ','], ""), String::new())
                } else {
                    return None;
                }
            } else {
                (
                    unsigned[..pos].replace(['.', ','], ""),
                    format!("{dec:0<2}"),
                )
            }
        }
        None => (unsigned.to_string(), String::new()),
    };
    if int_part.is_empty() {
        return None;
    }
    let euros: i64 = int_part.parse().ok()?;
    let cents: i64 = if dec_part.is_empty() {
        0
    } else {
        dec_part[..2].parse().ok()?
    };
    let total = euros.checked_mul(100)?.checked_add(cents)?;
    Some(if negative { -total } else { total })
}

/// Convierte "0,350" kg a gramos. Devuelve None si no es válido.
pub fn parse_weight_to_grams(raw: &str) -> Option<i64> {
    let cleaned: String = raw
        .trim()
        .replace(',', ".")
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let negative = cleaned.starts_with('-');
    let unsigned = cleaned.trim_start_matches('-');
    if unsigned.matches('.').count() > 1 {
        return None;
    }
    let mut parts = unsigned.split('.');
    let int_part = parts.next().unwrap_or("0");
    let dec_raw = parts.next().unwrap_or("");
    if dec_raw.len() > 3 {
        return None;
    }
    let mut dec = dec_raw.to_string();
    while dec.len() < 3 {
        dec.push('0');
    }
    let kg: i64 = if int_part.is_empty() { 0 } else { int_part.parse().ok()? };
    let grams: i64 = dec.parse().ok()?;
    let total = kg.checked_mul(1000)?.checked_add(grams)?;
    Some(if negative { -total } else { total })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nif_valido_e_invalido() {
        assert!(validate_spanish_id("12345678Z"));
        assert!(!validate_spanish_id("12345678A"));
        assert!(validate_spanish_id("X1234567L"));
        assert!(!validate_spanish_id("1234"));
    }

    #[test]
    fn cif_valido() {
        assert!(validate_spanish_id("B12345674"));
        assert!(validate_spanish_id("A12345674"));
        assert!(!validate_spanish_id("B12345678"));
    }

    #[test]
    fn importes() {
        assert_eq!(parse_amount_to_cents("12,50"), Some(1250));
        assert_eq!(parse_amount_to_cents("1.234,56"), Some(123456));
        assert_eq!(parse_amount_to_cents("18.90"), Some(1890));
        assert_eq!(parse_amount_to_cents("7"), Some(700));
        assert_eq!(parse_amount_to_cents("-3,5"), Some(-350));
        assert_eq!(parse_amount_to_cents("1.234"), Some(123400));
    }

    #[test]
    fn pesos() {
        assert_eq!(parse_weight_to_grams("0,350"), Some(350));
        assert_eq!(parse_weight_to_grams("1.5"), Some(1500));
        assert_eq!(parse_weight_to_grams("2"), Some(2000));
        assert_eq!(parse_weight_to_grams("0.1234"), None);
    }
}
