# CarniGest — Plan de Implementación Detallado (Guía de Construcción en Rust)

**Documento complementario a `CarniGest_01_Requisitos.md` (SRS v2.0)**

| Campo | Valor | 
| ----- | ----- | 
| Producto | **CarniGest** — Gestión de Carnicerías y Alimentación (España) | 
| Audiencia de este documento | Agente/modelo de IA implementador o desarrollador | 
| Stack tecnológico fijado | **Rust (edition 2021)** + **Tauri v2** + **SQLite (`rusqlite` bundled)** + **HTML5/CSS3/Vanilla JS (ES Modules)** | 
| Idioma de código vs. UI | Código/archivos/tablas en **Inglés**; Interfaz/mensajes/comentarios en **Español (`es-ES`)** | 
| Regla de oro | **No avanzar de fase sin superar la Puerta de Verificación (Gate) de la fase actual.** | 

## 1. Reglas de oro para el agente implementador

Antes de escribir una sola línea de código, interioriza estas **10 restricciones inviolables**. Violar cualquiera invalidará la aplicación:

 1. **Aislamiento estricto de SQLite en Rust**: Toda consulta SQL (`rusqlite`) reside exclusivamente en `src-tauri/src/db/` y `src-tauri/src/services/`. El frontend (`src/`) nunca accede directamente al disco ni a SQLite; se comunica únicamente mediante `window.__TAURI__.core.invoke('comando', payload)` encapsulado en `src/utils/api.js`.

 2. **Aritmética entera obligatoria (`i64` / `i128`) (RN-01, RN-02)**:

    * Todos los importes monetarios se almacenan y calculan en **céntimos enteros (`i64`)** (`18,90 €` → `1890`). Prohibido usar `f32`/`f64` para dinero.

    * Todos los tipos impositivos (IVA y recargo de equivalencia) se almacenan en **puntos básicos enteros (`i64`)** (`10 %` → `1000`, `1,4 %` → `140`, `5,2 %` → `520`) para eliminar cualquier decimal flotante en Rust.

    * Todos los productos de tipo `PESO` se almacenan y calculan en **gramos enteros (`i64`)** (`0,350 kg` → `350`).

    * El frontend **nunca** calcula totales, impuestos ni cambios; invoca el comando Rust `preview_sale_totals` o `create_sale`.

 3. **Transacciones atómicas ACID (RNF-02)**: Toda operación que modifique más de una tabla o cree registros dependientes (ventas, abonos, compras, cierres de caja, ajustes, restauración) debe ocurrir dentro de una única transacción `let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?; ... tx.commit()?;`.

 4. **Inmutabilidad fiscal y de auditoría (RN-11)**: Nunca ejecutes `DELETE` ni `UPDATE` sobre `sales`, `stock_movements`, `cash_sessions` (cerradas) o `audit_logs`. Refuerza esta regla creando **triggers SQLite** `BEFORE UPDATE` y `BEFORE DELETE` que lancen `RAISE(ABORT, 'Registro inmutable')`.

 5. **Seguridad Tauri v2 (RNF-04)**: Configura `capabilities/default.json` con el principio de mínimo privilegio y establece una política CSP estricta en `tauri.conf.json`. Ningún CDN externo (ni Google Fonts, ni Bootstrap CDN, ni Chart.js CDN). Todo debe ser 100 % local y offline.

 6. **Internacionalización desde el minuto 1 (RF-UI-02)**: Ningún texto visible en pantalla puede estar escrito "a fuego" (*hardcoded*) en HTML o JS de vistas. Todo pasa por `t('clave')` leyendo `src/i18n/es.js`.

 7. **Paleta de 3 colores principales (RF-UI-05/06)**: Usa únicamente las variables CSS definidas (`--primary-*`, `--green-*`, `--blue-*`, `--red-*` y neutros). El usuario puede alternar el color principal entre Verde (`#2E7D32`), Azul (`#1565C0`) y Rojo (`#C62828`), manteniendo los semánticos de éxito (verde) y peligro (rojo).

 8. **Validación de permisos en Backend Rust (RF-AUT-02)**: Cada `#[tauri::command]` de escritura o consulta restringida verifica la sesión activa almacenada en el estado gestionado (`State<AppState>`) y el rol del usuario antes de abrir transacción.

 9. **Sin bundlers ni frameworks frontend pesados**: No instales Node.js, npm, React, Vue ni Tailwind. Tauri v2 sirve directamente la carpeta `src/` estática (`frontendDist: "../src"`) usando **Vanilla JS moderno (ES Modules)** y **CSS3 puro**. Todo el proyecto se compila únicamente con `cargo`.

10. **Ubicación de datos (RNF-13)**: La base de datos (`carnigest.db`), los backups automáticos y los logs se guardan siempre dentro de `app.path().app_data_dir()`, nunca en el directorio del ejecutable.

## 2. Arquitectura y estructura exacta de directorios

Crea exactamente esta estructura de carpetas. No inventes rutas paralelas:

```
carnigest/
├── README.md
├── src-tauri/
│   ├── Cargo.toml                   # Dependencias Rust (tauri v2, rusqlite, argon2, sha2, chrono, etc.)
│   ├── build.rs                     # Script de compilación tauri_build::build()
│   ├── tauri.conf.json              # Configuración ventana, CSP, bundle NSIS, frontendDist: "../src"
│   ├── capabilities/
│   │   └── default.json             # Permisos mínimos de ventana y diálogos
│   ├── icons/
│   │   └── icon.png                 # Icono 512x512 PNG (generar iconos con `cargo tauri icon`)
│   └── src/
│       ├── main.rs                  # Punto de entrada desktop (llama a carnigest_lib::run())
│       ├── lib.rs                   # Configuración Tauri, single-instance, AppState, registro comandos
│       ├── error.rs                 # Enum AppError serializable a JSON/String para el frontend
│       ├── models.rs                # Structs Rust con #[derive(Serialize, Deserialize)] (DTOs)
│       ├── db/
│       │   ├── mod.rs               # Conexión SQLite (WAL, foreign_keys, busy_timeout) y migraciones
│       │   ├── schema.sql           # DDL completo (21 tablas, índices y triggers de inmutabilidad)
│       │   └── seed.rs              # Datos iniciales (IVA, categorías Anexo D, demo opcional)
│       ├── services/
│       │   ├── mod.rs
│       │   ├── auth_service.rs      # Login, hash Argon2id, bloqueo 5 intentos, verificación roles
│       │   ├── config_service.rs    # Asistente primer arranque, settings, tema, nombre opcional
│       │   ├── catalog_service.rs   # Categorías, productos, búsqueda sin tildes, CSV
│       │   ├── supplier_service.rs  # CRUD proveedores e historial
│       │   ├── purchase_service.rs  # Albaranes, recepción atómica, creación de lotes y coste
│       │   ├── stock_service.rs     # Movimientos inmutables, FEFO, mermas, ajustes, alertas
│       │   ├── trace_service.rs     # Trazabilidad hacia delante (lote->tickets) y atrás
│       │   ├── customer_service.rs  # Clientes, RGPD, límite crédito, fiado y cobros
│       │   ├── cash_service.rs      # Apertura, movimientos manuales, arqueo y cierre Z
│       │   ├── sale_service.rs      # TPV, cálculos i64, pago mixto, numeración, SHA-256, abonos
│       │   ├── expense_service.rs   # Gastos y vínculo opcional con caja
│       │   ├── report_service.rs    # Ventas, IVA trimestral, márgenes, stock, CSV/HTML-PDF
│       │   ├── backup_service.rs    # Copia manual/auto con SQLite `VACUUM INTO`, rotación y restore
│       │   ├── audit_service.rs     # Registro inmutable de auditoría
│       │   └── print_service.rs     # Generación HTML de ticket 80mm, factura A4 y etiquetas
│       ├── commands/
│       │   ├── mod.rs               # Handlers #[tauri::command] organizados por dominio
│       │   ├── auth_cmd.rs
│       │   ├── config_cmd.rs
│       │   ├── catalog_cmd.rs
│       │   ├── inventory_cmd.rs     # Proveedores, compras, stock y trazabilidad
│       │   ├── sales_cmd.rs         # Caja, TPV, ventas, abonos y clientes
│       │   └── admin_cmd.rs         # Gastos, informes, backups, auditoría e impresión
│       └── utils/
│           ├── mod.rs
│           ├── math.rs              # Funciones puras i64/i128 (céntimos, gramos, IVA, cambio)
│           ├── crypto.rs            # Argon2id contraseñas y SHA-256 encadenado
│           ├── nif.rs               # Validador oficial español de NIF / NIE / CIF
│           └── text.rs              # Normalización sin tildes/mayúsculas para búsquedas
└── src/                             # Frontend estático (servido directamente por Tauri sin build step)
    ├── index.html                   # Shell principal con CSP estricta
    ├── app.js                       # Arranque, router de vistas y manejo global de errores
    ├── styles/
    │   ├── tokens.css               # Variables CSS (verde, azul, rojo + temas dinámicos)
    │   ├── base.css                 # Reset, tipografía >=14px, accesibilidad, foco
    │   ├── components.css           # Botones, tablas, modales, badges, teclado numérico
    │   └── layouts.css              # Sidebar, header, grid TPV dividido
    ├── i18n/
    │   └── es.js                    # Diccionario completo en español de España
    ├── utils/
    │   ├── api.js                   # Wrapper tipado sobre window.__TAURI__.core.invoke
    │   ├── format.js                # Formato moneda 1.234,56 €, fechas dd/mm/aaaa, kg
    │   ├── dom.js                   # Helpers creación DOM seguros (anti-XSS) y modales
    │   ├── print.js                 # Impresión nativa 80mm / A4 mediante iframe oculto
    │   └── store.js                 # Estado de sesión UI (usuario actual, tema activo, caja)
    ├── components/
    │   ├── sidebar.js               # Navegación lateral filtrada por rol
    │   ├── header.js                # Cabecera con nombre opcional negocio, usuario, estado caja
    │   ├── numpad.js                # Teclado numérico táctil para pesos (kg) y cobros
    │   └── table.js                 # Tabla reutilizable con búsqueda, orden y paginación (50)
    └── views/
        ├── wizard.view.js           # Asistente de primer arranque (5 pasos)
        ├── login.view.js            # Pantalla de acceso (usuario/contraseña o PIN)
        ├── dashboard.view.js        # Panel inicio, tarjetas KPI y gráfico SVG 7 días
        ├── pos.view.js              # TPV completo (favoritos, peso, pago mixto, aparcar, atajos)
        ├── cash.view.js             # Apertura, movimientos y cierre Z de caja
        ├── products.view.js         # Catálogo productos, categorías, alérgenos, margen
        ├── stock.view.js            # Existencias, lotes, mermas, ajustes, inventario
        ├── purchases.view.js        # Compras a proveedores y entrada de lotes/origen carne
        ├── suppliers.view.js        # Gestión de proveedores
        ├── customers.view.js        # Clientes, cuenta corriente (fiado) y cobros
        ├── expenses.view.js         # Registro y filtro de gastos
        ├── reports.view.js          # Informes, resumen IVA trimestral, exportación CSV/PDF
        ├── trace.view.js            # Trazabilidad hacia delante y hacia atrás
        └── settings.view.js         # Configuración, tema color, usuarios, backups, auditoría

```

