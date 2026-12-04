# CarniGest — Documento de Requisitos del Software (SRS)

**Sistema de gestión para carnicerías y tiendas de alimentación (España)**

| Campo | Valor |
|---|---|
| Nombre de trabajo del producto | **CarniGest** (nombre opcional y sustituible; ver RF-CFG-02) |
| Versión del documento | 2.0 (Edición Rust / Tauri) |
| Fecha | 03/12/2026 |
| Tipo de aplicación | Aplicación de escritorio nativa, uso local y sin conexión (offline-first) |
| Tecnología obligatoria | Rust (Tauri v2 backend + WebView frontend) y base de datos local SQLite (modo WAL) |
| Idioma por defecto | Español de España (`es-ES`) |
| Colores principales | Verde, azul y rojo |
| Documento complementario | `CarniGest_02_Plan_Implementacion.md` |

---

## 1. Introducción

### 1.1 Propósito
Este documento define **qué** debe hacer CarniGest: funciones, reglas de negocio, interfaz, calidad y requisitos legales. El **cómo** (orden de construcción, arquitectura de crates/módulos en Rust, comandos Tauri) está en el Plan de Implementación.

### 1.2 Alcance
CarniGest permite a una carnicería, charcutería o tienda de alimentación pequeña o mediana (1 a 5 puestos de trabajo en un mismo local) gestionar:

- Catálogo de productos (venta por peso y por unidad).
- Compras a proveedores, recepción de mercancía y **lotes con trazabilidad**.
- Stock, caducidades, mermas e inventario.
- Punto de venta (TPV) rápido con venta por peso.
- Caja diaria (apertura, movimientos, arqueo y cierre).
- Clientes, ventas a crédito ("cuenta del cliente" o "fiado") y facturas.
- Gastos, informes, resumen de IVA y copias de seguridad.

**Fuera de alcance de la versión 1.0**: ver sección 10.

### 1.3 Definiciones

| Término | Significado |
|---|---|
| TPV | Terminal Punto de Venta (pantalla de cobro) |
| PVP | Precio de venta al público, **IVA incluido** |
| Venta por peso | Producto cuyo precio es por kg y la cantidad se introduce en kg (se guarda en gramos enteros `i64`) |
| Lote | Partida de un producto recibida en una compra, con código, caducidad y datos de origen |
| FEFO | *First Expired, First Out*: se consume primero el lote que caduca antes |
| Ticket | Factura simplificada emitida en el TPV |
| Abono | Factura rectificativa que anula o devuelve total o parcialmente una venta |
| Merma | Pérdida de producto (caducidad, rotura, desperdicio de despiece, etc.) |
| RE | Régimen especial de recargo de equivalencia (habitual en comercio minorista) |
| SIF | Sistema Informático de Facturación (normativa antifraude, ver sección 9) |
| IPC / Command | Comunicación tipada entre el frontend (WebView) y el núcleo Rust mediante `tauri::command` |

### 1.4 Convenciones de este documento
- **Prioridad (MoSCoW)**: **M** = Imprescindible (v1.0), **S** = Recomendable (v1.0 si hay tiempo; si no, v1.1), **C** = Opcional (futuro).
- **Identificadores**: `RF-XXX-nn` funcional, `RN-nn` regla de negocio, `RNF-nn` no funcional, `CA-XXX-nn` criterio de aceptación.
- Todo requisito marcado **M** debe estar implementado y verificado para dar la versión 1.0 por terminada.

---

## 2. Descripción general

### 2.1 Perspectiva del producto
Aplicación de escritorio nativa compilada en Rust. Todos los datos se guardan en un fichero SQLite local (`carnigest.db`) en el equipo del comercio con integridad referencial (`PRAGMA foreign_keys = ON`) y modo WAL. No requiere internet ni servidor. Un único equipo contiene la base de datos (instalación monopuesto en v1.0).

### 2.2 Tipos de usuario

| Rol | Descripción | Uso típico |
|---|---|---|
| **ADMIN** (Propietario) | Control total | Configuración, usuarios, informes, copias |
| **ENCARGADO** | Gestión diaria sin administración del sistema | Compras, stock, precios, cierres de caja, informes |
| **CAJERO** | Solo ventas y consultas básicas | TPV, clientes, abrir/cerrar su caja |

### 2.3 Entorno operativo
- **Sistema principal**: Windows 10/11 de 64 bits (usando WebView2 nativo del sistema). Deseable: macOS y Linux (compilación nativa multiplataforma).
- Resolución mínima de pantalla: 1280×720. Soporte de pantalla táctil (botones grandes en TPV).
- Periféricos (todos opcionales): lector de códigos de barras (modo teclado), impresora de tickets de 80 mm, impresora de etiquetas, balanza.

### 2.4 Restricciones de diseño
1. **Rust + Tauri v2** para el núcleo y el shell de escritorio.
2. **SQLite embebido (`rusqlite` con `bundled`)** como único almacenamiento de datos de negocio. La base de datos se gestiona **exclusivamente en el backend Rust**; el frontend accede mediante comandos Tauri tipados (`invoke`).
3. Aplicación **100 % offline**.
4. Idioma por defecto **español (es-ES)**; todos los textos externalizados para poder añadir otros idiomas.
5. Paleta principal **verde, azul y rojo** (sección 5.2).
6. Sin dependencias innecesarias: binario autocontenido sin requerir Node.js ni runtimes externos en el equipo del cliente.

