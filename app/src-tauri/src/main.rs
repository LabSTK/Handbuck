//! The shell of Handbuck: a window around the interface, with the core linked natively.
//!
//! It is the smallest of the three parts and the only one tied to Tauri. It opens the window,
//! hosts the system's web view and passes messages between the interface and the core.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// The measuring code is part of the debug build only (the feature `harness`). The release build
// has this stand-in in its place, which reads nothing, holds nothing and does nothing.
#[cfg(feature = "harness")]
mod harness;
#[cfg(not(feature = "harness"))]
mod harness {
    #[derive(Clone)]
    pub struct Harness;

    impl Harness {
        pub fn from_environment() -> Self {
            Self
        }

        pub fn mark(&self, _name: &'static str) {}

        pub fn initialization_script(&self) -> Option<String> {
            None
        }
    }
}

use harness::Harness;

/// The `Bridge` on the desktop: one request as JSON in, one response as JSON out. The core reads
/// and writes the JSON itself, as it does in the browser version. The command is asynchronous
/// so that the core never works on the thread that draws.
#[tauri::command(async)]
fn bridge_request(request: String) -> String {
    handbuck_core::bridge::handle_json(&request)
}

fn main() {
    let harness = Harness::from_environment();
    harness.mark("main");

    let for_setup = harness.clone();
    // Only the debug build has a command for the harness's report, and keeps what it needs.
    #[cfg(feature = "harness")]
    let builder =
        tauri::Builder::default()
            .manage(harness)
            .invoke_handler(tauri::generate_handler![
                bridge_request,
                harness::harness_report
            ]);
    #[cfg(not(feature = "harness"))]
    let builder =
        tauri::Builder::default().invoke_handler(tauri::generate_handler![bridge_request]);
    let result = builder
        .setup(move |app| {
            for_setup.mark("setup");
            // The window is made here, by the native side, before any of the page's code can
            // run: the web view needs about 300 ms of its own before that.
            let mut window = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("Handbuck")
            .inner_size(1280.0, 800.0);
            if let Some(script) = for_setup.initialization_script() {
                window = window.initialization_script(script);
            }
            window.build()?;
            for_setup.mark("window");
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(error) = result {
        eprintln!("handbuck-app: {error}");
        std::process::exit(1);
    }
}
