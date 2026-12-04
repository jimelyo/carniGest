# Compilación de CarniGest en Windows.
# Usa un directorio de destino sin espacios: windres (MinGW) no admite rutas con espacios.
param(
    [switch]$Debug,
    [switch]$Test
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path

# Rust
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }

# MinGW-w64: busca en PATH y en ubicaciones habituales.
if (-not (Get-Command gcc -ErrorAction SilentlyContinue)) {
    $candidates = @(
        "C:\Users\$env:USERNAME\tools\mingw64\bin",
        "C:\mingw64\bin",
        "C:\msys64\mingw64\bin",
        "C:\Program Files\mingw64\bin"
    )
    foreach ($candidate in $candidates) {
        if (Test-Path (Join-Path $candidate "gcc.exe")) {
            $env:PATH = "$candidate;$env:PATH"
            break
        }
    }
}

if (-not (Get-Command gcc -ErrorAction SilentlyContinue)) {
    Write-Error "No se ha encontrado MinGW-w64 (gcc). Instálalo y añade su carpeta bin al PATH."
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "No se ha encontrado cargo. Instala Rust desde https://rustup.rs"
}

$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA "CarniGestBuild"
$env:CARGO_TERM_COLOR = "never"

Push-Location (Join-Path $root "src-tauri")
try {
    if ($Test) {
        Write-Host "Ejecutando pruebas…" -ForegroundColor Cyan
        cargo test
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    if ($Debug) {
        Write-Host "Compilando en modo debug…" -ForegroundColor Cyan
        cargo build
    } else {
        Write-Host "Compilando en modo release…" -ForegroundColor Cyan
        cargo build --release
    }
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $profile = if ($Debug) { "debug" } else { "release" }
    $exe = Join-Path $env:CARGO_TARGET_DIR "$profile\carnigest.exe"
    Write-Host ""
    Write-Host "Listo: $exe" -ForegroundColor Green
} finally {
    Pop-Location
}
