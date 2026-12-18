use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::{thread::sleep, time::Duration};

pub fn prepare(text: &str, delay: u64) -> Result<String, String> {
    if text.is_empty() || !matches!(delay, 12 | 40 | 90) {
        return Err("Enter text and select a speed.".into());
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err("Remove unsupported control characters first.".into());
    }
    Ok(text)
}

pub fn target() -> Result<String, String> {
    let w = match active_win_pos_rs::get_active_window() {
        Ok(window) => window,
        Err(_) => {
            #[cfg(target_os = "linux")]
            if let Some(window) = X11Target::detect() {
                return Ok(format!("focus:{}", window.focus));
            }
            return Err(crate::diagnostics::focus_error().into());
        }
    };
    if w.process_id == u64::from(std::process::id()) {
        return Err("Select a destination outside PasteType.".into());
    }
    Ok(format!("{}:{}", w.process_id, w.window_id))
}

pub fn send(
    text: &str,
    delay: u64,
    expected: Option<String>,
    stopped: impl Fn() -> bool,
) -> Result<(), String> {
    let destination = match expected {
        Some(id) => id,
        None => target()?,
    };
    send_checked(text, delay, stopped, || Ok(target()? == destination))
}

fn send_checked(
    text: &str,
    delay: u64,
    stopped: impl Fn() -> bool,
    matches: impl Fn() -> Result<bool, String>,
) -> Result<(), String> {
    let mut keyboard = Enigo::new(&Settings::default())
        .map_err(|_| "Keyboard access failed. Check input permissions.")?;
    for c in text.chars() {
        if stopped() {
            return Err("Typing stopped. The draft is unchanged.".into());
        }
        if !matches()? {
            return Err("Destination changed. Typing stopped.".into());
        }
        let key = match c {
            '\n' => Key::Return,
            '\t' => Key::Tab,
            other => Key::Unicode(other),
        };
        keyboard
            .key(key, Direction::Click)
            .map_err(|_| "A key could not be sent. Check keyboard layout and permissions.")?;
        sleep(Duration::from_millis(delay));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_spacing_and_normalizes_newlines() {
        assert_eq!(prepare(" é\r\n\t中\r ", 40).unwrap(), " é\n\t中\n ");
    }

    #[test]
    fn rejects_invalid_jobs_before_typing() {
        assert!(prepare("", 12).is_err());
        assert!(prepare("a\0b", 90).is_err());
        assert!(prepare("abc", 0).is_err());
    }
}

// On XWayland a native Wayland field can leave focus on the root or a
// compositor helper. Only use X11 for a focused, mapped client window.
#[cfg(target_os = "linux")]
pub struct X11Target {
    connection: x11rb::rust_connection::RustConnection,
    focus: u32,
}

#[cfg(target_os = "linux")]
impl X11Target {
    pub fn detect() -> Option<Self> {
        use x11rb::{
            connection::Connection,
            protocol::xproto::{AtomEnum, ConnectionExt, MapState},
        };
        let (connection, screen) = x11rb::connect(None).ok()?;
        let root = connection.setup().roots[screen].root;
        let focus = connection.get_input_focus().ok()?.reply().ok()?.focus;
        let mut window = focus;
        for _ in 0..32 {
            if window <= 1 || window == root {
                return None;
            }
            let class = connection
                .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64)
                .ok()?
                .reply()
                .ok()?;
            if !class.value.is_empty() {
                let attrs = connection
                    .get_window_attributes(window)
                    .ok()?
                    .reply()
                    .ok()?;
                if attrs.map_state != MapState::VIEWABLE || attrs.override_redirect {
                    return None;
                }
                return Some(Self { connection, focus });
            }
            window = connection.query_tree(window).ok()?.reply().ok()?.parent;
        }
        None
    }

    pub fn send(&self, text: &str, delay: u64, stopped: impl Fn() -> bool) -> Result<(), String> {
        use x11rb::protocol::xproto::ConnectionExt;
        send_checked(text, delay, stopped, || {
            let focus = self
                .connection
                .get_input_focus()
                .map_err(|e| e.to_string())?
                .reply()
                .map_err(|e| e.to_string())?
                .focus;
            Ok(focus == self.focus)
        })
    }
}