## 3. Fases de ejecución y puertas de verificación

Ejecuta estrictamente en este orden. **No pases a la Fase N+1 hasta comprobar todos los puntos de control de la Fase N.**

### FASE 0: Inicialización del Proyecto Rust + Tauri v2 y Prueba de SQLite (CRÍTICA)

**Objetivo**: Configurar el proyecto Cargo/Tauri v2, verificar que `rusqlite` (compilación estática `bundled`) compila sin dependencias externas de sistema y genera un ejecutable nativo funcional.

#### Paso 0.1 — Configuración de `src-tauri/Cargo.toml`

```
[package]
name = "carnigest"
version = "1.0.0"
description = "Sistema de gestión para carnicerías y tiendas de alimentación"
authors = ["CarniGest"]
edition = "2021"

[lib]
name = "carnigest_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["devtools"] }
tauri-plugin-dialog = "2"
tauri-plugin-single-instance = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "0.32", features = ["bundled", "backup"] }
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4"] }
argon2 = "0.5"
sha2 = "0.10"
hex = "0.4"
thiserror = "2"
tracing = "0.1"
tracing-subscriber = "0.3"
tracing-appender = "0.2"

```

#### Paso 0.2 — Configuración de `src-tauri/tauri.conf.json` y `capabilities/default.json`

En `src-tauri/tauri.conf.json`:

```
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "CarniGest",
  "version": "1.0.0",
  "identifier": "es.carnigest.desktop",
  "build": {
    "frontendDist": "../src"
  },
  "app": {
    "withGlobalTauri": true,
    "windows": [
      {
        "title": "CarniGest",
        "width": 1366,
        "height": 800,
        "minWidth": 1280,
        "minHeight": 720,
        "resizable": true
      }
    ],
    "security": {
      "csp": "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'none'; object-src 'none'; base-uri 'self';"
    }
  },
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "icon": ["icons/icon.png"],
    "windows": {
      "nsis": {
        "installMode": "currentUser",
        "languages": ["Spanish"],
        "displayLanguageSelector": false
      }
    }
  }
}

```

En `src-tauri/capabilities/default.json`:

```
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Permisos mínimos para la ventana principal de CarniGest",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "dialog:default"
  ]
}

```

#### Paso 0.3 — Prueba mínima de SQLite en `src-tauri/src/db/mod.rs`

1. Abre o crea `carnigest.db` dentro de `app.path().app_data_dir()` (creando el directorio recursivamente con `std::fs::create_dir_all`).

2. Ejecuta `PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;` y comprueba una escritura/lectura de prueba en `settings`.

3. Ejecuta `cargo tauri dev` y verifica que la ventana nativa arranca y crea el fichero `.db`.

4. Ejecuta `cargo tauri build --no-bundle` para confirmar que compila el binario final `target/release/carnigest.exe`.

> **PUERTA DE VERIFICACIÓN FASE 0**:
>
> * \[ \] `cargo check` dentro de `src-tauri/` finaliza con 0 errores.
>
> * \[ \] `cargo tauri dev` abre la ventana nativa y confirma lectura/escritura en SQLite.
>
> * \[ \] `cargo tauri build --no-bundle` genera el ejecutable autónomo sin errores de enlazado.

### FASE 1: Esqueleto Seguro de Tauri, Estado Compartido, i18n y Sistema de Temas

**Objetivo**: Construir el cascarón de la aplicación con bloqueo de instancia única, estado gestionado en Rust (`AppState`), sistema de colores (verde, azul, rojo) y diccionario español.

#### Paso 1.1 — Seguridad y ciclo de vida (`src-tauri/src/lib.rs`)

* Implementar `tauri_plugin_single_instance::init` (RNF-03): si ya existe una instancia abierta, restaurar y enfocar la ventana `"main"` (`window.unminimize()`, `window.set_focus()`) y cerrar la segunda instancia.

* Definir el estado gestionado seguro:

  ```
  pub struct AppState {
      pub db: std::sync::Mutex<rusqlite::Connection>,
      pub db_path: std::path::PathBuf,
      pub app_data_dir: std::path::PathBuf,
      pub current_user: std::sync::Mutex<Option<crate::models::SessionUser>>,
  }
  
  ```

* En el evento de cierre de ventana / salida (`tauri::RunEvent::Exit`), ejecutar copia de seguridad automática si está activa y cerrar limpiamente el WAL de SQLite con `PRAGMA wal_checkpoint(TRUNCATE);`.

#### Paso 1.2 — CSP en `src/index.html`

```
<meta http-equiv="Content-Security-Policy"
      content="default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'none'; object-src 'none'; base-uri 'self';">

```

#### Paso 1.3 — Sistema de Colores Dinámicos (`src/styles/tokens.css`)

Implementa las variables del Anexo A y añade el selector de tema mediante atributo `data-theme="green" | "blue" | "red"` en `<html>`:

```
:root {
  --green-600: #2E7D32; --green-800: #1B5E20; --green-50: #E8F5E9;
  --blue-600:  #1565C0; --blue-800:  #0D47A1; --blue-50:  #E3F2FD;
  --red-600:   #C62828; --red-800:   #8E0000; --red-50:   #FFEBEE;

  --bg: #F5F7F6;
  --surface: #FFFFFF;
  --text: #1F2933;
  --text-muted: #52606D;
  --border: #D9E0DC;

  /* Tema por defecto: VERDE */
  --primary-600: var(--green-600);
  --primary-800: var(--green-800);
  --primary-50:  var(--green-50);
  --nav-bg:      var(--blue-800); /* Azul para navegación según tabla 5.2 */
}

html[data-theme="blue"] {
  --primary-600: var(--blue-600);
  --primary-800: var(--blue-800);
  --primary-50:  var(--blue-50);
}

html[data-theme="red"] {
  --primary-600: var(--red-600);
  --primary-800: var(--red-800);
  --primary-50:  var(--red-50);
}

```

*Nota importante*: Los botones destructivos (Anular, Eliminar, Stock bajo) siempre usan `--red-600` y los de confirmación positiva `--green-600` o `--primary-600`, acompañados siempre de texto e icono SVG inline (RF-UI-06).

