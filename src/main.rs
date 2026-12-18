#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod typing;
#[cfg(target_os = "linux")]
mod wayland;

use std::{
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Mutex,
    },
    thread,
    time::Duration,
};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[tauri::command]
fn uses_portal() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some())
}

fn has_x_shortcuts() -> bool {
    !uses_portal() || std::env::var_os("DISPLAY").is_some()
}

#[tauri::command]
fn stop_typing(state: tauri::State<'_, Session>) {
    state.stop.store(true, SeqCst);
}

#[derive(Default)]
struct Session {
    #[cfg(target_os = "linux")]
    keyboard: Mutex<Option<wayland::Keyboard>>,
    shortcut: Mutex<Option<String>>,
    destination: Mutex<Option<Result<String, String>>>,
    busy: AtomicBool,
    stop: AtomicBool,
}

fn reveal(window: &WebviewWindow) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
fn bind_key(app: AppHandle, combo: String) -> Result<(), String> {
    if !has_x_shortcuts() {
        return Err("No X11 shortcuts available. Use the app window to type.".into());
    }
    let state = app.state::<Session>();
    let mut previous = state.shortcut.lock().unwrap();
    if previous.as_ref() == Some(&combo) {
        return Ok(());
    }
    let shortcuts = app.global_shortcut();
    shortcuts
        .on_shortcut(combo.as_str(), |app, _, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let session = app.state::<Session>();
            if session.busy.load(SeqCst) {
                session.stop.store(true, SeqCst);
                return;
            }
            if let Some(window) = app.get_webview_window("main") {
                if !uses_portal() && !window.is_focused().unwrap_or(false) {
                    *session.destination.lock().unwrap() = Some(typing::target());
                }
                reveal(&window);
                let _ = window.eval("window.dispatchEvent(new Event('summon'))");
            }
        })
        .map_err(|_| "Shortcut unavailable. Try another combination.")?;
    if let Some(old) = previous.as_ref() {
        if shortcuts.unregister(old.as_str()).is_err() {
            let _ = shortcuts.unregister(combo.as_str());
            return Err("Could not replace the previous shortcut.".into());
        }
    }
    *previous = Some(combo);
    Ok(())
}

#[tauri::command]
fn resize_editor(window: WebviewWindow, height: u32) -> Result<(), String> {
    window
        .set_size(tauri::LogicalSize::new(560, height.clamp(300, 680)))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn dismiss(window: WebviewWindow) -> Result<(), String> {
    if uses_portal() {
        return window.minimize().map_err(|e| e.to_string());
    }
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
async fn type_text(window: WebviewWindow, text: String, delay: u64) -> Result<(), String> {
    let text = typing::prepare(&text, delay)?;
    let session = window.state::<Session>();
    if !uses_portal() && session.shortcut.lock().unwrap().is_none() {
        return Err("Set a shortcut first so you can stop typing.".into());
    }
    let destination = session.destination.lock().unwrap().clone().transpose()?;
    if session.busy.swap(true, SeqCst) {
        return Err("Already typing.".into());
    }
    session.stop.store(false, SeqCst);
    #[cfg(target_os = "linux")]
    if uses_portal() {
        let panel = window.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            let session = panel.state::<Session>();
            let stopped = || session.stop.load(SeqCst);
            let mut cached = session
                .keyboard
                .lock()
                .map_err(|_| "Keyboard unavailable. Restart PasteType.")?;
            if !cached.as_ref().is_some_and(wayland::Keyboard::active) {
                let token = panel
                    .path()
                    .app_config_dir()
                    .map_err(|e| e.to_string())?
                    .join("keyboard.restore");
                *cached = Some(wayland::Keyboard::open(&token, &stopped)?);
            }
            let focused = || panel.is_focused().map_err(|e| e.to_string());
            panel
                .eval("window.dispatchEvent(new Event('choose-target'))")
                .map_err(|e| e.to_string())?;
            wayland::type_after_focus_change(
                &text,
                delay,
                stopped,
                focused,
                |c| {
                    let result = cached.as_ref().ok_or("Keyboard session closed.")?.click(c);
                    if result.is_err() {
                        *cached = None;
                    }
                    result
                },
                thread::sleep,
            )
        })
        .await
        .unwrap_or_else(|_| Err("Keyboard worker stopped unexpectedly.".into()));
        session.busy.store(false, SeqCst);
        return result;
    }
    if let Err(error) = window.hide() {
        session.busy.store(false, SeqCst);
        return Err(error.to_string());
    }
    let app = window.app_handle().clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Session>();
        // Allow the window manager to return focus, or the user to click a field.
        let ticks = if destination.is_some() { 14 } else { 40 };
        for _ in 0..ticks {
            if state.stop.load(SeqCst) {
                return Err("Cancelled before typing.".to_string());
            }
            thread::sleep(Duration::from_millis(50));
        }
        typing::send(&text, delay, destination, || state.stop.load(SeqCst))
    })
    .await
    .unwrap_or_else(|_| Err("Keyboard worker stopped unexpectedly.".into()));
    session.busy.store(false, SeqCst);
    if result.is_err() {
        reveal(&window);
    }
    result
}

fn main() {
    let mut builder = tauri::Builder::default().manage(Session::default());
    if has_x_shortcuts() {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }
    builder
        .invoke_handler(tauri::generate_handler![
            uses_portal,
            stop_typing,
            bind_key,
            resize_editor,
            dismiss,
            type_text
        ])
        .run(tauri::generate_context!())
        .expect("Could not start PasteType");
}
