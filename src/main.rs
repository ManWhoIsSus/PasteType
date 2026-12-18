#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
#[cfg(target_os = "linux")]
mod linux_keys;
mod typing;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(any(windows, test))]
mod windows_keys;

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

// GDK_BACKEND controls PasteType's own panel, not the destination.
fn wayland_session(session: &str, wayland_display: bool) -> bool {
    match session {
        "x11" => false,
        "wayland" => true,
        _ => wayland_display,
    }
}

#[tauri::command]
fn uses_wayland() -> bool {
    cfg!(target_os = "linux")
        && wayland_session(
            &std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
            std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()),
        )
}

fn has_x_shortcuts() -> bool {
    !cfg!(target_os = "linux") || std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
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
    let state = app.state::<Session>();
    let mut previous = state.shortcut.lock().unwrap();
    if previous.as_ref() == Some(&combo) {
        return Ok(());
    }
    if combo.is_empty() {
        if let Some(old) = previous.as_ref() {
            app.global_shortcut()
                .unregister(old.as_str())
                .map_err(|_| "Could not remove the shortcut.")?;
        }
        *previous = None;
        *state.destination.lock().unwrap() = None;
        return Ok(());
    }
    if !has_x_shortcuts() {
        return Err("No X11 shortcuts available. Use the app window to type.".into());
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
                if !uses_wayland() && !window.is_focused().unwrap_or(false) {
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
    if uses_wayland() || window.state::<Session>().shortcut.lock().unwrap().is_none() {
        return window.minimize().map_err(|e| e.to_string());
    }
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
async fn type_text(window: WebviewWindow, text: String, delay: u64) -> typing::JobResult {
    let text = typing::prepare(&text, delay)?;
    let session = window.state::<Session>();
    let manual = session.shortcut.lock().unwrap().is_none();
    let destination = if manual {
        None
    } else {
        session.destination.lock().unwrap().clone().transpose()?
    };
    if session.busy.swap(true, SeqCst) {
        return Err("Already typing.".into());
    }
    session.stop.store(false, SeqCst);
    #[cfg(target_os = "linux")]
    if uses_wayland() {
        let panel = window.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            let session = panel.state::<Session>();
            let stopped = || session.stop.load(SeqCst);
            let focused = || panel.is_focused().map_err(|e| e.to_string());
            let notify = |name: &str| {
                panel
                    .eval(format!("window.dispatchEvent(new Event('{name}'))"))
                    .map_err(|e| e.to_string())
            };
            notify("choose-target")?;
            typing::wait_for_target(&stopped, focused, thread::sleep)?;
            // Probe after focus leaves PasteType, never while the panel itself
            // is the active XWayland window. Never retry partially sent text.
            if let Some(target) = typing::X11Target::detect() {
                notify("typing-x11")?;
                return target.send(&text, delay, stopped);
            }
            let mut cached = session
                .keyboard
                .lock()
                .map_err(|_| "Keyboard unavailable. Restart PasteType.")?;
            let (keyboard, opened) =
                wayland::reuse_or_open(&mut cached, wayland::Keyboard::active, || {
                    notify("request-keyboard")?;
                    let token = panel
                        .path()
                        .app_config_dir()
                        .map_err(|e| e.to_string())?
                        .join("keyboard.restore");
                    wayland::Keyboard::open(&token, &stopped)
                })?;
            if opened {
                // The consent dialog may have changed focus. Never send keys
                // into its previous destination without a fresh handoff.
                let _ = panel.set_focus();
                notify("keyboard-approved")?;
                typing::wait_for_target(&stopped, focused, thread::sleep)?;
            }
            notify("typing-wayland")?;
            let mut keys =
                linux_keys::Stream::new(|key, down| keyboard.event(key, down), thread::sleep);
            let result = wayland::send_focused(
                &text,
                delay,
                stopped,
                focused,
                |c| keys.click(c),
                thread::sleep,
            );
            keys.finish(result, &text)
        })
        .await
        .unwrap_or_else(|_| Err("Keyboard worker stopped unexpectedly.".into()));
        session.busy.store(false, SeqCst);
        return result;
    }
    if manual {
        // Without a hotkey the panel must remain accessible, including Stop.
        let panel = window.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            let state = panel.state::<Session>();
            let stopped = || state.stop.load(SeqCst);
            let focused = || panel.is_focused().map_err(|e| e.to_string());
            typing::wait_for_target(&stopped, focused, thread::sleep)?;
            let target = typing::target()?;
            panel
                .eval("window.dispatchEvent(new Event('typing-manual'))")
                .map_err(|e| e.to_string())?;
            typing::send(&text, delay, Some(target), || {
                stopped() || focused().unwrap_or(true)
            })
        })
        .await
        .unwrap_or_else(|_| Err("Keyboard worker stopped unexpectedly.".into()));
        session.busy.store(false, SeqCst);
        return result;
    }
    if let Err(error) = window.hide() {
        session.busy.store(false, SeqCst);
        return Err(error.to_string().into());
    }
    let app = window.app_handle().clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Session>();
        // Allow the window manager to return focus, or the user to click a field.
        let ticks = if destination.is_some() { 14 } else { 40 };
        for _ in 0..ticks {
            if state.stop.load(SeqCst) {
                return Err("Cancelled before typing.".into());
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
    let mut builder = tauri::Builder::default().manage(Session::default());
    #[cfg(target_os = "linux")]
    {
        // A second launch activates the existing GTK application. Bring its
        // window back with the same portal connection and draft.
        builder = builder
            .setup(|app| {
                use gtk::prelude::*;
                if let Some(panel) = app.get_webview_window("main") {
                    if let Some(application) = panel.gtk_window()?.application() {
                        application.connect_activate(move |_| reveal(&panel));
                    }
                }
                Ok(())
            })
            .on_window_event(|window, event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<Session>();
                    // Older portals cannot issue restore tokens. Preserve an approved
                    // connection when closing the panel. Quit still exits immediately.
                    let busy = state.busy.load(SeqCst);
                    if uses_wayland()
                        && (busy || state.keyboard.try_lock().is_ok_and(|k| k.is_some()))
                    {
                        state.stop.store(true, SeqCst);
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
            uses_wayland,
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
    fn selects_desktop_independently_of_panel_backend() {
        assert!(!wayland_session("x11", true));
        assert!(!wayland_session("", false));
        assert!(wayland_session("wayland", false));
        assert!(wayland_session("", true));
    }
}