#### Paso 1.4 — Internacionalización (`src/i18n/es.js`) y Cliente IPC (`src/utils/api.js`)

* Crea `src/i18n/es.js` con el objeto de claves organizadas por sección (`app`, `auth`, `wizard`, `nav`, `pos`, `cash`, `catalog`, `stock`, `purchases`, `customers`, `reports`, `settings`, `errors`) y exporta `export function t(key, params = {})` que interpola `{variable}`.

* Crea `src/utils/api.js` que envuelve `window.__TAURI__.core.invoke(cmd, args)` y normaliza los errores serializados desde `AppError` en Rust.

> **PUERTA DE VERIFICACIÓN FASE 1**:
>
> * \[ \] La app arranca sin errores en consola de DevTools (`Refused to...` CSP = 0).
>
> * \[ \] Cambiar `document.documentElement.dataset.theme` entre `'green'`, `'blue'` y `'red'` cambia al instante los colores principales de la interfaz.

### FASE 2: Esquema SQLite, Triggers de Inmutabilidad y Migraciones (`src-tauri/src/db/`)

**Objetivo**: Definir el DDL relacional completo en `src-tauri/src/db/schema.sql` con integridad referencial estricta (`FOREIGN KEY`), índices de búsqueda rápida y triggers que blinden la inmutabilidad fiscal.

#### Especificación exacta de `src-tauri/src/db/schema.sql` (`PRAGMA user_version = 1`)

```
-- 1. Configuración clave/valor
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- 2. Usuarios y roles
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('ADMIN', 'ENCARGADO', 'CAJERO')),
    password_hash TEXT NOT NULL,
    pin_hash TEXT,
    active INTEGER NOT NULL DEFAULT 1,
    failed_attempts INTEGER NOT NULL DEFAULT 0,
    locked_until TEXT,
    created_at TEXT NOT NULL
);

-- 3. Categorías de producto
CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    color TEXT,
    active INTEGER NOT NULL DEFAULT 1
);

-- 4. Proveedores
CREATE TABLE IF NOT EXISTS suppliers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    nif TEXT,
    phone TEXT,
    email TEXT,
    address TEXT,
    notes TEXT,
    active INTEGER NOT NULL DEFAULT 1
);

-- 5. Catálogo de productos (importes en céntimos i64, cantidades en gramos o uds i64, IVA en puntos básicos i64)
CREATE TABLE IF NOT EXISTS products (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    barcode TEXT,
    name TEXT NOT NULL,
    normalized_name TEXT NOT NULL,
    category_id TEXT NOT NULL REFERENCES categories(id),
    sale_mode TEXT NOT NULL CHECK (sale_mode IN ('PESO', 'UNIDAD')),
    price_cents INTEGER NOT NULL,
    cost_cents INTEGER NOT NULL DEFAULT 0,
    vat_bps INTEGER NOT NULL,
    stock_qty INTEGER NOT NULL DEFAULT 0,
    min_stock_qty INTEGER NOT NULL DEFAULT 0,
    allergens_json TEXT NOT NULL DEFAULT '[]',
    track_lots INTEGER NOT NULL DEFAULT 0,
    default_shelf_life_days INTEGER,
    default_supplier_id TEXT REFERENCES suppliers(id),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_products_norm_name ON products(normalized_name);
CREATE INDEX IF NOT EXISTS idx_products_barcode ON products(barcode);
CREATE INDEX IF NOT EXISTS idx_products_category ON products(category_id);

-- 6. Compras / Albaranes
CREATE TABLE IF NOT EXISTS purchases (
    id TEXT PRIMARY KEY,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id),
    delivery_note_number TEXT NOT NULL,
    date TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('RECIBIDA', 'ANULADA')),
    paid INTEGER NOT NULL DEFAULT 0,
    total_base_cents INTEGER NOT NULL,
    total_vat_cents INTEGER NOT NULL,
    total_re_cents INTEGER NOT NULL,
    total_cents INTEGER NOT NULL,
    user_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_purchases_date ON purchases(date);
CREATE INDEX IF NOT EXISTS idx_purchases_supplier ON purchases(supplier_id);

-- 7. Lotes con trazabilidad cárnica
CREATE TABLE IF NOT EXISTS lots (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id),
    supplier_id TEXT REFERENCES suppliers(id),
    purchase_id TEXT REFERENCES purchases(id),
    lot_code TEXT NOT NULL,
    received_date TEXT NOT NULL,
    expiry_date TEXT,
    initial_qty INTEGER NOT NULL,
    remaining_qty INTEGER NOT NULL,
    cost_cents INTEGER NOT NULL,
    origin_country_birth TEXT,
    origin_country_rearing TEXT,
    origin_country_slaughter TEXT,
    slaughterhouse_code TEXT,
    cutting_plant_code TEXT,
    slaughter_date TEXT,
    packing_date TEXT
);
CREATE INDEX IF NOT EXISTS idx_lots_product_fefo ON lots(product_id, expiry_date, received_date);
CREATE INDEX IF NOT EXISTS idx_lots_code ON lots(lot_code);

-- 8. Líneas de compra
CREATE TABLE IF NOT EXISTS purchase_lines (
    id TEXT PRIMARY KEY,
    purchase_id TEXT NOT NULL REFERENCES purchases(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    product_name TEXT NOT NULL,
    sale_mode TEXT NOT NULL CHECK (sale_mode IN ('PESO', 'UNIDAD')),
    qty INTEGER NOT NULL,
    unit_cost_cents INTEGER NOT NULL,
    vat_bps INTEGER NOT NULL,
    re_bps INTEGER NOT NULL DEFAULT 0,
    line_total_cents INTEGER NOT NULL,
    lot_id TEXT REFERENCES lots(id),
    lot_code TEXT,
    expiry_date TEXT,
    origin_country_birth TEXT,
    origin_country_rearing TEXT,
    origin_country_slaughter TEXT,
    slaughterhouse_code TEXT,
    cutting_plant_code TEXT,
    slaughter_date TEXT,
    packing_date TEXT
);

-- 9. Movimientos de stock (Inmutable)
CREATE TABLE IF NOT EXISTS stock_movements (
    id TEXT PRIMARY KEY,
    date TEXT NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('COMPRA', 'VENTA', 'DEVOLUCION', 'AJUSTE', 'MERMA', 'INVENTARIO')),
    product_id TEXT NOT NULL REFERENCES products(id),
    lot_id TEXT REFERENCES lots(id),
    lot_code TEXT,
    qty_delta INTEGER NOT NULL,
    reason TEXT NOT NULL,
    reference_id TEXT,
    user_id TEXT NOT NULL REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS idx_stock_mov_product ON stock_movements(product_id, date);

-- 10. Clientes
CREATE TABLE IF NOT EXISTS customers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    nif TEXT,
    phone TEXT,
    email TEXT,
    address TEXT,
    postal_code TEXT,
    city TEXT,
    notes TEXT,
    credit_limit_cents INTEGER NOT NULL DEFAULT 0,
    balance_cents INTEGER NOT NULL DEFAULT 0,
    gdpr_consent INTEGER NOT NULL DEFAULT 0,
    gdpr_consent_date TEXT,
    anonymized INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1
);

-- 11. Sesiones de caja
CREATE TABLE IF NOT EXISTS cash_sessions (
    id TEXT PRIMARY KEY,
    opened_at TEXT NOT NULL,
    opened_by_user_id TEXT NOT NULL REFERENCES users(id),
    opening_float_cents INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('ABIERTA', 'CERRADA')),
    closed_at TEXT,
    closed_by_user_id TEXT REFERENCES users(id),
    expected_cash_cents INTEGER NOT NULL DEFAULT 0,
    counted_cash_cents INTEGER NOT NULL DEFAULT 0,
    difference_cents INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_cash_status ON cash_sessions(status);

-- 12. Movimientos manuales de caja
CREATE TABLE IF NOT EXISTS cash_movements (
    id TEXT PRIMARY KEY,
    cash_session_id TEXT NOT NULL REFERENCES cash_sessions(id),
    date TEXT NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('ENTRADA', 'SALIDA')),
    amount_cents INTEGER NOT NULL,
    reason TEXT NOT NULL,
    user_id TEXT NOT NULL REFERENCES users(id)
);

-- 13. Contadores correlativos por serie
CREATE TABLE IF NOT EXISTS counters (
    series TEXT PRIMARY KEY CHECK (series IN ('T', 'F', 'R')),
    last_value INTEGER NOT NULL DEFAULT 0
);

-- 14. Documentos de venta: Tickets, Facturas y Abonos (Inmutable)
CREATE TABLE IF NOT EXISTS sales (
    id TEXT PRIMARY KEY,
    series TEXT NOT NULL CHECK (series IN ('T', 'F', 'R')),
    sequence_number INTEGER NOT NULL,
    full_number TEXT NOT NULL UNIQUE,
    type TEXT NOT NULL CHECK (type IN ('TICKET', 'FACTURA', 'ABONO')),
    date TEXT NOT NULL,
    cash_session_id TEXT NOT NULL REFERENCES cash_sessions(id),
    user_id TEXT NOT NULL REFERENCES users(id),
    customer_id TEXT REFERENCES customers(id),
    customer_snapshot_json TEXT,
    original_sale_id TEXT REFERENCES sales(id),
    original_full_number TEXT,
    re_mode INTEGER NOT NULL DEFAULT 0,
    vat_breakdown_json TEXT NOT NULL,
    total_base_cents INTEGER NOT NULL,
    total_vat_cents INTEGER NOT NULL,
    total_cents INTEGER NOT NULL,
    prev_hash TEXT NOT NULL,
    hash TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sales_date ON sales(date);
CREATE INDEX IF NOT EXISTS idx_sales_session ON sales(cash_session_id);

-- 15. Líneas de venta (Inmutable)
CREATE TABLE IF NOT EXISTS sale_lines (
    id TEXT PRIMARY KEY,
    sale_id TEXT NOT NULL REFERENCES sales(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    product_code TEXT NOT NULL,
    product_name TEXT NOT NULL,
    sale_mode TEXT NOT NULL CHECK (sale_mode IN ('PESO', 'UNIDAD')),
    qty INTEGER NOT NULL,
    unit_price_cents INTEGER NOT NULL,
    discount_bps INTEGER NOT NULL DEFAULT 0,
    discount_cents INTEGER NOT NULL DEFAULT 0,
    vat_bps INTEGER NOT NULL,
    line_total_cents INTEGER NOT NULL,
    cost_cents INTEGER NOT NULL DEFAULT 0
);

-- 16. Trazabilidad de lotes consumidos por línea de venta (Inmutable)
CREATE TABLE IF NOT EXISTS sale_line_lots (
    id TEXT PRIMARY KEY,
    sale_line_id TEXT NOT NULL REFERENCES sale_lines(id),
    lot_id TEXT NOT NULL REFERENCES lots(id),
    lot_code TEXT NOT NULL,
    qty INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sale_line_lots_lot ON sale_line_lots(lot_id);

-- 17. Pagos de cada documento de venta (Inmutable)
CREATE TABLE IF NOT EXISTS sale_payments (
    id TEXT PRIMARY KEY,
    sale_id TEXT NOT NULL REFERENCES sales(id),
    method TEXT NOT NULL CHECK (method IN ('EFECTIVO', 'TARJETA', 'BIZUM', 'TRANSFERENCIA', 'CUENTA_CLIENTE')),
    amount_cents INTEGER NOT NULL,
    tendered_cents INTEGER NOT NULL DEFAULT 0,
    change_cents INTEGER NOT NULL DEFAULT 0
);

-- 18. Libro mayor de cuenta de cliente ("fiado")
CREATE TABLE IF NOT EXISTS customer_ledger (
    id TEXT PRIMARY KEY,
    customer_id TEXT NOT NULL REFERENCES customers(id),
    date TEXT NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('CARGO_VENTA', 'COBRO', 'ABONO')),
    amount_cents INTEGER NOT NULL,
    payment_method TEXT,
    sale_id TEXT REFERENCES sales(id),
    notes TEXT,
    user_id TEXT NOT NULL REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS idx_ledger_customer ON customer_ledger(customer_id, date);

-- 19. Ventas aparcadas
CREATE TABLE IF NOT EXISTS parked_sales (
    id TEXT PRIMARY KEY,
    created_at TEXT NOT NULL,
    label TEXT NOT NULL,
    customer_id TEXT REFERENCES customers(id),
    lines_json TEXT NOT NULL,
    user_id TEXT NOT NULL REFERENCES users(id)
);

-- 20. Gastos
CREATE TABLE IF NOT EXISTS expenses (
    id TEXT PRIMARY KEY,
    date TEXT NOT NULL,
    concept TEXT NOT NULL,
    category TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    vat_bps INTEGER NOT NULL DEFAULT 0,
    vat_cents INTEGER NOT NULL DEFAULT 0,
    supplier_id TEXT REFERENCES suppliers(id),
    payment_method TEXT NOT NULL,
    cash_movement_added INTEGER NOT NULL DEFAULT 0,
    user_id TEXT NOT NULL REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS idx_expenses_date ON expenses(date);

-- 21. Registro de auditoría (Inmutable)
CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    date TEXT NOT NULL,
    user_id TEXT NOT NULL,
    username TEXT NOT NULL,
    action TEXT NOT NULL,
    entity TEXT NOT NULL,
    entity_id TEXT,
    details_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_audit_date ON audit_logs(date);

-- ============================================================================
-- TRIGGERS DE INMUTABILIDAD FISCAL Y AUDITORÍA (RN-11, RF-FAC-03, RF-AUD-03)
-- ============================================================================
CREATE TRIGGER IF NOT EXISTS trg_sales_no_update BEFORE UPDATE ON sales
BEGIN SELECT RAISE(ABORT, 'Los documentos de venta emitidos son inmutables'); END;

CREATE TRIGGER IF NOT EXISTS trg_sales_no_delete BEFORE DELETE ON sales
BEGIN SELECT RAISE(ABORT, 'Los documentos de venta emitidos no se pueden eliminar'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_lines_no_update BEFORE UPDATE ON sale_lines
BEGIN SELECT RAISE(ABORT, 'Las líneas de venta emitidas son inmutables'); END;

CREATE TRIGGER IF NOT EXISTS trg_sale_lines_no_delete BEFORE DELETE ON sale_lines
BEGIN SELECT RAISE(ABORT, 'Las líneas de venta emitidas no se pueden eliminar'); END;

CREATE TRIGGER IF NOT EXISTS trg_stock_mov_no_update BEFORE UPDATE ON stock_movements
BEGIN SELECT RAISE(ABORT, 'Los movimientos de stock son inmutables'); END;

CREATE TRIGGER IF NOT EXISTS trg_stock_mov_no_delete BEFORE DELETE ON stock_movements
BEGIN SELECT RAISE(ABORT, 'Los movimientos de stock no se pueden eliminar'); END;

CREATE TRIGGER IF NOT EXISTS trg_audit_no_update BEFORE UPDATE ON audit_logs
BEGIN SELECT RAISE(ABORT, 'El registro de auditoría es inmutable'); END;

CREATE TRIGGER IF NOT EXISTS trg_audit_no_delete BEFORE DELETE ON audit_logs
BEGIN SELECT RAISE(ABORT, 'El registro de auditoría no se pueden eliminar'); END;

CREATE TRIGGER IF NOT EXISTS trg_closed_cash_no_update BEFORE UPDATE ON cash_sessions
WHEN OLD.status = 'CERRADA'
BEGIN SELECT RAISE(ABORT, 'Una sesión de caja cerrada no se puede modificar'); END;

```

