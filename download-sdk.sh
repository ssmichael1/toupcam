#!/usr/bin/env bash
#
# download-sdk.sh — fetch the ToupTek (toupcam) camera SDK for building the
# `toupcam` / `toupcam-sys` crates.
#
# The SDK is proprietary and is NOT bundled with these crates, so it must be
# fetched once per machine. This script downloads and extracts it to a sibling
# `toupcamsdk/` directory, which `toupcam-sys`'s build script auto-discovers
# (no TOUPCAM_SDK_PATH needed).
#
# Usage:
#   ./download-sdk.sh                       # pinned known-good SDK (checksum-verified)
#   ./download-sdk.sh <url-or-zip>          # download from a URL or use a local .zip
#   TOUPCAM_SDK_URL=<url> ./download-sdk.sh  # override the URL via env
#   TOUPCAM_SDK_SHA256=<hex> ./download-sdk.sh  # verify a non-default download
#
# For a newer SDK, get the "SDK" zip link from the vendor download page and pass
# it as the first argument:
#   https://www.touptek-astro.com/download/
# Rebranded OEMs (Altair, Omegon, RisingCam, Meade, …) share this SDK.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="${TOUPCAM_SDK_DEST:-$SCRIPT_DIR/../toupcamsdk}"

# Known-good SDK the crates were built and tested against (v62.33366.20261205),
# mirrored as a GitHub release asset because vendor links rot.
PINNED_URL="https://github.com/ssmichael1/astroviewer/releases/download/toupcam-sdk/toupcamsdk-62.33366.20261205.zip"
PINNED_SHA256="95e04398a9f5c2a01d80efdc0a8795926b6b2e741d0176754cce30ffc45b413a"

SRC="${1:-${TOUPCAM_SDK_URL:-$PINNED_URL}}"
if [[ "$SRC" == "$PINNED_URL" ]]; then
  EXPECTED_SHA256="${TOUPCAM_SDK_SHA256:-$PINNED_SHA256}"
else
  EXPECTED_SHA256="${TOUPCAM_SDK_SHA256:-}"
fi

if [[ -f "$DEST/inc/toupcam.h" ]]; then
  echo "SDK already present at: $DEST"
  echo "(delete it and re-run to refresh.)"
  exit 0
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
if [[ -n "$EXPECTED_SHA256" ]]; then
  echo "Verifying SHA-256…"
  if command -v shasum >/dev/null 2>&1; then
    ACTUAL="$(shasum -a 256 "$ZIP" | awk '{print $1}')"
  else
    ACTUAL="$(sha256sum "$ZIP" | awk '{print $1}')"
  fi
  if [[ "$ACTUAL" != "$EXPECTED_SHA256" ]]; then
    echo "error: checksum mismatch" >&2
    echo "  expected: $EXPECTED_SHA256" >&2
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
