#!/usr/bin/env bash
set -euo pipefail

# metro-de installer
# Builds the compositor from source and installs it system-wide (or to a custom prefix).
#
# Usage:
#   ./install.sh                 # install to /usr/local (prompts for sudo if needed)
#   PREFIX=$HOME/.local ./install.sh   # user install (no sudo)
#   ./install.sh uninstall       # remove installed files

PREFIX="${PREFIX:-/usr/local}"
BINDIR="${BINDIR:-$PREFIX/bin}"
DATADIR="${DATADIR:-$PREFIX/share/metro-de}"
APPDIR="${APPDIR:-$PREFIX/share/applications}"

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || { echo "Missing required command: $1" >&2; exit 1; }
}

do_install() {
  need_cmd cargo
  need_cmd python3

  echo "==> Building metro-compositor (release)..."
  (cd "$(dirname "$0")/compositor" && cargo build --release)

  echo "==> Installing to PREFIX=$PREFIX"
  install -d -m 0755 "$BINDIR" "$DATADIR/shell" "$DATADIR/theme" "$DATADIR/slint" "$APPDIR"

  install -m 0755 "$(dirname "$0")/compositor/target/release/metro-compositor" "$BINDIR/metro-compositor"

  # Shell (QML) and theme assets
  cp -r "$(dirname "$0")/shell/." "$DATADIR/shell/"
  cp -r "$(dirname "$0")/theme/." "$DATADIR/theme/"
  cp -r "$(dirname "$0")/slint/." "$DATADIR/slint/"

  # Launcher: starts compositor and then the Quickshell shell against it.
  cat > "$BINDIR/metro-de" << 'LAUNCH'
#!/usr/bin/env bash
set -euo pipefail

DATA_DIR="${METRO_DE_DATA:-__DATADIR__}"
SHELL_DIR="$DATA_DIR/shell"

if ! command -v qs >/dev/null 2>&1; then
  echo "metro-de: 'qs' (Quickshell) not found in PATH." >&2
  echo "Install Quickshell (e.g. quickshell or quickshell-git) and try again." >&2
  exit 1
fi

# Run the compositor. It sets WAYLAND_DISPLAY for its own children and exposes
# $XDG_RUNTIME_DIR/metro-de.sock for the shell IPC.
# We start the shell once the socket appears.
metro-compositor "$@" &
COMP_PID=$!

cleanup() {
  if kill -0 "$COMP_PID" 2>/dev/null; then
    kill "$COMP_PID" 2>/dev/null || true
  fi
  if [ -n "${SHELL_PID:-}" ] && kill -0 "$SHELL_PID" 2>/dev/null; then
    kill "$SHELL_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT INT TERM

SOCK="${XDG_RUNTIME_DIR:-/tmp}/metro-de.sock"
# Wait for the compositor socket (up to ~10s)
for _ in $(seq 1 100); do
  [ -S "$SOCK" ] && break
  sleep 0.1
done

if [ -S "$SOCK" ]; then
  # Use the compositor's Wayland display if discoverable; fall back to wayland-1.
  # The compositor prints the socket name but also sets WAYLAND_DISPLAY for its
  # children; when nested we pass the common default and let the user override.
  export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}"
  qs -p "$SHELL_DIR" &
  SHELL_PID=$!
else
  echo "metro-de: compositor socket not found at $SOCK (shell not started)." >&2
fi

wait "$COMP_PID"
LAUNCH
  # bake the data dir into the launcher
  sed -i "s|__DATADIR__|$DATADIR|g" "$BINDIR/metro-de"
  chmod 0755 "$BINDIR/metro-de"

  # Desktop entry
  cat > "$APPDIR/metro-de.desktop" << DESKTOP
[Desktop Entry]
Name=Metro DE
Comment=Windows 8.1-style desktop environment for Linux (nested Wayland compositor)
Exec=$BINDIR/metro-de
TryExec=$BINDIR/metro-de
Type=Application
Categories=System;DesktopSettings;
Keywords=windows;metro;wayland;compositor;
DesktopNames=MetroDE
DESKTOP

  echo "==> Done."
  echo "    Binary:   $BINDIR/metro-compositor"
  echo "    Launcher: $BINDIR/metro-de"
  echo "    Data:     $DATADIR"
  echo "    Desktop:  $APPDIR/metro-de.desktop"
  echo ""
  echo "Run with: metro-de"
  echo "Note: requires Quickshell (qs) and the runtime deps listed in README.md."
}

do_uninstall() {
  echo "==> Uninstalling from PREFIX=$PREFIX"
  rm -f "$BINDIR/metro-compositor" "$BINDIR/metro-de" "$APPDIR/metro-de.desktop"
  rm -rf "$DATADIR"
  echo "==> Done."
}

case "${1:-install}" in
  install) do_install ;;
  uninstall) do_uninstall ;;
  *) echo "Usage: $0 [install|uninstall]" >&2; exit 2 ;;
esac