#### Gestión de conexión y migraciones (`src-tauri/src/db/mod.rs`)

Al abrir la base de datos:

```
conn.execute_batch(
    "PRAGMA journal_mode = WAL;
     PRAGMA synchronous = NORMAL;
     PRAGMA foreign_keys = ON;
     PRAGMA busy_timeout = 5000;"
)?;

let user_version: i32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
if user_version == 0 {
    conn.execute_batch(include_str!("schema.sql"))?;
    conn.execute("PRAGMA user_version = 1", [])?;
}

```

> **PUERTA DE VERIFICACIÓN FASE 2**:
>
> * \[ \] `init_db()` crea las 21 tablas, índices y triggers sin errores SQL.
>
> * \[ \] Un test comprueba que `UPDATE sales SET total_cents = 0` o `DELETE FROM audit_logs` falla con error de trigger SQLite.

### FASE 3: Núcleo Matemático (`i64`/`i128`), Fiscal, Trazabilidad y Pruebas Unitarias (`cargo test`)

**Objetivo**: Implementar y verificar con pruebas unitarias en Rust (`cargo test`) toda la lógica crítica **antes** de construir las pantallas.

#### Paso 3.1 — Fórmulas exactas en `src-tauri/src/utils/math.rs` (RN-01 a RN-10)

Implementa exactamente estas funciones puras con aritmética entera `i64`/`i128` y verifica que superan el caso de aceptación **CA-TPV-01**:

