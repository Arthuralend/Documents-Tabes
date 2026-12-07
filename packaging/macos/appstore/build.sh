#!/usr/bin/env bash
# Build Write (FS Office Write) — or, with APPSTORE_APP=table, Table (FS Office Table) — for the
# Mac App Store: a sandboxed, universal Write.app (Table.app) signed
# with an Apple Distribution certificate and its Mac App Store provisioning profile, wrapped in a
# .pkg signed with a Mac Installer Distribution certificate, ready for Transporter or altool.
#
#   packaging/macos/appstore/build.sh [--skip-build] [--upload]
#
# Needs a Mac with Xcode's command-line tools, Rust with the aarch64-apple-darwin and
# x86_64-apple-darwin targets, and (env):
#   APPSTORE_APP              write (default) or table
#   APPSTORE_BUNDLE_ID        the App ID registered for the app (default com.fantasticsoftware.write,
#                             com.fantasticsoftware.table for Table)
#   APPSTORE_APP_IDENTITY     "Apple Distribution: <name> (<TEAMID>)"
#   APPSTORE_INSTALLER_IDENTITY "3rd Party Mac Developer Installer: <name> (<TEAMID>)"
#                             (Xcode calls it "Mac Installer Distribution")
#   APPSTORE_PROFILE          path to the .provisionprofile (Mac App Store distribution)
#   APPSTORE_VERSION          the version shown in the App Store (default: the release version)
# --upload also needs an App Store Connect API key:
#   APPSTORE_API_KEY_ID, APPSTORE_API_ISSUER (the key's .p8 in ~/.appstoreconnect/private_keys/)
#
# Output: $DIST/FS-Office-Write-<version>-appstore.pkg (FS-Office-Table-… for Table)
# See docs/appstore/README.md for the whole path to the App Store.
set -euo pipefail
# shellcheck source=../../env.sh
. "$(dirname "${BASH_SOURCE[0]}")/../../env.sh"
HERE="$ROOT/packaging/macos"

SKIP_BUILD=0
UPLOAD=0
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    --upload) UPLOAD=1; shift ;;
    -h | --help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

# Which app: Write (the main workspace) or Table (tables/, its own workspace and target folder).
case "${APPSTORE_APP:-write}" in
  write)
    NAME=Write; DEFAULT_ID=com.fantasticsoftware.write; CRATE=wordcraft; SRC="$ROOT"
    TARGET_ROOT="$CARGO_TARGET_DIR"; ICON="$ROOT/assets/app-icon/wordcraft.icns"; ICON_NAME=Write
    PLIST_IN="$HERE/Info.plist.in"; LICENSES="$ROOT"; ENT_IN="$HERE/appstore/entitlements.plist"
    MIC_RU="Write слушает микрофон, пока вы диктуете текст."; SPEECH_RU="Write превращает вашу речь в текст во время диктовки."
    ;;
  table)
    NAME=Table; DEFAULT_ID=com.fantasticsoftware.table; CRATE=gridcraft; SRC="$ROOT/tables"
    TARGET_ROOT="$CARGO_TARGET_DIR/tables"; ICON="$ROOT/assets/app-icon/sheets.icns"; ICON_NAME=Tables
    PLIST_IN="$HERE/Info-sheets.plist.in"; LICENSES="$ROOT/tables"; ENT_IN="$HERE/appstore/entitlements-table.plist"
    # Table has no dictation: no microphone or speech recognition to explain.
    MIC_RU=""; SPEECH_RU=""
    ;;
  *) echo "error: APPSTORE_APP is write or table, not ${APPSTORE_APP}" >&2; exit 2 ;;
esac
BUNDLE_ID="${APPSTORE_BUNDLE_ID:-$DEFAULT_ID}"
: "${APPSTORE_APP_IDENTITY:?set APPSTORE_APP_IDENTITY (Apple Distribution certificate)}"
: "${APPSTORE_INSTALLER_IDENTITY:?set APPSTORE_INSTALLER_IDENTITY (Mac Installer Distribution certificate)}"
: "${APPSTORE_PROFILE:?set APPSTORE_PROFILE (Mac App Store provisioning profile)}"
[ -f "$APPSTORE_PROFILE" ] || { echo "error: no provisioning profile at $APPSTORE_PROFILE" >&2; exit 1; }

# Keep in sync with LSMinimumSystemVersion in Info.plist.in.
export MACOSX_DEPLOYMENT_TARGET=11.0
# The version the App Store shows (APPSTORE_VERSION, e.g. 1.0); the release version otherwise.
SHORT_VERSION="${APPSTORE_VERSION:-${VERSION%%-*}}"
# The App Store wants a build number that grows with every upload of the same version.
BUILD_NUMBER="${APPSTORE_BUILD_NUMBER:-$(date -u +%Y%m%d%H%M)}"
WORK="$CARGO_TARGET_DIR/appstore-package"
APP="$WORK/$NAME.app"
PKG="$DIST/FS-Office-$NAME-$VERSION-appstore.pkg"
TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)

echo "==> FS Office $NAME $SHORT_VERSION ($BUILD_NUMBER) for the Mac App Store, bundle id $BUNDLE_ID"

# ---- build -------------------------------------------------------------------------------------
if [ "$SKIP_BUILD" = 0 ]; then
  args=()
  for t in "${TARGETS[@]}"; do args+=(--target "$t"); done
  (cd "$SRC" && CARGO_TARGET_DIR="$TARGET_ROOT" cargo build --release --locked -p "$CRATE" "${args[@]}")
