#![windows_subsystem = "windows"]

fn main() {
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--seed-demo") {
        carnigest_lib::dev_seed_demo();
        return;
    }
    carnigest_lib::run();
}
