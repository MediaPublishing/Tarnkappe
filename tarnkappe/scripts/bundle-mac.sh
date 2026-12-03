#!/bin/zsh
# Baut dist/Tarnkappe.app (Release, eigenes Symbol, ad-hoc signiert).
# Läuft im Ordner tarnkappe/; Kompilate liegen im gemeinsamen ../target.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release
APP=dist/Tarnkappe.app
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" dist/AppIcon.iconset
cp ../target/release/tarnkappe "$APP/Contents/MacOS/Tarnkappe"
cp assets/Info.plist "$APP/Contents/Info.plist"
for s in 16 32 128 256 512; do
  cp "assets/icon_${s}.png" "dist/AppIcon.iconset/icon_${s}x${s}.png"
done
cp assets/icon_32.png   dist/AppIcon.iconset/icon_16x16@2x.png
cp assets/icon_64.png   dist/AppIcon.iconset/icon_32x32@2x.png
cp assets/icon_256.png  dist/AppIcon.iconset/icon_128x128@2x.png
cp assets/icon_512.png  dist/AppIcon.iconset/icon_256x256@2x.png
cp assets/icon_1024.png dist/AppIcon.iconset/icon_512x512@2x.png
iconutil -c icns dist/AppIcon.iconset -o "$APP/Contents/Resources/AppIcon.icns"
codesign --force --deep -s - "$APP"
echo "Fertig: $APP"