### 2.5 Suposiciones
- El comercio opera en España (EUR, IVA español, normativa alimentaria española y de la UE).
- Una sola moneda (EUR) y un solo local.
- El propietario es responsable de validar con su gestor/asesor fiscal el régimen de IVA y las obligaciones de facturación aplicables.

### 2.6 Ventajas y consideraciones de la arquitectura Rust
- **Compilación estática de SQLite**: Al compilar `rusqlite` con la característica `bundled`, SQLite queda integrado dentro del binario `.exe` sin depender de librerías externas ni sufrir incompatibilidades de ABI.
- **Seguridad de tipos y memoria**: Toda la lógica financiera, fiscal y de trazabilidad se ejecuta en Rust con tipos enteros estrictos (`i64`) y manejo explícito de errores (`Result<T, AppError>`).

---

## 3. Matriz de permisos por rol

| Módulo / acción | ADMIN | ENCARGADO | CAJERO |
|---|:---:|:---:|:---:|
| Iniciar sesión, cambiar su contraseña | ✔ | ✔ | ✔ |
| TPV: vender, aparcar, cobrar | ✔ | ✔ | ✔ |
| TPV: aplicar descuentos de línea | ✔ | ✔ | ✔ hasta el límite configurado (def. 10 %) |
| Emitir abono / devolución | ✔ | ✔ | ✖ (requiere PIN de encargado) |
| Abrir/cerrar caja propia | ✔ | ✔ | ✔ |
| Ver cierres de caja de otros | ✔ | ✔ | ✖ |
| Consultar productos y stock | ✔ | ✔ | ✔ (solo lectura) |
| Crear/editar productos y categorías | ✔ | ✔ | ✖ |
| Cambiar precios | ✔ | ✔ | ✖ |
| Proveedores y compras | ✔ | ✔ | ✖ |
| Ajustes de stock, mermas, inventario | ✔ | ✔ | ✖ |
| Clientes: crear/consultar | ✔ | ✔ | ✔ |
| Clientes: editar límite de crédito | ✔ | ✔ | ✖ |
| Cobros de cuenta de cliente | ✔ | ✔ | ✔ |
| Gastos | ✔ | ✔ | ✖ |
| Informes | ✔ | ✔ (sin informes de beneficio) | ✖ |
| Usuarios, configuración, copias de seguridad, auditoría | ✔ | ✖ | ✖ |

---

## 4. Requisitos funcionales

### 4.1 Acceso y usuarios (AUT)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-AUT-01 | La aplicación exige iniciar sesión con usuario y contraseña (o PIN numérico de 4 a 8 dígitos) al arrancar. | M |
| RF-AUT-02 | Existen los tres roles definidos en 2.2 con los permisos de la sección 3. Los permisos se comprueban **en el backend Rust**, no solo ocultando botones. | M |
| RF-AUT-03 | El ADMIN puede crear, editar y **desactivar** usuarios (nunca borrarlos). Siempre debe existir al menos un ADMIN activo. | M |
| RF-AUT-04 | Cada usuario puede cambiar su propia contraseña/PIN. | M |
| RF-AUT-05 | Tras 5 intentos fallidos seguidos, el usuario queda bloqueado 60 segundos. | M |
| RF-AUT-06 | Las contraseñas nunca se guardan en claro: se almacenan con hash criptográfico seguro (`Argon2id`) y sal aleatoria. | M |
| RF-AUT-07 | Cambio rápido de cajero en el TPV mediante PIN, sin cerrar la caja. | S |
| RF-AUT-08 | Bloqueo automático por inactividad (minutos configurables; por defecto desactivado). | S |

**CA-AUT-01**: Con 3 usuarios creados, cada uno solo ve los menús que su rol permite; si se invoca un comando Tauri no permitido (aunque sea manipulando la interfaz), el backend Rust devuelve el error "No tienes permiso para esta acción".

### 4.2 Primer arranque y configuración (CFG)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-CFG-01 | **Asistente de primer arranque** en español con pasos: (1) datos del negocio, (2) régimen de IVA, (3) crear usuario ADMIN, (4) elegir color principal, (5) cargar datos de ejemplo (sí/no). | M |
| RF-CFG-02 | **Nombre comercial opcional**. Si el usuario lo deja vacío se usa "Mi Carnicería". Se puede cambiar después en Configuración. Se muestra en cabecera y en tickets. | M |
| RF-CFG-03 | Datos fiscales del negocio: nombre o razón social, NIF/CIF, dirección, código postal, municipio, provincia, teléfono, email. El NIF se valida en Rust con el algoritmo español (NIF/NIE/CIF). | M |
| RF-CFG-04 | Régimen fiscal configurable: **General** o **Recargo de equivalencia** (afecta a tickets y compras; ver RN-12). | M |
| RF-CFG-05 | Tipos de IVA configurables con valores por defecto 4 %, 10 % y 21 % (y 0 % para exentos). | M |
| RF-CFG-06 | Formas de pago activables: efectivo, tarjeta, Bizum, transferencia, cuenta del cliente. (Bizum y tarjeta son solo un **registro**; no se integra con el datáfono.) | M |
| RF-CFG-07 | Texto de pie del ticket, número de copias a imprimir e impresora predeterminada. | M |
| RF-CFG-08 | Política de **stock negativo**: permitir con aviso (por defecto) o bloquear. | M |
| RF-CFG-09 | Días de antelación para alertas de caducidad (por defecto 3). | M |
| RF-CFG-10 | Tema de color principal elegible: verde (por defecto), azul o rojo. | M |
| RF-CFG-11 | Límite de descuento permitido al CAJERO (por defecto 10 %). | S |

