#!/usr/bin/env bash
# Install a built binary. Kept separate so packaging can be tested offline.
set -euo pipefail
binary=${1:?Supply the path to the compiled executable}
assets=$(cd "$(dirname "$0")/.." && pwd)
id=app.pastetype.desktop
if [[ $(uname -s) == Darwin ]]; then
  app="$HOME/Applications/PasteType.app"
  mkdir -p "$app/Contents/"{MacOS,Resources}
  install -m755 "$binary" "$app/Contents/MacOS/pastetype"
  install -m644 "$assets/icons/icon.icns" "$app/Contents/Resources/PasteType.icns"
  install -m644 "$assets/packaging/Info.plist" "$app/Contents/Info.plist"
  codesign --force --sign - "$app"
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
  echo "Installed $app"
  exit 0
fi
data=${XDG_DATA_HOME:-$HOME/.local/share}
bin="$HOME/.local/bin/pastetype"
icons="$data/icons/hicolor/256x256/apps"
entry="$data/applications/$id.desktop"
mkdir -p "$(dirname "$bin")" "$icons" "$data/applications"
tmp=$(mktemp "$bin.XXXXXX")
trap 'rm -f "$tmp"' EXIT
install -m755 "$binary" "$tmp"
mv -f "$tmp" "$bin"
install -m644 "$assets/icons/icon.png" "$icons/$id.png"
# Escape both the Desktop Entry string and Exec quoting layers.
exe=$(printf '%s' "$bin" | sed 's/["`$\\]/\\&/g; s/\\/\\\\/g; s/%/%%/g')
cat >"$entry" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PasteType
Comment=Type text into another application
Exec="$exe"
Icon=$id
StartupWMClass=pastetype
Terminal=false
Categories=Utility;Accessibility;
Keywords=typing;keyboard;paste;
DESKTOP
chmod 644 "$entry"
if command -v gtk-update-icon-cache >/dev/null; then
  gtk-update-icon-cache -qtf "$data/icons/hicolor" || true
fi
if command -v update-desktop-database >/dev/null; then
  update-desktop-database "$data/applications" || true
fi
echo "Installed $bin. Open PasteType from your applications list."
