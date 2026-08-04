#!/usr/bin/env bash
set -euo pipefail

TOOLS=/work/tools
EMULATOR_APPDIR=/work/emulator.AppDir
LAUNCHER_APPDIR=/work/launcher.AppDir
PAYLOAD_ROOT=/work/payload
OUTPUT=/work/output
mkdir -p "$TOOLS" "$EMULATOR_APPDIR/usr/bin" "$PAYLOAD_ROOT/emulator" "$PAYLOAD_ROOT/game" "$OUTPUT"

wget -q -O "$TOOLS/linuxdeploy" \
  https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
wget -q -O "$TOOLS/linuxdeploy-plugin-qt-x86_64.AppImage" \
  https://github.com/linuxdeploy/linuxdeploy-plugin-qt/releases/download/continuous/linuxdeploy-plugin-qt-x86_64.AppImage
chmod +x "$TOOLS/linuxdeploy" "$TOOLS/linuxdeploy-plugin-qt-x86_64.AppImage"
export PATH="$TOOLS:$PATH"
export APPIMAGE_EXTRACT_AND_RUN=1
export QMAKE=/usr/bin/qmake6

cp -a /work/duckstation-build/bin/. "$EMULATOR_APPDIR/usr/bin/"
cp /work/duckstation/bin/x64/settings.ini "$EMULATOR_APPDIR/usr/bin/settings.ini"
sed -i 's/^Renderer = D3D11$/Renderer = OpenGL/' "$EMULATOR_APPDIR/usr/bin/settings.ini"
cp /work/duckstation/bin/x64/portable.txt "$EMULATOR_APPDIR/usr/bin/portable.txt"
cp -a /work/duckstation/bin/x64/bios "$EMULATOR_APPDIR/usr/bin/bios"
if [ -d /work/duckstation/bin/x64/gamesettings ]; then
  cp -a /work/duckstation/bin/x64/gamesettings "$EMULATOR_APPDIR/usr/bin/gamesettings"
fi

"$TOOLS/linuxdeploy" --appdir "$EMULATOR_APPDIR" \
  --executable "$EMULATOR_APPDIR/usr/bin/duckstation-qt" --plugin qt
mv "$EMULATOR_APPDIR/usr/bin/duckstation-qt" "$EMULATOR_APPDIR/usr/bin/ctr-host"
cp "$EMULATOR_APPDIR/usr/bin/ctr-host" "$EMULATOR_APPDIR/usr/bin/ctr-guest"

cp -a "$EMULATOR_APPDIR/." "$PAYLOAD_ROOT/emulator/"
cp /work/game/ctr-60fps.bin /work/game/ctr-60fps.cue "$PAYLOAD_ROOT/game/"
(cd "$PAYLOAD_ROOT" && zip -q -r -9 /work/ctr-payload-linux.zip emulator game)

cp /work/client/target/release/CTR-Online /work/CTR-Online
chmod +x /work/CTR-Online

"$TOOLS/linuxdeploy" --appdir "$LAUNCHER_APPDIR" \
  --executable /work/CTR-Online \
  --desktop-file /work/linux/ctr-online.desktop \
  --icon-file /work/linux/ctr-online.svg

cat /work/ctr-payload-linux.zip >> "$LAUNCHER_APPDIR/usr/bin/CTR-Online"
printf 'CTRPKG01' >> "$LAUNCHER_APPDIR/usr/bin/CTR-Online"
python3 -c 'import os,struct; p="/work/ctr-payload-linux.zip"; open("/work/launcher.AppDir/usr/bin/CTR-Online","ab").write(struct.pack("<Q",os.path.getsize(p)))'

wget -q -O "$TOOLS/appimagetool" \
  https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x "$TOOLS/appimagetool"
ARCH=x86_64 "$TOOLS/appimagetool" "$LAUNCHER_APPDIR" "$OUTPUT/CTR-Online-Linux-x86_64.AppImage"
chmod +x "$OUTPUT/CTR-Online-Linux-x86_64.AppImage"
