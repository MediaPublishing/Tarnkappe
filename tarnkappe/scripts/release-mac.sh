#!/bin/zsh
# Baut die weitergebbare Mac-Version: signiert (Developer ID, Hardened Runtime),
# als DMG zum Hineinziehen, bei Apple notarisiert, mit SHA-256-Datei für den Updater.
#
#   scripts/release-mac.sh                          # signiert mit installiertem Developer-ID-Zertifikat
#   NOTARY_PROFILE=<Profil> scripts/release-mac.sh  # zusätzlich Apple-Notarisierung + Stapling
#
# Das Notarisierungsprofil wird einmalig angelegt mit
#   xcrun notarytool store-credentials <Profil>
# Zugangsdaten werden nie als Argument an dieses Skript übergeben.
#
# Ergebnis in dist/: Tarnkappe.app, Tarnkappe-<Version>.dmg, Tarnkappe-<Version>.dmg.sha256
# Für ein Update auf GitHub als Release v<Version> mit DMG und .sha256 hochladen.
set -euo pipefail
cd "$(dirname "$0")/.."

NAME="Tarnkappe"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
APP="dist/$NAME.app"
DMG="dist/$NAME-$VERSION.dmg"
WORK="dist/.work"

if [[ -z "${SIGN_ID:-}" ]]; then
  SIGN_ID="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -1 || true)"
fi
[[ -n "$SIGN_ID" ]] || { echo "Kein Developer-ID-Zertifikat gefunden. Für lokale Tests: scripts/bundle-mac.sh" >&2; exit 1; }

# Info.plist und Paket-Version müssen übereinstimmen
PLIST_VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' assets/Info.plist)"
[[ "$PLIST_VERSION" == "$VERSION" ]] || { echo "Version in assets/Info.plist ($PLIST_VERSION) passt nicht zu Cargo.toml ($VERSION)" >&2; exit 1; }

echo "Baue $NAME $VERSION …"
cargo build --locked --release
rm -rf "$APP" "$WORK"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$WORK/AppIcon.iconset"
cp ../target/release/tarnkappe "$APP/Contents/MacOS/$NAME"
cp assets/Info.plist "$APP/Contents/Info.plist"
for s in 16 32 128 256 512; do cp "assets/icon_${s}.png" "$WORK/AppIcon.iconset/icon_${s}x${s}.png"; done
cp assets/icon_32.png   "$WORK/AppIcon.iconset/icon_16x16@2x.png"
cp assets/icon_64.png   "$WORK/AppIcon.iconset/icon_32x32@2x.png"
cp assets/icon_256.png  "$WORK/AppIcon.iconset/icon_128x128@2x.png"
cp assets/icon_512.png  "$WORK/AppIcon.iconset/icon_256x256@2x.png"
cp assets/icon_1024.png "$WORK/AppIcon.iconset/icon_512x512@2x.png"
iconutil -c icns "$WORK/AppIcon.iconset" -o "$APP/Contents/Resources/AppIcon.icns"

echo "Signiere mit: $SIGN_ID"
codesign --force --options runtime --timestamp --entitlements packaging/Tarnkappe.entitlements --sign "$SIGN_ID" "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

echo "Packe DMG …"
mkdir -p "$WORK/dmg"
cp -R "$APP" "$WORK/dmg/"
ln -s /Applications "$WORK/dmg/Programme"
rm -f "$DMG"
hdiutil create -volname "$NAME" -srcfolder "$WORK/dmg" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$WORK"
codesign --force --timestamp --sign "$SIGN_ID" "$DMG"

if [[ -n "${NOTARY_PROFILE:-}" ]]; then
  echo "Notarisierung bei Apple (Profil $NOTARY_PROFILE) …"
  xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$DMG"
  xcrun stapler staple "$APP"
  xcrun stapler validate "$DMG"
  spctl -a -t open --context context:primary-signature -v "$DMG"
  spctl -a -t exec -vv "$APP"
else
  echo "Hinweis: ohne NOTARY_PROFILE nicht notarisiert (andere Macs zeigen eine Warnung)."
fi

(cd dist && shasum -a 256 "$(basename "$DMG")" > "$(basename "$DMG").sha256")
echo "Fertig:"
echo "  $APP"
echo "  $DMG"
echo "  $DMG.sha256"
