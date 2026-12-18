//! Reuse the approved keyboard session until revoked or PasteType exits.
//! The private connection stays open across all three asynchronous requests.
use dbus::{
    arg::{AppendAll, PropMap, Variant},
    blocking::{stdintf::org_freedesktop_dbus::Properties, Connection},
    MessageType, Path,
};
use std::{
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path as FilePath,
    time::{Duration, Instant},
};

const BUS: &str = "org.freedesktop.portal.Desktop";
const ROOT: &str = "/org/freedesktop/portal/desktop";
const REMOTE: &str = "org.freedesktop.portal.RemoteDesktop";
const KEYBOARD: u32 = 1;
const TIMEOUT: Duration = Duration::from_secs(5);

fn error(e: dbus::Error) -> String {
    format!("Wayland keyboard portal unavailable: {e}")
}

fn request(
    bus: &Connection,
    method: &str,
    args: impl AppendAll,
    stopped: &impl Fn() -> bool,
) -> Result<PropMap, String> {
    let proxy = bus.with_proxy(BUS, ROOT, TIMEOUT);
    let (path,): (Path<'static>,) = proxy.method_call(REMOTE, method, args).map_err(error)?;
    // Portal responses are unicast to this connection, including responses
    // queued before the method returned. Match the exact request object.
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if stopped() || Instant::now() >= deadline {
            let _: Result<(), _> = bus.with_proxy(BUS, &path, TIMEOUT).method_call(
                "org.freedesktop.portal.Request",
                "Close",
                (),
            );
            return Err("Keyboard request stopped or timed out.".into());
        }
        let Some(msg) = bus
            .channel()
            .blocking_pop_message(Duration::from_millis(80))
            .map_err(error)?
        else {
            continue;
        };
        if msg.msg_type() != MessageType::Signal
            || msg.path().as_ref() != Some(&path)
            || msg.interface().as_deref() != Some("org.freedesktop.portal.Request")
            || msg.member().as_deref() != Some("Response")
        {
            continue;
        }
        let (code, data) = msg.read2::<u32, PropMap>().map_err(|e| e.to_string())?;
        return match code {
            0 => Ok(data),
            1 => Err("Keyboard permission cancelled. No text sent.".into()),
            _ => Err(format!(
                "The desktop declined {method}. Check remote desktop support."
            )),
        };
    }
}

pub struct Keyboard {
    bus: Connection,
    path: Path<'static>,
}

// Restore tokens are single-use secrets. Keep them out of the webview.
fn save_token(path: &FilePath, token: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(token.as_bytes())
}

fn select_options(version: u32, token: Option<String>) -> PropMap {
    let mut options = PropMap::new();
    options.insert("types".into(), Variant(Box::new(KEYBOARD)));
    if version >= 2 {
        options.insert("persist_mode".into(), Variant(Box::new(2u32)));
        if let Some(value) = token {
            options.insert("restore_token".into(), Variant(Box::new(value)));
        }
    }
    options
}

impl Keyboard {
    pub fn active(&self) -> bool {
        let channel = self.bus.channel();
        if channel.read_write(Some(Duration::ZERO)).is_err() {
            return false;
        }
        while let Some(msg) = channel.pop_message() {
            if msg.path().as_ref() == Some(&self.path) && msg.member().as_deref() == Some("Closed")
            {
                return false;
            }
        }
        true
    }

    pub fn open(token_path: &FilePath, stopped: &impl Fn() -> bool) -> Result<Self, String> {
        let bus = Connection::new_session().map_err(error)?;
        let mut options = PropMap::new();
        options.insert(
            "session_handle_token".into(),
            Variant(Box::new("pastetype".to_string())),
        );
        let created = request(&bus, "CreateSession", (options,), stopped)?;
        let handle = created
            .get("session_handle")
            .and_then(|v| v.0.as_str())
            .ok_or("Missing portal session handle.")?;
        let path = Path::new(handle.to_owned())?;
        let keyboard = Self { bus, path };
        let version: u32 = keyboard
            .bus
            .with_proxy(BUS, ROOT, TIMEOUT)
            .get(REMOTE, "version")
            .unwrap_or(1);
        let token = if version >= 2 {
            fs::read_to_string(token_path).ok()
        } else {
            None
        };
        let options = select_options(version, token);
        request(
            &keyboard.bus,
            "SelectDevices",
            (&keyboard.path, options),
            stopped,
        )?;
        if version >= 2 {
            let _ = fs::remove_file(token_path);
        }
        let grant = request(
            &keyboard.bus,
            "Start",
            (&keyboard.path, "", PropMap::new()),
            stopped,
        )?;
        if !granted(&grant) {
            return Err("The desktop did not grant keyboard access.".into());
        }
        if let Some(token) = grant.get("restore_token").and_then(|v| v.0.as_str()) {
            if let Err(e) = save_token(token_path, token) {
                eprintln!("Could not remember keyboard permission: {e}");
            }
        }
        Ok(keyboard)
    }

