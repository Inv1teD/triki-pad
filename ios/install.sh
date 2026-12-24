#!/bin/bash
# Usage: [TEAM=XXXXXXXXXX] ./install.sh [device name, identifier or UDID]
set -euo pipefail
cd "$(dirname "$0")"

fail() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }

team=${TEAM:-}
if [[ -z $team && -f Local.xcconfig ]]; then
  team=$(sed -nE 's/^[[:space:]]*DEVELOPMENT_TEAM[[:space:]]*=[[:space:]]*([A-Z0-9]+).*/\1/p' Local.xcconfig | tail -n 1)
fi
if [[ -z $team ]]; then
  certificates=$(security find-certificate -a -c "Apple Development" -p 2>/dev/null || true)
  team=$(awk -v q="'" '/BEGIN CERT/{c="openssl x509 -noout -subject -nameopt multiline 2>/dev/null"} c{print | c} /END CERT/{close(c); c=""}' <<<"$certificates" |
    sed -nE 's/^ *organizationalUnitName *= *//p' | sort -u)
  [[ -n $team ]] || fail "no team id. Add your Apple ID in Xcode > Settings > Accounts, or run with TEAM=XXXXXXXXXX."
  [[ $team != *$'\n'* ]] || fail "several teams in the keychain (${team//$'\n'/, }). Pick one with TEAM=XXXXXXXXXX."
fi

list=$(mktemp)
trap 'rm -f "$list"' EXIT
xcrun devicectl list devices --json-output "$list" >/dev/null || fail "devicectl could not list devices."

phones=$(jq -r --arg want "${1:-}" '
  .result.devices[]
  | select(.hardwareProperties.deviceType == "iPhone" and .hardwareProperties.reality == "physical")
  | select(if $want == ""
      then .connectionProperties.pairingState == "paired" and .connectionProperties.tunnelState != "unavailable"
      else [.identifier, .hardwareProperties.udid, .deviceProperties.name] | index($want) != null
      end)
  | [.hardwareProperties.udid, .deviceProperties.name] | @tsv' "$list")

[[ -n $phones ]] || fail "no matching iPhone. Connect it, unlock it, tap Trust, and turn on Developer Mode (Settings > Privacy & Security)."
[[ $phones != *$'\n'* ]] || fail "several iPhones found, pass one as an argument:"$'\n'"$phones"
udid=${phones%%$'\t'*}

xcodebuild build -quiet -project TrikiPad.xcodeproj -scheme TrikiPad -configuration Release \
  -destination "platform=iOS,id=$udid" -derivedDataPath build/device \
  -allowProvisioningUpdates DEVELOPMENT_TEAM="$team" ||
  fail "build failed, see the errors above."

xcrun devicectl device install app --device "$udid" build/device/Build/Products/Release-iphoneos/TrikiPad.app ||
  fail "install failed. Is the iPhone unlocked?"
xcrun devicectl device process launch --device "$udid" --terminate-existing app.trikipad.phone ||
  fail "installed, but it did not start. Unlock the iPhone; on first install trust the developer in Settings > General > VPN & Device Management."
