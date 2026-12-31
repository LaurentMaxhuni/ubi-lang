#[allow(dead_code)]
#[path = "src/app_manifest.rs"]
mod app_manifest;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/app_manifest.rs");
    // Embed the source-owned UI package without maintaining a second component list.
    let ui = std::path::Path::new("ubi-ui/packages/ubi-ui");
    println!("cargo:rerun-if-changed={}", ui.display());
    let mut modules = vec!["core.ubi".to_owned()];
    for item in std::fs::read_dir(ui.join("components")).unwrap() {
        let path = item.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "ubi") {
            modules.push(format!(
                "components/{}",
                path.file_name().unwrap().to_str().unwrap()
            ));
        }
    }
    modules.sort();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("ui_files.rs"), format!("&{modules:?}")).unwrap();
    let mut table = String::from("match id.as_str() {\n");
    for module in modules {
        table.push_str(&format!("{module:?} => include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/ubi-ui/packages/ubi-ui/\", {module:?})),\n"));
    }
    table.push_str("_ => return Err(format!(\"missing UI module {id}\")), }");
    std::fs::write(out.join("ui_sources.rs"), table).unwrap();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // Reach the bounded parser's depth diagnostic on Windows' main thread.
        // Keep UI initialization on that thread; reserve virtual stack only.
        println!("cargo:rustc-link-arg-bin=ubi=/STACK:8388608");
        // Desktop packages are copies of this CLI with another console policy.
        let manifest = out.join("manifest.res");
        std::fs::write(&manifest, app_manifest::resources(app_manifest::CLI)).unwrap();
        println!("cargo:rustc-link-arg-bin=ubi={}", manifest.display());
        // Most commands never open a window. Load graphics libraries on first use,
        // because loading them slows every command down. Don't add user32, gdi32 or
        // imm32: with those delayed, opening a window crashes.
        if std::env::var_os("CARGO_FEATURE_NATIVE_UI").is_some() {
            println!("cargo:rustc-link-arg-bin=ubi=delayimp.lib");
            for library in ["dwmapi", "dxgi", "opengl32", "setupapi", "uxtheme"] {
                println!("cargo:rustc-link-arg-bin=ubi=/DELAYLOAD:{library}.dll");
            }
        }
    }
}
