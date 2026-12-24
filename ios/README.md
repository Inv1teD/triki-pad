# Triki Pad for iPhone

Stands in for the Triki bottle cap: the iPhone is a Bluetooth LE peripheral that speaks the cap's protocol.
Press anywhere on the screen to press the cap's button, and move or turn the phone as you would the cap.
It works only while the app is on screen.

## Trackpad mode

Once the computer and the phone have approved each other, tap **Trackpad** under the dial (or double tap, if the
computer is set up for it) and the phone becomes a trackpad.

| Gesture | Result |
|---|---|
| Slide one finger | move the pointer |
| Tap | left click (twice for a double click) |
| Tap, then touch again and move or hold | drag |
| Hold one finger still for half a second | press and keep the left button; move to drag |
| Two-finger tap | right click |
| Slide two fingers | scroll |
| Three fingers (or more) up / down | Mission Control / app windows |
| Three fingers left / right | switch desktops |
| Pinch / spread three fingers | Apps / show desktop |
| Two fingers in from the right edge | Notification Center |

The **?** button lists the gestures. Leave with **Done** in the top corner.

## Install

Needs a Mac with Xcode, your Apple ID added in Xcode, and an iPhone (iOS 17 or later) with Developer Mode on.

```sh
./install.sh                 # the only connected iPhone
./install.sh "My iPhone"     # or a name, identifier or UDID
```

The team id comes from `TEAM=…`, from `Local.xcconfig` (`DEVELOPMENT_TEAM = XXXXXXXXXX`, not committed),
or from the "Apple Development" certificate in the keychain.
Then allow Bluetooth on the phone and start Triki Pad on the computer. The first time, both screens show a
six-digit code: check that they match and allow it on both.

## Orientation

The trackpad follows the phone in all four directions, also when it lies flat or rotation is locked in iOS:
the gyro tracks turns on the table, gravity decides when the phone is held. The button next to Done turns it by hand.

## Protocol

Advertised name `Triki`, one primary service `7B1D0001-5452-494B-4950-484F4E450001`.

| Characteristic | Access | Content |
|---|---|---|
| `6E400003-B5A3-F393-E0A9-E50E24DCCA9E` (TX) | notify | handshake messages, then sealed frames |
| `6E400002-B5A3-F393-E0A9-E50E24DCCA9E` (RX) | write, write without response | the same, from the computer |
| `7B1D0002-5452-494B-4950-484F4E450001` | read | battery, one byte 0 to 100, empty if unknown |

One message per notification or write. The phone sends nothing but the handshake until it completes, and streams
only to a computer approved on the phone.

### Handshake

`P` and `C` are the Ed25519 identities of the phone and the computer, `ep` and `ec` new X25519 keys for each
connection, `np` and `nd` 16 random bytes.

| Step | Message | Bytes |
|---|---|---|
| 1, computer | `30 01`, `C`, `ec` | 66 |
| 2, phone | `31`, SHA256(`"triki-pad-v2 commit"`, `P`, `ep`, `np`) | 33 |
| 3, computer | `32`, `nd` | 17 |
| 4, phone | `33`, `P`, `ep`, `np`, sigP | 145 |
| 5, computer | `34`, sigC | 65 |

`T` = SHA256(`"triki-pad-v2"`, `C`, `ec`, `nd`, `P`, `ep`, `np`).
sigP = Ed25519(`P`, `"triki-pad-v2 phone"` + `T`), sigC = Ed25519(`C`, `"triki-pad-v2 computer"` + `T`).
Keys: HKDF-SHA256(ikm = X25519, salt = `T`, info = `"triki-pad-v2 keys"`, 64 bytes); the first 32 are
phone to computer, the last 32 computer to phone. An all-zero shared secret is refused.
Code: first 4 bytes of SHA256(`"triki-pad-v2 code"`, `T`), big-endian, mod 1000000, six digits.

The phone takes one message 1 per subscription, in this order. Anything unexpected ends the handshake until the
next subscription. Once message 1 has arrived no other computer can take its place; a handshake that isn't
finished in 10 s is dropped. Cancelling the card of an already known computer forgets it. A first write of `20 10` or `22 ...` is an old desktop app: the phone asks to update it.
The link's maximum notification must be at least 145 bytes.

### Sealed frames

`40`, counter (UInt32 LE), ChaCha20-Poly1305 ciphertext, tag (16). Nonce: 4 zero bytes and the counter as
UInt64 LE. AAD: the first 5 bytes. Each direction starts at 0 and must strictly increase; a frame that fails or
repeats ends the session.

| Computer to phone | Meaning |
|---|---|
| `20 10` / `20 00` | start / stop the stream |
| `21 01` / `21 00` | trackpad on / off |
| `26 01` / `26 00` | the phone is approved on the computer / not yet |

Phone to computer a frame holds one or more whole packets, motion (`22`, 14 bytes) and touch (`23`, 8 bytes)
mixed, or `27 01` / `27 00` alone (the user approved / refused this computer on the phone).

### Motion packets

52 per second. In trackpad mode they go on with the button bit at 0.

| Bytes | Content |
|---|---|
| 0 | `0x22` |
| 1 | flags, bit 0 is the button |
| 2..7 | gyro x, y, z, little-endian Int16, 0.07 deg/s per unit |
| 8..13 | accel x, y, z, little-endian Int16, 1/2048 g per unit, +1 g on z when lying screen up |

### Touch packets

`23`, kind, `t`, `a`, `b`. `t` is the touch time in ms (UInt16, wrapping); `a` and `b` are Int16; all
little-endian. Apart from kind 5 with `a = 1`, they are sent only in trackpad mode. A new subscription or start,
a disconnect or the app going to the background returns to normal mode.

| Kind | Meaning | a, b |
|---|---|---|
| 1 | move | dx, dy in 0.005 mm, x right, y down |
| 2 | scroll | the same, mean of two fingers |
| 3 | scroll end | a = 1 if cancelled |
| 4 | button | a: 0 left, 1 right; b: 0 up, 1 down, 2 down that starts a drag |
| 5 | request from the phone | a = 1 enter, a = 0 leave |
| 6 | a finger touched the surface | 0, 0 |
| 7 | swipe with three or more fingers | a: travel since the previous kind 7 in 0.005 mm (right, up, spreading positive); b: 1 horizontal, 2 vertical, 3 pinch |
| 8 | swipe end, once per started swipe | a: 0 lifted, 1 cancelled; b: the axis |
| 9 | two fingers in from the right edge | 1, 0 |



## Tests

```sh
xcodebuild test -project TrikiPad.xcodeproj -scheme TrikiPad \
  -destination "platform=iOS Simulator,name=iPhone 17 Pro Max" -derivedDataPath build/test
```

Debug builds accept `-demo waiting|connected|pressed|denied|trackpad|trackpad1|trackpad2|trackpad-help|code|code-wait|outdated|bluetooth-error` to show a state in the simulator.