    pub fn click(&self, c: char) -> Result<(), String> {
        let proxy = self.bus.with_proxy(BUS, ROOT, TIMEOUT);
        let method = if c.is_ascii() {
            "NotifyKeyboardKeycode"
        } else {
            "NotifyKeyboardKeysym"
        };
        emit_char(c, |symbol, state| {
            let result: Result<(), _> =
                proxy.method_call(REMOTE, method, (&self.path, PropMap::new(), symbol, state));
            result.map_err(error)?;
            if symbol == SHIFT_L && state == 1 {
                std::thread::sleep(Duration::from_millis(8));
            }
            Ok(())
        })
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        let _: Result<(), _> = self.bus.with_proxy(BUS, &self.path, TIMEOUT).method_call(
            "org.freedesktop.portal.Session",
            "Close",
            (),
        );
    }
}

fn granted(data: &PropMap) -> bool {
    data.get("devices").and_then(|v| v.0.as_u64()).unwrap_or(0) & u64::from(KEYBOARD) != 0
}

// Linux evdev codes (not XKB keycodes, which include an offset of 8).
const SHIFT_L: i32 = 42;

fn physical_key(c: char) -> Option<(i32, bool)> {
    for (first, plain, shifted) in [
        (2, "1234567890-=", "!@#$%^&*()_+"),
        (16, "qwertyuiop[]", "QWERTYUIOP{}"),
        (30, "asdfghjkl;'`", "ASDFGHJKL:\"~"),
        (43, "\\zxcvbnm,./", "|ZXCVBNM<>?"),
    ] {
        if let Some(offset) = plain.find(c) {
            return Some((first + offset as i32, false));
        }
        if let Some(offset) = shifted.find(c) {
            return Some((first + offset as i32, true));
        }
    }
    match c {
        '\n' => Some((28, false)),
        '\t' => Some((15, false)),
        ' ' => Some((57, false)),
        _ => None,
    }
}

fn emit_char(c: char, mut event: impl FnMut(i32, u32) -> Result<(), String>) -> Result<(), String> {
    let (symbol, shift) = if c.is_ascii() {
        physical_key(c).ok_or("Unsupported control character.")?
    } else {
        (keysym(c), false)
    };
    if shift {
        event(SHIFT_L, 1)?;
    }
    // Always attempt both releases, even if the portal reports a send error.
    let pressed = event(symbol, 1);
    let released = event(symbol, 0);
    let unshifted = if shift { event(SHIFT_L, 0) } else { Ok(()) };
    pressed.and(released).and(unshifted)
}