```
use std::collections::BTreeMap;

/// Redondeo mitad hacia arriba (round half up) exacto con enteros i128.
pub fn div_round_half_up(numerator: i128, denominator: i128) -> i64 {
    assert!(denominator > 0, "El divisor debe ser positivo");
    if numerator >= 0 {
        ((numerator + denominator / 2) / denominator) as i64
    } else {
        -(((-numerator) + denominator / 2) / denominator) as i64
    }
}

#[derive(Debug, Clone)]
pub struct LineCalcInput {
    pub sale_mode: String,      // "PESO" | "UNIDAD"
    pub qty: i64,               // gramos si PESO, unidades si UNIDAD
    pub unit_price_cents: i64,  // PVP céntimos por kg o por unidad
    pub discount_bps: i64,      // puntos básicos (ej. 1000 = 10,00 %)
    pub vat_bps: i64,           // puntos básicos (ej. 1000 = 10 %, 2100 = 21 %)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineCalcOutput {
    pub raw_cents: i64,
    pub discount_cents: i64,
    pub line_total_cents: i64,
}

pub fn calculate_line(line: &LineCalcInput) -> LineCalcOutput {
    let raw_cents = if line.sale_mode == "PESO" {
        div_round_half_up((line.unit_price_cents as i128) * (line.qty as i128), 1000)
    } else {
        line.unit_price_cents * line.qty
    };

    let discount_cents = div_round_half_up((raw_cents as i128) * (line.discount_bps as i128), 10_000);
    let line_total_cents = raw_cents - discount_cents;
    LineCalcOutput {
        raw_cents,
        discount_cents,
        line_total_cents,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VatGroupSummary {
    pub vat_bps: i64,
    pub base_cents: i64,
    pub vat_cents: i64,
    pub total_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentTotals {
    pub vat_breakdown: Vec<VatGroupSummary>,
    pub total_base_cents: i64,
    pub total_vat_cents: i64,
    pub total_cents: i64,
}

/// Calcula totales y desglose de IVA agrupando por tipo impositivo (RN-05).
pub fn calculate_document_totals(lines: &[LineCalcInput]) -> DocumentTotals {
    let mut groups: BTreeMap<i64, i64> = BTreeMap::new();
    for line in lines {
        let calc = calculate_line(line);
        *groups.entry(line.vat_bps).or_insert(0) += calc.line_total_cents;
    }

    let mut vat_breakdown = Vec::with_capacity(groups.len());
    let mut total_base_cents = 0i64;
    let mut total_vat_cents = 0i64;
    let mut total_cents = 0i64;

    for (vat_bps, group_total) in groups {
        let base_cents = div_round_half_up(
            (group_total as i128) * 10_000,
            10_000 + (vat_bps as i128),
        );
        let vat_cents = group_total - base_cents;
        vat_breakdown.push(VatGroupSummary {
            vat_bps,
            base_cents,
            vat_cents,
            total_cents: group_total,
        });
        total_base_cents += base_cents;
        total_vat_cents += vat_cents;
        total_cents += group_total;
    }

    DocumentTotals {
        vat_breakdown,
        total_base_cents,
        total_vat_cents,
        total_cents,
    }
}

#[derive(Debug, Clone)]
pub struct PaymentInput {
    pub method: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentSettlement {
    pub non_cash_sum: i64,
    pub cash_due_cents: i64,
    pub cash_tendered: i64,
    pub change_cents: i64,
}

/// Valida y calcula el cambio en pago mixto (RN-09).
pub fn calculate_payment_settlement(total_cents: i64, payments: &[PaymentInput]) -> Result<PaymentSettlement, String> {
    let mut non_cash_sum = 0i64;
    let mut cash_tendered = 0i64;
    let mut has_cash = false;

    for p in payments {
        if p.amount_cents < 0 && total_cents >= 0 {
            return Err("El importe de pago no puede ser negativo.".into());
        }
        if p.method == "EFECTIVO" {
            has_cash = true;
            cash_tendered += p.amount_cents;
        } else {
            non_cash_sum += p.amount_cents;
        }
    }

    if total_cents >= 0 {
        if non_cash_sum > total_cents {
            return Err("Los pagos distintos de efectivo no pueden superar el total.".into());
        }
        let cash_due_cents = total_cents - non_cash_sum;
        if cash_due_cents > 0 && !has_cash {
            return Err("Falta importe por cobrar.".into());
        }
        if has_cash && cash_tendered < cash_due_cents {
            return Err("El efectivo entregado es insuficiente.".into());
        }
        let change_cents = if has_cash { cash_tendered - cash_due_cents } else { 0 };
        Ok(PaymentSettlement {
            non_cash_sum,
            cash_due_cents,
            cash_tendered,
            change_cents,
        })
    } else {
        // Caso de Abono (total negativo)
        let abs_total = -total_cents;
        let abs_refunded: i64 = payments.iter().map(|p| p.amount_cents.abs()).sum();
        if abs_refunded != abs_total {
            return Err("El importe devuelto debe coincidir exactamente con el total del abono.".into());
        }
        Ok(PaymentSettlement {
            non_cash_sum,
            cash_due_cents: if has_cash { -cash_tendered.abs() } else { 0 },
            cash_tendered: 0,
            change_cents: 0,
        })
    }
}

```

#### Paso 3.2 — Validador de NIF/NIE/CIF español (`src-tauri/src/utils/nif.rs`)

Implementa el algoritmo oficial español:

* **NIF (DNI)**: 8 dígitos + letra de control de la tabla `b"TRWAGMYFPDXBNJZSQVHLCKE"[(numero % 23) as usize]`.

* **NIE**: empieza por `X`, `Y` o `Z` (sustituir por `0`, `1`, `2`), 7 dígitos + misma letra de control.

* **CIF**: letra inicial en `"ABCDEFGHJNPQRSUVW"` + 7 dígitos + dígito/letra de control calculado según suma de posiciones pares e impares.

#### Paso 3.3 — Algoritmo FEFO (`src-tauri/src/services/stock_service.rs`, RN-08)

Al descontar `qty_to_consume` de un `product_id` dentro de `tx: &rusqlite::Transaction`:

1. Consultar los lotes activos con saldo:

   ```
   SELECT id, lot_code, expiry_date, remaining_qty
   FROM lots
   WHERE product_id = ?1 AND remaining_qty > 0
   ORDER BY CASE WHEN expiry_date IS NULL THEN 1 ELSE 0 END ASC,
            expiry_date ASC,
            received_date ASC
   
   ```

2. Si existe un lote caducado (`expiry_date < hoy`) y `confirm_expired == false`, retornar `Err(AppError::ExpiredLotConfirmRequired(lot_code))` para que el TPV pida confirmación expresa al cajero (RN-17).

3. Consumir secuencialmente de cada lote hasta cubrir `qty_to_consume`, ejecutando `UPDATE lots SET remaining_qty = remaining_qty - ?1 WHERE id = ?2` e insertando un registro en `stock_movements`. Si se agotan los lotes y queda remanente (cuando la política de stock negativo es `'WARN'`), registrar la parte restante sin `lot_id` y devolver advertencia.

#### Paso 3.4 — Hash Encadenado SHA-256 (`src-tauri/src/utils/crypto.rs` y `sale_service.rs`, RF-FAC-04)

1. Dentro de la transacción `tx` de creación de venta, leer el último `hash` de `sales` (`SELECT hash FROM sales ORDER BY rowid DESC LIMIT 1`), usando `"0".repeat(64)` si es el primer documento.

2. Construir la cadena canónica determinista:
   `let canonical = format!("{}|{}|{}|{}|{}|{}", full_number, date_iso, doc_type, total_cents, customer_nif.unwrap_or(""), prev_hash);`

3. Calcular `hash = hex::encode(Sha256::digest(canonical.as_bytes()))`.

4. Implementar `verify_chain_integrity(conn: &Connection) -> Result<ChainVerificationResult, AppError>`: recorre todos los registros de `sales` en orden `rowid ASC`, recalcula el SHA-256 con el `prev_hash` anterior y comprueba que coincide bit a bit.

#### Paso 3.5 — Suite de pruebas automáticas en Rust (`cargo test`)

Incluir módulos `#[cfg(test)] mod tests` en:

1. `utils/math.rs`: CA-TPV-01, descuentos de línea, abonos negativos, cálculo de arqueo de caja.

2. `utils/nif.rs`: DNI válidos e inválidos, NIE (`X`/`Y`/`Z`), CIF de sociedad (`B...`).

3. `services/stock_service.rs`: CA-TRZ-01 (lotes L1 y L2 con distintas caducidades) y bloqueo por lote caducado.

4. `services/sale_service.rs`: Encadenado de 3 documentos + detección de alteración simulada.

5. `services/auth_service.rs`: Matriz de permisos (Cajero bloqueado al crear producto o abrir informes).

> **PUERTA DE VERIFICACIÓN FASE 3**:
>
> * \[ \] `cargo test` ejecuta todas las pruebas unitarias y pasan al **100 %**.