### 4.3 Catálogo de productos (CAT)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-CAT-01 | CRUD de **categorías** (nombre, orden, color opcional). Se suministran categorías de ejemplo (Anexo D). | M |
| RF-CAT-02 | CRUD de **productos** con: código interno único, código de barras opcional, nombre, categoría, modo de venta (**PESO** o **UNIDAD**), PVP (IVA incl.) por kg o por unidad, precio de coste, tipo de IVA, stock mínimo, alérgenos (14 de declaración obligatoria), "controlar lotes", días de vida útil por defecto, proveedor habitual, favorito para el TPV, activo. | M |
| RF-CAT-03 | Los productos **no se borran** si tienen movimientos: se desactivan. | M |
| RF-CAT-04 | Búsqueda por nombre, código o código de barras, **insensible a mayúsculas y tildes** ("jamon" encuentra "Jamón"). | M |
| RF-CAT-05 | Mostrar el **margen** (%) calculado en el formulario a partir de PVP sin IVA y coste. | M |
| RF-CAT-06 | Listado con filtros: categoría, activo/inactivo, stock bajo, favoritos. | M |
| RF-CAT-07 | Importar y exportar productos en CSV (separador `;`, codificación UTF-8 con BOM, para abrir en Excel español). | S |
| RF-CAT-08 | Historial de cambios de precio por producto. | C |

**CA-CAT-01**: Crear "Chuletón de ternera", venta por PESO, 18,90 €/kg, IVA 10 %, controlar lotes; aparece en búsqueda al escribir "chuleton" y en el TPV si es favorito.

### 4.4 Proveedores (PRV)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-PRV-01 | CRUD de proveedores: nombre, NIF, teléfono, email, dirección, notas, activo. | M |
| RF-PRV-02 | Ficha de proveedor con historial de compras y total comprado por periodo. | S |

### 4.5 Compras y recepción de mercancía (CMP)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-CMP-01 | Registrar una **compra/albarán**: proveedor, nº de albarán/factura del proveedor, fecha y líneas (producto, cantidad, coste unitario). | M |
| RF-CMP-02 | Cada línea de un producto con "controlar lotes" exige: código de lote, fecha de caducidad (si aplica) y datos de origen (ver 4.7). | M |
| RF-CMP-03 | Al **confirmar la recepción** se crean los lotes, se suma el stock, se registran los movimientos y se actualiza el precio de coste del producto con el de la última compra. | M |
| RF-CMP-04 | Una compra recibida no es editable. Solo puede **anularse** si ningún lote de ella se ha consumido (la anulación revierte stock). | S |
| RF-CMP-05 | Marcar la compra como pagada/pendiente y consultar deudas con proveedores. | S |
| RF-CMP-06 | Con régimen RE, cada línea guarda el tipo de recargo aplicado (RN-12). | S |

### 4.6 Stock y lotes (STK)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-STK-01 | Stock actual por producto en kg (productos de peso) o unidades. | M |
| RF-STK-02 | **Registro inmutable de movimientos** de stock: compra, venta, devolución, ajuste, merma, inventario. Cada movimiento guarda fecha, usuario, producto, lote, cantidad con signo y motivo. | M |
| RF-STK-03 | **Ajuste manual** de stock con motivo obligatorio. | M |
| RF-STK-04 | **Mermas** con motivo: caducidad, rotura, desperdicio de despiece, consumo propio, otros. | M |
| RF-STK-05 | Las ventas consumen lotes automáticamente por **FEFO** (RN-08). | M |
| RF-STK-06 | Alertas: productos bajo stock mínimo y lotes que caducan en ≤ N días o ya caducados. | M |
| RF-STK-07 | **Inventario físico**: hoja de recuento por categoría; al confirmar se generan ajustes por las diferencias. | S |
| RF-STK-08 | Valoración de existencias (stock × coste). | S |
| RF-STK-09 | **Despiece/transformación**: consumir una pieza y generar varios cortes con rendimiento (%) y merma. | C |

### 4.7 Trazabilidad (TRZ)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-TRZ-01 | Cada lote guarda: producto, proveedor, código de lote, fecha de recepción, caducidad, cantidad inicial y restante, coste. | M |
| RF-TRZ-02 | Para **carne**, el lote admite los datos de origen exigibles en etiquetado: país de nacimiento, país de cría, país de sacrificio, nº de autorización/registro sanitario del matadero y de la sala de despiece, fecha de sacrificio y fecha de envasado/despiece. Campos opcionales en el sistema, obligatorios a nivel de proceso si el propietario los exige en su categoría. | M |
| RF-TRZ-03 | Cada línea de venta guarda qué lotes se descontaron (código y cantidad). | M |
| RF-TRZ-04 | **Consulta de trazabilidad hacia delante**: dado un lote, listar los tickets/facturas en los que se vendió (para retiradas de producto). | M |
| RF-TRZ-05 | **Consulta de trazabilidad hacia atrás**: dado un ticket, mostrar los lotes y proveedores de cada línea. | M |
| RF-TRZ-06 | Exportar el informe de trazabilidad a CSV y PDF. | S |

**CA-TRZ-01**: Tras vender 2 kg de un producto con lotes L1 (1,5 kg restantes, caduca antes) y L2, el ticket guarda L1:1,5 kg y L2:0,5 kg; la consulta del lote L1 muestra ese ticket.

