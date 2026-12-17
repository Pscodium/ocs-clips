fn main() {
    // Cada comando declarado vira uma permissão `allow-<comando>`, que precisa estar numa capability.
    let commands = &["settings_get", "settings_update", "recorder_status", "recorder_save"];
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("falha no tauri-build");
}
