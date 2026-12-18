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

**Always on top** is on by default. Change it in **•••**. In a mixed Wayland/X11 session, enable **Use X11 input** there to type into X11 or XWayland apps without a Remote Desktop prompt. Turn it off for native Wayland apps.

- **Windows, macOS, X11** — Focus the destination and press **Ctrl + Shift + Space**. Change the shortcut in PasteType. Press it again to stop. On macOS, allow Accessibility access.
- **Wayland** — Open PasteType, click **Type**, approve keyboard control, then click the destination. Keep it focused. Return to PasteType to stop. After approval, closing the window minimizes PasteType to keep access active. **••• → Quit PasteType** ends the session. Your desktop may ask again after a restart. Use a US keyboard layout with Caps Lock off.

Enter and Tab can submit forms or move focus. Test in a blank editor first.
