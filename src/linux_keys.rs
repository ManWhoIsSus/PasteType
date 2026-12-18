use crate::typing::{self, JobResult};
use std::{thread, time::Duration};
use x11rb::protocol::{
    xproto::{ConnectionExt, KEY_PRESS_EVENT, KEY_RELEASE_EVENT},
    xtest::ConnectionExt as _,
};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Key {
    Physical(u8),
    Unicode(char),
}

// Linux evdev codes (not XKB keycodes, which include an offset of 8).
const SHIFT: Key = Key::Physical(42);

fn physical_key(c: char) -> Option<(u8, bool)> {
    for (first, plain, shifted) in [
        (2, "1234567890-=", "!@#$%^&*()_+"),
        (16, "qwertyuiop[]", "QWERTYUIOP{}"),
        (30, "asdfghjkl;'`", "ASDFGHJKL:\"~"),
        (43, "\\zxcvbnm,./", "|ZXCVBNM<>?"),
    ] {
        if let Some(offset) = plain.find(c) {
            return Some((first + offset as u8, false));
        }
        if let Some(offset) = shifted.find(c) {
            return Some((first + offset as u8, true));
        }
    }
    match c {
        '\n' => Some((28, false)),
        '\t' => Some((15, false)),
        ' ' => Some((57, false)),
        _ => None,
    }
}

pub struct Stream<F: FnMut(Key, bool) -> Result<(), String>, W: Fn(Duration)> {
    event: F,
    wait: W,
    shifted: bool,
    us: bool,
}

impl<F: FnMut(Key, bool) -> Result<(), String>, W: Fn(Duration)> Stream<F, W> {
    pub fn new(event: F, wait: W) -> Self {
        Self {
            event,
            wait,
            shifted: false,
            us: true,
        }
    }

    fn with_layout(mut self, us: bool) -> Self {
        self.us = us;
        self
    }

    fn shift(&mut self, down: bool) -> Result<(), String> {
        if self.shifted == down {
            return Ok(());
        }
        // A timeout on press may still mean the compositor received it.
        // Keep the cleanup armed until release has been acknowledged.
        self.shifted = true;
        (self.event)(SHIFT, down)?;
        self.shifted = down;
        (self.wait)(Duration::from_millis(if down { 24 } else { 12 }));
        Ok(())
    }

    pub fn click(&mut self, c: char) -> Result<(), String> {
        let (key, shift) = match physical_key(c) {
            _ if !self.us => (Key::Unicode(c), false),
            Some((code, shifted)) => (Key::Physical(code), shifted),
            None if !c.is_ascii() => (Key::Unicode(c), false),
            None => return Err("Unsupported control character.".into()),
        };
        self.shift(shift)?;
        let press = (self.event)(key, true);
        if shift {
            (self.wait)(Duration::from_millis(6));
        }
        let release = (self.event)(key, false);
        press.and(release)
    }

    pub fn finish(mut self, result: JobResult, text: &str) -> JobResult {
        let released = self.shift(false);
        result?;
        released.map_err(|message| typing::Interruption {
            sent: text.chars().count(),
            message,
        })
    }
}

impl<F: FnMut(Key, bool) -> Result<(), String>, W: Fn(Duration)> Drop for Stream<F, W> {
    fn drop(&mut self) {
        if self.shifted {
            let _ = (self.event)(SHIFT, false);
        }
    }
}

