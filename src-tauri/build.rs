fn main() {
    // Recompila los recursos embebidos cuando cambia la interfaz estática.
    println!("cargo:rerun-if-changed=../src");
    tauri_build::build()
}
