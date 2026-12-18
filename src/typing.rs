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
    let w =
        active_win_pos_rs::get_active_window().map_err(|_| crate::diagnostics::focus_error())?;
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
    let mut keyboard = Enigo::new(&Settings::default())
        .map_err(|_| "Keyboard access failed. Check input permissions.")?;
    let destination = match expected {
        Some(id) => id,
        None => target()?,
    };
    for c in text.chars() {
        if stopped() {
            return Err("Typing stopped. The draft is unchanged.".into());
        }
        if target()? != destination {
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
