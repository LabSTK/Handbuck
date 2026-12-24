fn main() {
    // Naming the commands here makes them subject to the permission file in `capabilities/`:
    // the page may call exactly the commands that file allows, and nothing of Tauri's own.
    let attributes = tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["bridge_request", "harness_report"]),
    );
    tauri_build::try_build(attributes).expect("the Tauri build script failed");
}
