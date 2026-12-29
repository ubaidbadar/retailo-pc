#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod driver_print;
mod escpos;
mod logo;
mod native_printers;
mod slips;

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};

/// The page's address. No such site exists: WebView2 serves the installed files under it. It is a name under the server's
/// own, so the sign-in cookie counts as same-site, and not the server's own name, whose API must stay reachable.
const APP_URL: &str = concat!("https://", env!("STORE_PAGE"), "/index.html");
const APP_NAME: &str = env!("STORE_NAME");

fn trusted_navigation(url: &tauri::Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    url.scheme() == "https"
        && matches!(
            url.host_str(),
            Some(env!("STORE_PAGE"))
                | Some("www.facebook.com")
                | Some("business.facebook.com")
        )
}

/// Open safe external links in the user's default browser. New Tauri
/// webviews would not have our local-file mapping and could expose untrusted UI.
fn external_link(url: &tauri::Url) -> bool {
    matches!(url.scheme(), "https" | "mailto" | "tel")
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            native_printers::native_printers,
            native_printers::native_printer_geometry,
            native_printers::native_print,
            native_printers::native_desktop_ready,
            native_printers::native_receipt_logo,
        ])
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            app.manage(std::sync::Arc::new(native_printers::PrintState::new(app.path().app_local_data_dir()?)));

            // Both debug and release installers load packaged files, not a server.
            let url = WebviewUrl::External("about:blank".parse()?);
            let window = WebviewWindowBuilder::new(app, "main", url)
                .title(APP_NAME)
                .inner_size(1320.0, 880.0)
                .min_inner_size(900.0, 620.0)
                .background_color(tauri::window::Color(246, 247, 249, 255))
                .initialization_script(
                    concat!("if (location.origin === 'https://", env!("STORE_PAGE"), "') { Object.defineProperty(window, '__STORE_DESKTOP__', { value: true }); }"),
                )
                .on_navigation(trusted_navigation)
                .on_new_window(|url, _| {
                    // WhatsApp, support, maps and email links should work in
                    // the system browser without creating remote Tauri windows.
                    if external_link(&url) {
                        let _ = tauri_plugin_opener::open_url(url.as_str(), None::<&str>);
                    }
                    NewWindowResponse::Deny
                })
                .build()?;

            #[cfg(windows)]
            {
                use webview2_com::Microsoft::Web::WebView2::Win32::{
                    COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND, ICoreWebView2_3,
                };
                use windows::core::{HSTRING, Interface};

                // WebView2 serves the installed files under the page's address, so the app opens without internet.
                let files = app.path().resource_dir()?.join("web");
                if !files.join("index.html").is_file() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        format!("The app's files are missing: {}", files.display()),
                    )
                    .into());
                }
                let path = files.to_string_lossy().into_owned();
                // Map *and navigate* in the same WebView2 UI-thread callback.
                // with_webview dispatches asynchronously; a separate
                // window.navigate() could race the mapping, leaving index.html
                // or its module imports served by the live website instead of
                // by the installed React bundle.
                window.with_webview(move |webview| unsafe {
                    let core = webview
                        .controller()
                        .CoreWebView2()
                        .expect("WebView2 controller unavailable");
                    core.cast::<ICoreWebView2_3>()
                        .expect("WebView2 virtual-host support missing")
                        .SetVirtualHostNameToFolderMapping(
                            &HSTRING::from(env!("STORE_PAGE")),
                            &HSTRING::from(&path),
                            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND(2),
                        )
                        .expect("Could not mount bundled React assets");
                    core.Navigate(&HSTRING::from(APP_URL))
                        .expect("Could not navigate to bundled React assets");
                })?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("The app could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_external_links_never_launch_from_the_native_app() {
        for url in [
            "https://wa.me/923001234567",
            "https://maps.google.com/",
            "mailto:help@example.com",
            "tel:+923001234567",
        ] {
            assert!(external_link(&url.parse().unwrap()), "{url}");
        }
        for url in [
            "file:///C:/Windows",
            "javascript:alert(1)",
            "http://untrusted.example",
        ] {
            assert!(!external_link(&url.parse().unwrap()), "{url}");
        }
    }

    #[test]
    fn keeps_native_window_on_trusted_origins() {
        for url in ["about:blank", APP_URL, "https://www.facebook.com/dialog"] {
            assert!(trusted_navigation(&url.parse().unwrap()), "{url}");
        }
        let page = env!("STORE_PAGE");
        for url in [
            "http://localhost:3000/orders/new".to_string(),
            "http://127.0.0.1:3000/".to_string(),
            format!("http://{page}"),
            format!("https://{page}.evil.example"),
            // The server itself is for requests, never for the window.
            concat!("https://", env!("STORE_SERVER"), "/").to_string(),
            "https://untrusted.example".to_string(),
            "file:///C:/Windows/win.ini".to_string(),
            "javascript:alert(1)".to_string(),
        ] {
            assert!(!trusted_navigation(&url.parse().unwrap()), "{url}");
        }
    }
}
