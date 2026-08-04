#!/usr/bin/env bash
set -euo pipefail

appimage="${1:?Uso: smoke-appimage.sh ARCHIVO.AppImage}"
bash "$(dirname "$0")/validate-appimage.sh" "$appimage"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp "$appimage" "$work/ctr.AppImage"
chmod +x "$work/ctr.AppImage"

set +e
APPIMAGE_EXTRACT_AND_RUN=1 timeout 8s xvfb-run -a "$work/ctr.AppImage" >"$work/launch.log" 2>&1
status=$?
set -e
cat "$work/launch.log"
echo "launch_status=$status"
# 124 means the GUI stayed alive until the deliberate timeout.
test "$status" -eq 124