### 4.8 Clientes (CLI)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-CLI-01 | CRUD de clientes: nombre/razón social, NIF, teléfono, email, dirección completa, notas, consentimiento RGPD (casilla y fecha), activo. | M |
| RF-CLI-02 | Los clientes no se borran (desactivar). A petición del cliente (RGPD) se puede **anonimizar** su ficha conservando los documentos fiscales. | S |
| RF-CLI-03 | **Cuenta del cliente**: saldo pendiente y límite de crédito (def. 0 = sin crédito). | M |
| RF-CLI-04 | Ventas con forma de pago "cuenta del cliente" suman al saldo; el sistema bloquea si se supera el límite. | M |
| RF-CLI-05 | Registrar **cobros** (efectivo, tarjeta, etc.) que reducen el saldo. Libro de movimientos por cliente. | M |
| RF-CLI-06 | Historial de compras del cliente. | S |
| RF-CLI-07 | Listado de morosos/saldos pendientes ordenable. | S |

### 4.9 Caja (CAJ)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-CAJ-01 | Para vender hay que tener una **caja abierta**. Apertura con fondo inicial (efectivo). | M |
| RF-CAJ-02 | **Movimientos de caja** manuales: entradas y salidas de efectivo con motivo (ej. pago a proveedor en mano, retirada). | M |
| RF-CAJ-03 | **Cierre de caja** (arqueo): el sistema calcula el efectivo esperado (RN-10); el usuario introduce el efectivo contado; se registra la diferencia. | M |
| RF-CAJ-04 | Informe de cierre (Z): ventas por forma de pago, desglose de IVA, nº de tickets, abonos, movimientos, diferencia. Imprimible. | M |
| RF-CAJ-05 | Un cierre no se puede reabrir ni editar. | M |
| RF-CAJ-06 | Solo una caja abierta a la vez en v1.0. | M |

### 4.10 Punto de venta (TPV)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-TPV-01 | Pantalla dividida: productos/favoritos y búsqueda a la izquierda; carrito y totales a la derecha. | M |
| RF-TPV-02 | Añadir productos por: botón de favorito, búsqueda de texto o lector de código de barras (entrada rápida terminada en Enter). | M |
| RF-TPV-03 | **Venta por peso**: al elegir un producto de peso se pide el peso en kg (teclado numérico en pantalla, coma decimal, hasta 3 decimales). | M |
| RF-TPV-04 | Modificar cantidad, eliminar línea y **descuento % por línea** (límite por rol). | M |
| RF-TPV-05 | Los totales, desglose de IVA y redondeos los **calcula el backend Rust** (el frontend nunca calcula dinero). | M |
| RF-TPV-06 | Cobro con **pago mixto**: varias formas de pago en una venta; cálculo de cambio en efectivo. | M |
| RF-TPV-07 | **Aparcar** ventas en curso y recuperarlas. | M |
| RF-TPV-08 | Asociar un cliente a la venta (opcional; obligatorio para "cuenta del cliente" y para factura completa). | M |
| RF-TPV-09 | Tras cobrar: imprimir ticket (o no), y la pantalla queda lista para la siguiente venta. | M |
| RF-TPV-10 | Atajos de teclado (Anexo E). | M |
| RF-TPV-11 | Reimprimir el último ticket y consultar tickets del día. | M |
| RF-TPV-12 | Lectura de **códigos EAN-13 de precio/peso variable** generados por balanzas (prefijo configurable). | S |
| RF-TPV-13 | Integración directa con balanza por puerto serie/USB (`serialport` crate). | C |
| RF-TPV-14 | Aviso en pantalla al vender un producto con stock insuficiente o con lote caducado. | M |

**CA-TPV-01**: Con 0,350 kg de un producto a 12,40 €/kg (IVA 10 %) y 2 unidades de otro a 1,50 € (IVA 21 %), el total es 7,34 € (4,34 € + 3,00 €). Si se paga con 5,00 € de tarjeta y el cliente entrega 10,00 € en efectivo, la parte en efectivo es 2,34 € y el cambio es **7,66 €** (RN-09). El desglose de IVA es: 10 % → base 3,95 € + cuota 0,39 €; 21 % → base 2,48 € + cuota 0,52 €.

### 4.11 Facturación y documentos (FAC)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-FAC-01 | Cada venta genera un **documento numerado correlativamente**: ticket (factura simplificada, serie `T`), factura completa (serie `F`, requiere cliente con NIF y dirección) o abono (serie `R`). | M |
| RF-FAC-02 | La numeración es **correlativa, sin saltos ni duplicados**, por serie. | M |
| RF-FAC-03 | **Los documentos emitidos son inmutables**: no se editan ni se borran (protegido tanto en lógica Rust como mediante triggers SQLite). Una corrección se hace con un **abono** que referencia al original. | M |
| RF-FAC-04 | Cada documento guarda un **hash SHA-256 encadenado** (huella) con el del documento anterior, para detectar manipulaciones. Existe una función de **verificación de integridad** de la cadena. | M |
| RF-FAC-05 | **Devolución/abono** total o parcial: restituye stock (opcional por línea) y devuelve el importe en la forma de pago elegida; las cantidades y totales del abono son negativos. | M |
| RF-FAC-06 | Convertir un ticket en **factura completa** a petición del cliente (genera abono implícito del ticket y nueva factura, o factura que lo sustituya, según RN-13). | S |
| RF-FAC-07 | Imprimir/guardar en PDF la factura completa con todos los datos legales (emisor, receptor, desglose de IVA). | M |
| RF-FAC-08 | Código QR y envío de registros a la AEAT (VERI*FACTU). Ver sección 9. | S |
| RF-FAC-09 | Libro de facturas emitidas exportable a CSV. | M |

