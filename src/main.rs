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

fn needs_portal(session: &str, backend: &str, wayland_display: bool) -> bool {
    if session == "x11" || backend == "x11" {
        return false;
    }
    session == "wayland" || backend == "wayland" || wayland_display
}

fn portal_default() -> bool {
    cfg!(target_os = "linux")
        && needs_portal(
            &std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
            &std::env::var("GDK_BACKEND").unwrap_or_default(),
            std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()),
        )
}

fn has_x_shortcuts() -> bool {
    !cfg!(target_os = "linux") || std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
}

#[tauri::command]
fn configure_input(state: tauri::State<'_, Session>, x11: bool) -> Result<(bool, bool), String> {
    if state.busy.load(SeqCst) {
        return Err("Wait for typing to finish before changing input.".into());
    }
    let can_select = portal_default() && has_x_shortcuts();
    let portal = portal_default() && !(can_select && x11);
    if state.portal.swap(portal, SeqCst) != portal {
        *state.destination.lock().unwrap() = None;
        #[cfg(target_os = "linux")]
        if !portal {
            state.keyboard.lock().unwrap().take();
        }
    }
    Ok((portal, can_select))
}

#[tauri::command]
fn set_pinned(window: WebviewWindow, pinned: bool) -> Result<(), String> {
    window.set_always_on_top(pinned).map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn stop_typing(state: tauri::State<'_, Session>) {
    state.stop.store(true, SeqCst);
}

#[derive(Default)]
struct Session {
    #[cfg(target_os = "linux")]
    keyboard: Mutex<Option<wayland::Keyboard>>,
    portal: AtomicBool,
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
                if !session.portal.load(SeqCst) && !window.is_focused().unwrap_or(false) {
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
fn dismiss(window: WebviewWindow, session: tauri::State<'_, Session>) -> Result<(), String> {
    if session.portal.load(SeqCst) {
        return window.minimize().map_err(|e| e.to_string());
    }
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
async fn type_text(window: WebviewWindow, text: String, delay: u64) -> Result<(), String> {
    let text = typing::prepare(&text, delay)?;
    let session = window.state::<Session>();
    if !session.portal.load(SeqCst) && session.shortcut.lock().unwrap().is_none() {
        return Err("Set a shortcut first so you can stop typing.".into());
    }
    let destination = session.destination.lock().unwrap().clone().transpose()?;
    if session.busy.swap(true, SeqCst) {
        return Err("Already typing.".into());
    }
    session.stop.store(false, SeqCst);
    #[cfg(target_os = "linux")]
    if session.portal.load(SeqCst) {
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
    // GTK implements keep-above on X11. Prefer it for the panel on GNOME
    // with XWayland, while retaining portal input for native Wayland targets.
    #[cfg(target_os = "linux")]
    if has_x_shortcuts()
        && std::env::var_os("GDK_BACKEND").is_none()
        && std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .contains("GNOME")
    {
        std::env::set_var("GDK_BACKEND", "x11,wayland");
    }
    let mut builder = tauri::Builder::default().manage(Session {
        portal: AtomicBool::new(portal_default()),
        ..Session::default()
    });
    #[cfg(target_os = "linux")]
    {
        builder = builder.on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Session>();
                // Older portals cannot issue restore tokens. Preserve an approved
                // connection when closing the panel. Quit still exits immediately.
                if state.portal.load(SeqCst) && state.keyboard.try_lock().is_ok_and(|k| k.is_some())
                {
                    if window.minimize().is_ok() {
                        api.prevent_close();
                    }
                }
            }
        });
    }
    if has_x_shortcuts() {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }
    builder
        .invoke_handler(tauri::generate_handler![
            configure_input,
            set_pinned,
            quit,
            stop_typing,
            bind_key,
            resize_editor,
            dismiss,
            type_text
        ])
        .run(tauri::generate_context!())
        .expect("Could not start PasteType");
}

#[cfg(test)]
mod session_tests {
    use super::*;
    #[test]
    fn x11_overrides_leftover_wayland_environment() {
        assert!(!needs_portal("x11", "", true));
        assert!(!needs_portal("wayland", "x11", true));
        assert!(!needs_portal("", "", false));
    }
    #[test]
    fn wayland_input_survives_xwayland_panel_preference() {
        assert!(needs_portal("wayland", "x11,wayland", true));
        assert!(needs_portal("", "", true));
    }
}