### FASE 4: Servicios de Negocio y Comandos Tauri (`src-tauri/src/commands/`)

**Objetivo**: Implementar todos los servicios transaccionales en Rust y exponerlos mediante `#[tauri::command]` registrados en `lib.rs` con `.invoke_handler(tauri::generate_handler![...])`.

#### Paso 4.1 — Mapa completo de comandos Tauri (`src/utils/api.js`)

En `src/utils/api.js`, expón estos espacios de nombres llamando a `window.__TAURI__.core.invoke`:

* **`api.auth`**: `get_session`, `has_admin`, `login`, `logout`, `change_password`, `verify_supervisor_pin` (para autorizar abonos desde cuenta de Cajero, sección 3).

* **`api.config`**: `is_first_run`, `complete_wizard`, `get_all_settings`, `update_settings`, `get_business_header` (devuelve `business_name || 'Mi Carnicería'` y tema activo).

* **`api.users`**: `list_users`, `save_user`, `toggle_user_active` (impide desactivar el último ADMIN activo, RF-AUT-03).

* **`api.catalog`**: `list_categories`, `save_category`, `list_products`, `search_products`, `save_product`, `toggle_product_active`, `export_products_csv`, `import_products_csv`.

* **`api.suppliers`**: `list_suppliers`, `save_supplier`, `get_supplier_history`.

* **`api.purchases`**: `list_purchases`, `get_purchase_by_id`, `create_and_receive_purchase`, `cancel_purchase` (solo si ningún lote se consumió, RF-CMP-04), `mark_purchase_paid`.

* **`api.stock`**: `get_stock_alerts` (stock bajo + lotes por caducar en `<= N` días), `list_stock_movements`, `list_lots`, `create_stock_adjustment`, `create_waste`, `apply_physical_inventory`.

* **`api.trace`**: `trace_forward_by_lot`, `trace_backward_by_sale`.

* **`api.customers`**: `list_customers`, `save_customer`, `anonymize_customer` (RGPD, RF-CLI-02), `add_customer_payment`, `get_customer_ledger`.

* **`api.cash`**: `get_current_cash_session`, `open_cash_session`, `add_cash_movement`, `get_cash_expected_summary`, `close_cash_session`, `list_cash_sessions`.

* **`api.sales`**: `preview_sale_totals` (cálculo en tiempo real desde Rust), `create_sale`, `create_refund`, `list_sales`, `get_sale_by_id`, `park_sale`, `list_parked_sales`, `delete_parked_sale`, `verify_chain_integrity`.

* **`api.expenses`**: `list_expenses`, `create_expense`.

* **`api.reports`**: `get_dashboard_summary`, `get_sales_report`, `get_product_ranking`, `get_vat_quarterly`, `get_margins_report` (solo ADMIN), `get_stock_valuation`, `export_report_csv`.

* **`api.backup`**: `create_manual_backup`, `restore_from_backup`, `list_auto_backups`.

* **`api.audit`**: `list_audit_logs` (solo ADMIN).

* **`api.print`**: `get_ticket_print_html`, `get_invoice_print_html`, `get_cash_z_print_html`, `get_label_print_html` (RF-ETQ-01).

#### Paso 4.2 — Patrón estándar de autorización en Comandos Rust

Todos los comandos restringidos deben validar sesión y rol antes de operar con la base de datos:

```
pub fn require_role(state: &AppState, allowed_roles: &[&str]) -> Result<SessionUser, AppError> {
    let guard = state.current_user.lock().map_err(|_| AppError::Internal("Error de bloqueo de sesión".into()))?;
    let user = guard.as_ref().ok_or(AppError::Unauthorized("Sesión no iniciada.".into()))?;
    if !allowed_roles.is_empty() && !allowed_roles.contains(&user.role.as_str()) {
        return Err(AppError::Forbidden("No tienes permiso para esta acción.".into()));
    }
    Ok(user.clone())
}

```

#### Paso 4.3 — Copias de Seguridad Atómicas con SQLite `VACUUM INTO` (`backup_service.rs`)

* **Copia manual / automática**: Ejecutar `conn.execute("VACUUM INTO ?1", [&dest_path])?;`. Genera un archivo `.db` completamente íntegro y desfragmentado sin bloquear lecturas concurrentes.

* **Restauración segura**:

  1. Verificar que el archivo origen existe y es válido abriendo una conexión temporal de solo lectura y ejecutando `PRAGMA integrity_check`.

  2. Crear una copia automática previa del estado actual en `app_data_dir/backups/pre_restore_<timestamp>.db`.

  3. Bajo el `Mutex<Connection>` de `AppState`, cerrar la conexión activa, copiar el archivo de respaldo sobre `carnigest.db` (eliminando posibles ficheros `-wal` y `-shm` residuales) y reabrir la conexión ejecutando las `PRAGMA` iniciales.

#### Paso 4.4 — Generador de Datos de Ejemplo (Anexo D, `src-tauri/src/db/seed.rs`)

1. Siempre en primer arranque: Tipos de IVA (`0`, `400`, `1000`, `2100` bps), configuración por defecto y las categorías del Anexo D (`Vacuno`, `Cerdo`, `Pollo y aves`, `Cordero y cabrito`, `Embutidos`, `Jamón y paleta`, `Quesos`, `Conservas`, `Legumbres y arroz`, `Lácteos y huevos`, `Pan y bollería`, `Bebidas`, etc.).

2. Si el usuario marca "Cargar datos de ejemplo" en el asistente (RF-CFG-01): crear 2 proveedores españoles ficticios, 15 productos representativos (ej. *Chuletón de ternera*, *Solomillo de cerdo*, *Pechuga de pollo*, *Jamón ibérico*, *Queso manchego*, *Pan barra*, *Agua 1,5L*) con alérgenos, lotes iniciales con caducidades y 1 cliente de ejemplo.

> **PUERTA DE VERIFICACIÓN FASE 4**:
>
> * \[ \] `cargo check` compila todos los servicios y comandos sin errores.
>
> * \[ \] Cualquier acción de escritura sensible (`login`, cambios de precio, ajustes, mermas, abonos, cierres de caja, backups, usuarios, config) llama a `audit_service::log(...)` dentro de la misma transacción `tx`.

### FASE 5: Interfaz de Usuario — Shell, Asistente, Login, TPV y Caja

**Objetivo**: Construir la interfaz principal en `src/` en español con especial cuidado en el **TPV táctil/teclado** y la **Caja diaria**.

#### Paso 5.1 — Flujo de entrada (`src/app.js`)

Al cargar `src/index.html`:

1. Llamar a `api.config.isFirstRun()`.

2. Si es `true` → mostrar `wizard.view.js` (5 pasos: 1. Datos negocio con nombre opcional `placeholder="Mi Carnicería"`, 2. Régimen IVA General/RE, 3. Crear usuario ADMIN, 4. Selector visual de color Verde/Azul/Rojo con vista previa en vivo, 5. Cargar datos de ejemplo).

3. Si es `false` → aplicar tema guardado (`data-theme`) y comprobar `api.auth.getSession()`. Si no hay sesión → mostrar `login.view.js`.

4. Si hay sesión → renderizar Shell (`sidebar.js` + `header.js` + contenedor principal).

#### Paso 5.2 — Pantalla TPV (`src/views/pos.view.js`, RF-TPV-01 a 14)

1. **Verificación de caja**: Si `api.cash.getCurrentSession()` devuelve `null`, mostrar banner claro en rojo con botón directo "Abrir caja ahora" (RF-CAJ-01).

2. **Distribución dividida (2 columnas)**:

   * **Izquierda (60 %)**:

     * Barra de búsqueda superior (`F1`) que captura tanto escritura sin tildes como escáner de código de barras (al pulsar `Enter` con código exacto, añade automáticamente). Soporta códigos EAN-13 de balanza (`20`/`22` + 5 dígitos producto + 5 dígitos peso/precio + dígito control, RF-TPV-12).

     * Pestañas horizontales de Categorías + pestaña "★ Favoritos".

     * Cuadrícula de botones grandes táctiles (`min-height: 64px`) con nombre del producto y precio (`18,90 €/kg` o `1,50 €/ud`).

   * **Derecha (40 %)**:

     * Cabecera ticket: cliente asociado (`F3`), botones "Aparcar (`F4`)" y "Recuperar (`F6`)".

     * Lista de líneas seleccionables con `↑`/`↓`, botones `+`/`-`, descuento % (`F7`, validando límite de cajero) y eliminar (`Supr`).

     * Pie de totales (calculados vía `api.sales.previewTotals`) con tipografía grande (`>= 24px` para el Total a cobrar) y botón gigante verde/tema **"Cobrar (`F2`)"**.