### 4.12 Gastos (GAS)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-GAS-01 | Registrar gastos: fecha, concepto, categoría (alquiler, suministros, nóminas, mantenimiento, otros), importe, IVA soportado opcional, proveedor opcional, forma de pago. | M |
| RF-GAS-02 | Listado y filtros por fecha y categoría. | M |
| RF-GAS-03 | Un gasto pagado en efectivo desde caja genera un movimiento de caja si hay caja abierta (casilla). | S |

### 4.13 Informes (INF)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-INF-01 | **Ventas** por día/semana/mes con total, nº de tickets y ticket medio. | M |
| RF-INF-02 | Ventas por producto y por categoría (cantidad e importe) y ranking de más vendidos. | M |
| RF-INF-03 | Ventas por forma de pago. | M |
| RF-INF-04 | **Resumen de IVA** por trimestre: base y cuota por tipo (repercutido de ventas; soportado de compras y gastos con IVA). Informativo, no sustituye a la declaración oficial. | M |
| RF-INF-05 | **Margen bruto** por producto y global (solo ADMIN). | S |
| RF-INF-06 | Stock valorado, stock bajo, caducidades próximas y mermas por motivo. | M |
| RF-INF-07 | Cuentas por cobrar (clientes) y por pagar (proveedores). | S |
| RF-INF-08 | Exportación de cada informe a **CSV** y a **PDF** (impresión del informe). | M |
| RF-INF-09 | Todos los informes aceptan rango de fechas con atajos: hoy, ayer, esta semana, este mes, este trimestre, personalizado. | M |

### 4.14 Panel de inicio (DSH)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-DSH-01 | Tarjetas: ventas de hoy, nº de tickets, caja (abierta/cerrada), productos bajo stock, lotes por caducar. | M |
| RF-DSH-02 | Gráfico sencillo de ventas de los últimos 7 días (dibujado con HTML/CSS/SVG propio, sin librerías). | S |
| RF-DSH-03 | Accesos rápidos: Nueva venta, Nueva compra, Ajustar stock. | M |

### 4.15 Etiquetas y balanza (ETQ)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-ETQ-01 | Imprimir etiqueta de producto: nombre, precio/kg, peso, importe, fecha de envasado, caducidad, lote, alérgenos y código de barras. | S |
| RF-ETQ-02 | Plantillas de etiqueta por tamaño. | C |

### 4.16 Copias de seguridad (BCK)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-BCK-01 | **Copia de seguridad manual** a una carpeta elegida por el usuario (fichero `.db` generado de forma consistente mediante la API `VACUUM INTO` / Online Backup de SQLite, con fecha y hora en el nombre). | M |
| RF-BCK-02 | **Copia automática** al cerrar la aplicación o al cerrar caja (configurable), conservando las últimas N (por defecto 10). | M |
| RF-BCK-03 | **Restaurar** desde una copia con confirmación explícita; antes de restaurar se hace una copia automática del estado actual. | M |
| RF-BCK-04 | Aviso si hace más de 7 días que no se hace copia a una carpeta externa. | S |

### 4.17 Auditoría (AUD)

| ID | Requisito | Prio |
|---|---|:---:|
| RF-AUD-01 | Registro de acciones sensibles: inicios de sesión (correctos y fallidos), cambios de precio, ajustes y mermas, abonos, cierres de caja, copias/restauraciones, cambios de usuarios y de configuración. | M |
| RF-AUD-02 | Pantalla de consulta del registro (solo ADMIN) con filtros por fecha, usuario y tipo. | M |
| RF-AUD-03 | El registro de auditoría no se puede editar ni borrar desde la aplicación (protegido con triggers `BEFORE UPDATE/DELETE` en SQLite). | M |

---

## 5. Requisitos de interfaz de usuario (UI/UX)

### 5.1 Idioma
- **RF-UI-01 (M)** Toda la interfaz, mensajes de error, tickets e informes están en **español de España** por defecto.
- **RF-UI-02 (M)** Ningún texto visible está escrito directamente en el código de las pantallas: se obtienen de un diccionario `es` mediante una función `t('clave')`. Esto permite añadir catalán, euskera, gallego o inglés en el futuro.
- **RF-UI-03 (M)** Formatos españoles: moneda `1.234,56 €`, fecha `dd/mm/aaaa`, hora de 24 h, decimales con **coma**, miles con punto, primer día de la semana el lunes. Los campos numéricos aceptan coma y punto como separador decimal.
- **RF-UI-04 (M)** Etiquetas de botones en infinitivo ("Guardar", "Cancelar", "Cobrar"); mensajes claros, sin jerga técnica ni códigos de error visibles al usuario.

### 5.2 Colores principales (verde, azul y rojo)

| Rol de color | Uso | Valor |
|---|---|---|
| **Verde** (principal por defecto) | Acción principal, confirmar, cobrar, estado correcto, stock correcto | `#2E7D32` (oscuro `#1B5E20`, claro `#E8F5E9`) |
| **Azul** | Navegación (barra lateral), enlaces, información, acciones secundarias | `#1565C0` (oscuro `#0D47A1`, claro `#E3F2FD`) |
| **Rojo** | Eliminar, anular, errores, stock bajo, caducidad, importes en deuda | `#C62828` (oscuro `#8E0000`, claro `#FFEBEE`) |
| Neutros | Fondo `#F5F7F6`, superficie `#FFFFFF`, texto `#1F2933`, borde `#D9E0DC`, texto secundario `#52606D` | — |

