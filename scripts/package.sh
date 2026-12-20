#!/bin/sh
# A separate staging area keeps the running local copy and its approvals intact.
set -eu
cd "$(dirname "$0")/.."
mode=${1:---local}
case "$mode" in
    --local) channel=local ;;
    --notarize)
        channel=release
        : "${PORTAL_SIGN_IDENTITY:?Set PORTAL_SIGN_IDENTITY to a Developer ID Application certificate}"
        : "${PORTAL_NOTARY_PROFILE:?Set PORTAL_NOTARY_PROFILE to the notarytool keychain profile}"
        case "$PORTAL_SIGN_IDENTITY" in
            "Developer ID Application: "*) ;;
            *) echo "Refusing submission without a Developer ID Application identity." >&2; exit 2 ;;
        esac
        ;;
    *) echo "Usage: $0 [--local | --notarize]" >&2; exit 2 ;;
esac
out="${CARGO_TARGET_DIR:-target}/dist"
mkdir -p "$out"
stage=$(mktemp -d "$out/.package.XXXXXX")
trap 'rm -rf "$stage"' EXIT
root="$stage/Rune Portal"
bundle="$root/Rune Portal.app"
PORTAL_BUNDLE_DIR="$root" ./scripts/bundle.sh
version=$(plutil -extract CFBundleShortVersionString raw "$bundle/Contents/Info.plist")
arch=$(lipo -archs "$bundle/Contents/MacOS/rune-portal" | tr ' ' '-')
name="Rune-Portal-$version-$arch-$channel.zip"
cp macos/Getting-Started.txt "$root/Getting Started.txt"
if [ "$channel" = release ]; then
    codesign --force --options runtime --timestamp --sign "$PORTAL_SIGN_IDENTITY" "$bundle"
    codesign --verify --strict "$bundle"
    codesign -dv --verbose=4 "$bundle" 2>&1 | grep -q '^Authority=Developer ID Application: '
    ditto -c -k --sequesterRsrc --keepParent "$bundle" "$stage/submission.zip"
    xcrun notarytool submit "$stage/submission.zip" --keychain-profile "$PORTAL_NOTARY_PROFILE" --wait
    xcrun stapler staple "$bundle"
    xcrun stapler validate "$bundle"
else
    printf '\nLocal development build. This copy has not been notarized by Apple.\n' >> "$root/Getting Started.txt"
fi
ditto -c -k --sequesterRsrc --keepParent "$root" "$stage/$name"
ditto -x -k "$stage/$name" "$stage/check"
extracted="$stage/check/Rune Portal/Rune Portal.app"
codesign --verify --strict "$extracted"
test -x "$extracted/Contents/MacOS/rune-portal"
if [ "$channel" = release ]; then
    xcrun stapler validate "$extracted"
    spctl --assess --type execute --verbose "$extracted"
fi
(cd "$stage" && shasum -a 256 "$name" > "$name.sha256")
mv "$stage/$name" "$stage/$name.sha256" "$out/"
(cd "$out" && shasum -a 256 -c "$name.sha256")
printf 'Verified %s/%s\n' "$out" "$name"
