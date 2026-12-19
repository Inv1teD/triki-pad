#!/bin/bash
# Збирає TrikiPad.icns з rust/assets/icon.ico (найбільший PNG там 256 px).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
python3 - "$here/../../assets/icon.ico" "$work" <<'PY'
import struct, sys
data = open(sys.argv[1], "rb").read()
for i in range(struct.unpack("<H", data[4:6])[0]):
    w, h, _, _, _, _, size, off = struct.unpack("<BBBBHHII", data[6 + 16 * i:22 + 16 * i])
    open(f"{sys.argv[2]}/{w or 256}.png", "wb").write(data[off:off + size])
PY
set="$work/TrikiPad.iconset"
mkdir "$set"
cp "$work/16.png" "$set/icon_16x16.png"
cp "$work/32.png" "$set/icon_16x16@2x.png"
cp "$work/32.png" "$set/icon_32x32.png"
cp "$work/64.png" "$set/icon_32x32@2x.png"
cp "$work/128.png" "$set/icon_128x128.png"
cp "$work/256.png" "$set/icon_128x128@2x.png"
cp "$work/256.png" "$set/icon_256x256.png"
iconutil -c icns "$set" -o "$here/TrikiPad.icns"