- **RF-UI-05 (M)** Los tres colores se definen como variables CSS y se usan con el significado de la tabla.
- **RF-UI-06 (M)** El usuario puede elegir el **color principal** de la aplicación entre verde, azul y rojo (RF-CFG-10). Los colores semánticos de peligro (rojo) y éxito (verde) se mantienen en todos los temas, y **nunca se transmite un estado solo con el color**: siempre hay icono o texto.
- **RF-UI-07 (M)** Contraste mínimo WCAG AA (4,5:1) entre texto y fondo.

### 5.3 Estructura y navegación
- **RF-UI-08 (M)** Barra lateral izquierda con: Inicio, TPV, Caja, Productos, Stock, Compras, Proveedores, Clientes, Gastos, Informes, Trazabilidad, Ajustes (los elementos se ocultan según el rol).
- **RF-UI-09 (M)** Cabecera con nombre del negocio, usuario actual, estado de caja y botón de cerrar sesión.
- **RF-UI-10 (M)** Tablas con búsqueda, ordenación por columna y paginación (50 filas por página).
- **RF-UI-11 (M)** Formularios con validación en línea y mensajes junto al campo.
- **RF-UI-12 (M)** Confirmación obligatoria antes de acciones destructivas o irreversibles (anular, cerrar caja, restaurar copia).
- **RF-UI-13 (M)** Estados vacíos con mensaje útil ("Aún no hay productos. Crea el primero.") y estados de carga.

### 5.4 Usabilidad y accesibilidad
- **RF-UI-14 (M)** TPV operable al 100 % con teclado y con pantalla táctil (objetivos táctiles ≥ 44 px).
- **RF-UI-15 (M)** Tipografía mínima 14 px (16 px en formularios; 18 px o más en importes del TPV).
- **RF-UI-16 (M)** Foco visible, orden de tabulación lógico, `label` asociado a cada campo, atributos ARIA en diálogos y alertas.
- **RF-UI-17 (S)** Tamaño de letra ajustable (normal / grande).

---

## 6. Requisitos no funcionales

| ID | Requisito | Prio |
|---|---|:---:|
| RNF-01 | **Rendimiento**: arranque < 1,5 s con 5.000 productos y 100.000 documentos; añadir una línea al TPV < 50 ms; búsqueda de producto < 100 ms mediante índices SQLite. | M |
| RNF-02 | **Fiabilidad**: toda operación que toque varias entidades (p. ej. completar una venta) se ejecuta en **una única transacción SQLite (`BEGIN IMMEDIATE ... COMMIT`)**: o se guarda todo o nada. | M |
| RNF-03 | **Integridad**: cierre ordenado de conexiones SQLite (`PRAGMA wal_checkpoint(TRUNCATE)`) al salir; una sola instancia de la aplicación mediante `tauri-plugin-single-instance`. | M |
| RNF-04 | **Seguridad de Tauri**: `withGlobalTauri: false` (o capacidades estrictas en `capabilities/default.json`), política CSP estricta, lista blanca explícita de comandos autorizados, sin acceso directo a sistema de archivos desde el frontend, sin cargar contenido remoto. | M |
| RNF-05 | **Privacidad (RGPD/LOPDGDD)**: datos personales solo en local; minimización; posibilidad de exportar y anonimizar datos de un cliente. | M |
| RNF-06 | **Cifrado en reposo** opcional de la base de datos mediante SQLCipher (`bundled-sqlcipher`) con clave almacenada en el almacén seguro del sistema (`keyring`). | C |
| RNF-07 | **Mantenibilidad**: código Rust modular (`commands/` → `services/` → `db/`), nombres en inglés para código y español para interfaz, comentarios en español, funciones puras para cálculos. | M |
| RNF-08 | **Pruebas**: cálculos monetarios, FEFO, numeración, hash encadenado y permisos cubiertos con pruebas automáticas (`cargo test`). | M |
| RNF-09 | **Migraciones**: cada cambio de esquema incrementa `PRAGMA user_version` y ejecuta migraciones SQL embebidas transaccionales que no pierden datos. | M |
| RNF-10 | **Instalador** para Windows (NSIS y MSI generados por `cargo tauri build`) con icono, nombre y versión; actualización manual (instalar encima conserva datos). | M |
| RNF-11 | **Registros técnicos** (log) en fichero con rotación (`tracing-appender`), sin datos personales ni contraseñas. | S |
| RNF-12 | **Compatibilidad**: la base de datos y copias creadas con una versión se abren con las versiones posteriores. | M |
| RNF-13 | **Datos de usuario** en la carpeta `app_data_dir()` de Tauri (`%APPDATA%\es.carnigest.desktop`), nunca dentro de la carpeta de instalación. | M |

---

## 7. Modelo de datos conceptual (Relacional SQLite)

Tablas principales (el DDL SQL exacto se define en el Plan de Implementación, Fase 2):

