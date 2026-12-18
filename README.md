# PasteType

A Rust desktop utility that sends a draft one key at a time. The interface runs in a Tauri webview. Rust registers the global shortcut, sends keyboard events through the desktop portal on Wayland and uses foreground-window checks and Enigo on X11, Windows and macOS.

## Native Wayland, including Firefox and Chromium

Launch PasteType normally. It selects the [Remote Desktop portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html) automatically in a Wayland session. Use a desktop with a running portal backend that supports keyboard control. On Ubuntu GNOME this is provided by xdg-desktop-portal and xdg-desktop-portal-gnome.

1. Open a blank browser text field and place PasteType beside it. Paste a short test string and click **Type**.
2. Approve keyboard control in the desktop dialog. PasteType requests only a keyboard for this job. It closes the session when the job ends.
3. Wait for the destination prompt. If PasteType is inactive, click its title bar first. Click the destination within 30 seconds. Typing starts after about half a second away from PasteType.
4. Return to PasteType to stop typing. The **Stop** button or Escape also cancels a pending request. After cancellation the full draft remains, including any text already sent.

**Typing follows keyboard focus.** Wayland does not give this backend an identity for other windows. Switching to a different app or tab can redirect the remaining text. Avoid switching until finished. Enter and Tab can submit a form or change focus. Characters unavailable on your keyboard layout may be skipped by the compositor.

Global shortcuts on Linux use X11 and may only work with XWayland windows. In native Wayland apps use the task switcher to open PasteType. Escape minimizes the idle window.

## X11, Windows and macOS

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
- Linux supports X11 and Wayland. On Ubuntu 24.04 install the packages below.

```sh
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libxcb1-dev libxkbcommon-x11-dev libxtst-dev
```

From the repository root run `cargo run --release`. The executable is under `target/release/`. HTML, CSS and JavaScript are bundled directly. No frontend build step is required.

## Checks

Run `cargo test` for text validation and `node --test tests/ui.test.js` with Node 22 for UI logic with a simulated native bridge. GitHub Actions is configured to test and compile on Windows, macOS and Linux.

For a non-Wayland desktop smoke test, change the shortcut, restart, and summon PasteType from a blank editor. Check punctuation, uppercase letters, multiline text and a long draft. Test cancellation at slow speed, then switch windows mid-job and confirm the next window gets no further text. Test a shortcut already reserved by another application.
