// Sem console no Windows em release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod core;
mod platform;

use std::time::Instant;

use tauri::{Manager, RunEvent};

use crate::core::{
    control::{self, Control},
    log, media, settings, tray, updater, windows,
};

/// Usado pelo início com o Windows: sobe só a bandeja.
const BACKGROUND_ARG: &str = "--background";

fn main() {
    let started = Instant::now();
    tauri::Builder::default()
        // Precisa ser o primeiro: a segunda execução só repassa os argumentos e sai.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if !in_background(&argv) {
                windows::open(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![BACKGROUND_ARG]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol(media::SCHEME, |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || responder.respond(media::serve(&app, &request)));
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings_get,
            commands::settings_update,
            commands::recorder_status,
            commands::recorder_save,
            commands::mic_level,
            commands::monitors_list,
            commands::audio_apps_list,
            commands::folder_pick,
            commands::folder_open,
            commands::clips_list,
            commands::clip_info,
            commands::clip_rename,
            commands::clip_recycle,
            commands::clip_show,
            commands::clip_open,
            commands::clip_edit,
            commands::clip_copy,
            updater::update_pending,
            updater::update_check,
            updater::update_install,
        ])
        .setup(move |app| {
            let app = app.handle();
            log::init(&app.path().app_log_dir()?);
            let path = app.path().app_config_dir()?.join(settings::FILE_NAME);
            let receiver = Control::manage(app, path);
            tray::create(app)?;
            control::spawn(app, receiver)?;
            updater::check_on_startup(app);
            if in_background(&std::env::args().collect::<Vec<_>>()) {
                platform::trim_working_set();
            } else {
                windows::open(app);
            }
            log::info(&format!("[app] pronto em {} ms", started.elapsed().as_millis()));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("falha ao iniciar o ocs-clips")
        .run(|app, event| {
            // Última janela destruída. "Sair" chega com `code: Some(_)` e passa.
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
                let control = app.state::<Control>();
                if control.settings().app.run_in_background == Some(true) {
                    platform::trim_working_set();
                } else {
                    control.quit();
                }
            }
        });
}

fn in_background(argv: &[String]) -> bool {
    argv.iter().any(|arg| arg == BACKGROUND_ARG)
}
