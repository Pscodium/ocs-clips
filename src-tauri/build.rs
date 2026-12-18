fn main() {
    // Cada comando declarado vira uma permissão `allow-<comando>`, que precisa estar numa capability.
    let commands = &[
        "settings_get",
        "settings_update",
        "recorder_status",
        "recorder_save",
        "mic_level",
        "monitors_list",
        "audio_apps_list",
        "folder_pick",
        "folder_open",
        "clips_list",
        "clip_info",
        "clip_rename",
        "clip_recycle",
        "clip_show",
        "clip_open",
        "clip_edit",
        "clip_copy",
        "update_pending",
        "update_check",
        "update_install",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("falha no tauri-build");
}
