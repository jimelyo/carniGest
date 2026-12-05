# CarniGest — Verificación frente al SRS v2.0

Documento de trazabilidad entre los requisitos del SRS (`CarniGest_01_Requisitos.md`) y la
implementación entregada. Se indican los requisitos **imprescindibles (M)**, las pruebas y la
evidencia disponible.

**Fecha de verificación:** 03/12/2026 · **Versión:** 1.0.0

---

## 1. Requisitos funcionales (M)

| Requisito | Implementación | Verificación |
|---|---|---|
| RF-AUT-01 | `screens/login.js`, `services/auth.rs` | Inicio de sesión con usuario + contraseña o PIN. Probado en ejecución real. |
| RF-AUT-02 | `commands/*` con `require_*`; `state.rs` | Comandos de escritura comprueban rol; compras e informes exigen ENCARGADO/ADMIN. |
| RF-AUT-03 | `services/users.rs` | Desactivación sin borrado y protección del último ADMIN activo. |
| RF-AUT-04 | `auth::change_own_secret`, Ajustes → Seguridad | Cambio de contraseña/PIN propio con verificación de la actual. |
| RF-AUT-05 | `auth::login` | 5 intentos fallidos → bloqueo 60 s; auditado. |
| RF-AUT-06 | `auth::hash_secret` | Argon2id con sal aleatoria; prueba unitaria. |
| RF-AUT-08 | `models::nav_sections`, `screens/users.js`, `router.js` | Permisos por lista de módulos por usuario; `users` y `settings` ADMIN_ONLY; rol como techo. |
| RF-CFG-01 | `screens/setup.js` | Asistente de 5 pasos probado sobre base vacía; crea el administrador y, opcionalmente, datos de ejemplo. |
| RF-CFG-02 | `store.businessName`, `settings::business_name` | «Mi Carnicería» por defecto en cabecera y tickets. |
| RF-CFG-03 | `validation::validate_spanish_id` | NIF/NIE/CIF validados en Rust; pruebas unitarias. |
| RF-CFG-04 | Ajustes → Negocio | Régimen GENERAL/RE; RE oculta el desglose de IVA en el ticket. |
| RF-CFG-05 | Tabla `vat_rates`, Ajustes → Stock | Tipos 0/4/10/21 editables y ampliables. |
| RF-CFG-06 | Tabla `payment_methods`, Ajustes → Ventas | Formas de pago del TPV: efectivo, tarjeta y Bizum (sin transferencia ni cuenta de cliente). |
| RF-CFG-07 | Ajustes → Ventas | Pie de ticket, copias, impresora, tipo de letra, tamaño (7-18 pt) y letra gruesa del ticket, con vista previa. |
| RF-CFG-08 | `allow_negative_stock` | Política avisar/bloquear aplicada en `sales::create`. |
| RF-CFG-09 | `expiry_alert_days` | Alertas de caducidad en panel y stock. |
| RF-CFG-10 | `data-theme` + Ajustes → Apariencia | Temas verde/azul/rojo. |
| RF-CFG-11 | `maintenance.rs`, Ajustes → Copias | Restablece datos de negocio conservando usuarios (incluidos bloqueados) y configuración; confirmación `REINICIAR`. |
| RF-UPD-01 | `commands/updater.rs`, `updater.js`, `tauri-plugin-updater` | Comprueba GitHub Releases al iniciar (ADMIN) y desde Ajustes → Copias; descarga e instala actualizaciones firmadas. |
| RF-CAT-01/02 | `services/catalog.rs`, `screens/products.js` | CRUD completo de productos y categorías (alta, edición y borrado); no se borra una categoría con productos. |
| RF-CAT-03 | `set_product_active` | Nunca se borran productos; se desactivan. |
| RF-CAT-04 | `db::normalize_text` | Búsqueda sin mayúsculas ni tildes; prueba unitaria. |
| RF-CAT-05 | `compute_margin` | Margen calculado en Rust y mostrado en el formulario. |
| RF-CAT-06 | `ProductFilter` | Filtros por categoría, estado, stock bajo y favoritos. |
| RF-PRV-01 | `services/suppliers.rs` | CRUD de proveedores e historial por periodo. |
| RF-CMP-01/02/03 | `services/purchases.rs` | Albarán, líneas, lote obligatorio, recepción con stock y coste. |
| RF-STK-01/02 | `products.stock_qty` + `stock_movements` | Movimientos inmutables por trigger. |
| RF-STK-03/04 | `stock::adjust`, `stock::waste` | Ajustes y mermas con motivo obligatorio. |
| RF-STK-05 | `sales::allocate_lots` | FEFO por caducidad y antigüedad. |
| RF-STK-06 | `stock::expiring_lots`, panel | Alertas de mínimo, caducados y próximos. |
| RF-TRZ-01/02 | Tabla `lots` | Lote, caducidad, coste y datos de origen. |
| RF-TRZ-03/04/05 | `sale_line_lots`, `traceability.rs` | Trazabilidad hacia delante y hacia atrás en la interfaz. |
| RF-CLI-01/02 | `services/customers.rs` | Ficha, RGPD, anonimización y exportación JSON. |
| RF-CLI-03/04/05 | `customer_ledger`, `register_payment` | Saldo, límite bloqueante y cobros. |
| RF-CAJ-01..06 | `services/cash.rs` | Apertura, movimientos, arqueo, Z, cierre inmutable y caja única. |
| RF-TPV-01..11, 14 | `screens/pos.js`, `sales.rs` | Venta por peso/unidad, descuentos, mixto, aparcadas, reimpresión y avisos. |
| RF-FAC-01/02/03 | `sales`, `counters`, Ajustes → Ventas | Series T/F/R correlativas, numeración de factura configurable (secuencial, año, mes o fecha) e inmutabilidad. |
| RF-FAC-04 | `documents.rs` | SHA-256 encadenado y verificación desde Informes; prueba de flujo. |
| RF-FAC-05 | `sales::credit_note` | Abono total/parcial con restitución de stock y lotes. Un CAJERO necesita el PIN de un ENCARGADO/ADMIN (verificado en Rust y auditado). |
| RF-FAC-06 | `services/invoices.rs`, pantalla Facturas | Listado filtrado, creación de facturas (con alta de cliente desde el formulario), borradores editables con vista previa e impresión/PDF, emisión, duplicado y conversión de ticket (abono + factura). Las emitidas son inmutables. |
| RF-FAC-07 | `ticket.js::invoiceHtml` | Factura completa imprimible/PDF con datos legales. |
| RF-FAC-08 | `services/verifactu.rs`, pantalla Veri*Factu | Registro de alta con huella SHA-256 oficial, XML AEAT, QR de cotejo, envío SOAP con certificado, declaración responsable y verificación de cadena. Probado con F1/F2/R5 y vector oficial de huella. |
| RF-FAC-09 | Informes → ventas | Exportación CSV del libro de documentos. |
| RF-GAS-01/02 | `services/expenses.rs` | Gastos con IVA soportado y filtros. |
| RF-INF-01..04, 06, 08, 09 | `services/reports.rs`, `screens/reports.js` | Ventas, productos, categorías, pagos, IVA, stock, mermas; CSV e impresión. |
| RF-DSH-01/03 | `reports::dashboard` | Tarjetas, avisos y accesos rápidos. |
| RF-BCK-01/02/03 | `services/backup.rs` | `VACUUM INTO`, copias automáticas y restauración con copia previa. |
| RF-AUD-01/02/03 | `db::audit`, triggers, pantalla Auditoría | Registro inmutable con filtros. |
| RF-UI-01..09, 12..16 | `src/i18n/es.js`, CSS, `ui.js`, pantallas | Español, formatos es-ES, paleta, navegación, diálogos y foco. |
| RF-UI-10/11/13 | `ui.js::dataTable`, formularios, estados vacíos | Tablas con orden y paginación, validación y estados. |

