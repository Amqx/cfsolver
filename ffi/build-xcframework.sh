#!/usr/bin/env bash
#
# Build CFSolve.xcframework for iOS devices and Apple silicon simulators, with dSYMs.
#
# Usage: ffi/build-xcframework.sh [OUT_DIR]   (default: build/)
#
# Also writes CFSolve.xcframework.zip and prints the checksum a SwiftPM binaryTarget needs.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:-$ROOT/build}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
cd "$ROOT"

export IPHONEOS_DEPLOYMENT_TARGET=15.0
# Line tables only, for the dSYMs; the shipped binary is stripped.
export CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
TARGETS=(aarch64-apple-ios aarch64-apple-ios-sim)
cargo build --release --locked -p cfsolve-ffi "${TARGETS[@]/#/--target=}"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' ffi/Cargo.toml | head -1)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
ARGS=()
for target in "${TARGETS[@]}"; do
    case "$target" in
        *-sim) platform=iPhoneSimulator ;;
        *) platform=iPhoneOS ;;
    esac
    framework="$STAGE/$target/CFSolve.framework"
    mkdir -p "$framework/Headers" "$framework/Modules"
    cp "$TARGET_DIR/$target/release/libcfsolve_ffi.dylib" "$framework/CFSolve"
    install_name_tool -id @rpath/CFSolve.framework/CFSolve "$framework/CFSolve" 2>/dev/null
    dsymutil "$framework/CFSolve" -o "$STAGE/$target/CFSolve.framework.dSYM" 2>/dev/null
    strip -x "$framework/CFSolve" 2>/dev/null
    cp ffi/include/CFSolve.h "$framework/Headers/"
    cat >"$framework/Modules/module.modulemap" <<MAP
framework module CFSolve {
    umbrella header "CFSolve.h"
    export *
}
MAP
    cat >"$framework/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>CFSolve</string>
    <key>CFBundleIdentifier</key><string>org.ry-st.CFSolve</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>CFSolve</string>
    <key>CFBundlePackageType</key><string>FMWK</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>CFBundleSupportedPlatforms</key><array><string>$platform</string></array>
    <key>MinimumOSVersion</key><string>$IPHONEOS_DEPLOYMENT_TARGET</string>
</dict>
</plist>
PLIST
    codesign --force --sign - "$framework"
    ARGS+=(-framework "$framework" -debug-symbols "$STAGE/$target/CFSolve.framework.dSYM")
done

rm -rf "$OUT/CFSolve.xcframework" "$OUT/CFSolve.xcframework.zip"
xcodebuild -create-xcframework "${ARGS[@]}" -output "$OUT/CFSolve.xcframework"
(cd "$OUT" && zip -qry CFSolve.xcframework.zip CFSolve.xcframework)
echo "checksum: $(swift package compute-checksum "$OUT/CFSolve.xcframework.zip")"
