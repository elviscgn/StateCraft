#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then
    echo "The application bundle requires macOS." >&2
    exit 1
fi
profile=release
case "${1:-}" in
    --debug) profile=debug; cargo build --locked -j 2 -p statecraft ;;
    "") cargo build --locked --release -p statecraft ;;
    *) echo "Usage: $0 [--debug]" >&2; exit 2 ;;
esac
bundle="${STATECRAFT_BUNDLE_DIR:-$PWD/dist/StateCraft.app}"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
iconset="$(mktemp -d)/StateCraft.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/branding/statecraft-app.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    retina=$((size * 2))
    sips -z "$retina" "$retina" assets/branding/statecraft-app.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$bundle/Contents/Resources/StateCraft.icns"
rm -r "$(dirname "$iconset")"
# Ship redistribution notices and editable source for GSHHG-derived geography.
notices="$bundle/Contents/Resources/Licenses"
geography="$bundle/Contents/Resources/Geography"
mkdir -p "$notices" "$geography/scripts" "$geography/assets/world"
cp assets/fonts/*OFL.txt assets/fonts/*provenance.json assets/world/licenses/* "$notices/"
cp assets/kenney/License.txt "$notices/Kenney-industrial.txt"
cp assets/kenney/roads/License.txt "$notices/Kenney-roads.txt"
cp assets/kenney/source-archives.json "$notices/Kenney-source-archives.json"
cp assets/kenney-kit/models.json "$notices/Kenney-kit-models.json"
cp assets/art/manifest.json "$notices/StateCraft-art-provenance.json"
cp assets/world/ATTRIBUTION.md assets/world/credits.txt "$notices/"
cp assets/world/source-nations.geojson assets/world/earth.json assets/world/reference-labels.json assets/world/earth-terrain.jpg assets/world/earth-raster-provenance.json "$geography/assets/world/"
cp scripts/import-earth.py scripts/prepare-region.py scripts/geography-requirements.txt "$geography/scripts/"
# Keep the old executable inode intact if a campaign is currently running.
cp "target/$profile/statecraft" "$bundle/Contents/MacOS/statecraft.next"
mv -f "$bundle/Contents/MacOS/statecraft.next" "$bundle/Contents/MacOS/statecraft"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>StateCraft</string>
    <key>CFBundleDisplayName</key><string>StateCraft</string>
    <key>CFBundleIdentifier</key><string>games.statecraft.foundation</string>
    <key>CFBundleExecutable</key><string>statecraft</string>
    <key>CFBundleIconFile</key><string>StateCraft.icns</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>15.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.strategy-games</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$bundle"
# Finder shows the bundle directory date, even when only its contents changed.
touch -r "$bundle/Contents/MacOS/statecraft" "$bundle"
echo "Built $bundle ($profile, $(uname -m))"
echo "Launch: open '$bundle'"