3. **Modal de Peso (`src/components/numpad.js`)**: Al pulsar un producto `saleMode === 'PESO'`, abrir modal táctil con teclas `0-9`, `,` (coma), `Borrar`, botones rápidos (`100 g`, `250 g`, `500 g`, `1 kg`) y cálculo visual de importe al instante.

4. **Modal de Cobro Mixto**: Permite añadir múltiples líneas de pago (`Efectivo`, `Tarjeta`, `Bizum`, `Transferencia`, `Cuenta cliente`), muestra el pendiente por cubrir y calcula el cambio en tiempo real. Al confirmar, llama a `api.sales.createSale(...)` y ofrece imprimir ticket o continuar.

5. **Atajos de teclado**: Registrar listener global `keydown` activo solo cuando la vista TPV está montada y no hay modales abiertos (excepto `Esc` y `Enter`), cumpliendo el Anexo E.

#### Paso 5.3 — Pantalla de Caja (`src/views/cash.view.js`)

* Si cerrada: formulario de apertura con fondo inicial en efectivo.

* Si abierta: resumen en tiempo real (fondo, ventas por forma de pago, entradas/salidas), formulario rápido de entrada/salida manual de efectivo y modal de **Cierre de Caja (Arqueo Z)** con confirmación irreversible y botón de imprimir cierre.

> **PUERTA DE VERIFICACIÓN FASE 5**:
>
> * \[ \] Primer arranque completo funcionando y persistiendo datos en SQLite al reiniciar la app.
>
> * \[ \] Flujo TPV completo con teclado y ratón: añadir producto por peso (`0,350 kg`), añadir producto por unidad, aplicar descuento, cobrar con pago mixto y verificar que el stock disminuye por FEFO.

### FASE 6: Módulos de Gestión, Facturación, Trazabilidad, Informes y Backups

**Objetivo**: Completar el resto de vistas de gestión conectadas a los comandos Tauri:

1. **`products.view.js`**: Tabla paginada (50 filas) con filtros, modal CRUD completo (con selector visual de los 14 alérgenos del Anexo B, cálculo en vivo del margen %, toggle favorito) e importación/exportación CSV con `;` y UTF-8 BOM.

2. **`suppliers.view.js` & `purchases.view.js`**: Alta de proveedores y registro de albaranes de compra. Cuando un producto tiene `trackLots: true`, desplegar subformulario de lote y trazabilidad cárnica (país nacimiento/cría/sacrificio, matadero, sala despiece, caducidad).

3. **`stock.view.js`**: Alertas en rojo de stock bajo y lotes caducados/próximos a caducar, registro de mermas (con motivos reglamentarios), ajustes manuales y hoja de inventario físico por categoría.

4. **`trace.view.js`**: Dos pestañas: *Por Lote (hacia delante)* y *Por Ticket/Factura (hacia atrás)*, con exportación a PDF.

5. **`customers.view.js`**: Ficha cliente con validación de NIF, consentimiento RGPD con fecha, límite de crédito ("fiado"), botón "Registrar cobro" y extracto de movimientos.

6. **`expenses.view.js`**: Alta y filtro de gastos con opción de descontar de la caja abierta si es en efectivo.

7. **`reports.view.js` & Historial de Ventas/Abonos**:

   * Listado de tickets/facturas emitidos con modal de **Devolución/Abono** (solicita PIN de encargado si el usuario es Cajero) y botón **"Verificar integridad de cadena"** (RF-FAC-04).

   * Informes con selector de fechas rápido (Hoy, Ayer, Semana, Mes, Trimestre) y tabla de **Resumen de IVA Trimestral** (repercutido vs. soportado). Exportación CSV y PDF en todos.

8. **`dashboard.view.js`**: Tarjetas KPI + gráfico de barras de los últimos 7 días dibujado con **SVG nativo puro** (cero librerías externas).

9. **`settings.view.js`**: Pestañas para Datos del Negocio, Impuestos/RE, Apariencia (Verde/Azul/Rojo + tamaño letra), Usuarios y Roles, Copias de Seguridad (manual + restauración segura con `VACUUM INTO`) y Registro de Auditoría (solo ADMIN).

> **PUERTA DE VERIFICACIÓN FASE 6**:
>
> * \[ \] Todas las 12 opciones del menú lateral renderizan sin errores.
>
> * \[ \] La emisión de una Factura Completa (`serie F`) exige cliente con NIF válido y dirección (RN-06) y genera formato A4 con todos los datos legales.
>
> * \[ \] Un Abono parcial restituye stock y resta del efectivo esperado en caja.

### FASE 7: Empaquetado Final, Pruebas Extremo a Extremo y Entrega

**Objetivo**: Generar el instalador nativo de Windows y verificar todos los criterios de aceptación de la sección 12 del SRS.

#### Checklist Final de Aceptación (Sección 12 del SRS)

1. `cargo test` → 100 % verde.

2. Flujo E2E completo:

   * Primer arranque sin nombre de carnicería → muestra `"Mi Carnicería"` por defecto.

   * Cambiar color principal a Azul y luego a Rojo → toda la UI responde.

   * Registrar compra de producto cárnico con 2 lotes de distinta caducidad → abrir caja → vender por peso (`0,350 kg`) y unidad con pago mixto → verificar trazabilidad del lote → emitir abono parcial → cerrar caja → consultar resumen IVA → hacer copia de seguridad manual → restaurar copia.

3. Ejecutar **Verificación de integridad de documentos** → devuelve estado `"Íntegra y sin alteraciones"`.

4. `cargo tauri build` → genera `src-tauri/target/release/bundle/nsis/CarniGest_1.0.0_x64-setup.exe` sin errores.

## 4. Plantillas de referencia rápida para evitar errores comunes

### 4.1 Impresión nativa de Ticket 80 mm y Factura A4 (`src/utils/print.js`)

Crea un `<iframe>` oculto en el DOM, inyecta el HTML devuelto por Rust con estilos `@media print` (`@page { size: 80mm auto; margin: 2mm; }` para tickets térmicos y `@page { size: A4; margin: 12mm; }` para facturas e informes) y llama a `iframe.contentWindow.print()`. Funciona con cualquier impresora instalada en Windows (térmica 80 mm, láser A4 o "Microsoft Print to PDF") sin depender de drivers propietarios ESC/POS.

### 4.2 Normalización de búsquedas en español (`src-tauri/src/utils/text.rs`)

```
pub fn normalize_text(input: &str) -> String {
    input
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            other => other,
        })
        .collect()
}

```

Guarda siempre `normalized_name = normalize_text(&product.name)` al crear o editar un producto para que las consultas SQLite (`WHERE normalized_name LIKE ?1`) sean instantáneas (< 10 ms) con 5.000 productos (RNF-01).

## 5. Lista Final de Comprobación y Auditoría de Calidad (QA)

### 5.1 Arquitectura, Seguridad y Restricciones Técnicas

* \[ \] **\[CRÍTICO\] Aislamiento de SQLite en Rust**: Toda consulta SQL (`rusqlite`) reside exclusivamente en `src-tauri/src/`. El frontend solo usa `window.__TAURI__.core.invoke`.

* \[ \] **\[CRÍTICO\] Seguridad Tauri v2**: En `tauri.conf.json` está activa la política `Content-Security-Policy` sin enlaces externos (`connect-src 'none'`). La aplicación funciona 100 % offline.

* \[ \] **\[CRÍTICO\] Instancia única**: `tauri-plugin-single-instance` impide abrir dos instancias simultáneas y enfoca la ventana existente.

* \[ \] **\[CRÍTICO\] Ubicación de datos**: El archivo `carnigest.db`, las copias automáticas y los logs se guardan dentro de `app.path().app_data_dir()`, nunca en la carpeta de instalación.

* \[ \] **\[CRÍTICO\] Transacciones atómicas ACID**: Las ventas, abonos, compras, cierres de caja y restauraciones se ejecutan dentro de un único bloque `TransactionBehavior::Immediate`.

* \[ \] **\[CRÍTICO\] Inmutabilidad a nivel de motor**: Los triggers SQLite (`trg_sales_no_update`, `trg_sales_no_delete`, `trg_stock_mov_no_update`, `trg_audit_no_update`) abortan cualquier intento de alterar registros históricos.

* \[ \] **\[CRÍTICO\] Permisos en backend Rust**: Si un usuario `CAJERO` invoca por consola DevTools un comando Tauri restringido, Rust rechaza la petición con `"No tienes permiso para esta acción."`.

### 5.2 Idioma, Interfaz y Paleta de Colores (Verde, Azul y Rojo)

* \[ \] **\[CRÍTICO\] Español por defecto**: Toda la interfaz, botones, menús, mensajes de error, tickets e informes están en español de España (`es-ES`).

