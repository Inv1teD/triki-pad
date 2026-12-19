#!/bin/bash
set -euo pipefail
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
target="aarch64-apple-darwin"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/app}"
app="$root/dist/Triki Pad.app"
version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"

cd "$root"
cargo build --release --target "$target" -p triki-pad

[ -f "$here/TrikiPad.icns" ] || "$here/make-icns.sh"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$CARGO_TARGET_DIR/$target/release/triki-pad" "$app/Contents/MacOS/Triki Pad"
cp "$here/TrikiPad.icns" "$app/Contents/Resources/TrikiPad.icns"
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" >/dev/null

# Якщо ключниця питає пароль через вікно, codesign зависає: даємо йому хвилину.
sign() {
  codesign --force --deep "$@" "$app" &
  local pid=$! waited=0
  while kill -0 "$pid" 2>/dev/null; do
    if [ "$waited" -ge 60 ]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; return 124; fi
    sleep 1; waited=$((waited + 1))
  done
  wait "$pid"
}

identities="$(security find-identity -v -p codesigning || true)"
developer_id="$(printf '%s\n' "$identities" | sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' | head -1)"
development="$(printf '%s\n' "$identities" | sed -n 's/.*"\(Apple Development:[^"]*\)".*/\1/p' | head -1)"

signed=""
if [ -n "$developer_id" ] && sign --sign "$developer_id" --options runtime --timestamp; then
  signed="$developer_id"
  zip="$root/dist/Triki Pad.zip"
  ditto -c -k --keepParent "$app" "$zip"
  echo "Notarize with:"
  echo "  xcrun notarytool submit \"$zip\" --keychain-profile <profile> --wait"
  echo "  xcrun stapler staple \"$app\""
elif [ -n "$development" ] && sign --sign "$development"; then
  signed="$development"
fi
if [ -z "$signed" ]; then
  sign --sign - || { echo "codesign failed" >&2; exit 1; }
  signed="ad-hoc"
fi
codesign --verify --deep --strict "$app"
echo "Built: $app"
echo "Signed with: $signed"
