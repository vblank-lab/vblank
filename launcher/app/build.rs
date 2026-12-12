fn main() {
    // DLL plantada ao lado do exe: o Windows procura primeiro na pasta do programa. Este flag (o mesmo que
    // SetDefaultDllDirectories(SYSTEM32), mas valendo já para as DLLs ligadas na carga, antes do main) manda o
    // carregador olhar só em System32. Ver também `restringir_dlls` em src/main.rs.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    tauri_build::build()
}
