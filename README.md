# <img src="icons/icon.png" width="40" alt=""> PasteType

Paste text, choose a speed, and click **Type** to send it as keystrokes.

## Install

**Linux** (Ubuntu, Debian, Fedora, Arch) **or macOS** · Terminal

```sh
curl -fsSL https://raw.githubusercontent.com/ManWhoIsSus/PasteType/main/install.sh | bash
```

**Windows 10/11** · PowerShell with winget

```powershell
irm https://raw.githubusercontent.com/ManWhoIsSus/PasteType/main/install.ps1 | iex
```

The installer sets up build tools, compiles PasteType and adds it to your app list. Allow a few minutes and approve any system prompts. To update, quit PasteType and rerun the command.

## Use

No shortcut is assigned by default. Click **Type**, then click the destination within 30 seconds. PasteType stays open. Return to it or click **Stop** to pause.

**Always on top** is on by default. Change it in **•••**. PasteType selects X11 or Wayland when you focus the destination.

- **Windows, macOS, X11** — Optionally click **Set shortcut** and press a key combination. Use it to open PasteType or stop typing. Clear it under **••• → Remove shortcut**. On macOS, allow Accessibility access.
- **Wayland** — Click **Type**, then click the destination. If prompted, approve keyboard control and refocus the destination as directed. Keep it focused. Return to PasteType to stop. After approval, closing the window minimizes PasteType. Reopening the launcher reuses the same session. **••• → Quit PasteType** ends the session. Your desktop may ask again after a restart. Use a US keyboard layout with Caps Lock off.

After a partial send, **Resume** continues with the next character, including spaces and tabs. Put the destination cursor where typing stopped. **Type** starts over. Editing or clearing the draft, finishing it, or quitting resets the saved position.

Enter and Tab can submit forms or move focus. Test in a blank editor first.
