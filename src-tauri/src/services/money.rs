//! Aritmética monetaria entera (RN-01, RN-02, RN-04, RN-05).
//! Ningún importe se calcula con coma flotante.

/// Redondeo "mitad hacia arriba" con aritmética entera.
/// El denominador debe ser positivo.
pub fn round_half_up_div(num: i128, den: i128) -> i128 {
    debug_assert!(den > 0);
    if num >= 0 {
        (num + den / 2) / den
    } else {
        -((-num + den / 2) / den)
    }
}

/// Importe de una línea de peso: precio/kg (céntimos) × gramos / 1000.
pub fn line_total_weight(price_cents_per_kg: i64, grams: i64) -> i64 {
    round_half_up_div(price_cents_per_kg as i128 * grams as i128, 1000) as i64
}

/// Importe de una línea por unidad.
pub fn line_total_unit(price_cents: i64, units: i64) -> i64 {
    price_cents.saturating_mul(units)
}

/// Descuento de línea en puntos básicos (1000 = 10 %).
pub fn discount_amount(line_total_cents: i64, discount_bps: i64) -> i64 {
    if discount_bps <= 0 {
        return 0;
    }
    round_half_up_div(line_total_cents as i128 * discount_bps as i128, 10_000) as i64
}

/// Desglose de IVA de un importe con IVA incluido (RN-05).
/// Devuelve (base, cuota). base + cuota = gross_cents.
pub fn vat_split(gross_cents: i64, vat_bps: i64) -> (i64, i64) {
    if vat_bps <= 0 {
        return (gross_cents, 0);
    }
    let base =
        round_half_up_div(gross_cents as i128 * 10_000, 10_000 + vat_bps as i128) as i64;
    (base, gross_cents - base)
}

/// Precio sin IVA a partir del PVP con IVA incluido.
pub fn price_without_vat(price_cents: i64, vat_bps: i64) -> i64 {
    vat_split(price_cents, vat_bps).0
}

/// Margen en puntos básicos: (pvp_sin_iva - coste) / coste.
pub fn margin_bps(price_cents: i64, cost_cents: i64, vat_bps: i64) -> Option<i64> {
    if cost_cents <= 0 {
        return None;
    }
    let net = price_without_vat(price_cents, vat_bps);
    Some(round_half_up_div((net - cost_cents) as i128 * 10_000, cost_cents as i128) as i64)
}

/// Formato español de importe: 123456 -> "1.234,56 €".
pub fn format_cents(cents: i64) -> String {
    let negative = cents < 0;
    let abs = cents.unsigned_abs();
    let euros = abs / 100;
    let dec = abs % 100;
    let mut s = String::new();
    let digits = euros.to_string();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            s.push('.');
        }
        s.push(ch);
    }
    format!("{}{},{:02} €", if negative { "-" } else { "" }, s, dec)
}

/// Formato de peso: 1250 gramos -> "1,250 kg".
pub fn format_weight(grams: i64) -> String {
    let negative = grams < 0;
    let abs = grams.unsigned_abs();
    format!(
        "{}{},{:03} kg",
        if negative { "-" } else { "" },
        abs / 1000,
        abs % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redondeo_mitad_hacia_arriba() {
        assert_eq!(round_half_up_div(5, 2), 3);
        assert_eq!(round_half_up_div(7, 2), 4);
        assert_eq!(round_half_up_div(-5, 2), -3);
        assert_eq!(round_half_up_div(4, 2), 2);
    }

    #[test]
    fn linea_de_peso_redondea_correctamente() {
        // 999 céntimos/kg × 333 g = 332,667 -> 333
        assert_eq!(line_total_weight(999, 333), 333);
        // 12,40 €/kg × 0,350 kg = 4,34 €
        assert_eq!(line_total_weight(1240, 350), 434);
        assert_eq!(line_total_weight(0, 500), 0);
    }

    #[test]
    fn descuento_de_linea() {
        assert_eq!(discount_amount(434, 1000), 43); // 10 % de 4,34 = 0,434 -> 0,43
        assert_eq!(discount_amount(1234, 1000), 123); // 123,4 -> 123
        assert_eq!(discount_amount(500, 0), 0);
        assert_eq!(discount_amount(500, 2500), 125);
    }

    #[test]
    fn desglose_iva_ca_tpv_01() {
        // Grupo al 10 %: 4,34 € -> base 3,95 + cuota 0,39
        assert_eq!(vat_split(434, 1000), (395, 39));
        // Grupo al 21 %: 3,00 € -> base 2,48 + cuota 0,52
        assert_eq!(vat_split(300, 2100), (248, 52));
        assert_eq!(vat_split(1000, 0), (1000, 0));
    }

    #[test]
    fn margen() {
        // PVP 12,10 € con IVA 10 % -> neto 11,00 €; coste 7,00 € -> 57,14 %
        assert_eq!(margin_bps(1210, 700, 1000), Some(5714));
        assert_eq!(margin_bps(100, 0, 1000), None);
    }

    #[test]
    fn formato_espanol() {
        assert_eq!(format_cents(123456), "1.234,56 €");
        assert_eq!(format_cents(5), "0,05 €");
        assert_eq!(format_cents(-123456), "-1.234,56 €");
        assert_eq!(format_weight(1250), "1,250 kg");
    }
}
