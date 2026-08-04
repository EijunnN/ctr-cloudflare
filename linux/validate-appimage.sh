#!/usr/bin/env bash
set -euo pipefail

appimage="${1:?Uso: validate-appimage.sh ARCHIVO.AppImage}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cp "$appimage" "$work/ctr.AppImage"
chmod +x "$work/ctr.AppImage"
cd "$work"
./ctr.AppImage --appimage-extract >/dev/null
file squashfs-root/usr/bin/CTR-Online

python3 - <<'PY'
import pathlib
import struct

launcher = pathlib.Path("squashfs-root/usr/bin/CTR-Online").read_bytes()
assert launcher[-16:-8] == b"CTRPKG01", "no se encontró el paquete incrustado"
length = struct.unpack("<Q", launcher[-8:])[0]
pathlib.Path("payload.zip").write_bytes(launcher[-16 - length:-16])
print(f"payload_bytes={length}")
PY

mkdir payload
unzip -q payload.zip -d payload
file payload/emulator/usr/bin/ctr-host
file payload/emulator/usr/bin/ctr-guest
printf 'host_mode=%s\n' "$(stat -c %a payload/emulator/usr/bin/ctr-host)"
test -x payload/emulator/usr/bin/ctr-host
test -x payload/emulator/usr/bin/ctr-guest
test -f payload/emulator/usr/bin/bios/scph5501.bin
echo BIOS_OK
test -f payload/game/ctr-60fps.cue
test -f payload/game/ctr-60fps.bin
echo GAME_OK

ldd_output="$(LD_LIBRARY_PATH="$work/payload/emulator/usr/lib" ldd payload/emulator/usr/bin/ctr-host || true)"
printf '%s\n' "$ldd_output" | grep 'not found' || true
missing="$(printf '%s\n' "$ldd_output" | grep -c 'not found' || true)"
echo "missing_libs=$missing"
test "$missing" -eq 0
