fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("src/ui/app.slint", config).expect("Invalid Slint source");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=assets/micforge-muted.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winres::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set_icon_with_id("assets/micforge-muted.ico", "2")
            .compile()
            .expect("Windows icon resource");

        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            let object =
                std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo OUT_DIR"))
                    .join("resource.o");
            assert!(
                object.is_absolute() && object.is_file(),
                "GNU: se esperaba el objeto de iconos en una ruta absoluta: {}",
                object.display()
            );
            // El archivo estático de winres no extrae por sí solo el objeto de recursos.
            println!("cargo:rustc-link-arg-bins={}", object.display());
        }
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:level='asInvoker' uiAccess='false'");
        }
    }
}
