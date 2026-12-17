//! Bandeja: a única interface viva em segundo plano.

use tauri::{
    image::Image,
    include_image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

use super::{
    control::{Control, Phase},
    updater, windows,
};

const OPEN: &str = "open";
const RECORD: &str = "record";
const SAVE: &str = "save";
const UPDATE: &str = "update";
const QUIT: &str = "quit";

const ICON_IDLE: Image<'_> = include_image!("icons/tray-idle.png");
const ICON_RECORDING: Image<'_> = include_image!("icons/tray-recording.png");

struct Tray {
    icon: TrayIcon,
    record: CheckMenuItem<Wry>,
    save: MenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Abrir", true, None::<&str>)?;
    let record = CheckMenuItem::with_id(app, RECORD, "Gravar", true, false, None::<&str>)?;
    let save = MenuItem::with_id(app, SAVE, "Salvar clipe", false, None::<&str>)?;
    let update = MenuItem::with_id(app, UPDATE, "Procurar atualizações", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Sair", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &record, &save, &separator, &update, &quit])?;

    let icon = TrayIconBuilder::with_id("main")
        .icon(ICON_IDLE)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => windows::open(app),
            RECORD => app.state::<Control>().toggle_recording(),
            SAVE => app.state::<Control>().save(),
            UPDATE => updater::check_now(app),
            QUIT => app.state::<Control>().quit(),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                windows::open(tray.app_handle());
            }
        })
        .build(app)?;
    app.manage(Tray { icon, record, save });
    refresh(app);
    Ok(())
}

/// Chamar na thread principal.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    let control = app.state::<Control>();
    let recording = control.settings().recording;
    let phase = control.status().phase;

    let text = match phase {
        Phase::Off => "gravação desligada".to_owned(),
        Phase::Starting => "iniciando a gravação".to_owned(),
        Phase::Recording => format!("gravando os últimos {} s", recording.duration_sec),
        Phase::Recovering => "tentando voltar a gravar".to_owned(),
        Phase::Failed => "a gravação parou por um erro".to_owned(),
    };
    let _ = tray.icon.set_tooltip(Some(format!("OCS Clips: {text}")));
    let icon = if phase == Phase::Recording { ICON_RECORDING } else { ICON_IDLE };
    let _ = tray.icon.set_icon(Some(icon));
    // O clique já alterna a marca sozinho; aqui ela volta a ser o que está valendo.
    let _ = tray.record.set_checked(recording.enabled);
    let _ = tray.save.set_enabled(phase == Phase::Recording);
    // `\t` alinha o atalho à direita no menu do Windows.
    let _ = tray.save.set_text(format!("Salvar clipe\t{}", recording.shortcut));
}
