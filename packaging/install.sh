#!/bin/sh
# OpenDither installer for macOS and Linux, for the current user (no sudo).
#
#   curl -fsSL https://raw.githubusercontent.com/Sarionyx/opendither/main/packaging/install.sh | sh
#
# It downloads the latest release, checks every file against the release's SHA256SUMS.txt, and installs
#   macOS: OpenDither.app in /Applications (or ~/Applications), opendither-cli and opendither-mcp in ~/.local/bin
#   Linux: OpenDither, opendither-cli and opendither-mcp in ~/.local/bin, with a menu entry and an icon
# Run from an unpacked OpenDither-Linux.tar.gz, it installs the files next to it instead of downloading.
#
# Options (when piped, pass them as: ... | sh -s -- --with-ffmpeg):
#   --with-ffmpeg   also install FFmpeg, which video needs, with Homebrew / apt / dnf / pacman / zypper
#   --uninstall     remove what this script installed
set -eu

RELEASE="${OPENDITHER_RELEASE:-https://github.com/Sarionyx/opendither/releases/latest/download}"
BIN="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
with_ffmpeg=0
uninstall=0
for arg in "$@"; do
  case "$arg" in
    --with-ffmpeg) with_ffmpeg=1 ;;
    --uninstall) uninstall=1 ;;
    *) echo "unknown option: $arg (use --with-ffmpeg or --uninstall)" >&2; exit 2 ;;
  esac
done

say() { printf '%s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

os=$(uname -s)
case "$os" in
  Darwin) apps=/Applications; [ -w "$apps" ] || apps="$HOME/Applications" ;;
  Linux) ;;
  *) die "this script is for macOS and Linux. On Windows, see packaging/install.ps1." ;;
esac

if [ "$uninstall" = 1 ]; then
  rm -f "$BIN/OpenDither" "$BIN/opendither-cli" "$BIN/opendither-mcp" \
        "$DATA/applications/opendither.desktop" "$DATA/icons/hicolor/scalable/apps/opendither.svg"
  [ "$os" = Darwin ] && rm -rf "$apps/OpenDither.app"
  say "OpenDither removed. Your settings are kept."
  exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

# download a release file and check it against SHA256SUMS.txt
fetch() {
  curl -fsSL --retry 3 "$RELEASE/$1" -o "$tmp/$1" || die "could not download $1"
  want=$(awk -v f="$1" '$2 == f || $2 == "*" f { print $1 }' "$tmp/SHA256SUMS.txt")
  if command -v sha256sum >/dev/null 2>&1; then got=$(sha256sum "$tmp/$1" | cut -d' ' -f1)
  else got=$(shasum -a 256 "$tmp/$1" | cut -d' ' -f1); fi
  [ -n "$want" ] && [ "$want" = "$got" ] || die "$1 does not match its checksum; nothing was installed"
}

here=""
[ -f "$0" ] && here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$BIN"

if [ "$os" = Linux ]; then
  if [ -n "$here" ] && [ -x "$here/OpenDither" ] && [ -f "$here/opendither.desktop" ]; then
    src="$here"
  else
    [ "$(uname -m)" = x86_64 ] || die "no ready-made build for $(uname -m) yet: pip install \"opendither[gui]\" works everywhere"
    curl -fsSL --retry 3 "$RELEASE/SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt" || die "could not reach GitHub"
    fetch OpenDither-Linux.tar.gz
    tar -xzf "$tmp/OpenDither-Linux.tar.gz" -C "$tmp"
    src="$tmp/OpenDither"
  fi
  for f in OpenDither opendither-cli opendither-mcp; do
    cp "$src/$f" "$BIN/$f.new" && chmod 755 "$BIN/$f.new" && mv -f "$BIN/$f.new" "$BIN/$f"
  done
  mkdir -p "$DATA/applications" "$DATA/icons/hicolor/scalable/apps"
  sed "s#^Exec=OpenDither#Exec=\"$BIN/OpenDither\"#" "$src/opendither.desktop" > "$DATA/applications/opendither.desktop"
  cp "$src/opendither.svg" "$DATA/icons/hicolor/scalable/apps/opendither.svg"
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$DATA/applications" || true
  say "Installed OpenDither in $BIN, with a menu entry."
else
  curl -fsSL --retry 3 "$RELEASE/SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt" || die "could not reach GitHub"
  fetch OpenDither-macOS.zip
  fetch opendither-cli-macOS
  fetch opendither-mcp-macOS
  mkdir -p "$apps"
  rm -rf "$apps/OpenDither.app"
  ditto -x -k "$tmp/OpenDither-macOS.zip" "$apps"
  for f in cli mcp; do
    chmod 755 "$tmp/opendither-$f-macOS" && mv -f "$tmp/opendither-$f-macOS" "$BIN/opendither-$f"
  done
  say "Installed OpenDither.app in $apps, and opendither-cli and opendither-mcp in $BIN."
fi

case ":$PATH:" in
  *":$BIN:"*) ;;
  *) say "Add $BIN to your PATH to run opendither-cli from a terminal." ;;
esac

# FFmpeg is only needed for video; everything else works without it
if command -v ffmpeg >/dev/null 2>&1 || { [ "$os" = Darwin ] && [ -x /opt/homebrew/bin/ffmpeg ]; }; then
  say "FFmpeg found: video works too."
  exit 0
fi
if [ "$os" = Darwin ]; then
  brew=$(command -v brew || ls /opt/homebrew/bin/brew /usr/local/bin/brew 2>/dev/null | head -n1 || true)
  cmd="${brew:-brew} install ffmpeg"
  [ -n "$brew" ] || cmd="install Homebrew from https://brew.sh, then: brew install ffmpeg"
elif command -v apt-get >/dev/null 2>&1; then cmd="sudo apt-get install -y ffmpeg"
elif command -v dnf >/dev/null 2>&1; then cmd="sudo dnf install -y ffmpeg-free"
elif command -v pacman >/dev/null 2>&1; then cmd="sudo pacman -S --needed ffmpeg"
elif command -v zypper >/dev/null 2>&1; then cmd="sudo zypper install -y ffmpeg"
else cmd="install ffmpeg with your package manager (https://ffmpeg.org/download.html)"; fi
if [ "$with_ffmpeg" = 1 ] && [ "${cmd#install }" = "$cmd" ]; then
  say "Installing FFmpeg: $cmd"
  sh -c "$cmd"
else
  say "Video needs FFmpeg, which is not installed. To add it: $cmd"
fi