## 2. Requisitos no funcionales (M)

| Requisito | Evidencia |
|---|---|
| RNF-01 | Índices SQLite; consultas por producto y fecha; arranque inmediato con datos de ejemplo. |
| RNF-02 | `state.with_tx` usa `BEGIN IMMEDIATE`; ventas, compras, abonos, cierres y restauración. |
| RNF-03 | `PRAGMA wal_checkpoint(TRUNCATE)` al salir; `tauri-plugin-single-instance` probado. |
| RNF-04 | `withGlobalTauri: false`, CSP estricta, capacidades mínimas, sin acceso a disco desde JS. |
| RNF-05 | Datos locales, exportación JSON y anonimización de clientes. |
| RNF-07 | Capas `commands → services → db`; importes en `money.rs`. |
| RNF-08 | 32 pruebas `cargo test` (aritmética, FEFO, numeración, cadena, NIF, permisos, autorización y flujo completo). |
| RNF-09 | `db::migrate` con `PRAGMA user_version` y migraciones transaccionales. |
| RNF-10 | Instalador NSIS generado y probado (`dist/CarniGest_1.0.0_x64-setup.exe`). |
| RNF-12 | Migraciones incrementales; apertura de bases anteriores. |
| RNF-13 | Datos en `app_data_dir()` (`%APPDATA%\es.carnigest.desktop`). |