| Tabla | Descripción | Relaciones clave |
|---|---|---|
| `settings` | Configuración clave/valor | — |
| `users` | Usuarios y roles | — |
| `categories` | Categorías de producto | 1 categoría → N productos |
| `products` | Producto del catálogo | `FK category_id`, `FK default_supplier_id` |
| `suppliers` | Proveedor | 1 proveedor → N compras, N lotes |
| `purchases` + `purchase_lines` | Compra/albarán y líneas | `FK supplier_id`, `FK product_id`, `FK lot_id` |
| `lots` | Lote con trazabilidad | `FK product_id`, `FK supplier_id`, `FK purchase_id` |
| `stock_movements` | Historial de stock (inmutable) | `FK product_id`, `FK lot_id`, `FK user_id` |
| `customers` | Cliente | 1 cliente → N ventas, N movimientos de cuenta |
| `customer_ledger` | Movimientos de cuenta de cliente | `FK customer_id`, `FK sale_id` |
| `cash_sessions` + `cash_movements` | Caja y movimientos | `FK user_id` |
| `sales` + `sale_lines` + `sale_line_lots` + `sale_payments` | Documento de venta (ticket/factura/abono) | `FK customer_id`, `FK cash_session_id`, `FK user_id`, `FK original_sale_id` |
| `parked_sales` | Venta aparcada | `FK user_id` |
| `expenses` | Gasto | `FK supplier_id` |
| `audit_logs` | Registro de auditoría (inmutable) | `FK user_id` |
| `counters` | Contadores correlativos por serie | — |

---

## 8. Reglas de negocio

| ID | Regla |
|---|---|
| RN-01 | **Dinero** siempre como **entero `i64` en céntimos** (`1250` = 12,50 €). Prohibido usar coma flotante (`f32`/`f64`) para almacenar o calcular importes. |
| RN-02 | **Cantidades**: productos de PESO en **gramos enteros (`i64`)**; productos de UNIDAD en unidades enteras (`i64`). En pantalla los pesos se muestran en kg con 3 decimales. |
| RN-03 | Los **PVP incluyen IVA**. El IVA se desglosa en el documento. |
| RN-04 | **Importe de línea** (PESO) = redondeo mitad hacia arriba (`round_half_up`) de `(precio_kg_céntimos * gramos) / 1000` usando aritmética entera `i128`; (UNIDAD) = `precio * unidades`. El descuento de línea es `round_half_up((importe * pct_bps) / 10000)` y se resta. |
| RN-05 | **Desglose de IVA**: se agrupan los importes de línea por tipo de IVA (en puntos básicos, ej. `1000` = 10 %); por cada grupo `base = round_half_up(total_grupo * 10000 / (10000 + tipo_bps))` y `cuota = total_grupo - base`. El total del documento es la suma de los grupos. |
| RN-06 | El **ticket** (factura simplificada) se usa por defecto. Solo se emite **factura completa** si hay cliente con NIF y dirección. |
| RN-07 | **Numeración** correlativa por serie (`T`, `F`, `R`), asignada dentro de la misma transacción SQLite (`BEGIN IMMEDIATE`) que guarda el documento. Formato visible: `T-000123`. |
| RN-08 | **FEFO**: al vender, se consumen primero los lotes con caducidad más próxima (los lotes sin caducidad al final; empate: el más antiguo por recepción). Si no hay stock de lotes suficiente, la parte restante se vende sin lote y se avisa. |
| RN-09 | **Cobro**: la suma de pagos no efectivo no puede exceder el total. La parte en efectivo es `total - pagos no efectivo`; el cambio es `efectivo entregado - parte en efectivo` y solo se aplica al efectivo. Los pagos se guardan por su importe neto (sin cambio). |
| RN-10 | **Efectivo esperado en caja** = fondo inicial + pagos en efectivo de documentos de la sesión (los abonos restan) + entradas manuales − salidas manuales. |
| RN-11 | **Inmutabilidad**: un documento emitido, un movimiento de stock, un cierre de caja y un registro de auditoría no se modifican ni borran (protegido en código Rust y mediante triggers SQLite). |
| RN-12 | **Recargo de equivalencia**: con RE, el ticket **no desglosa IVA** y en las compras se registra el recargo (por defecto 0,5 % para IVA 4 %, 1,4 % para 10 % y 5,2 % para 21 %, editables). Validar con el asesor fiscal. |
| RN-13 | Un **abono** copia las líneas del original con cantidades e importes negativos, referencia al documento original y no puede devolver más de lo vendido. |
| RN-14 | **Cuenta del cliente**: `saldo + importe_a_crédito <= límite` o la venta se rechaza. |
| RN-15 | Un **producto inactivo** no aparece en el TPV ni en compras nuevas, pero se conserva en históricos. |
| RN-16 | **Stock negativo**: según RF-CFG-08. En modo "bloquear", la venta se rechaza si falta stock. |
| RN-17 | **Caducidad**: se alerta cuando `fecha_caducidad - hoy <= N días`. Un lote caducado no se vende sin confirmación expresa. |
| RN-18 | **Cada comando de escritura** comprueba el rol del usuario en el backend Rust. |

---

## 9. Requisitos legales y normativos (España/UE)

> **Aviso importante**: esta sección recoge obligaciones habituales para orientar el diseño. No constituye asesoramiento legal ni fiscal. **El propietario y quien distribuya el software deben validar su aplicación con un asesor fiscal y, en su caso, un experto en normativa antifraude**, porque estas normas cambian con frecuencia.

### 9.1 Sistemas informáticos de facturación (antifraude / VERI*FACTU)
- Marco: Ley 11/2021 (antifraude) y Real Decreto 1007/2023 (Reglamento de requisitos de los sistemas informáticos de facturación).
- Exige que el software de facturación garantice **integridad, conservación, accesibilidad, legibilidad, trazabilidad e inalterabilidad** de los registros, con huella encadenada, y permite el envío voluntario a la AEAT (VERI*FACTU) o el modo no verificable.
- **Decisión de diseño**: la versión 1.0 incluye la **base técnica** (RF-FAC-02 a 04: documentos inmutables con triggers SQLite, numeración correlativa, hash SHA-256 encadenado, abonos en lugar de borrados). El **cumplimiento completo** (formato XML oficial, firma electrónica XAdES, QR y envío telemático mediante `reqwest`) es el requisito **RF-FAC-08 (S)** y debe desarrollarse siguiendo la documentación oficial de la Sede Electrónica de la AEAT y validarse con un especialista antes de comercializar el producto a terceros.

