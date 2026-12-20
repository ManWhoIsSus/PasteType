# <img src="icons/icon.png" width="42" alt=""> PasteType

## About

When a remote desktop or browser editor won’t let you paste, PasteType can type your text one keystroke at a time.

You can **stop mid-line and resume** without retyping the first part. PasteType keeps your spaces, tabs, and line breaks.

<p align="center">
  <a href="docs/ready.png"><img src="docs/ready.png" width="48%" align="top" alt="A Python script that lists JPEG files, ready to type at Normal speed"></a>
  <a href="docs/paused.png"><img src="docs/paused.png" width="48%" align="top" alt="A JavaScript reading time function paused after 78 characters, with Resume beside Type"></a>
</p>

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

On a fresh Windows machine without Visual Studio Build Tools, the installer uses the lightweight MinGW (`gnu`) toolchain instead of installing the full VS Build Tools workload. To use MSVC instead (installing only the minimal C++ compiler and Windows SDK components), set `$env:PASTETYPE_TOOLCHAIN = 'msvc'` before running the command.

## Try it

1. Open PasteType and paste your text. You don’t need a shortcut.
2. Pick **Slow**, **Normal**, or **Fast**.
3. Click **Type**, then click the destination field within **30 seconds**.

> [!TIP]
> Click **Stop** to pause. Leave the cursor where typing stopped, then click **Resume** and refocus the field. **Type** starts over. Editing the draft resets your place.

Try a blank editor first. **Enter** can run a terminal command, and **Tab** can move the cursor to another field.

## Settings and permissions

- Choose **Set shortcut** to assign a key combination. Press it in the destination field to open PasteType, or press it while typing to stop.
- **Always on top** is on by default. Turn it off under **•••**.
- **macOS** may ask for Accessibility access. Allow it so PasteType can send keystrokes.
- On **Wayland**, use a US keyboard layout with Caps Lock off. If prompted, allow keyboard control and click the field again. Closing the window keeps the approved session open. Choose **••• → Quit PasteType** to end it.