## 3. Criterios de aceptación globales

| Criterio | Estado |
|---|---|
| 1. Requisitos M y puertas de fase | Cumplido (matriz anterior). |
| 2. Flujo extremo a extremo | Verificado: configuración → compra con lote → caja → venta por peso con pago mixto → abono → cierre Z → informe de IVA. |
| 3. Cadena de documentos correcta y detección de alteración | Verificado con `verify_chain` y prueba de inmutabilidad por trigger. |
| 4. Persistencia tras reinicio | Comprobada con la base de ejemplo y reinicios de la aplicación. |
| 5. Interfaz en español, paleta y teclado | Comprobado en todas las pantallas; atajos F2/F4/F8/Esc/Enter en TPV. |
| 6. `cargo test` al 100 % | 32/32 pruebas correctas. |
| 7. Instalador en Windows y datos persistentes | Instalador NSIS probado; los datos viven en `%APPDATA%`, fuera de la instalación. |

## 4. Requisitos S/C no incluidos en esta entrega

| Requisito | Motivo |
|---|---|
| RF-TPV-12 (S) | La lectura de EAN-13 de balanza depende del formato del fabricante; el prefijo es configurable. |
| RF-TPV-13 (C) | Integración serie con balanza, fuera del alcance v1.0. |
| RF-STK-09 (C) | Despiece/transformación avanzado. |
| RF-CAT-08 (C) | Historial de precios (la auditoría registra cada cambio). |
| RNF-06 (C) | Cifrado SQLCipher con llavero del sistema. |
| RF-ETQ-02 (C) | Plantillas de etiqueta por tamaño (se incluye una plantilla de 70×50 mm). |

## 5. Pruebas automáticas

```
cd src-tauri
cargo test
```

Resultado: **32 pruebas superadas**. Cubren:

- Redondeo monetario, líneas de peso, descuentos y desglose de IVA (CA-TPV-01).
- Margen, formatos españoles, validación NIF/NIE/CIF, importes y pesos.
- Hash encadenado determinista y sensible a cambios.
- Bloqueo de PIN/contraseña y formato de secretos.
- Flujo completo: configuración, compra con lote, recepción, caja, venta con pago mixto,
  abono parcial, cierre de caja, verificación de cadena, inmutabilidad y venta a crédito.
- Autorización de abonos por un cajero con el PIN de un encargado.
- Facturación: guardar y editar un borrador, emitir la factura, eliminar el borrador y crear
  su registro fiscal; conversión de un ticket en abono + factura y exclusión posterior del
  ticket de la lista de convertibles. Vista previa del borrador y generación del documento
  imprimible/PDF mediante el diálogo del sistema (Microsoft Print to PDF).
- Permisos por módulo: un CAJERO con lista `dashboard,pos,cash` no recibe `users` ni
  `settings`; la navegación muestra solo Inicio, TPV y Caja.
- Categorías: alta, edición y borrado; el borrado se rechaza si la categoría tiene
  productos asignados.
- Restablecimiento: conserva usuarios (incluidos los bloqueados) y configuración, y deja
  productos, ventas, compras, clientes y auditoría operativa a cero.
- Actualizaciones: comprobación contra `releases/latest/download/latest.json`, firma
  minisign del instalador y aviso con notas de la versión.
- Numeración de facturas: formatos secuencial, por año, por mes y por fecha, y reinicio del
  contador por periodo sin colisionar con `UNIQUE(series, number)`.
- Huella Veri*Factu con el vector oficial de la AEAT, QR, alta F2, factura F1, abono R5 y
  encadenamiento de registros fiscales.

> El envío SOAP real a la AEAT requiere un certificado electrónico cualificado y no se ha
> podido ejecutar en este equipo. El XML, la huella, el QR, la cadena y la exportación sí se
> han verificado localmente; antes de producción debe probarse en el entorno de pruebas de
> la AEAT con el certificado del obligado tributario.
>
> Los XML generados para F1, F2 y R5 se han validado además contra los esquemas oficiales
> `SuministroLR.xsd` y `SuministroInformacion.xsd` de la AEAT con `lxml`, sin errores de
> validación.











