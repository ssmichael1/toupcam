#!/usr/bin/env bash
#
# download-sdk.sh — fetch the ToupTek (toupcam) camera SDK for building the
# `toupcam` / `toupcam-sys` crates.
#
# The SDK is proprietary and is NOT bundled with these crates, so it must be
# obtained from the vendor once per machine. This script downloads and extracts
# it to a sibling `toupcamsdk/` directory, which `toupcam-sys`'s build script
# auto-discovers (no TOUPCAM_SDK_PATH needed).
#
# Usage:
#   ./download-sdk.sh                       # use the built-in default URL
#   ./download-sdk.sh <url-or-zip>          # download from a URL or use a local .zip
#   TOUPCAM_SDK_URL=<url> ./download-sdk.sh  # override the URL via env
#   TOUPCAM_SDK_SHA256=<hex> ./download-sdk.sh  # verify integrity (recommended)
#
# The vendor download page (pick the SDK matching your camera line):
#   ToupTek Astro:  https://www.touptek-astro.com/download/
#   ToupTek:        https://www.touptek.com/service/downloads.html
# Copy the "SDK" zip link from there and pass it as the first argument, or set
# TOUPCAM_SDK_URL. Rebranded OEMs (Altair, Omegon, RisingCam, Meade, …) share
# this SDK.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="${TOUPCAM_SDK_DEST:-$SCRIPT_DIR/../toupcamsdk}"

# A default URL can be baked in here if you host a known-good copy. Left blank
# so the script fails loudly rather than fetching a stale/rotted vendor link.
DEFAULT_URL="${TOUPCAM_SDK_URL:-}"
SRC="${1:-$DEFAULT_URL}"

if [[ -f "$DEST/inc/toupcam.h" ]]; then
  echo "SDK already present at: $DEST"
  echo "(delete it and re-run to refresh.)"
  exit 0
fi

if [[ -z "$SRC" ]]; then
  cat >&2 <<'EOF'
error: no SDK source given.

Provide the vendor SDK zip as an argument or via TOUPCAM_SDK_URL, e.g.:

  ./download-sdk.sh https://www.touptek-astro.com/upload/download/toupcamsdk.zip
  ./download-sdk.sh /path/to/toupcamsdk.zip
  TOUPCAM_SDK_URL=<url> ./download-sdk.sh

Get the link from:
  https://www.touptek-astro.com/download/   (astronomy cameras)
  https://www.touptek.com/service/downloads.html
EOF
  exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
ZIP="$WORK/toupcamsdk.zip"

if [[ -f "$SRC" ]]; then
  echo "Using local archive: $SRC"
  cp "$SRC" "$ZIP"
else
  echo "Downloading SDK from: $SRC"
  if command -v curl >/dev/null 2>&1; then
    curl -fL --progress-bar -o "$ZIP" "$SRC"
  elif command -v wget >/dev/null 2>&1; then
    wget -O "$ZIP" "$SRC"
  else
    echo "error: need curl or wget to download" >&2
    exit 1
  fi
fi

# Optional integrity check.
if [[ -n "${TOUPCAM_SDK_SHA256:-}" ]]; then
  echo "Verifying SHA-256…"
  if command -v shasum >/dev/null 2>&1; then
    ACTUAL="$(shasum -a 256 "$ZIP" | awk '{print $1}')"
  else
    ACTUAL="$(sha256sum "$ZIP" | awk '{print $1}')"
  fi
  if [[ "$ACTUAL" != "$TOUPCAM_SDK_SHA256" ]]; then
    echo "error: checksum mismatch" >&2
    echo "  expected: $TOUPCAM_SDK_SHA256" >&2
    echo "  actual:   $ACTUAL" >&2
    exit 1
  fi
  echo "checksum OK"
fi

echo "Extracting…"
EXTRACT="$WORK/extract"
mkdir -p "$EXTRACT"
unzip -q "$ZIP" -d "$EXTRACT"

# The zip may contain the SDK at its root or nested one level down; locate the
# directory that actually holds inc/toupcam.h.
ROOT="$(dirname "$(find "$EXTRACT" -type f -name toupcam.h -path '*/inc/*' | head -n1)")"
ROOT="$(dirname "$ROOT")" # strip the trailing /inc
if [[ -z "$ROOT" || ! -f "$ROOT/inc/toupcam.h" ]]; then
  echo "error: could not find inc/toupcam.h in the archive" >&2
  exit 1
fi

mkdir -p "$DEST"
cp -R "$ROOT/." "$DEST/"

echo
echo "SDK installed to: $DEST"
echo "toupcam-sys will auto-discover it. You can now: cargo build"
