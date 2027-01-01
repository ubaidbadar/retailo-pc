use std::{env, fs, path::Path};

/// Reads which server and website the app is for, makes it known to the code, and lets only that app's own page use the printers.
fn main() {
    println!("cargo:rerun-if-changed=../store.config.json");
    let text = fs::read_to_string("../store.config.json").expect("pc/store.config.json is missing");
    let config: serde_json::Value = serde_json::from_str(&text).expect("pc/store.config.json is not valid JSON");
    let field = |name: &str| config[name].as_str().unwrap_or_default().trim().to_string();
    let host_of = |name: &str| {
        let value = field(name);
        let host = value.trim_start_matches("https://").trim_end_matches('/').to_string();
        let valid = !host.is_empty() && host.contains('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        assert!(valid && value.starts_with("https://"), "store.config.json: \"{name}\" must be a plain https address");
        host
    };
    let host = host_of("server");
    let page = format!("desktop.{}", host_of("website"));
    println!("cargo:rustc-env=STORE_SERVER={host}");
    println!("cargo:rustc-env=STORE_PAGE={page}");
    println!("cargo:rustc-env=STORE_NAME={}", field("name"));

    let capability = serde_json::json!({
        "identifier": "native-printing",
        "description": "Only the app's own window may use the printers",
        "windows": ["main"],
        "platforms": ["windows"],
        "remote": { "urls": [format!("https://{page}/*")] },
        "permissions": [
            "allow-native-printers", "allow-native-printer-geometry", "allow-native-print",
            "allow-native-desktop-ready", "allow-native-receipt-logo"
        ]
    });
    let file = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("capabilities/native-printing.json");
    let wanted = serde_json::to_string_pretty(&capability).unwrap() + "\n";
    if fs::read_to_string(&file).ok().as_deref() != Some(&wanted) {
        // The file is made here, so a fresh copy of the code has no folder for it yet.
        fs::create_dir_all(file.parent().unwrap()).expect("cannot make the capabilities folder");
        fs::write(&file, wanted).expect("cannot write the printing capability");
    }

    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "native_printers",
        "native_printer_geometry",
        "native_print",
        "native_desktop_ready",
        "native_receipt_logo",
    ])))
    .expect("Could not generate the restricted printing permissions");
}
