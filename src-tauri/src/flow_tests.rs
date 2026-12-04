//! Prueba de extremo a extremo del núcleo (sin interfaz):
//! configuración → catálogo → compra con lote → caja → venta por peso y unidad
//! → abono parcial → cierre de caja → verificación de la cadena de documentos.

#![cfg(test)]

use rusqlite::Connection;

use crate::db;
use crate::models::{
    CategoryInput, CustomerInput, NewUserInput, PaymentInput, ProductInput, PurchaseInput,
    PurchaseLineInput, Role, SaleInput, SaleLineInput, SupplierInput,
};
use crate::services::sales::{CreditNoteInput, CreditNoteLine};
use crate::services::setup::SetupInput;
use crate::services::{cash, catalog, customers, purchases, sales, setup, users};

fn test_conn() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrate(&mut conn).unwrap();
    db::ensure_defaults(&conn).unwrap();
    conn
}

fn setup_input() -> SetupInput {
    SetupInput {
        business_name: "Carnicería de prueba".into(),
        legal_name: "Carnicería de prueba S.L.".into(),
        nif: "B12345674".into(),
        address: "Calle Mayor 1".into(),
        postal_code: "41701".into(),
        city: "Dos Hermanas".into(),
        province: "Sevilla".into(),
        phone: "955000000".into(),
        email: "prueba@example.com".into(),
        vat_regime: "GENERAL".into(),
        theme: "green".into(),
        admin_username: "admin".into(),
        admin_full_name: "Administradora".into(),
        admin_secret: "secreto-123".into(),
        admin_secret_kind: "PASSWORD".into(),
        demo_data: false,
    }
}