// XTEST uses X11 keycodes (evdev + 8). Read the server mapping so a
// non-US keyboard does not get US punctuation mapped onto arbitrary keys.
pub fn x11_stream(
    keyboard: &mut enigo::Enigo,
) -> Result<Stream<impl FnMut(Key, bool) -> Result<(), String> + '_, impl Fn(Duration)>, String> {
    let (connection, _) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let map = connection
        .get_keyboard_mapping(8, 64)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    let width = usize::from(map.keysyms_per_keycode);
    let us = width >= 2
        && ('!'..='~').all(|c| {
            let (code, shift) = physical_key(c).unwrap();
            map.keysyms
                .get(usize::from(code) * width + usize::from(shift))
                == Some(&(c as u32))
        });
    Ok(Stream::new(
        move |key, down| {
            let code = match key {
                Key::Unicode(c) => {
                    return if down {
                        typing::enigo_click(keyboard, c)
                    } else {
                        Ok(())
                    }
                }
                Key::Physical(code) => code,
            };
            let kind = if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            };
            connection
                .xtest_fake_input(kind, code + 8, 0, 0, 0, 0, 0)
                .map_err(|e| e.to_string())?
                .check()
                .map_err(|e| e.to_string())
        },
        thread::sleep,
    )
    .with_layout(us))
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
        {
            let mut keys = Stream::new(
                |symbol, down| {
                    let Key::Physical(sym) = symbol else {
                        panic!("expected physical key")
                    };
                    let code = xkb::Keycode::new(u32::from(sym) + 8);
                    if down {
                        state.update_key(code, xkb::KeyDirection::Down);
                        output.push_str(&state.key_get_utf8(code).replace('\r', "\n"));
                    } else {
                        state.update_key(code, xkb::KeyDirection::Up);
                    }
                    Ok(())
                },
                |_| {},
            );
            for c in input.chars() {
                keys.click(c).unwrap();
            }
        }
        assert_eq!(output, input);
    }

    #[test]
    fn us_keyboard_preserves_code_and_printable_ascii() {
        round_trip("void setup()\n{\n  pinMode(A1, OUTPUT);\n  digitalWrite(A0,HIGH);\n}\n");
        round_trip(&(' '..='~').collect::<String>());
        round_trip(&"HIGH(){}aZzA_+0123!@#[]{LOW}\n".repeat(500));
    }

    #[test]
    fn shift_spans_a_run_and_is_released_on_interruption() {
        let mut shifts = Vec::new();
        {
            let mut stream = Stream::new(
                |key, down| {
                    if key == SHIFT {
                        shifts.push(down);
                    }
                    Ok(())
                },
                |_| {},
            );
            for c in "OUTPUT()aHIGH".chars() {
                stream.click(c).unwrap();
            }
            assert!(stream.shifted);
        }
        assert_eq!(shifts, [true, false, true, false]);
    }

    #[test]
    fn releases_shift_after_key_error() {
        let mut events = vec![];
        {
            let mut keys = Stream::new(
                |sym, down| {
                    events.push((sym, down));
                    if events.len() == 2 {
                        return Err("failed".into());
                    }
                    Ok(())
                },
                |_| {},
            );
            assert!(keys.click('(').is_err());
        }
        assert_eq!(
            events,
            [
                (SHIFT, true),
                (Key::Physical(10), true),
                (Key::Physical(10), false),
                (SHIFT, false)
            ]
        );
    }
}

#[cfg(test)]
mod timing_tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn modifier_settles_before_key_down_at_every_speed() {
        for delay in [12, 40, 90] {
            let now = Cell::new(0u128);
            let wait = |d: Duration| now.set(now.get() + d.as_millis());
            let mut transitions = Vec::new();
            let mut stream = Stream::new(
                |symbol, down| {
                    transitions.push((symbol, down, now.get()));
                    Ok(())
                },
                wait,
            );
            let text = "aA()b_0";
            let result = typing::send_chars(text, delay, |c| stream.click(c), wait);
            stream.finish(result, text).unwrap();
            let mut shift = false;
            let mut last_change = None;
            let mut expected = text.chars();
            for (symbol, down, time) in transitions {
                if symbol == SHIFT {
                    assert_ne!(shift, down);
                    shift = down;
                    last_change = Some(time);
                } else if down {
                    if let Some(at) = last_change {
                        assert!(time - at >= if shift { 24 } else { 12 });
                    }
                    let (code, shifted) = physical_key(expected.next().unwrap()).unwrap();
                    assert_eq!((symbol, shift), (Key::Physical(code), shifted));
                }
            }
            assert!(expected.next().is_none());
            assert!(!shift);
        }
    }
}
