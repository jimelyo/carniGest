# CarniGest — Gestión de carnicerías y tiendas de alimentación

Aplicación de escritorio **local y offline** para carnicerías, charcuterías y tiendas de
alimentación (España). Construida con **Rust + Tauri v2**, **SQLite (modo WAL)** y
**HTML/CSS/JavaScript vainilla** (sin frameworks ni bundlers). Solo se conecta a la AEAT
cuando se usa el envío Veri*Factu con un certificado configurado.

> Versión 1.1.1 · Interfaz en español de España (`es-ES`) · Moneda EUR

![Panel de inicio de CarniGest](docs/capturas/dashboard.png)

---

## 1. Qué incluye

| Módulo | Funcionalidad |
|---|---|
| **Acceso** | Usuarios con roles ADMIN / ENCARGADO / CAJERO, permisos por módulos (`NavSection`) por usuario, contraseña o PIN con Argon2id, bloqueo tras 5 intentos |
| **Configuración** | Asistente de primer arranque, datos fiscales con validación NIF/NIE/CIF, régimen general o recargo de equivalencia, tipos de IVA y formas de pago (efectivo, tarjeta y Bizum) |
| **Catálogo** | Categorías y productos por peso o unidad, alérgenos (14), lotes, margen, búsqueda sin tildes, importación/exportación CSV |
| **Compras** | Albaranes con líneas, recepción con creación de lotes, actualización de costes, anulación controlada, deudas con proveedores |
| **Stock** | Movimientos inmutables, ajustes con motivo, mermas, inventario físico, valoración, alertas de mínimo y caducidad, etiquetas 70×50 mm |
| **Trazabilidad** | Del lote a los tickets y del ticket a los lotes/proveedores, con datos de origen de la carne y exportación CSV |
| **TPV** | Venta por peso y unidad, favoritos, lector de códigos, descuentos por línea con límite por rol, pago mixto con cambio, ventas aparcadas, reimpresión |
| **Documentos** | Ticket (T), factura (F) y abono (R) con numeración correlativa, inmutables por triggers y **huella SHA-256 encadenada** verificable |
| **Facturación** | Pantalla de facturas, creación y edición de borradores, emisión, conversión de ticket en factura (abono + factura) e impresión |
| **Veri\*Factu** | Registro fiscal con la huella oficial de la AEAT, XML `RegistroAlta`, QR de cotejo, envío SOAP con certificado y verificación de la cadena |
| **Clientes** | Fichas con RGPD, cuenta corriente (fiado), límite de crédito, cobros, anonimización, exportación de datos, historial |
| **Caja** | Apertura con fondo, movimientos, arqueo con diferencia, informe Z imprimible, cierres inmutables |
| **Gastos e informes** | Gastos con IVA soportado; ventas, productos, categorías, pagos, IVA trimestral, margen, mermas, stock y cuentas pendientes con exportación CSV e impresión |
| **Copias** | Copia manual y automática con `VACUUM INTO`, restauración con copia previa, aviso de copia externa |
| **Auditoría** | Registro inmutable de acciones sensibles con filtros |

---

## 2. Instalación en Windows

1. Ejecuta `dist/CarniGest_1.1.1_x64-setup.exe` (instalador NSIS).
2. Abre CarniGest desde el menú Inicio.
3. Sigue el asistente de primer arranque (datos del negocio, IVA, administrador, color y
   datos de ejemplo opcionales).

También se incluye una versión portable: `dist/CarniGest_1.1.1-portable.exe` (junto con
`WebView2Loader.dll`, que debe permanecer en la misma carpeta).

### Actualizaciones automáticas