### 9.2 Facturación
- Real Decreto 1619/2012 (obligaciones de facturación): factura simplificada (ticket) permitida con carácter general hasta 400 € (IVA incluido); factura completa cuando el cliente lo solicita y es empresario/profesional o lo pide con sus datos; factura rectificativa para correcciones.
- Contenido mínimo: número y serie, fecha, datos del emisor (nombre, NIF, domicilio), descripción, base, tipo y cuota de IVA, total.

### 9.3 IVA e impuestos
- Tipos habituales: 4 % (alimentos básicos), 10 % (carne y alimentos en general) y 21 % (bebidas alcohólicas, productos no alimenticios, etc.). **Son configurables (RF-CFG-05)** y el propietario debe validarlos con su gestor.
- Régimen de recargo de equivalencia para comercio minorista (RN-12).

### 9.4 Seguridad alimentaria y trazabilidad
- Reglamento (CE) 178/2002: trazabilidad "un paso atrás, un paso adelante" de los alimentos.
- Etiquetado y origen de la carne: Reglamento (CE) 1760/2000 (vacuno) y Reglamento (UE) 1337/2013 (porcino, ovino, caprino y aves frescas).
- Información de **alérgenos**: Reglamento (UE) 1169/2011 (14 alérgenos de declaración obligatoria, Anexo B).
- Autocontrol (APPCC): CarniGest facilita la trazabilidad y las alertas de caducidad pero **no sustituye al plan APPCC**.

### 9.5 Protección de datos
- RGPD (UE 2016/679) y LOPDGDD (LO 3/2018): base legal, minimización, derechos de acceso/rectificación/supresión, registro de consentimientos (RF-CLI-01/02, RNF-05).

### 9.6 Conservación
- Los documentos fiscales y registros contables no se pueden borrar desde la aplicación (RN-11). El periodo mínimo de conservación aplicable debe confirmarlo el asesor.

---

## 10. Fuera de alcance de la versión 1.0 (hoja de ruta)

- Multi-local, multi-equipo, red local o sincronización en la nube.
- Tienda online, pedidos por teléfono/WhatsApp, reparto a domicilio.
- Integración directa con datáfono, balanzas con protocolos propietarios y cajón portamonedas.
- Contabilidad completa, nóminas, presentación telemática de modelos (303, 390…).
- Factura electrónica estructurada (FacturaE) para administración pública.
- Gestión de fidelización/puntos, promociones 2×1.
- Despiece avanzado y recetas de elaborados propios (RF-STK-09 es opcional).
- Aplicación móvil.

---

## 11. Riesgos y supuestos

| ID | Riesgo | Impacto | Mitigación |
|---|---|---|---|
| RIE-01 | Ausencia de WebView2 en versiones antiguas de Windows 10 | Bajo | El instalador NSIS de Tauri v2 incluye comprobación/descarga automática del runtime WebView2 de Microsoft |
| RIE-02 | Bloqueos por concurrencia en SQLite (`SQLITE_BUSY`) | Medio | Configurar `PRAGMA journal_mode = WAL`, `PRAGMA busy_timeout = 5000` y pool/mutex controlado en el estado de Tauri |
| RIE-03 | Cambios normativos (Verifactu, IVA) | Alto | Tipos configurables; arquitectura de documentos inmutables; validación con asesor |
| RIE-04 | Pérdida de datos por avería del equipo | Alto | Copias atómicas con `VACUUM INTO` y recordatorio de copia externa (RF-BCK-*) |
| RIE-05 | Errores de redondeo en importes | Medio | Enteros `i64`/`i128` en céntimos y gramos, cálculos solo en Rust, pruebas unitarias con `cargo test` |
| RIE-06 | Fichero SQLite abierto por dos procesos | Medio | Bloqueo de instancia única mediante `tauri-plugin-single-instance` (RNF-03) |
| RIE-07 | El modelo de IA implementador se desvía del diseño | Medio | Plan por fases con puertas de verificación (`cargo check` / `cargo test`) y reglas explícitas |

---

## 12. Criterios de aceptación globales de la versión 1.0

1. Todos los requisitos **M** están implementados y cada fase del plan pasó su lista de verificación.
2. Flujo extremo a extremo correcto: primer arranque → crear productos → registrar compra con lotes → abrir caja → vender por peso y por unidad con pago mixto → abono parcial → cerrar caja → informe de IVA → copia de seguridad → restaurar.
3. La verificación de integridad de la cadena de documentos devuelve "correcta" tras el flujo anterior y detecta una alteración inducida manualmente en pruebas.
4. Tras cerrar y reabrir la aplicación, los datos persisten.
5. La interfaz está íntegramente en español, usa verde/azul/rojo según 5.2 y es operable con teclado.
6. Las pruebas automáticas (`cargo test`) pasan al 100 %.
7. Se genera un instalador de Windows (`cargo tauri build`) que instala y ejecuta la aplicación en un equipo limpio, y los datos sobreviven a una reinstalación.

---

## Anexos

*(Los Anexos A, B, C, D, E y F se mantienen idénticos en contenido funcional al documento original).*