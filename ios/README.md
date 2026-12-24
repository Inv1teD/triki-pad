# Triki Pad for iPhone

Stands in for the Triki bottle cap: the iPhone is a Bluetooth LE peripheral that speaks the cap's protocol.
Press anywhere on the screen to press the cap's button, and move or turn the phone as you would the cap.
It works only while the app is on screen.

## Trackpad mode

With Triki Pad on the computer connected, tap **Trackpad** under the dial (or double tap, if the computer is set up
for it) and the phone becomes a trackpad. The button appears only when the desktop app supports this.

| Gesture | Result |
|---|---|
| Slide one finger | move the pointer |
| Tap | left click (twice for a double click) |
| Tap, then touch again and move or hold | drag |
| Two-finger tap | right click |
| Slide two fingers | scroll |

Leave with **Done** in the top corner.

## Install

Needs a Mac with Xcode, your Apple ID added in Xcode, and an iPhone (iOS 17 or later) with Developer Mode on.

```sh
./install.sh                 # the only connected iPhone
./install.sh "My iPhone"     # or a name, identifier or UDID
```

The team id comes from `TEAM=…`, from `Local.xcconfig` (`DEVELOPMENT_TEAM = XXXXXXXXXX`, not committed),
or from the "Apple Development" certificate in the keychain.
Then allow Bluetooth on the phone and start Triki Pad on the computer.

## Orientation

The trackpad follows the phone in all four directions, also when it lies flat or rotation is locked in iOS:
the gyro tracks turns on the table, gravity decides when the phone is held. The button next to Done turns it by hand.

## Protocol

Advertised name `Triki`, one primary service `7B1D0001-5452-494B-4950-484F4E450001`.

| Characteristic | Access | Content |
|---|---|---|
| `6E400003-B5A3-F393-E0A9-E50E24DCCA9E` (TX) | notify | motion packets, touch packets, key reply |
| `6E400002-B5A3-F393-E0A9-E50E24DCCA9E` (RX) | write, write without response | `20 10` start, `20 00` stop, `21 01` / `21 00` trackpad on / off, `22` + 16 bytes challenge, `25 01` / `25 00` show / hide the code |
| `7B1D0002-5452-494B-4950-484F4E450001` | read | battery, one byte 0 to 100, empty if unknown |

A motion packet is 14 bytes, 52 per second. One notification holds one or more whole packets, and may mix
motion and touch packets. In trackpad mode the motion packets go on with the button bit at 0.

| Bytes | Content |
|---|---|
| 0 | `0x22` |
| 1 | flags, bit 0 is the button |
| 2..7 | gyro x, y, z, little-endian Int16, 0.07 deg/s per unit |
| 8..13 | accel x, y, z, little-endian Int16, 1/2048 g per unit, +1 g on z when lying screen up |

Touch packets are 8 bytes: `23`, kind, `t`, `a`, `b`. `t` is the touch time in ms (UInt16, wrapping);
`a` and `b` are Int16; all little-endian. The phone sends none until the desktop has written a `21 xx` command
in this connection (it sends `21 00` right after start). Apart from kind 5 with `a = 1`, they are sent only in
trackpad mode. A new subscription or start, a disconnect or the app going to the background returns to normal mode.

| Kind | Meaning | a, b |
|---|---|---|
| 1 | move | dx, dy in 0.005 mm, x right, y down |
| 2 | scroll | the same, mean of two fingers |
| 3 | scroll end | a = 1 if cancelled |
| 4 | button | a: 0 left, 1 right; b: 0 up, 1 down, 2 down that starts a drag |
| 5 | request from the phone | a = 1 enter, a = 0 leave |
| 6 | a finger touched the surface | 0, 0 |

## Pairing

The desktop approves a phone's key once, so that another device nearby can't pose as it and drive the pointer.
The phone creates a Curve25519 signing key on first use and keeps it in its Keychain, on that device only.

| Message | Content |
|---|---|
| challenge (RX) | `22`, 16 random bytes; sent after `21 00` on every connection |
| reply (TX) | 97 bytes: `24`, public key (32), Ed25519 signature (64) over `triki-pad-v1` + challenge |
| code | first 4 bytes of SHA-256(public key + challenge) as a big-endian UInt32, mod 1000000, 6 digits |

The reply is never split over notifications; a link whose maximum notification is under 97 bytes gets none.

## Tests

```sh
xcodebuild test -project TrikiPad.xcodeproj -scheme TrikiPad \
  -destination "platform=iOS Simulator,name=iPhone 17 Pro Max" -derivedDataPath build/test
```

Debug builds accept `-demo waiting|connected|pressed|denied|trackpad|trackpad1|trackpad2|code` to show a state in the simulator.
