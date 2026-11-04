#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then
    echo "The application bundle requires macOS." >&2
    exit 1
fi
profile=release
case "${1:-}" in
    --debug) profile=debug; cargo build --locked -p statecraft ;;
    "") cargo build --locked --release -p statecraft ;;
    *) echo "Usage: $0 [--debug]" >&2; exit 2 ;;
esac
bundle="$PWD/dist/StateCraft.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
# Ship redistribution notices and editable source for GSHHG-derived geography.
notices="$bundle/Contents/Resources/Licenses"
geography="$bundle/Contents/Resources/Geography"
mkdir -p "$notices" "$geography/scripts" "$geography/assets/world"
cp assets/fonts/*OFL.txt assets/fonts/*provenance.json assets/world/licenses/* "$notices/"
cp assets/kenney/License.txt "$notices/Kenney-industrial.txt"
cp assets/kenney/roads/License.txt "$notices/Kenney-roads.txt"
cp assets/kenney/source-archives.json "$notices/Kenney-source-archives.json"
cp assets/world/ATTRIBUTION.md assets/world/credits.txt "$notices/"
cp assets/world/source-nations.geojson assets/world/earth.json assets/world/reference-labels.json assets/world/earth-terrain.jpg assets/world/earth-raster-provenance.json "$geography/assets/world/"
cp scripts/import-earth.py scripts/prepare-region.py scripts/geography-requirements.txt "$geography/scripts/"
cp "target/$profile/statecraft" "$bundle/Contents/MacOS/statecraft"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>StateCraft</string>
    <key>CFBundleDisplayName</key><string>StateCraft</string>
    <key>CFBundleIdentifier</key><string>games.statecraft.foundation</string>
    <key>CFBundleExecutable</key><string>statecraft</string>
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
echo "Built $bundle ($profile, $(uname -m))"
echo "Launch: open '$bundle'"
