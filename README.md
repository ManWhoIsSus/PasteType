# <img src="icons/icon.png" width="42" alt=""> PasteType

## About

PasteType types text into the field you choose, one keystroke at a time. It’s handy when you can type in a remote desktop or a browser editor but can’t paste there.

You can pause mid-line and **resume without losing your place**. PasteType keeps the spaces, tabs, and line breaks in your draft.

## Install

Run the command for your system. The installer sets up the build tools, compiles PasteType, and adds it to your app list. To update, quit PasteType and run the same command again.

**Linux or macOS** (Terminal)

```sh
curl -fsSL https://raw.githubusercontent.com/ManWhoIsSus/PasteType/main/install.sh | bash
```

**Windows 10 or 11** (PowerShell with winget)

```powershell
irm https://raw.githubusercontent.com/ManWhoIsSus/PasteType/main/install.ps1 | iex
```

## Try it

1. Open PasteType and paste your text.
2. Pick **Slow**, **Normal**, or **Fast**.
3. Click **Type**. You have **30 seconds** to click the destination field.

> [!TIP]
> Click **Stop** to pause. Leave the cursor where typing stopped, then click **Resume** and refocus the field. **Type** starts over. Editing the draft resets your place.

Try a blank editor first. **Enter** can run a terminal command, and **Tab** can move the cursor to another field.

## Settings and permissions

- **Shortcuts are optional.** Click **Set shortcut** to choose one. Use it to bring up PasteType or stop typing. Remove it under **••• → Remove shortcut**.
- **Always on top** is on by default. Turn it off under **•••**.
- **macOS** may ask for Accessibility access. Allow it so PasteType can send keystrokes.
- On **Wayland**, use a US keyboard layout with Caps Lock off. If prompted, allow keyboard control and click the field again. Closing the window keeps the approved session open. Choose **••• → Quit PasteType** to end it.
