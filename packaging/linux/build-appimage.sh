#!/usr/bin/env bash
# Builds dist/isolix-linux.AppImage: one file that runs on most x86-64 distributions.
# Run on Linux from the repository root. Build on the oldest supported system
# (CI uses Ubuntu 22.04): the AppImage needs a glibc at least as recent as the build's.
set -euo pipefail

tool_version=1.9.1
tool_sha256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0

cargo build --release --locked

appdir=dist/AppDir
rm -rf "$appdir" dist/isolix-linux.AppImage
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" \
  "$appdir/usr/share/mime/packages" \
  "$appdir/usr/share/icons/hicolor/256x256/apps" "$appdir/usr/share/licenses/isolix"
install -m 755 target/release/isolix "$appdir/usr/bin/isolix"
cp packaging/linux/isolix.desktop "$appdir/isolix.desktop"
cp packaging/linux/isolix.desktop "$appdir/usr/share/applications/"
cp assets/icon/isolix.png "$appdir/isolix.png"
cp assets/icon/isolix.png "$appdir/usr/share/icons/hicolor/256x256/apps/"
cp packaging/linux/isolix.xml "$appdir/usr/share/mime/packages/"
cp LICENSE "$appdir/usr/share/licenses/isolix/"
cp assets/fonts/OFL-*.txt "$appdir/usr/share/licenses/isolix/"
ln -s usr/bin/isolix "$appdir/AppRun"

tool="dist/appimagetool-$tool_version.AppImage"
if [ ! -f "$tool" ]; then
  curl -fsSL -o "$tool" \
    "https://github.com/AppImage/appimagetool/releases/download/$tool_version/appimagetool-x86_64.AppImage"
fi
echo "$tool_sha256  $tool" | sha256sum --check
chmod +x "$tool"
# Extract-and-run: no FUSE needed on the build machine.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$tool" --no-appstream "$appdir" dist/isolix-linux.AppImage
echo "dist/isolix-linux.AppImage"
