#!/bin/bash
# Builds RePixel for this Mac's processor and packages it for download:
#
#   packaging/macos/package.sh
#
# makes, in dist/release/ (or $DIST), where every system's packages go:
#   RePixel.app                        the app itself (what goes in Applications)
#   RePixel-<version>-<arch>.dmg       a disk image holding RePixel.app and a link to Applications
#
# The app is signed ad hoc (no Apple account needed), so people who download it confirm it once in
# System Settings → Privacy & Security → Open Anyway. With an Apple Developer ID certificate in the
# keychain, REPIXEL_SIGN_IDENTITY="Developer ID Application: Name (TEAMID)" signs with it instead, ready to
# be notarised (notarising is not done here).
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

name="RePixel"
executable="repixel"
bundle_id="io.github.juansebsol.repixel"
identity="${REPIXEL_SIGN_IDENTITY:--}"

pkgid="$(cargo pkgid -p repixel)"
version="${pkgid##*[#@]}"
arch="$(uname -m)"
dist="${DIST:-$root/dist/release}"
app="$dist/$name.app"
dmg="$dist/$name-$version-$arch.dmg"
stage="$dist/dmg"

echo "Building $name $version for ${arch}…"
cargo build --release --locked -p repixel

rm -rf "$app" "$dmg" "$stage"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "target/release/$executable" "$app/Contents/MacOS/$executable"

# The icon: every size macOS asks for, from the 1024 px icon (`cargo xtask icon` makes it from a picture).
iconset="$dist/$name.iconset"
rm -rf "$iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -s format png -z "$size" "$size" assets/app-icon/repixel-1024.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -s format png -z "$double" "$double" assets/app-icon/repixel-1024.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/$name.icns"
rm -rf "$iconset"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>$bundle_id</string>
  <key>CFBundleExecutable</key><string>$executable</string>
  <key>CFBundleIconFile</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.photography</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT OR Apache-2.0</string>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"

if [ "$identity" = "-" ]; then
  codesign --force --sign - "$app"
else
  codesign --force --sign "$identity" --options runtime --timestamp "$app"
fi
codesign --verify --strict "$app"

mkdir -p "$stage"
ditto "$app" "$stage/$name.app"
ln -s /Applications "$stage/Applications"
# `diskutil image` replaces `hdiutil create` on newer macOS; older systems only have the latter.
if diskutil image create from --help >/dev/null 2>&1; then
  diskutil image create from --format UDZO --volumeName "$name" "$stage" "$dmg" >/dev/null
else
  hdiutil create -quiet -volname "$name" -srcfolder "$stage" -format UDZO -ov "$dmg"
fi
rm -rf "$stage"
if [ "$identity" != "-" ]; then
  codesign --force --sign "$identity" --timestamp "$dmg"
fi

printf '\nMade %s\n' "$dmg"
