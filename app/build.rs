fn main() {
    // Las librerías que carga el arranque, solo de System32: el portable se abre desde Descargas, y
    // sin esto valdría una `dwmapi.dll` que alguien hubiera dejado allí. Ver `only_system_libraries`.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    tauri_build::build()
}