fn keysym(c: char) -> i32 {
    match c {
        '\n' => 0xff0d,
        '\t' => 0xff09,
        '\u{0}'..='\u{ff}' => c as i32,
        _ => 0x01000000 | c as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_keysyms() {
        assert_eq!(keysym('A'), 65);
        assert_eq!(keysym('é'), 233);
        assert_eq!(keysym('中'), 0x01004e2d);
        assert_eq!(keysym('\n'), 0xff0d);
        assert_eq!(keysym('\t'), 0xff09);
    }

    #[test]
    fn persistence_depends_on_portal_version() {
        let v1 = select_options(1, Some("old".into()));
        assert_eq!(v1.len(), 1);
        let v2 = select_options(2, Some("previous".into()));
        assert_eq!(v2["persist_mode"].0.as_u64(), Some(2));
        assert_eq!(v2["restore_token"].0.as_str(), Some("previous"));
        assert!(!select_options(2, None).contains_key("restore_token"));
    }

    #[test]
    fn requires_keyboard_grant() {
        let mut data = PropMap::new();
        assert!(!granted(&data));
        for devices in 0..8u32 {
            data.insert("devices".into(), Variant(Box::new(devices)));
            assert_eq!(granted(&data), devices & 1 != 0);
        }
    }
}

pub fn reuse_or_open<T>(
    cache: &mut Option<T>,
    active: impl FnOnce(&T) -> bool,
    open: impl FnOnce() -> Result<T, String>,
) -> Result<(&T, bool), String> {
    let needed = !cache.as_ref().is_some_and(active);
    if needed {
        cache.take();
        *cache = Some(open()?);
    }
    Ok((cache.as_ref().expect("connected keyboard"), needed))
}

pub fn wait_for_target(
    stopped: impl Fn() -> bool,
    mut focused: impl FnMut() -> Result<bool, String>,
    wait: impl Fn(Duration),
) -> Result<(), String> {
    let mut armed = false;
    let mut away = 0;
    for _ in 0..600 {
        if stopped() {
            return Err("Cancelled before typing.".into());
        }
        if focused()? {
            armed = true;
            away = 0;
        } else if armed {
            away += 1;
            if away >= 10 {
                break;
            }
        }
        wait(Duration::from_millis(50));
    }
    if away < 10 {
        return Err("Timed out waiting for a destination. No text sent.".into());
    }
    Ok(())
}

pub fn send_focused(
    text: &str,
    delay: u64,
    stopped: impl Fn() -> bool,
    mut focused: impl FnMut() -> Result<bool, String>,
    mut send: impl FnMut(char) -> Result<(), String>,
    wait: impl Fn(Duration),
) -> Result<(), String> {
    let total = text.chars().count();
    for (sent, c) in text.chars().enumerate() {
        let interrupted =
            |reason: String| format!("{reason} Sent {sent} of {total} characters. Draft retained.");
        if stopped() {
            return Err(interrupted("Typing cancelled.".into()));
        }
        if focused().map_err(interrupted)? {
            return Err(interrupted("PasteType regained focus.".into()));
        }
        send(c).map_err(interrupted)?;
        wait(Duration::from_millis(delay));
    }
    Ok(())
}

#[cfg(test)]
mod focus_tests {
    use super::*;

    #[test]
    fn reuses_grant_across_jobs_until_desktop_closes_it() {
        let mut cache = None;
        let mut requests = 0;
        for (live, expected) in [(false, true), (true, false), (true, false), (false, true)] {
            let (_, opened) = reuse_or_open(
                &mut cache,
                |_| live,
                || {
                    requests += 1;
                    Ok(requests)
                },
            )
            .unwrap();
            assert_eq!(opened, expected);
        }
        assert_eq!(requests, 2);
    }

    #[test]
    fn requires_focus_handoff() {
        for focus in [true, false] {
            let result = wait_for_target(|| false, || Ok(focus), |_| {});
            assert!(result.is_err());
        }
    }

    #[test]
    fn stops_when_panel_regains_focus() {
        let mut calls = 0;
        let mut sent = String::new();
        let result = send_focused(
            "abc",
            12,
            || false,
            || {
                calls += 1;
                Ok(calls == 2)
            },
            |c| {
                sent.push(c);
                Ok(())
            },
            |_| {},
        );
        assert!(result.unwrap_err().contains("Sent 1 of 3"));
        assert_eq!(sent, "a");
    }

    #[test]
    fn cancellation_does_not_send() {
        assert!(wait_for_target(|| true, || Ok(true), |_| {}).is_err());
    }
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;
    use xkbcommon::xkb;

    // Feed actual evdev press/release events to an independent US XKB state.
    fn round_trip(input: &str) {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map = xkb::Keymap::new_from_names(
            &ctx,
            "evdev",
            "pc105",
            "us",
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .unwrap();
        let mut state = xkb::State::new(&map);
        let mut output = String::new();
        for c in input.chars() {
            emit_char(c, |sym, down| {
                let code = xkb::Keycode::new(sym as u32 + 8);
                if down == 1 {
                    state.update_key(code, xkb::KeyDirection::Down);
                    output.push_str(&state.key_get_utf8(code).replace('\r', "\n"));
                } else {
                    state.update_key(code, xkb::KeyDirection::Up);
                }
                Ok(())
            })
            .unwrap();
        }
        assert_eq!(output, input);
    }

    #[test]
    fn us_keyboard_preserves_code_and_printable_ascii() {
        round_trip("void setup()\n{\n  pinMode(A1, OUTPUT);\n  digitalWrite(A0,HIGH);\n}\n");
        round_trip(&(' '..='~').collect::<String>());
    }

    #[test]
    fn releases_shift_after_key_error() {
        let mut events = vec![];
        let result = emit_char('(', |sym, down| {
            events.push((sym, down));
            if events.len() == 2 {
                return Err("failed".into());
            }
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(events, [(SHIFT_L, 1), (10, 1), (10, 0), (SHIFT_L, 0)]);
    }
}