* \[ \] **\[CRÍTICO\] Sin textos fijos (*hardcoded*)**: Los textos de las vistas provienen del diccionario `src/i18n/es.js` mediante `t('clave')`.

* \[ \] **\[CRÍTICO\] Formatos españoles**:

  * Moneda formateada como `1.234,56 €`.

  * Fechas formateadas como `dd/mm/aaaa` y horas en formato `24 h`.

  * Campos numéricos aceptan tanto coma (`,`) como punto (`.`) como separador decimal.

* \[ \] **\[CRÍTICO\] Sistema de 3 colores principales**:

  * Por defecto arranca en **Verde** (`#2E7D32`), con navegación en **Azul** (`#1565C0`) y alertas/borrados/deudas en **Rojo** (`#C62828`).

  * Desde Configuración se puede cambiar el color principal entre **Verde**, **Azul** y **Rojo** y se actualiza toda la interfaz al instante.

  * Ningún estado se comunica solo con color (siempre lleva texto o icono).

* \[ \] **Accesibilidad y pantallas táctiles**: Botones del TPV con altura mínima de `44px`, tipografía base `>= 14px` y navegación completa mediante teclado (`Tab`, `Enter`, `Esc`).

### 5.3 Primer Arranque, Configuración y Usuarios

* \[ \] **\[CRÍTICO\] Asistente de primer arranque**: Aparece en una instalación limpia con los 5 pasos (Negocio, IVA/RE, Usuario ADMIN, Color principal, Datos de ejemplo).

* \[ \] **\[CRÍTICO\] Nombre de carnicería opcional**: Si se deja vacío en el asistente o en Configuración, el sistema muestra automáticamente `"Mi Carnicería"` en la cabecera y en los tickets.

* \[ \] **\[CRÍTICO\] Validación de NIF/NIE/CIF**: Rechaza documentos españoles con letra o dígito de control incorrecto.

* \[ \] **\[CRÍTICO\] Seguridad de acceso**:

  * Contraseñas y PIN almacenados con hash `Argon2id` y sal (nunca en texto plano).

  * Tras 5 intentos fallidos consecutivos, bloquea el acceso durante 60 segundos.

  * No permite desactivar ni eliminar el último usuario con rol `ADMIN` activo.

### 5.4 Catálogo, Compras, Stock y Trazabilidad Cárnica

* \[ \] **\[CRÍTICO\] Venta por PESO y por UNIDAD**:

  * Los precios se guardan en **céntimos enteros (`i64`)** y los pesos en **gramos enteros (`i64`)**.

  * El formulario de producto calcula y muestra el **margen (%)** en tiempo real.

* \[ \] **\[CRÍTICO\] Búsqueda normalizada**: Buscar `"chuleton"` encuentra `"Chuletón de ternera"` sin importar tildes ni mayúsculas.

* \[ \] **\[CRÍTICO\] Alérgenos**: Permite marcar los 14 alérgenos de declaración obligatoria (Anexo B).

* \[ \] **\[CRÍTICO\] Recepción de compras y lotes**:

  * Al confirmar una compra, se crean los lotes, se incrementa el stock y se actualiza el precio de coste del producto.

  * Para productos cárnicos con trazabilidad, permite registrar país de nacimiento, cría, sacrificio, registro de matadero, sala de despiece, fecha de sacrificio y fecha de envasado.

* \[ \] **\[CRÍTICO\] Consumo automático FEFO**: Al vender un producto con lotes, descuenta primero el lote con fecha de caducidad más próxima.

* \[ \] **\[CRÍTICO\] Alerta de lote caducado**: Si el siguiente lote a consumir está caducado, el TPV avisa y exige confirmación expresa antes de venderlo.

* \[ \] **\[CRÍTICO\] Trazabilidad bidireccional**:

  * *Hacia delante*: Introducir un código de lote muestra todos los tickets/facturas donde se vendió.

  * *Hacia atrás*: Introducir un número de ticket muestra los lotes y proveedores de cada producto vendido.

* \[ \] **Mermas y ajustes**: Registrar una merma (caducidad, rotura, desperdicio de despiece, etc.) o ajuste manual exige motivo y crea un `stock_movement` inmutable.

### 5.5 Punto de Venta (TPV), Caja y Facturación

* \[ \] **\[CRÍTICO\] Bloqueo sin caja abierta**: No se puede completar ninguna venta si no existe una sesión de caja abierta.

* \[ \] **\[CRÍTICO\] Teclado numérico de peso**: Al seleccionar un producto de `PESO` en el TPV, se abre el teclado numérico para introducir el peso en kg (hasta 3 decimales).

* \[ \] **\[CRÍTICO\] Precisión matemática (Prueba CA-TPV-01)**:

  * `0,350 kg` a `12,40 €/kg` (IVA 10 %) + `2 uds` a `1,50 €` (IVA 21 %) = **`7,34 €`**.

  * Pago mixto: `5,00 €` tarjeta + `10,00 €` efectivo entregado → cambio exacto de **`7,66 €`**.

  * Desglose IVA: 10 % (`3,95 €` base + `0,39 €` cuota) y 21 % (`2,48 €` base + `0,52 €` cuota).

* \[ \] **\[CRÍTICO\] Aparcar y recuperar ventas**: Permite aparcar un carrito en curso y recuperarlo posteriormente sin perder líneas.

* \[ \] **\[CRÍTICO\] Cuenta del cliente ("fiado")**:

  * Impide cobrar a cuenta de un cliente si `saldo_actual + importe > límite_crédito`.

  * Registrar un cobro posterior reduce el saldo pendiente y queda reflejado en el libro del cliente.

* \[ \] **\[CRÍTICO\] Numeración correlativa e inmutabilidad**:

  * Series separadas (`T-000001` tickets, `F-000001` facturas completas, `R-000001` abonos) sin saltos ni duplicados.

  * La factura completa (`F`) exige cliente con NIF válido y dirección completa.

  * Ningún documento emitido puede editarse ni borrarse.

* \[ \] **\[CRÍTICO\] Devoluciones / Abonos**:

  * Un cajero requiere PIN de Encargado/Admin para emitir un abono.

  * El abono genera cantidades e importes negativos, referencia al ticket original y restituye el stock si se indica.

* \[ \] **\[CRÍTICO\] Hash encadenado y verificación de integridad**:

  * Cada venta guarda su SHA-256 encadenado con el documento anterior.

  * El botón **"Verificar integridad de cadena"** devuelve estado válido tras operar y detecta manipulaciones si se altera un registro en la base de datos.

* \[ \] **\[CRÍTICO\] Cierre de caja (Arqueo Z)**:

  * Calcula el efectivo esperado sumando fondo inicial + ventas en efectivo - abonos en efectivo + entradas - salidas.

  * Registra la diferencia con el efectivo contado y bloquea el cierre de forma irreversible.

### 5.6 Informes, Copias de Seguridad y Auditoría

* \[ \] **\[CRÍTICO\] Resumen de IVA trimestral**: Muestra correctamente el IVA repercutido (ventas) y soportado (compras y gastos con IVA) por trimestre.

* \[ \] **\[CRÍTICO\] Exportación CSV y PDF**: Los informes y el libro de facturas se exportan a CSV (compatible con Excel español, separador `;` y UTF-8 BOM) y a PDF.

* \[ \] **\[CRÍTICO\] Copias de seguridad y restauración**:

  * Crea copia manual en la carpeta elegida por el usuario mediante `VACUUM INTO` con fecha y hora en el nombre.

  * Crea copia automática al cerrar caja / cerrar aplicación (rotando las últimas N).

  * Al restaurar una copia, verifica integridad, crea primero un respaldo de seguridad del estado actual y recarga los datos sin errores.

* \[ \] **\[CRÍTICO\] Registro de auditoría**: Registra inicios de sesión, cambios de precio, mermas, abonos, cierres de caja, cambios de usuarios y restauraciones; no se puede editar ni borrar.

### 5.7 Pruebas Automáticas y Empaquetado Final

* \[ \] **\[CRÍTICO\] Suite de pruebas unitarias**: Ejecutar `cargo test` supera al **100 %** las pruebas de cálculos monetarios, NIF, FEFO, hash encadenado y permisos.

* \[ \] **\[CRÍTICO\] Generación de instalador**: Ejecutar `cargo tauri build` genera el instalador nativo de Windows (`CarniGest_1.0.0_x64-setup.exe`) sin errores.

* \[ \] **\[CRÍTICO\] Prueba en equipo limpio y actualización**:

  * El instalador instala y ejecuta la aplicación correctamente en un entorno limpio.

  * Reinstalar encima conserva intactos los datos y la configuración del comercio.