#[test]
fn flujo_completo_de_negocio() {
    let mut conn = test_conn();

    // 1) Configuración inicial y usuario ADMIN.
    let session = {
        let tx = conn.transaction().unwrap();
        let session = setup::complete_setup(&tx, &setup_input()).unwrap();
        tx.commit().unwrap();
        session
    };
    assert_eq!(session.username, "admin");

    // 2) Proveedor y productos.
    let tx = conn.transaction().unwrap();
    let supplier = crate::services::suppliers::save(
        &tx,
        &session,
        &SupplierInput {            id: None,
            name: "Cárnicas del Sur".into(),
            nif: Some("B12345674".into()),
            phone: None,
            email: None,
            address: None,
            city: None,
            postal_code: None,
            province: None,
            notes: None,
            active: true,
        },
    )
    .unwrap();
    tx.commit().unwrap();

    let tx = conn.transaction().unwrap();
    let chuleto = catalog::save_product(
        &tx,
        &session,
        &ProductInput {
            id: None,
            internal_code: "P001".into(),
            barcode: Some("8412345678905".into()),
            name: "Chuletón de ternera".into(),
            category_id: None,
            sale_mode: "WEIGHT".into(),
            price_cents: 1890,
            cost_cents: 1200,
            vat_bps: 1000,
            min_stock: 500,
            allergens: String::new(),
            track_lots: true,
            shelf_life_days: Some(21),
            default_supplier_id: Some(supplier.id),
            favorite: true,
            active: true,
        },
    )
    .unwrap();
    let unidades = catalog::save_product(
        &tx,
        &session,
        &ProductInput {
            id: None,
            internal_code: "P002".into(),
            barcode: None,
            name: "Bolsa".into(),
            category_id: None,
            sale_mode: "UNIT".into(),
            price_cents: 150,
            cost_cents: 50,
            vat_bps: 2100,
            min_stock: 0,
            allergens: String::new(),
            track_lots: false,
            shelf_life_days: None,
            default_supplier_id: None,
            favorite: false,
            active: true,
        },
    )
    .unwrap();
    tx.commit().unwrap();
    assert_eq!(chuleto.margin_bps, Some(4317)); // (17,18 − 12,00) / 12,00

    // 3) Compra con lote y recepción.
    let purchase_id = {
        let tx = conn.transaction().unwrap();
        let id = purchases::create(
            &tx,
            &session,
            &PurchaseInput {
                supplier_id: supplier.id,
                doc_number: "A-1".into(),
                purchase_date: db::today(),
                notes: None,
                paid: false,
                payment_method: Some("TRANSFER".into()),
                lines: vec![
                    PurchaseLineInput {
                        product_id: chuleto.id,
                        qty: 2000,
                        unit_cost_cents: 1200,
                        vat_bps: 1000,
                        re_bps: Some(0),
                        lot_code: Some("L-TEST-1".into()),
                        expiry_date: None,
                        origin: None,
                    },
                    PurchaseLineInput {
                        product_id: unidades.id,
                        qty: 100,
                        unit_cost_cents: 50,
                        vat_bps: 2100,
                        re_bps: Some(0),
                        lot_code: None,
                        expiry_date: None,
                        origin: None,
                    },
                ],
            },
        )
        .unwrap();
        purchases::receive(&tx, &session, id).unwrap();
        tx.commit().unwrap();
        id
    };
    assert_eq!(purchases::get(&conn, purchase_id).unwrap().status, "RECEIVED");

    let stock: i64 = conn
        .query_row(
            "SELECT stock_qty FROM products WHERE id = ?1",
            [chuleto.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stock, 2000);
    let lot_remaining: i64 = conn
        .query_row("SELECT qty_remaining FROM lots WHERE code = 'L-TEST-1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(lot_remaining, 2000);

    // 4) Apertura de caja.
    let cash_session = {
        let tx = conn.transaction().unwrap();
        let opened = cash::open(&tx, &session, 10_000).unwrap();
        tx.commit().unwrap();
        opened
    };

    // 5) Venta por peso y por unidad con pago mixto.
    let sale_input = SaleInput {
        doc_type: None,
        customer_id: None,
        notes: None,
        lines: vec![
            SaleLineInput {
                product_id: chuleto.id,
                qty: 350,
                discount_bps: 0,
                unit_price_cents: None,
            },
            SaleLineInput {
                product_id: unidades.id,
                qty: 2,
                discount_bps: 0,
                unit_price_cents: None,
            },
        ],
        payments: vec![
            PaymentInput {
                method: "CARD".into(),
                amount_cents: 500,
            },
            PaymentInput {
                method: "CASH".into(),
                amount_cents: 1000,
            },
        ],
        allow_expired: false,
        allow_negative: false,
        invoice_requested: false,
    };

    let preview = sales::preview(&conn, &session, &sale_input).unwrap();
    // 0,350 kg × 18,90 = 6,62 € (redondeo mitad hacia arriba) + 2 × 1,50 = 3,00 €.
    assert_eq!(preview.total_cents, 662 + 300);
    assert_eq!(preview.change_cents, 1000 - (962 - 500));

    let result = {
        let tx = conn.transaction().unwrap();
        let result = sales::create(&tx, &session, &sale_input).unwrap();
        tx.commit().unwrap();
        result
    };
    assert_eq!(result.sale.full_number, "T-000001");
    assert_eq!(result.change_cents, 538);
    assert_eq!(result.sale.total_cents, 962);
    assert_eq!(result.sale.lines.len(), 2);
    // El lote se descuenta por FEFO.
    assert_eq!(result.sale.lines[0].lots[0].lot_code, "L-TEST-1");
    assert_eq!(result.sale.lines[0].lots[0].qty, 350);

    // 6) Abono parcial de 100 g.
    let credit = {
        let tx = conn.transaction().unwrap();
        let credit = sales::credit_note(
            &tx,
            &session,
            &CreditNoteInput {
                sale_id: result.sale.id,
                lines: vec![CreditNoteLine {
                    sale_line_id: result.sale.lines[0].id,
                    qty: 100,
                }],
                method: "CASH".into(),
                reason: Some("Devolución de prueba".into()),
                supervisor_pin: None,
            },
        )
        .unwrap();
        tx.commit().unwrap();
        credit
    };
    assert_eq!(credit.sale.full_number, "R-000001");
    assert_eq!(credit.sale.total_cents, -189);

    // 7) Cierre de caja: efectivo esperado = fondo + venta en efectivo + abono.
    let cash_expected = cash::expected_cash(&conn, cash_session.id).unwrap();
    assert_eq!(cash_expected, 10_000 + 462 - 189);
    {
        let tx = conn.transaction().unwrap();
        let report = cash::close(&tx, &session, cash_expected, None).unwrap();
        tx.commit().unwrap();
        assert_eq!(report.ticket_count, 1);
        assert_eq!(report.credit_note_count, 1);
    }

    // 8) La cadena de documentos es correcta.
    let check = sales::verify_chain(&conn).unwrap();
    assert!(check.broken_at.is_none());
    assert_eq!(check.total_documents, 2);

    // 9) Los documentos son inmutables (trigger).
    let tamper = conn.execute("UPDATE sales SET total_cents = 1 WHERE id = ?1", [result.sale.id]);
    assert!(tamper.is_err());
    let delete = conn.execute("DELETE FROM sales WHERE id = ?1", [result.sale.id]);
    assert!(delete.is_err());

    // 10) El stock final refleja venta y devolución.
    let stock_final: i64 = conn
        .query_row(
            "SELECT stock_qty FROM products WHERE id = ?1",
            [chuleto.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stock_final, 2000 - 350 + 100);

    // 11) Cliente a crédito: límite y saldo (se reabre la caja).
    {
        let tx = conn.transaction().unwrap();
        cash::open(&tx, &session, 0).unwrap();
        tx.commit().unwrap();
    }
    let customer = {
        let tx = conn.transaction().unwrap();
        let customer = customers::save(
            &tx,
            &session,
            &CustomerInput {
                id: None,
                name: "Bar de prueba".into(),
                nif: Some("B12345674".into()),
                phone: None,
                email: None,
                address: Some("Plaza 2".into()),
                city: Some("Dos Hermanas".into()),
                postal_code: Some("41701".into()),
                province: Some("Sevilla".into()),
                notes: None,
                rgpd_consent: true,
                credit_limit_cents: 5_000,
                active: true,
            },
        )
        .unwrap();
        tx.commit().unwrap();
        customer
    };

    let tx = conn.transaction().unwrap();
    let credit_sale = sales::create(
        &tx,
        &session,
        &SaleInput {
            doc_type: None,
            customer_id: Some(customer.id),
            notes: None,
            lines: vec![SaleLineInput {
                product_id: unidades.id,
                qty: 1,
                discount_bps: 0,
                unit_price_cents: None,
            }],
            payments: vec![PaymentInput {
                method: "CUSTOMER_ACCOUNT".into(),
                amount_cents: 150,
            }],
            allow_expired: false,
            allow_negative: false,
            invoice_requested: false,
        },
    )
    .unwrap();
    tx.commit().unwrap();
    assert_eq!(credit_sale.sale.total_cents, 150);
    let balance: i64 = conn
        .query_row(
            "SELECT balance_cents FROM customers WHERE id = ?1",
            [customer.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(balance, 150);
}

#[test]
fn cajero_necesita_pin_de_encargado_para_abonar() {
    use crate::models::{NewUserInput, Role, Session};
    use crate::services::{stock, users};

    let mut conn = test_conn();
    let admin = {
        let tx = conn.transaction().unwrap();
        let admin = setup::complete_setup(&tx, &setup_input()).unwrap();
        tx.commit().unwrap();
        admin
    };

    // Producto con stock inicial y caja abierta.
    let product = {
        let tx = conn.transaction().unwrap();
        let product = catalog::save_product(
            &tx,
            &admin,
            &ProductInput {
                id: None,
                internal_code: "P900".into(),
                barcode: None,
                name: "Producto de prueba".into(),
                category_id: None,
                sale_mode: "UNIT".into(),
                price_cents: 250,
                cost_cents: 100,
                vat_bps: 1000,
                min_stock: 0,
                allergens: String::new(),
                track_lots: false,
                shelf_life_days: None,
                default_supplier_id: None,
                favorite: false,
                active: true,
            },
        )
        .unwrap();
        stock::adjust(&tx, &admin, product.id, 50, "Stock inicial de prueba").unwrap();
        cash::open(&tx, &admin, 0).unwrap();
        tx.commit().unwrap();
        product
    };

    let sale = {
        let tx = conn.transaction().unwrap();
        let sale = sales::create(
            &tx,
            &admin,
            &SaleInput {
                doc_type: None,
                customer_id: None,
                notes: None,
                lines: vec![SaleLineInput {
                    product_id: product.id,
                    qty: 2,
                    discount_bps: 0,
                    unit_price_cents: None,
                }],
                payments: vec![PaymentInput {
                    method: "CASH".into(),
                    amount_cents: 500,
                }],
                allow_expired: false,
                allow_negative: false,
                invoice_requested: false,
            },
        )
        .unwrap();
        tx.commit().unwrap();
        sale
    };

    // Encargado con PIN y cajero.
    let encargado_session = {
        let tx = conn.transaction().unwrap();
        users::create(
            &tx,
            &admin,
            &NewUserInput {
                username: "encargado".into(),
                full_name: "Encargado".into(),
                role: Role::Encargado,
                secret: "4321".into(),
                secret_kind: "PIN".into(),
                nav_sections: None,
            },
        )
        .unwrap();
        let cajero = users::create(
            &tx,
            &admin,
            &NewUserInput {
                username: "cajero".into(),
                full_name: "Cajero".into(),
                role: Role::Cajero,
                secret: "1234".into(),
                secret_kind: "PIN".into(),
                nav_sections: None,
            },
        )
        .unwrap();
        tx.commit().unwrap();
        Session {
            user_id: cajero.id,
            username: cajero.username,
            full_name: cajero.full_name,
            role: Role::Cajero,
            nav_sections: crate::models::role_nav_sections(Role::Cajero),
        }
    };

    let base_input = |pin: Option<&str>| CreditNoteInput {
        sale_id: sale.sale.id,
        lines: vec![CreditNoteLine {
            sale_line_id: sale.sale.lines[0].id,
            qty: 1,
        }],
        method: "CASH".into(),
        reason: None,
        supervisor_pin: pin.map(|p| p.to_string()),
    };

    // Sin PIN y con PIN incorrecto: rechazado.
    {
        let tx = conn.transaction().unwrap();
        assert!(sales::credit_note(&tx, &encargado_session, &base_input(None)).is_err());
        assert!(sales::credit_note(&tx, &encargado_session, &base_input(Some("0000"))).is_err());
        drop(tx);
    }

    // Con el PIN del encargado: autorizado.
    let tx = conn.transaction().unwrap();
    let credit = sales::credit_note(&tx, &encargado_session, &base_input(Some("4321"))).unwrap();
    tx.commit().unwrap();
    assert_eq!(credit.sale.doc_type, "CREDIT_NOTE");
    assert!(credit.sale.total_cents < 0);
}

#[test]
fn registro_verifactu_se_crea_y_encadena() {
    let mut conn = test_conn();
    let session = {
        let tx = conn.transaction().unwrap();
        let session = setup::complete_setup(&tx, &setup_input()).unwrap();
        tx.commit().unwrap();
        session
    };
    let product = {
        let tx = conn.transaction().unwrap();
        let product = catalog::save_product(
            &tx,
            &session,
            &ProductInput {
                id: None,
                internal_code: "V001".into(),
                barcode: None,
                name: "Chorizo de prueba".into(),
                category_id: None,
                sale_mode: "UNIT".into(),
                price_cents: 500,
                cost_cents: 300,
                vat_bps: 1000,
                min_stock: 0,
                allergens: String::new(),
                track_lots: false,
                shelf_life_days: None,
                default_supplier_id: None,
                favorite: false,
                active: true,
            },
        )
        .unwrap();
        crate::services::stock::adjust(&tx, &session, product.id, 20, "Stock inicial").unwrap();
        cash::open(&tx, &session, 0).unwrap();
        tx.commit().unwrap();
        product
    };

    for _ in 0..2 {
        let tx = conn.transaction().unwrap();
        sales::create(
            &tx,
            &session,
            &SaleInput {
                doc_type: None,
                customer_id: None,
                notes: None,
                lines: vec![SaleLineInput {
                    product_id: product.id,
                    qty: 1,
                    discount_bps: 0,
                    unit_price_cents: None,
                }],
                payments: vec![PaymentInput {
                    method: "CASH".into(),
                    amount_cents: 500,
                }],
                allow_expired: false,
                allow_negative: false,
                invoice_requested: false,
            },
        )
        .unwrap();
        tx.commit().unwrap();
    }

    let (first_id, first_serie, first_xml, first_huella, first_qr): (i64, String, String, String, String) = conn
        .query_row(
            "SELECT id, num_serie, xml, huella, qr_url FROM fiscal_records ORDER BY id ASC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    let (second_anterior, second_xml): (String, String) = conn
        .query_row(
            "SELECT huella_anterior, xml FROM fiscal_records ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(first_id, 1);
    assert!(first_serie.starts_with("T-"));
    assert!(first_xml.contains("<sum1:TipoFactura>F2</sum1:TipoFactura>"));
    assert!(first_xml.contains("<sum1:PrimerRegistro>S</sum1:PrimerRegistro>"));
    assert!(first_xml.contains("<sum1:TipoHuella>01</sum1:TipoHuella>"));
    assert!(first_xml.contains(&format!("<sum1:Huella>{first_huella}</sum1:Huella>")));
    assert!(first_xml.contains("<sum1:IndicadorMultiplesOT>N</sum1:IndicadorMultiplesOT>"));
    assert!(first_qr.starts_with("https://prewww2.aeat.es/wlpl/TIKE-CONT/ValidarQR?"));
    assert_eq!(second_anterior, first_huella);
    assert!(second_xml.contains("<sum1:RegistroAnterior>"));
    assert!(second_xml.contains(&format!("<sum1:Huella>{first_huella}</sum1:Huella>")));

    let check = crate::services::verifactu::verify_chain(&conn).unwrap();
    assert!(check.ok);
    assert_eq!(check.total, 2);
}

#[test]
fn borrador_de_factura_se_edita_y_emite() {
    use crate::services::invoices::{self, InvoiceDraftInput};
    use crate::services::stock;

    let mut conn = test_conn();
    let session = {
        let tx = conn.transaction().unwrap();
        let session = setup::complete_setup(&tx, &setup_input()).unwrap();
        tx.commit().unwrap();
        session
    };
    let (product, customer) = {
        let tx = conn.transaction().unwrap();
        let product = catalog::save_product(
            &tx,
            &session,
            &ProductInput {
                id: None,
                internal_code: "F001".into(),
                barcode: None,
                name: "Producto factura".into(),
                category_id: None,
                sale_mode: "UNIT".into(),
                price_cents: 1000,
                cost_cents: 500,
                vat_bps: 1000,
                min_stock: 0,
                allergens: String::new(),
                track_lots: false,
                shelf_life_days: None,
                default_supplier_id: None,
                favorite: false,
                active: true,
            },
        )
        .unwrap();
        stock::adjust(&tx, &session, product.id, 100, "Stock inicial").unwrap();
        let customer = customers::save(
            &tx,
            &session,
            &CustomerInput {
                id: None,
                name: "Cliente Factura S.L.".into(),
                nif: Some("B12345674".into()),
                phone: Some("955000000".into()),
                email: None,
                address: Some("Calle Mayor 1".into()),
                city: Some("Dos Hermanas".into()),
                postal_code: Some("41701".into()),
                province: Some("Sevilla".into()),
                notes: None,
                rgpd_consent: true,
                credit_limit_cents: 0,
                active: true,
            },
        )
        .unwrap();
        cash::open(&tx, &session, 0).unwrap();
        tx.commit().unwrap();
        (product, customer)
    };

    let draft = {
        let tx = conn.transaction().unwrap();
        let draft = invoices::save_draft(
            &tx,
            &session,
            &InvoiceDraftInput {
                id: None,
                customer_id: customer.id,
                payment_method: "CASH".into(),
                notes: Some("Borrador".into()),
                lines: vec![SaleLineInput {
                    product_id: product.id,
                    qty: 1,
                    discount_bps: 0,
                    unit_price_cents: None,
                }],
            },
        )
        .unwrap();
        tx.commit().unwrap();
        draft
    };
    assert_eq!(draft.total_cents, 1000);

    // Edición: dos unidades.
    let edited = {
        let tx = conn.transaction().unwrap();
        let edited = invoices::save_draft(
            &tx,
            &session,
            &InvoiceDraftInput {
                id: Some(draft.id),
                customer_id: customer.id,
                payment_method: "CARD".into(),
                notes: Some("Editado".into()),
                lines: vec![SaleLineInput {
                    product_id: product.id,
                    qty: 2,
                    discount_bps: 0,
                    unit_price_cents: None,
                }],
            },
        )
        .unwrap();
        tx.commit().unwrap();
        edited
    };
    assert_eq!(edited.total_cents, 2000);
    assert_eq!(invoices::list_drafts(&conn).unwrap().len(), 1);

    crate::db::set_setting(&conn, "invoice_numbering", "YEAR").unwrap();
    let result = {
        let tx = conn.transaction().unwrap();
        let result = invoices::issue_draft(&tx, &session, edited.id).unwrap();
        tx.commit().unwrap();
        result
    };
    assert_eq!(result.sale.doc_type, "INVOICE");
    assert!(result.sale.full_number.starts_with("F-2026-"));
    assert_eq!(result.sale.total_cents, 2000);
    assert_eq!(invoices::list_drafts(&conn).unwrap().len(), 0);
    let fiscal: i64 = conn
        .query_row("SELECT COUNT(*) FROM fiscal_records WHERE sale_id = ?1", [result.sale.id], |r| r.get(0))
        .unwrap();
    assert_eq!(fiscal, 1);
}

#[test]
fn ticket_se_convierte_en_factura() {
    use crate::services::invoices;
    use crate::services::stock;

    let mut conn = test_conn();
    let session = {
        let tx = conn.transaction().unwrap();
        let session = setup::complete_setup(&tx, &setup_input()).unwrap();
        tx.commit().unwrap();
        session
    };
    let (product, customer) = {
        let tx = conn.transaction().unwrap();
        let product = catalog::save_product(
            &tx,
            &session,
            &ProductInput {
                id: None,
                internal_code: "C001".into(),
                barcode: None,
                name: "Producto conversión".into(),
                category_id: None,
                sale_mode: "UNIT".into(),
                price_cents: 500,
                cost_cents: 200,
                vat_bps: 1000,
                min_stock: 0,
                allergens: String::new(),
                track_lots: false,
                shelf_life_days: None,
                default_supplier_id: None,
                favorite: false,
                active: true,
            },
        )
        .unwrap();
        stock::adjust(&tx, &session, product.id, 50, "Stock inicial").unwrap();
        let customer = customers::save(
            &tx,
            &session,
            &CustomerInput {
                id: None,
                name: "Cliente Conversión S.L.".into(),
                nif: Some("B12345674".into()),
                phone: None,
                email: None,
                address: Some("Calle Feria 2".into()),
                city: Some("Sevilla".into()),
                postal_code: Some("41003".into()),
                province: Some("Sevilla".into()),
                notes: None,
                rgpd_consent: true,
                credit_limit_cents: 0,
                active: true,
            },
        )
        .unwrap();
        cash::open(&tx, &session, 0).unwrap();
        tx.commit().unwrap();
        (product, customer)
    };

    let ticket = {
        let tx = conn.transaction().unwrap();
        let result = sales::create(
            &tx,
            &session,
            &SaleInput {
                doc_type: None,
                customer_id: None,
                notes: None,
                lines: vec![SaleLineInput {
                    product_id: product.id,
                    qty: 2,
                    discount_bps: 0,
                    unit_price_cents: None,
                }],
                payments: vec![PaymentInput {
                    method: "CASH".into(),
                    amount_cents: 1000,
                }],
                allow_expired: false,
                allow_negative: false,
                invoice_requested: false,
            },
        )
        .unwrap();
        tx.commit().unwrap();
        result.sale
    };
    assert_eq!(ticket.doc_type, "TICKET");
    assert_eq!(
        invoices::list_convertible_tickets(&conn, Some(&ticket.created_at[0..10]))
            .unwrap()
            .len(),
        1
    );

    let invoice = {
        let tx = conn.transaction().unwrap();
        let result = invoices::convert_ticket(&tx, &session, ticket.id, customer.id).unwrap();
        tx.commit().unwrap();
        result.sale
    };
    assert_eq!(invoice.doc_type, "INVOICE");
    assert!(invoice.full_number.starts_with("F-"));
    let credit: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sales WHERE doc_type = 'CREDIT_NOTE' AND original_sale_id = ?1",
            [ticket.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(credit, 1);
    assert_eq!(
        invoices::list_convertible_tickets(&conn, Some(&ticket.created_at[0..10]))
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn modo_demostracion_crea_datos_y_usuario_demo() {
    let conn = test_conn();
    let session = setup::start_demo(&conn).unwrap();
    assert_eq!(session.username, "demo");
    assert_eq!(session.full_name, "Usuario de demostración");
    assert!(setup::is_complete(&conn));
    let login = crate::services::auth::login(&conn, "demo", "demo123").unwrap();
    assert_eq!(login.username, "demo");
    let products: i64 = conn
        .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
        .unwrap();
    let suppliers: i64 = conn
        .query_row("SELECT COUNT(*) FROM suppliers", [], |r| r.get(0))
        .unwrap();
    let customers: i64 = conn
        .query_row("SELECT COUNT(*) FROM customers", [], |r| r.get(0))
        .unwrap();
    assert!(products >= 15, "productos demo: {products}");
    assert!(suppliers >= 1);
    assert!(customers >= 1);
    assert!(conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'demo_data'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap()
        == "1");
    // No se puede volver a lanzar la demo sobre una instalación ya configurada.
    assert!(setup::start_demo(&conn).is_err());
}

#[test]
fn permisos_por_modulo_excluyen_usuarios_y_ajustes() {
    let conn = test_conn();
    let session = setup::start_demo(&conn).unwrap();
    let cajero = users::create(
        &conn,
        &session,
        &NewUserInput {
            username: "cajero_permisos".into(),
            full_name: "Cajero con permisos".into(),
            role: Role::Cajero,
            secret: "1234".into(),
            secret_kind: "PIN".into(),
            nav_sections: Some(vec![
                "dashboard".into(),
                "pos".into(),
                "users".into(),
                "settings".into(),
                "cash".into(),
            ]),
        },
    )
    .unwrap();
    assert_eq!(cajero.nav_sections, vec!["cash", "dashboard", "pos"]);
    let users_list = users::list(&conn).unwrap();
    let admin = users_list.iter().find(|u| u.username == "demo").unwrap();
    assert!(admin.nav_sections.contains(&"settings".to_string()));
    assert!(admin.nav_sections.contains(&"users".to_string()));
}

#[test]
fn categorias_se_crean_editan_y_eliminan() {
    let conn = test_conn();
    let session = setup::start_demo(&conn).unwrap();
    let created = catalog::save_category(
        &conn,
        &session,
        &CategoryInput {
            id: None,
            name: "Temporada".into(),
            sort_order: 99,
            color: Some("#123456".into()),
            active: true,
        },
    )
    .unwrap();
    assert_eq!(created.name, "Temporada");
    let edited = catalog::save_category(
        &conn,
        &session,
        &CategoryInput {
            id: Some(created.id),
            name: "Temporada navideña".into(),
            sort_order: 98,
            color: Some("#654321".into()),
            active: false,
        },
    )
    .unwrap();
    assert_eq!(edited.name, "Temporada navideña");
    assert!(!edited.active);
    catalog::delete_category(&conn, &session, created.id).unwrap();
    let remaining: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM categories WHERE id = ?1",
            [created.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);

    // Una categoría con productos no se puede borrar.
    let used: i64 = conn
        .query_row(
            "SELECT category_id FROM products WHERE category_id IS NOT NULL LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(catalog::delete_category(&conn, &session, used).is_err());
}

#[test]
fn no_se_puede_vender_sin_caja_abierta() {
    let mut conn = test_conn();
    let session = {
        let tx = conn.transaction().unwrap();
        let session = setup::complete_setup(&tx, &setup_input()).unwrap();
        tx.commit().unwrap();
        session
    };
    let input = SaleInput {
        doc_type: None,
        customer_id: None,
        notes: None,
        lines: vec![],
        payments: vec![],
        allow_expired: false,
        allow_negative: false,
        invoice_requested: false,
    };
    let tx = conn.transaction().unwrap();
    let result = sales::create(&tx, &session, &input);
    assert!(result.is_err());
}