CarniGest comprueba al iniciar (usuario ADMIN) si hay una versión nueva en
[GitHub Releases](https://github.com/jimelyo/carniGest/releases). También se puede
buscar manualmente en **Ajustes → Copias → Actualizaciones**.

Si hay una versión nueva, muestra las novedades y permite descargarla e instalarla.
Las actualizaciones van firmadas con la clave del proyecto (`tauri-plugin-updater`), no
con un certificado Authenticode de Windows; SmartScreen puede pedir confirmación.

### Primer acceso

En el primer arranque la aplicación muestra el asistente para crear el **administrador**
con el usuario y la contraseña que elija el negocio. No se incluye ningún usuario demo.

Requisitos: Windows 10/11 de 64 bits con **WebView2** (incluido en Windows 11 y en la
mayoría de Windows 10; el instalador puede descargarlo si falta).

Los datos se guardan en:

```
%APPDATA%\es.carnigest.desktop\carnigest.db
%APPDATA%\es.carnigest.desktop\backups\
%APPDATA%\es.carnigest.desktop\logs\
```

Nunca se escriben en la carpeta de instalación, de modo que **reinstalar conserva los datos**.

---

### Usuarios y permisos

Cada usuario tiene una lista de módulos de navegación (`NavSection`). El rol sigue
limitando el máximo disponible y la lista marcada decide qué secciones ve. **Usuarios**
y **Ajustes** son siempre solo para ADMIN.

En **Usuarios → Editar** se marcan los módulos permitidos; «Todos» selecciona los del rol
y «Solo inicio» deja únicamente el panel. Los usuarios desactivados o bloqueados se
conservan y no pueden iniciar sesión.

## 3. Primeros pasos recomendados

1. Configura los datos fiscales y el régimen de IVA (Ajustes → Negocio).
2. Configura **Veri\*Factu** (Administración → Veri\*Factu): entorno de pruebas, NIF,
   certificado y declaración responsable.
3. Revisa los tipos de IVA y las formas de pago (Ajustes → Ventas / Stock).
4. Crea productos (o importa el CSV de ejemplo) y proveedores.
5. Registra una compra y pulsa **Recibir mercancía**: se crean los lotes y el stock.
6. Abre la caja con el fondo inicial y empieza a vender en el TPV.
7. Al terminar el día, cierra la caja, imprime el informe Z y crea una copia de seguridad.

### Atajos del TPV

| Tecla | Acción |
|---|---|
| `F2` | Ir a la búsqueda de productos |
| `F4` | Abrir el cobro |
| `F8` | Aparcar la venta |
| `Esc` | Cerrar el diálogo abierto / volver a la búsqueda |
| `Enter` | Añadir el producto escrito o escaneado |

---

## 4. Compilar desde el código

### Requisitos

- Rust estable (probado con 1.100).
- Toolchain GNU de Windows + **MinGW-w64** (`gcc`, `windres`, `ar`) en el `PATH`.
- No se necesita Node.js ni npm para compilar ni ejecutar la aplicación.

> **Importante (Windows):** el compilador de recursos `windres` de MinGW falla con rutas
> que contienen espacios. Este proyecto vive en una ruta con espacios, así que los scripts
> de compilación usan un directorio de destino sin espacios (`%LOCALAPPDATA%\CarniGestBuild`).

### Compilación

```powershell
.\build.ps1              # compila en modo release
.\build.ps1 -Debug       # compila en modo debug
```

O manualmente:

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\CarniGestBuild"
cd src-tauri
cargo build --release
```

El ejecutable queda en `%LOCALAPPDATA%\CarniGestBuild\release\carnigest.exe`.

### Pruebas

```powershell
cd src-tauri
cargo test
```

Cubren aritmética monetaria (redondeo, líneas de peso, descuentos, desglose de IVA),
FEFO y reparto de lotes, numeración correlativa, huella encadenada, validación de NIF/CIF,
normalización de búsquedas, permisos, autorización de abonos y un flujo completo de negocio.

### Instalador

Con la CLI de Tauri (`npx @tauri-apps/cli@2 build --bundles nsis`) y NSIS disponible:

```powershell
cd src-tauri
npx @tauri-apps/cli@2 build --bundles nsis
```

---

## 5. Arquitectura

```
src-tauri/                 Núcleo Rust (única capa con acceso a SQLite)
  src/
    main.rs                Punto de entrada
    lib.rs                 Arranque Tauri, instancia única, cierre ordenado
    state.rs               Conexión SQLite + sesión + transacciones IMMEDIATE
    error.rs               Errores con mensajes en español
    models.rs              Tipos compartidos con la interfaz (camelCase)
    db/                    Esquema, migraciones, auditoría, utilidades
      schema.sql           Tablas, índices y triggers de inmutabilidad
    services/              Lógica de negocio pura y transaccional
      money.rs             Aritmética entera (céntimos, gramos, puntos básicos)
      sales.rs             TPV, FEFO, pagos, abonos, facturas
      invoices.rs          Facturas: listado, borradores y conversión de tickets
      verifactu.rs         Registro fiscal AEAT, huella, QR, XML y envío
      documents.rs         Huella SHA-256 encadenada y verificación
      cash.rs · stock.rs · purchases.rs · customers.rs · catalog.rs
      reports.rs · backup.rs · settings.rs · setup.rs · users.rs
    commands/              Comandos Tauri (validan rol y abren transacción)
src/                       Interfaz estática servida por Tauri
  index.html
  css/                     Tokens, componentes y estilos de impresión
  i18n/es.js               Todos los textos visibles
  js/                      api, router, componentes, pantallas
  js/screens/              Una pantalla por módulo
tools/                     Utilidades de desarrollo (iconos, comprobaciones)
dist/                      Instalador NSIS y ejecutable portable
docs/                      Verificación requisito a requisito
```

Reglas de oro respetadas:

- Todo el SQL vive en `services/` y `db/`; la interfaz solo usa `invoke`.
- Importes en **céntimos `i64`**, pesos en **gramos `i64`**, impuestos en **puntos básicos**.
  Ningún cálculo monetario en JavaScript: los totales siempre vienen de Rust.
- Escrituras multi-tabla dentro de `BEGIN IMMEDIATE` (transacción única).
- Documentos, movimientos, cierres y auditoría protegidos con triggers `RAISE(ABORT)`.
- CSP estricta, sin contenido remoto ni CDN.
- Textos en español externalizados en `src/i18n/es.js` (función `t('clave')`).
- Paleta verde/azul/rojo con tema principal conmutable y contraste AA.

---

## 6. Copias de seguridad y recuperación

- **Manual:** Copias de seguridad → *Crear copia ahora* (o *Guardar copia en otra carpeta*).
- **Automática:** al cerrar caja y al salir (configurable), conservando las últimas N.
- **Restaurar:** selecciona una copia y confirma. Antes se guarda automáticamente el estado
  actual y se cierra la sesión.

Las copias son ficheros `.db` consistentes generados con `VACUUM INTO`.

---

### Restablecer datos

En **Ajustes → Copias** hay una zona de peligro para **restablecer todos los datos de
negocio**: borra productos, ventas, compras, stock, clientes, proveedores, gastos, caja,
auditoría y registros fiscales. Se conservan **todos los usuarios, incluidos los
bloqueados**, y la configuración del negocio. Exige escribir `REINICIAR` y queda auditado.

## 7. Facturación (crear, editar y convertir)

![Pantalla de facturas](docs/capturas/facturas.png)

![Nueva factura con cliente nuevo](docs/capturas/facturas-nueva.png)

![Vista previa de borrador](docs/capturas/facturas-borrador.png)

La pantalla **Facturas** (menú Venta) permite:

- **Listar** facturas con filtros por fecha, número, cliente o NIF, y ver su estado
  Veri\*Factu.
- **Crear una factura** desde cero: cliente (o **crear uno nuevo** si no existe, sin salir del formulario), forma de pago, observaciones y líneas
  (producto, cantidad, precio y descuento). Los totales se calculan en Rust.
- **Guardar borradores** editables: se pueden recuperar, cambiar líneas, cliente o forma de
  pago y volver a guardar. Los borradores no consumen numeración ni generan registro fiscal.
- **Ver, editar e imprimir borradores** desde la propia lista, con vista previa marcada como
  BORRADOR y botón **Imprimir / PDF**.
- **Emitir la factura**: asigna el número correlativo `F-…`, genera el registro Veri\*Factu y
  descuenta stock. Requiere la caja abierta.
- **Numeración configurable** (Ajustes → Ventas y tickets): secuencial (`F-000001`), por
  año (`F-2026-000001`), por mes (`F-2026-12-000001`) o por fecha (`F-20261203-000001`).
- **Tipografía del ticket** (Ajustes → Ventas y tickets): tipo de letra, tamaño de 7 a 18 pt
  y letra gruesa, con vista previa. Se aplica al ticket y al cierre Z.
- **Editar un borrador** con cantidades, precios y descuentos modificables en la propia tabla.
- **Duplicar una factura emitida** como borrador para reutilizarla (las emitidas no se editan).
- **Convertir un ticket en factura**: elige fecha, ticket y cliente; se emite un abono del
  ticket y una factura completa con las mismas líneas, enlazadas en la trazabilidad.
- **Ver e imprimir** la factura emitida con su QR Veri\*Factu.
- **Imprimir / PDF desde Nueva factura**: imprime el borrador en curso sin emitirlo. En el
  diálogo de impresión se elige «Microsoft Print to PDF» para guardar el archivo PDF.

> Las facturas emitidas son **inmutables** (trigger en SQLite). Para corregirlas se usa un
> abono o se duplica como borrador; nunca se modifica el documento original.

---

## 8. Veri*Factu (facturación verificable)

![Pantalla de Veri*Factu](docs/capturas/verifactu.png)

CarniGest genera, para cada ticket, factura y abono, un **registro de facturación**
conforme a la Orden HAC/1177/2024:

- **Huella SHA-256 oficial**, encadenada con el registro anterior (IDEmisor, NumSerie,
  FechaExpedicion, TipoFactura, CuotaTotal, ImporteTotal, Huella anterior y
  FechaHoraHusoGenRegistro).
- **XML `RegistroAlta`** en los namespaces de la AEAT, con desglose de IVA, destinatario
  (F1) o factura simplificada (F2) y rectificativas R1/R5 para los abonos. Los XML se han
  validado contra los esquemas oficiales `SuministroLR.xsd` y `SuministroInformacion.xsd`.
- **QR de cotejo** (30 mm) impreso en el ticket y en la factura, con NIF, número, fecha e
  importe, apuntando al servicio de validación de la AEAT.
- **Envío SOAP** por mTLS con certificado `.p12/.pfx` a preproducción o producción,
  guardando el CSV, el estado por registro y el XML de respuesta.
- **Registros inmutables** por trigger; los estados de envío viven en una tabla aparte.
- **Verificación de la cadena** desde la propia pantalla, con detección del primer registro
  alterado.
- **Declaración responsable** y bloqueo del cambio de entorno o desactivación cuando ya
  existen registros emitidos.

### Configuración

1. Abre **Administración → Veri\*Factu**.
2. Elige el entorno (**Pruebas** hasta validar con la AEAT), el NIF y el certificado
   digital (personal o de representante).
3. Acepta la declaración responsable y guarda.
4. Emite tickets y facturas con normalidad. En la pestaña pueden verse el XML, el QR y la
   huella de cada documento.
5. Pulsa **Enviar pendientes** e introduce la contraseña del certificado (no se almacena).
6. Cuando la AEAT confirme, cambia a **Producción** *antes* de emitir el primer registro:
   con registros ya emitidos el entorno queda bloqueado para evitar mezclar pruebas y
   realidad.

### Requisitos y límites

- Se necesita un **certificado electrónico cualificado** válido para la AEAT, también en el
  entorno de pruebas.
- Endpoints oficiales: `prewww1/prewww10` y `www1/www10` para el envío; `prewww2/www2` para
  el QR.
- El envío real no se puede probar sin certificado; el XML, la huella y el QR se generan y
  validan localmente.
- Se respeta el límite de frecuencia de la AEAT (`TiempoEsperaEnvio`, 60 s por defecto).
- El modo **NO VERI\*FACTU** (firma XAdES y registro de eventos) no está incluido: la
  aplicación funciona en modalidad **VERI\*FACTU**.

---

## 9. Aviso legal

CarniGest facilita la trazabilidad, el etiquetado y la facturación, pero **no sustituye** al
asesor fiscal, al plan APPCC ni a las obligaciones de la normativa antifraude (VERI\*FACTU).
La versión 1.0 implementa el modo **VERI\*FACTU** (registros, huella, QR, XML y envío
telemático). Antes de usarlo en producción, valida la configuración y el certificado en el
entorno de pruebas de la AEAT y consúltalo con un especialista.

### Limitaciones conocidas de la versión 1.0

- **Envío a la AEAT (VERI\*FACTU):** implementado, pero requiere un certificado cualificado y
  validación previa en el entorno de pruebas; no se ha podido probar un envío real en este
  equipo por falta de certificado.
- **Modo NO VERI\*FACTU:** no incluido (firma XAdES de registros y registro de eventos).
- **Balanza y EAN-13 variable (RF-TPV-12/13, S/C):** el prefijo de balanza es configurable,
  pero no se interpreta el formato propietario de cada fabricante.
- **Cifrado en reposo (RNF-06, C):** SQLCipher no está activado.
- **Despiece avanzado (RF-STK-09, C)** e **historial de precios (RF-CAT-08, C):** no incluidos;
  los cambios de precio sí quedan en la auditoría.
- El instalador no está firmado digitalmente: Windows puede mostrar un aviso SmartScreen.

---

## 10. Verificación

- Todas las pantallas se han recorrido con la aplicación en ejecución (sin errores de
  JavaScript ni desbordamientos horizontales).
- Flujo completo probado sobre base vacía: configuración inicial, compra con lote, apertura de
  caja, venta por peso con pago mixto, abono parcial, cierre Z y verificación de la cadena.
- Permisos por módulo probados: un CAJERO con lista reducida solo ve Inicio/TPV y no puede abrir Ajustes ni Usuarios.
- Restablecimiento probado: conserva usuarios y configuración, y deja el catálogo y las ventas a cero.
- Categorías probadas: alta, edición y borrado; una categoría con productos no se elimina.
- Numeración probada en la app: secuencial, por año, por mes y por fecha.
- Facturación probada: crear/editar borrador, vista previa e impresión/PDF, emitir factura, duplicar y convertir ticket.
- Veri*Factu probado: alta F2, factura F1, abono R5, QR, XML, cadena y exportación.
- `cargo test`: **32/32 pruebas superadas**.
- Instalador NSIS instalado y ejecutado en Windows; la instancia única está comprobada.

La matriz detallada requisito → implementación → prueba está en
[`docs/VERIFICACION.md`](docs/VERIFICACION.md).

### Herramientas de desarrollo

- `tools/gen_icons.py`: regenera los iconos de la aplicación.
- `tools/check_i18n.mjs`: comprueba que no falten claves de traducción.
- `tools/qa.mjs` y `tools/cdp.mjs`: auditoría automática de pantallas mediante CDP
  (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`).

---

© 2026 CarniGest · Uso local · Sin telemetría











