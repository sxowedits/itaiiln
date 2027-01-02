#!/bin/sh
# Builds dist/Glide.app and dist/Glide.dmg. Needs a Mac with Rust (https://rustup.rs) and Apple's command line tools
# (xcode-select --install). For both kinds of Mac in one app: sh build.sh universal
set -eu
cd "$(dirname "$0")"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=13.0
app=dist/Glide.app
rm -rf dist
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" dist/icon.iconset

if [ "${1:-}" = universal ]; then
    for cpu in aarch64 x86_64; do
        rustup target add "$cpu-apple-darwin"
        cargo build --release --locked --target "$cpu-apple-darwin"
    done
    lipo -create -output "$app/Contents/MacOS/Glide" target/aarch64-apple-darwin/release/Glide target/x86_64-apple-darwin/release/Glide
else
    cargo build --release --locked
    cp target/release/Glide "$app/Contents/MacOS/Glide"
fi

for size in 16 32 128 256 512; do
    sips -z $size $size assets/icon.png --out dist/icon.iconset/icon_${size}x$size.png >/dev/null
    sips -z $((size * 2)) $((size * 2)) assets/icon.png --out dist/icon.iconset/icon_${size}x$size@2x.png >/dev/null
done
iconutil -c icns dist/icon.iconset -o "$app/Contents/Resources/Glide.icns"
rm -r dist/icon.iconset
cp LICENSE assets/Onest-OFL.txt "$app/Contents/Resources/"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.glide-mac</string>
<key>CFBundleName</key><string>Glide</string>
<key>CFBundleExecutable</key><string>Glide</string>
<key>CFBundleIconFile</key><string>Glide</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict></plist>
PLIST

# "-" signs it for this Mac only. With an Apple developer certificate, name it in SIGN_AS
codesign --force --options runtime --sign "${SIGN_AS:--}" "$app"
codesign --verify --strict "$app"

mkdir dist/dmg
cp -R "$app" dist/dmg/
ln -s /Applications dist/dmg/Applications
hdiutil create -quiet -volname Glide -srcfolder dist/dmg -format UDZO dist/Glide.dmg
rm -r dist/dmg
echo "Done: $app and dist/Glide.dmg"
