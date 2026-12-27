#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::Arc, thread, time::Duration};
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, WindowEvent,
};
use viryune_native::{
    desktop::{self as native, Action, Close, Desktop, Instance},
    output::panel::{Panel, State},
};

#[tauri::command]
async fn control(state: tauri::State<'_, Arc<Panel>>, message: String) -> Result<String, String> {
    let panel = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || panel.request(&message))
        .await
        .map_err(|err| err.to_string())?
}

/// Preferences, plus the window actions the panel asks for.
#[tauri::command]
async fn desktop(app: AppHandle, message: String) -> Result<String, String> {
    match message.as_str() {
        "show" => show(&app),
        "tray" => hide(&app),
        "quit" => quit(&app),
        "manual" => {
            let folder = app.path().resource_dir().map_err(|e| e.to_string())?;
            let english = app.state::<Desktop>().english();
            native::open_file(&folder.join(if english { "manual.en.html" } else { "manual.html" }))?;
        }
        _ => {
            let app = app.clone();
            return tauri::async_runtime::spawn_blocking(move || {
                app.state::<Desktop>().request(&message)
            })
            .await
            .map_err(|err| err.to_string())?;
        }
    }
    Ok(String::new())
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // A reload or closed panel must never leave the hotkeys paused.
        let _ = app.state::<Desktop>().request("resume");
        let _ = window.hide();
    }
}
/// Stops the output and restores a muted device before the process ends.
fn quit(app: &AppHandle) {
    app.state::<Arc<Panel>>().shutdown();
    app.exit(0);
}
fn notify(app: &AppHandle, event: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.eval(format!("dispatchEvent(new Event('{event}'))"));
    }
}
fn act(app: &AppHandle, action: Action) {
    let panel = app.state::<Arc<Panel>>();
    let state = panel.state();
    let _ = match action {
        Action::Toggle if state.active => panel.request("stop"),
        // The panel owns source selection and its safety checks, so it also starts.
        Action::Toggle => {
            notify(app, "viryune-start");
            return;
        }
        Action::Mute => panel.request("key\nmute"),
        Action::Hide => panel.request("key\nhide"),
    };
}

/// The app icon with a red dot while capturing.
fn live_icon(base: &Image<'_>) -> Image<'static> {
    let (w, h) = (base.width() as i32, base.height() as i32);
    let mut rgba = base.rgba().to_vec();
    let r = w / 4;
    for (i, pixel) in rgba.chunks_exact_mut(4).enumerate() {
        let (dx, dy) = (i as i32 % w - (w - r - 1), i as i32 / w - (h - r - 1));
        if dx * dx + dy * dy <= r * r {
            pixel.copy_from_slice(&[255, 74, 74, 255]);
        }
    }
    Image::new_owned(rgba, w as u32, h as u32)
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    // The texts are written by the loop below, which also follows a language change.
    let open = MenuItem::with_id(app, "show", "Viryune", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Viryune", true, None::<&str>)?;
    let mute = CheckMenuItem::with_id(app, "mute", "Viryune", false, false, None::<&str>)?;
    let line = PredefinedMenuItem::separator(app)?;
    let exit = MenuItem::with_id(app, "quit", "Viryune", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &mute, &line, &exit])?;
    let idle = app.default_window_icon().cloned().ok_or(tauri::Error::WindowNotFound)?.to_owned();
    let live = live_icon(&idle);
    let icon = TrayIconBuilder::with_id("viryune")
        .icon(idle.clone())
        .tooltip("Viryune")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show(app),
            "toggle" => act(app, Action::Toggle),
            "mute" => act(app, Action::Mute),
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(icon.app_handle());
            }
        })
        .build(app)?;
    let panel = Arc::clone(app.state::<Arc<Panel>>().inner());
    thread::spawn(move || {
        let mut last: Option<(State, bool)> = None;
        loop {
            if last.is_some() {
                thread::sleep(Duration::from_millis(400));
            }
            let now = panel.state();
            let english = icon.app_handle().state::<Desktop>().english();
            let text = |zh, en| if english { en } else { zh };
            // A click flips the check mark by itself, so it is always written back.
            let _ = mute.set_checked(now.muted && now.relay);
            if last == Some((now, english)) {
                continue;
            }
            last = Some((now, english));
            let _ = open.set_text(text("開啟控制面板", "Open control panel"));
            let _ = mute.set_text(text("直播靜音", "Mute stream audio"));
            let _ = exit.set_text(text("結束 Viryune", "Quit Viryune"));
            let _ = toggle.set_text(if now.active {
                text("停止輸出", "Stop output")
            } else {
                text("開始輸出", "Start output")
            });
            let _ = mute.set_enabled(now.relay);
            let _ = icon.set_icon(Some(if now.active { live.clone() } else { idle.clone() }));
            let _ = icon.set_tooltip(Some(match (now.active, now.relay && now.muted) {
                (false, _) => text("Viryune · 待機", "Viryune · Idle"),
                (true, false) => text("Viryune · 輸出中", "Viryune · Live"),
                (true, true) => text("Viryune · 輸出中，直播已靜音", "Viryune · Live, stream audio muted"),
            }));
        }
    });
    Ok(())
}

fn main() {
    if std::env::args().any(|a| a == "--shutdown") {
        std::process::exit(!native::shut_down_running_copy() as i32);
    }
    let Some(instance) = Instance::acquire() else {
        return;
    };
    tauri::Builder::default()
        .manage(Arc::new(Panel::default()))
        .setup(move |app| {
            let handle = app.handle().clone();
            app.manage(Desktop::new({
                let app = handle.clone();
                move |action| act(&app, action)
            }));
            tray(&handle)?;
            let app = handle.clone();
            instance.listen(move || show(&handle), move || quit(&app));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let ("main", WindowEvent::CloseRequested { api, .. }) = (window.label(), event) {
                let app = window.app_handle();
                match app.state::<Desktop>().close() {
                    Close::Quit => app.state::<Arc<Panel>>().shutdown(),
                    Close::Tray => {
                        api.prevent_close();
                        hide(app);
                    }
                    Close::Ask => {
                        api.prevent_close();
                        notify(app, "viryune-close");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![control, desktop])
        .run(tauri::generate_context!())
        .expect("Failed to start Viryune Studio");
}
