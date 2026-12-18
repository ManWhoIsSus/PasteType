#!/usr/bin/env bash
set -euo pipefail
os=$(uname -s)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

linux_deps() {
  local portal=()
  case "${XDG_CURRENT_DESKTOP:-}" in
    *GNOME*) portal=(xdg-desktop-portal-gnome) ;;
    *KDE*) portal=(xdg-desktop-portal-kde) ;;
  esac
  if command -v apt-get >/dev/null; then
    local packages=(build-essential pkg-config curl ca-certificates libwebkit2gtk-4.1-dev
      libdbus-1-dev librsvg2-dev libxdo-dev libxcb1-dev libxkbcommon-x11-dev
      libxtst-dev xdg-desktop-portal "${portal[@]}")
    local pkg
    for pkg in "${packages[@]}"; do
      if [[ $(dpkg-query -W -f='${db:Status-Status}' "$pkg" 2>/dev/null || true) != installed ]]; then
        sudo apt-get update
        sudo apt-get install -y "${packages[@]}"
        break
      fi
    done
  elif command -v dnf >/dev/null; then
    sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config curl webkit2gtk4.1-devel \
      dbus-devel librsvg2-devel libxdo-devel libxcb-devel libxkbcommon-x11-devel libXtst-devel xdg-desktop-portal "${portal[@]}"
  elif command -v pacman >/dev/null; then
    sudo pacman -S --needed --noconfirm base-devel curl webkit2gtk-4.1 dbus librsvg \
      xdotool libxcb libxkbcommon-x11 libxtst xdg-desktop-portal "${portal[@]}"
  else
    echo "Install the WebKitGTK 4.1, X11, DBus and libxdo development packages for this distribution first." >&2
  fi
}

case "$os" in
  Linux) linux_deps ;;
  Darwin)
    if ! xcode-select -p >/dev/null 2>&1; then
      xcode-select --install
      echo 'Finish installing the Apple developer tools in the system dialog.'
      until xcode-select -p >/dev/null 2>&1; do sleep 5; done
    fi ;;
  *) echo 'Use install.ps1 on Windows.' >&2; exit 1 ;;
esac

export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null; then
  curl -fsSL https://sh.rustup.rs -o "$work/rustup.sh"
  sh "$work/rustup.sh" -y --profile minimal --default-toolchain stable
fi
rustup toolchain install stable --profile minimal --no-self-update

if [[ ${1:-} == --local ]]; then
  cd "$(dirname "$0")"
else
  curl -fsSL https://codeload.github.com/ManWhoIsSus/PasteType/tar.gz/refs/heads/main -o "$work/src.tgz"
  mkdir "$work/src"
  tar -xzf "$work/src.tgz" -C "$work/src" --strip-components=1
  cd "$work/src"
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/pastetype/target}"
cargo +stable build --release --locked
bash packaging/install-user.sh "$CARGO_TARGET_DIR/release/pastetype"
