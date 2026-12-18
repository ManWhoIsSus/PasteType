pub fn focus_error() -> &'static str {
    if cfg!(target_os = "linux") {
        "No active X11 window detected. Focus a text field and press the PasteType shortcut again."
    } else {
        "Could not identify the active window. Check desktop permissions."
    }
}
