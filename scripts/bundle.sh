#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
identity=${PORTAL_SIGN_IDENTITY:-${DEV_CODESIGN_IDENTITY:-local-dev}}
out="${CARGO_TARGET_DIR:-target}"
bundle="${PORTAL_BUNDLE_DIR:-$out}/Rune Portal.app"
if [ "$identity" = "-" ]; then
    printf '%s\n' 'Ad hoc signing. Changed builds may need fresh permissions.' >&2
fi
cargo build --locked --release
mkdir -p "$(dirname "$bundle")"
# Verify a complete candidate before touching the installed, approved copy.
stage=$(mktemp -d "$(dirname "$bundle")/.portal.XXXXXX")
trap 'rm -rf "$stage"' EXIT
candidate="$stage/Rune Portal.app"
contents="$candidate/Contents"
icons="$stage/Portal.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources" "$icons"
cp macos/Info.plist "$contents/Info.plist"
cp "$out/release/rune-portal" "$contents/MacOS/rune-portal"
for size in 16 32 128 256 512; do
    rsvg-convert -w "$size" -h "$size" macos/Portal.svg -o "$icons/icon_${size}x${size}.png"
    double=$((size*2))
    rsvg-convert -w "$double" -h "$double" macos/Portal.svg -o "$icons/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$icons" -o "$contents/Resources/Portal.icns"
if ! codesign --force --sign "$identity" "$candidate"; then
    printf 'Could not sign with "%s". Existing app unchanged. List identities with security find-identity -p codesigning.\n' "$identity" >&2
    exit 1
fi
codesign --verify --strict "$candidate"
if [ -d "$bundle" ]; then
    requirement=$(codesign -d -r- "$bundle" 2>&1 | sed -n 's/^.*designated => //p')
    if [ -n "$requirement" ] && ! codesign --verify -R="$requirement" "$candidate" 2>/dev/null; then
        printf '%s\n' 'Signing identity changed. If needed, remove the old entry in Screen & System Audio Recording and add this copy.' >&2
    fi
    mv "$bundle" "$stage/previous.app"
    if ! mv "$candidate" "$bundle"; then
        mv "$stage/previous.app" "$bundle"
        exit 1
    fi
else
    mv "$candidate" "$bundle"
fi
codesign --verify --strict "$bundle"
printf 'Built %s with %s\n' "$bundle" "$identity"
