# PasteType

A Rust desktop utility that sends a draft one key at a time. The interface runs in a Tauri webview. Rust registers the global shortcut, checks the foreground window and sends synthetic keyboard events with Enigo.

## Use

1. Launch PasteType. Click the shortcut in the upper right, then press your preferred combination. The default is **Ctrl + Shift + Space**. Use Ctrl, Alt or Super (Command on macOS) with a letter, digit, Space or F1–F12. Shift is optional. Escape cancels recording.
2. Press **Esc** to hide the window. Click a text field in another app and press your shortcut.
3. Paste or edit text, pick a speed and click **Type**. PasteType hides and waits 700 ms for the original window to regain focus. When using the initial window directly, you have two seconds after clicking Type to select the destination.
4. Press the global shortcut again to stop. If the foreground window changes during typing, PasteType attempts to stop before the next key. A stopped draft is retained in full. Retrying starts at the beginning.

Close the window to quit. The options menu controls motion and whether to clear a successful draft. Only preferences are saved in local storage. The app does not read the clipboard in the background.

**Try a plain text editor first.** Enter and Tab are actual key events and can submit forms or switch fields. Window checks cannot distinguish fields or tabs in the same window and focus can change between checking and sending. Avoid sensitive text and command prompts. Keyboard layout, OS permissions, input methods and the receiving application can affect which characters arrive. A successful send means the input API accepted the events.

## Build from source

Install stable Rust with Cargo and the platform prerequisites for Tauri 2.

- Windows requires the MSVC C++ build tools, Windows SDK and WebView2 runtime.
- macOS requires Xcode command line tools. Allow Accessibility access for keyboard control. Foreground window detection may also require Screen Recording permission.
- Linux targets an X11 session. Native Wayland is unsupported. On Ubuntu 24.04 install the packages below.

```sh
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libxcb1-dev libxkbcommon-x11-dev libxtst-dev
```

From the repository root run `cargo run --release`. The executable is under `target/release/`. HTML, CSS and JavaScript are bundled directly. No frontend build step is required.

## Checks

Run `cargo test` for text validation and `node --test tests/ui.test.js` with Node 22 for UI logic with a simulated native bridge. GitHub Actions is configured to test and compile on Windows, macOS and Linux.

For a desktop smoke test, change the shortcut, restart, and summon PasteType from a blank editor. Check punctuation, uppercase letters, multiline text and a long draft. Test cancellation at slow speed, then switch windows mid-job and confirm the next window gets no further text. Test a shortcut already reserved by another application.
