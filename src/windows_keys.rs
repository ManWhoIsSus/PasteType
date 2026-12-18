//! VkKeyScanExW packs the virtual key and shift state into separate bytes.
//! Only the low byte is a virtual key. Passing both bytes drops shifted keys.
const LEFT_SHIFT: u8 = 0xa0;
type Event = (u8, bool); // virtual key, pressed

fn sequence(mapping: i16, caps_lock: bool) -> Option<Vec<Event>> {
    let [key, modifiers] = mapping.to_le_bytes();
    // Unmapped characters and AltGr combinations use Unicode input. Avoid
    // accidentally invoking a terminal's Ctrl/Alt shortcuts.
    if key == 0 || modifiers > 1 {
        return None;
    }
    let shift = (modifiers == 1) ^ (caps_lock && key.is_ascii_uppercase());
    let mut events = Vec::with_capacity(4);
    if shift {
        events.push((LEFT_SHIFT, true));
    }
    events.extend([(key, true), (key, false)]);
    if shift {
        events.push((LEFT_SHIFT, false));
    }
    Some(events)
}

#[cfg(windows)]
pub fn click(keyboard: &mut enigo::Enigo, c: char) -> Result<(), String> {
    use enigo::Keyboard;
    use std::mem::size_of;
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{
            GetKeyState, GetKeyboardLayout, MapVirtualKeyExW, SendInput, VkKeyScanExW, INPUT,
            INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VIRTUAL_KEY,
            VK_CAPITAL, VK_RETURN, VK_TAB,
        },
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };

    // SAFETY: query only the current foreground window's thread and layout.
    let layout = unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        GetKeyboardLayout(thread)
    };
    let mapping = match c {
        '\n' => VK_RETURN.0 as i16,
        '\t' => VK_TAB.0 as i16,
        _ if c.len_utf16() == 1 => unsafe { VkKeyScanExW(c as u16, layout) },
        _ => -1,
    };
    let caps_lock = unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) } & 1 != 0;
    let Some(events) = sequence(mapping, caps_lock) else {
        return keyboard.text(&c.to_string()).map_err(|e| e.to_string());
    };

    let packet = |&(key, down): &Event| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(u16::from(key)),
                wScan: unsafe { MapVirtualKeyExW(u32::from(key), MAPVK_VK_TO_VSC, layout) } as u16,
                dwFlags: if down {
                    Default::default()
                } else {
                    KEYEVENTF_KEYUP
                },
                ..Default::default()
            },
        },
    };
    // Submit the whole chord together, including both releases, so physical
    // input cannot be interleaved between Shift and the character.
    let packets: Vec<_> = events.iter().map(packet).collect();
    let size = size_of::<INPUT>() as i32;
    let sent = unsafe { SendInput(&packets, size) } as usize;
    if sent == packets.len() {
        return Ok(());
    }
    if sent > 0 {
        // On partial insertion only send the outstanding releases.
        let releases: Vec<_> = events[sent..].iter().filter(|e| !e.1).map(packet).collect();
        unsafe { SendInput(&releases, size) };
    }
    Err("Windows blocked keyboard input. Check the destination's permissions.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powershell_shifted_sample() {
        let input = "Hello World 1234567890!@#$%^*()";
        // Packed VkKeyScanExW responses on a US layout.
        let mappings = [
            0x148, 0x45, 0x4c, 0x4c, 0x4f, 0x20, 0x157, 0x4f, 0x52, 0x4c, 0x44, 0x20, 0x31, 0x32,
            0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x30, 0x131, 0x132, 0x133, 0x134, 0x135,
            0x136, 0x138, 0x139, 0x130,
        ];
        let mut output = String::new();
        let mut shift = false;
        for mapping in mappings {
            for (key, down) in sequence(mapping, false).unwrap() {
                if key == LEFT_SHIFT {
                    shift = down;
                } else if down {
                    output.push(match (shift, key) {
                        (true, b'0'..=b'9') => b")!@#$%^&*("[(key - b'0') as usize] as char,
                        (true, _) => key as char,
                        (false, _) => key.to_ascii_lowercase() as char,
                    });
                }
            }
            assert!(!shift);
        }
        assert_eq!(output, input);
    }

    #[cfg(windows)]
    #[test]
    fn windows_us_layout_reports_expected_shift_chords() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, VkKeyScanExW};
        let layout = unsafe { GetKeyboardLayout(0) };
        if layout.0 as usize & 0xffff != 0x0409 {
            return; // Expected virtual keys below are for the US test runner.
        }
        for (ch, base) in "HW!@#$%^*()".chars().zip(b"HW123456890") {
            let mapping = unsafe { VkKeyScanExW(ch as u16, layout) };
            assert_eq!(
                sequence(mapping, false).unwrap(),
                [
                    (LEFT_SHIFT, true),
                    (*base, true),
                    (*base, false),
                    (LEFT_SHIFT, false)
                ],
                "wrong modifier or virtual key for {ch}"
            );
        }
    }

    #[test]
    fn caps_lock_only_inverts_letters() {
        assert_eq!(sequence(0x148, true), sequence(0x48, false));
        assert_eq!(sequence(0x48, true), sequence(0x148, false));
        assert_eq!(sequence(0x131, true), sequence(0x131, false));
    }

    #[test]
    fn unmapped_and_altgr_use_unicode() {
        assert!(sequence(-1, false).is_none());
        assert!(sequence(0x645, false).is_none());
    }
}