fi
rm -rf "$WORK"
mkdir -p "$WORK/bin" "$DIST"
inputs=()
for t in "${TARGETS[@]}"; do inputs+=("$TARGET_ROOT/$t/release/$CRATE"); done
lipo -create -output "$WORK/bin/$CRATE" "${inputs[@]}"
# App Review refuses private window-server calls (CGS…/SLS…) automatically; stop here instead.
if PRIVATE="$(nm -u "$WORK/bin/$CRATE" | grep -E '^ *_(CGS|SLS)[A-Z]' | sort -u)" && [ -n "$PRIVATE" ]; then
  echo "error: the binary references private macOS APIs the App Store rejects:" >&2
  echo "$PRIVATE" >&2
  exit 1
fi

# ---- the bundle --------------------------------------------------------------------------------
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$WORK/bin/$CRATE" "$APP/Contents/MacOS/$NAME"
cp "$ICON" "$APP/Contents/Resources/$ICON_NAME.icns"
cp "$LICENSES/LICENSE-MIT" "$LICENSES/LICENSE-APACHE" "$LICENSES/NOTICE" "$APP/Contents/Resources/"
for loc in en ru hy; do
  mkdir -p "$APP/Contents/Resources/$loc.lproj"
  printf 'CFBundleDisplayName = "%s";\nCFBundleName = "%s";\n' "$NAME" "$NAME" > "$APP/Contents/Resources/$loc.lproj/InfoPlist.strings"
done
if [ -n "$MIC_RU" ]; then
  printf 'NSMicrophoneUsageDescription = "%s";\nNSSpeechRecognitionUsageDescription = "%s";\n' "$MIC_RU" "$SPEECH_RU" \
    >> "$APP/Contents/Resources/ru.lproj/InfoPlist.strings"
fi
sed -e "s/@VERSION@/$VERSION/g" -e "s/@SHORT_VERSION@/$SHORT_VERSION/g" \
  -e "s/@BUILD_SHA@/${WORDCRAFT_BUILD_SHA:-unknown}/g" "$PLIST_IN" >"$APP/Contents/Info.plist"
PL="$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $BUNDLE_ID" "$PL"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $BUILD_NUMBER" "$PL"
if [ -z "$MIC_RU" ]; then
  /usr/libexec/PlistBuddy -c "Delete :NSMicrophoneUsageDescription" "$PL" 2>/dev/null || true
  /usr/libexec/PlistBuddy -c "Delete :NSSpeechRecognitionUsageDescription" "$PL" 2>/dev/null || true
fi
# Export compliance: Write uses only the system's standard cryptography (opening password-protected
# Word documents), which is exempt; App Store Connect still asks once, see docs/appstore/README.md.
/usr/libexec/PlistBuddy -c "Add :ITSAppUsesNonExemptEncryption bool false" "$PL"
plutil -lint "$PL"
printf 'APPL????' >"$APP/Contents/PkgInfo"
cp "$APPSTORE_PROFILE" "$APP/Contents/embedded.provisionprofile"

# ---- sign and package --------------------------------------------------------------------------
# The signature carries the application and team identifiers from the provisioning profile:
# without them App Store Connect accepts the build but TestFlight refuses it (ITMS-90886).
PROFILE_PLIST="$WORK/profile.plist"
security cms -D -i "$APPSTORE_PROFILE" >"$PROFILE_PLIST"
APP_IDENTIFIER="$(/usr/libexec/PlistBuddy -c "Print :Entitlements:com.apple.application-identifier" "$PROFILE_PLIST")"
TEAM_ID="$(/usr/libexec/PlistBuddy -c "Print :Entitlements:com.apple.developer.team-identifier" "$PROFILE_PLIST")"
[ "$APP_IDENTIFIER" = "$TEAM_ID.$BUNDLE_ID" ] || {
  echo "error: the provisioning profile is for $APP_IDENTIFIER, not $TEAM_ID.$BUNDLE_ID" >&2
  exit 1
}
ENTITLEMENTS="$WORK/entitlements.plist"
cp "$ENT_IN" "$ENTITLEMENTS"
/usr/libexec/PlistBuddy -c "Add :com.apple.application-identifier string $APP_IDENTIFIER" "$ENTITLEMENTS"
/usr/libexec/PlistBuddy -c "Add :com.apple.developer.team-identifier string $TEAM_ID" "$ENTITLEMENTS"
plutil -lint "$ENTITLEMENTS"

xattr -cr "$APP"
codesign --force --timestamp --options runtime --entitlements "$ENTITLEMENTS" \
  --sign "$APPSTORE_APP_IDENTITY" "$APP/Contents/MacOS/$NAME"
codesign --force --timestamp --options runtime --entitlements "$ENTITLEMENTS" \
  --sign "$APPSTORE_APP_IDENTITY" "$APP"
codesign --verify --strict --deep --verbose=2 "$APP"
codesign -d --entitlements :- "$APP"
productbuild --component "$APP" /Applications --sign "$APPSTORE_INSTALLER_IDENTITY" "$PKG"
pkgutil --check-signature "$PKG"
echo "==> $PKG"

if [ "$UPLOAD" = 1 ]; then
  : "${APPSTORE_API_KEY_ID:?set APPSTORE_API_KEY_ID}"
  : "${APPSTORE_API_ISSUER:?set APPSTORE_API_ISSUER}"
  xcrun altool --validate-app -f "$PKG" -t macos --apiKey "$APPSTORE_API_KEY_ID" --apiIssuer "$APPSTORE_API_ISSUER"
  xcrun altool --upload-app -f "$PKG" -t macos --apiKey "$APPSTORE_API_KEY_ID" --apiIssuer "$APPSTORE_API_ISSUER"
fi
