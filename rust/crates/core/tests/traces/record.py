"""Записує еталонні траси з Python-коду (python/src/) у *.jsonl: Rust-тести програють їх і порівнюють точно.

Запуск: python3 rust/crates/core/tests/traces/record.py
"""
import json
import math
import random
import struct
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
sys.path.insert(0, str(ROOT / "python" / "src"))

import actions  # noqa: E402
import app  # noqa: E402
import mouse  # noqa: E402
from gestures import DT, GESTURES, RATE, Frame, FrameParser, Recognizer  # noqa: E402


def dump(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":"))


def write(name, rows):
    with open(HERE / f"{name}.jsonl", "w", encoding="utf-8") as f:
        for row in rows:
            f.write(dump(row) + "\n")
    print(name, len(rows))



def math_rows():
    rng = random.Random(1)
    rows = []
    for i in range(1500):
        scale = rng.choice([1e-300, 1e-8, 1e-3, 1.0, 1.0, 1.0, 50.0, 1e6, 1e150])
        n = rng.choice([2, 3, 3, 3])
        v = [rng.uniform(-1, 1) * scale * rng.choice([1, 1, 0.001, 1000]) for _ in range(n)]
        if i % 7 == 0:
            v = [round(x, 2) for x in v]
        rows.append(["hypot", v, math.hypot(*v)])
        w = [rng.uniform(-1, 1) * scale for _ in range(n)]
        if n == 3:
            rows.append(["dist", v, w, math.dist(v, w)])
    rows.append(["hypot", [0.0, 0.0, 0.0], 0.0])
    rows.append(["hypot", [0.0, 0.0, 1.0], 1.0])
    rows.append(["hypot", [3.0, 4.0], 5.0])
    return rows



class Script:
    def __init__(self):
        self.frames = []

    def play(self, seconds, gz=0.0, z=1.0, button=False, gyro=None, accel=None):
        g = gyro or (0, 0, gz)
        a = accel or (0, 0, z)
        for _ in range(round(seconds * RATE)):
            self.frames.append([float(g[0]), float(g[1]), float(g[2]), float(a[0]), float(a[1]), float(a[2]), int(button)])
        return self


def s0():
    return Script().play(0.5)


REAL_SHAKE = [2.3, 3.5, 3.8, 2.8, 3.9, 7.4, 11.0, 7.0, 2.6, 2.1, 2.9, 4.4, 5.2, 4.8, 3.2, 2.6, 5.3, 11.6,
              10.2, 5.0, 4.4, 5.9, 8.3, 7.6, 4.6, 3.1, 3.7, 6.9, 12.9, 10.1, 4.6, 3.6, 4.3, 6.9, 7.8, 5.7,
              3.2, 2.8, 4.9, 10.0, 11.3, 6.2, 4.1, 4.1, 6.3, 7.2, 4.9, 2.9, 2.0, 2.1, 3.2, 5.4, 8.2, 8.1,
              4.4, 2.3]
KNOCK = (0.35, 0.2, 1.55)


def knock(s, button=False):
    return s.play(DT, accel=KNOCK, button=button).play(DT, accel=(0.1, 0, 0.8), button=button)


def scripted():
    out = {}
    out["click_quick"] = s0().play(0.1, button=True).play(0.02)
    out["click_slow"] = s0().play(1.5, button=True).play(0.1)
    for n in (1, 2, 3, 4):
        s = s0()
        for _ in range(n):
            s.play(0.1, button=True).play(0.1)
        out[f"series_{n}"] = s.play(1)
    out["series_slow_gap"] = s0().play(0.1, button=True).play(0.5).play(0.1, button=True).play(1)
    out["hold_1_5"] = s0().play(1.5, button=True).play(0.5)
    out["hold_exact"] = s0().play(1.0, button=True).play(0.5)
    out["toggle_3_2"] = s0().play(3.2, button=True).play(1)
    out["toggle_5"] = s0().play(5, button=True).play(1)
    out["ptt"] = s0().play(1, button=True).play(1)
    out["click_hold_click"] = s0().play(0.1, button=True).play(0.1).play(1.4, button=True).play(0.3).play(0.1, button=True).play(1)
    for gz in (-92, 92, -20, 20, -300, 300, -14.9, 15.1, -45.5):
        out[f"rot_{gz}"] = s0().play(1, gz=gz).play(0.3)
    out["rot_then_reverse"] = s0().play(0.5, gz=-100).play(0.5, gz=100).play(0.5, gz=-80)
    out["rot_pause_rot"] = s0().play(0.3, gz=-100).play(0.4, gz=2).play(0.3, gz=-100)
    out["rot_face_down"] = s0().play(1, z=-1).play(1, z=-1, gz=92).play(0.5, z=-1)
    out["rot_with_button"] = s0().play(0.3, gz=-100, button=True).play(1)
    out["rot_with_button_left"] = s0().play(0.3, gz=100, button=True).play(0.5, gz=-120, button=True).play(1)
    out["rot_button_mid"] = s0().play(0.5, gz=-100).play(0.4, gz=-100, button=True).play(0.5, gz=-100).play(1)
    out["drift"] = s0().play(10, gz=3)
    s = s0()
    for _ in range(20):
        s.play(0.1, gz=90).play(0.5)
    out["tiny_moves"] = s
    s = s0()
    for z in (-1, 1, -1, 1):
        s.play(0.3, gyro=(600, 0, 50), accel=(0, 1, 0)).play(1, z=z)
    out["flips"] = s
    out["flip_slow"] = s0().play(1, z=-1).play(1, z=1).play(0.2, z=-1).play(0.2, z=1).play(1, z=-1)
    out["flip_calibrated"] = s0().play(1, z=-1).play(1, z=1)
    s = s0()
    for _ in range(5):
        s.play(0.08, accel=(2.5, 0, 1), gz=300).play(0.08, accel=(0.3, 0, 1), gz=40)
    out["shake_scripted"] = s
    s = s0()
    for _ in range(2):
        for a in REAL_SHAKE:
            s.play(DT, accel=(0, 0, a))
        s.play(1.5)
    out["shake_real"] = s
    out["bump"] = s0().play(0.05, accel=(0, 0, 4)).play(1)
    out["shake_then_tap"] = knock(s0().play(0.5, accel=(2.5, 0, 1)).play(1)).play(0.5)
    out["tap"] = knock(s0()).play(0.5)
    s = s0()
    knock(s).play(0.2)
    knock(s).play(0.6)
    out["tap2"] = s
    out["tap_wait"] = knock(s0()).play(0.2).play(0.4)
    s = s0()
    knock(s).play(0.3)
    knock(s).play(0.3)
    knock(s).play(0.8)
    out["tap3"] = s
    s = s0()
    knock(s, button=True).play(0.1, button=True).play(0.5)
    out["tap_button"] = s
    out["tap_before_button"] = knock(s0()).play(0.1).play(0.1, button=True).play(0.5)
    s = s0()
    for i in range(30):
        s.play(DT, accel=(1.8 if i % 3 == 0 else -0.4, 0, 1))
    out["moving_shaking"] = s.play(1)
    s = s0()
    for i in range(20):
        s.play(DT, accel=(0.05 * i, 0.2, 1 + 0.03 * i), gyro=(80, 20, 0))
    out["carried"] = s.play(1)
    out["tap_soft"] = s0().play(DT, accel=(0.12, 0.05, 1.17)).play(0.5)
    out["tap_side"] = s0().play(DT, gyro=(150, -40, 30), accel=(0.03, 0, 1.02)).play(DT, gyro=(-60, 10, 0)).play(0.5)
    s = s0()
    for i in range(100):
        s.play(DT, accel=(0.02 * (i % 3 - 1), 0, 1 + 0.04 * (i % 2)), gyro=(3 * (i % 2), 0, 0))
    out["desk_vibration"] = s.play(0.5)
    out["rate"] = s0().play(0.2, gz=-90).play(0.1, gz=5)
    out["rot_tap"] = knock(s0().play(0.3, gz=-100)).play(0.5)
    return out


def noise_stream(rng, n, sigma_g, sigma_a, p_button):
    s = Script()
    button = False
    for _ in range(n):
        if rng.random() < p_button:
            button = not button
        s.frames.append([round(rng.gauss(0, sigma_g), 2), round(rng.gauss(0, sigma_g), 2), round(rng.gauss(0, sigma_g), 2),
                         round(rng.gauss(0, sigma_a), 3), round(rng.gauss(0, sigma_a), 3),
                         round(1 + rng.gauss(0, sigma_a), 3), int(button)])
    return s


def walk_stream(rng, n):
    s = Script()
    g = [0.0, 0.0, 0.0]
    a = [0.0, 0.0, 1.0]
    button = False
    for _ in range(n):
        for i in range(3):
            g[i] = max(-500, min(500, g[i] * 0.97 + rng.gauss(0, 25)))
            a[i] = max(-4, min(4, a[i] * 0.98 + (1 if i == 2 else 0) * 0.02 + rng.gauss(0, 0.06)))
        if rng.random() < 0.01:
            button = not button
        s.frames.append([round(x, 2) for x in g] + [round(x, 3) for x in a] + [int(button)])
    return s


def segment_stream(rng, n_segments):
    s = Script()
    for _ in range(n_segments):
        k = rng.choice(["rot", "rot", "click", "hold", "flip", "shake", "tap", "rest", "rotbutton", "still", "wobble"])
        if k == "rot":
            s.play(rng.uniform(0.1, 1.2), gz=rng.choice([-1, 1]) * rng.uniform(10, 250), z=rng.choice([1, 1, -1]))
        elif k == "click":
            s.play(rng.uniform(0.05, 0.3), button=True).play(rng.uniform(0.05, 0.5))
        elif k == "hold":
            s.play(rng.uniform(0.8, 3.6), button=True).play(rng.uniform(0.1, 0.6))
        elif k == "flip":
            s.play(0.3, gyro=(rng.uniform(300, 700), 0, rng.uniform(0, 80)), accel=(0, 1, 0)).play(rng.uniform(0.4, 1.2), z=rng.choice([-1, 1]))
        elif k == "shake":
            for _ in range(rng.randint(2, 6)):
                s.play(0.08, accel=(rng.uniform(1.5, 3), 0, 1), gz=rng.uniform(-300, 300)).play(0.08, accel=(0.3, 0, 1), gz=40)
        elif k == "tap":
            knock(s).play(rng.uniform(0.1, 0.6))
        elif k == "rotbutton":
            s.play(rng.uniform(0.1, 0.8), gz=rng.choice([-1, 1]) * rng.uniform(40, 200), button=True).play(rng.uniform(0.1, 0.5))
        elif k == "wobble":
            for _ in range(rng.randint(5, 25)):
                s.play(DT, accel=(rng.uniform(-0.5, 0.5), rng.uniform(-0.5, 0.5), 1 + rng.uniform(-0.4, 0.4)),
                       gyro=(rng.uniform(-100, 100), rng.uniform(-100, 100), rng.uniform(-100, 100)))
        elif k == "still":
            s.play(rng.uniform(0.2, 1.5))
        else:
            s.play(rng.uniform(0.2, 1.0))
    return s


ALL = [g for g in GESTURES]
MAPPED = [
    ALL,
    [],
    ["click"],
    ["click", "click2", "click3"],
    ["click", "hold", "rot_right_held", "rot_left_held"],
    ["button_held", "rot_right", "rot_left"],
    ["tap", "tap2", "shake"],
    ["flip_down", "flip_up", "rot_right", "rot_left", "click", "click2"],
    ["click2", "tap2", "hold", "rot_right_held"],
    ["rot_right", "rot_left", "rot_right_held", "rot_left_held", "tap"],
]
SETTINGS = [(15.0, False, 1), (30.0, True, -1), (5.0, False, 1), (90.0, False, -1), (15.0, True, 1), (7.5, False, -1)]


def run_recognizer(frames, mapped, settings):
    r = Recognizer()
    r.step, r.reverse, r.up_sign = settings
    mapped = set(mapped)
    out = []
    for f in frames:
        events = r.update(Frame(tuple(f[0:3]), tuple(f[3:6]), bool(f[6])), mapped)
        out.append([[list(e) for e in events], r.angle, r.rate])
    return out


def gesture_rows():
    rng = random.Random(7)
    cases = list(scripted().items())
    for i in range(24):
        cases.append((f"segments_{i}", segment_stream(rng, rng.randint(12, 22))))
    for i in range(6):
        cases.append((f"noise_{i}", noise_stream(rng, 700, [4, 20, 80][i % 3], [0.02, 0.1, 0.6][i % 3], [0.003, 0.01, 0.02][i % 3])))
    for i in range(6):
        cases.append((f"walk_{i}", walk_stream(rng, 800)))
    rows = []
    for name, s in cases:
        runs = []
        picks = [0, rng.randrange(1, len(MAPPED)), rng.randrange(1, len(MAPPED))]
        settings = [0, rng.randrange(len(SETTINGS)), rng.randrange(len(SETTINGS))]
        for m, st in zip(picks, settings):
            mapped = MAPPED[m]
            runs.append({"mapped": mapped, "settings": list(SETTINGS[st]),
                         "out": run_recognizer(s.frames, mapped, SETTINGS[st])})
        rows.append({"name": name, "frames": s.frames, "runs": runs})
    return rows



def raw(gyro=(0, 0, 0), accel=(0, 0, 2048), button=False):
    return bytes([0x22, int(button)]) + struct.pack("<6h", *gyro, *accel)


def parser_rows():
    rng = random.Random(3)
    streams = []
    streams.append(bytes([0x21, 0, 0, 0, 0]) + raw((100, 0, -100), button=True) + b"\x89\x01" + raw())
    for _ in range(25):
        data = b""
        for _ in range(rng.randint(1, 12)):
            k = rng.random()
            if k < 0.6:
                data += raw(tuple(rng.randint(-32768, 32767) for _ in range(3)),
                            tuple(rng.randint(-32768, 32767) for _ in range(3)), rng.random() < 0.5)
            elif k < 0.75:
                data += bytes([0x21]) + bytes(rng.randrange(256) for _ in range(4))
            else:
                data += bytes(rng.randrange(256) for _ in range(rng.randint(1, 6)))
        streams.append(data)
    rows = []
    for data in streams:
        chunkings = [[data], [data[i:i + 20] for i in range(0, len(data), 20)], [data[i:i + 1] for i in range(len(data))]]
        cuts = sorted(rng.sample(range(len(data) + 1), min(3, len(data) + 1)))
        pieces, last = [], 0
        for c in cuts + [len(data)]:
            pieces.append(data[last:c])
            last = c
        chunkings.append(pieces)
        for chunks in chunkings:
            p = FrameParser()
            outs = []
            for c in chunks:
                outs.append([[list(f.gyro), list(f.accel), f.button] for f in p.feed(c)])
            rows.append({"chunks": [c.hex() for c in chunks], "out": outs})
    return rows



VK_NAMES = {v: k for k, v in actions.VK.items()}
APPS = {"Deadlock": "steam://rungameid/1422450", "Empty": "", "Notepad": "C:\\Windows\\notepad.exe"}

TRICKY = [
    "", "   ", "F13", "f13", "F24", "f25", "CTRL+SHIFT+M", " ctrl + m ", "ctrl+ь", "ctrl++", "+", "a+b+c", "ctrl+f24",
    "lock", "LOCK", " Lock ", "light_up", "light_down", "mouse_left", "mouse_right", "mouse_middle", "wheel_up",
    "wheel_down", "volume_up", "ctrl+lock", "Запустити: Deadlock", "Запустити: Empty", "Запустити: Чужа гра",
    "Запустити:  Deadlock", "Запустити: ", "Запустити:", "  Запустити: Notepad  ",
    "https://Example.com/A", "HTTP://x", '"C:\\My Games\\Game.exe"', "C:\\x.exe", "c:/x", "steam://run/1",
    "a1b://x", "1abc://x", "-x://y", "a://x", "ab://", "ab.c-d_e://f", '"https://x"', '""https://x"',
    'ctrl+"a"', "enter", "ESC", "f1", "ctrl+alt+delete", "win+d", "ctrl+shift+esc", ";", "=", ",", "-", ".",
    "ctrl+,", "ctrl+/", "`", "[", "\\", "]", "'", "ctrl+[", "media_play", "media_stop", "volume_mute",
    "printscreen", "pause", "scrolllock", "capslock", "rctrl+rshift+ralt", "space", "Space", "TAB", "0", "9", "z",
    "я", "ctrl+ctrl", "shift+", "+shift", "ctrl +", "mouse", "—", "— нічого —", "Запустити програму…",
]


def describe(result):
    if result == ():
        return ["none"]
    if result[0] == "run":
        return ["run", result[1]]
    if len(result) == 1 and result[0] in actions.SPECIAL:
        return ["special", result[0]]
    if len(result) == 1 and result[0] in actions.LIGHT:
        return ["light", actions.LIGHT[result[0]]]
    if len(result) == 1 and result[0] in actions.BUTTONS:
        return ["button", result[0]]
    return ["keys", [VK_NAMES[k] for k in result]]


def parse_rows():
    rows = []
    texts = list(actions.PRESETS) + TRICKY
    for text in texts:
        for apps in (APPS, None):
            try:
                result = describe(actions.parse(text, apps))
            except ValueError as e:
                result = ["err", str(e)]
            rows.append({"text": text, "apps": apps, "result": result,
                         "preset": text in actions.PRESETS})
    return rows



CONFIGS = [
    None, "", "{", "[1]", "[]", "null", "5", '"x"', "{}", '{"step": 50, "actions": {"click": "F20"}}',
    '{"actions": 7}', '{"actions": {"click": "F14"}, "profiles": []}', '{"profiles": []}',
    '{"profiles": [5, {"name": "x"}], "profile": 9}', '{"profiles": [{"name": "A", "actions": {}}, {"name": 1, "actions": {}}, {"name": "B", "actions": {"click": "F5"}, "extra": 1}], "profile": 1}',
    '{"profiles": [{"name": "A", "actions": {}}], "profile": -4}',
    '{"profiles": [{"name": "A", "actions": {}}, {"name": "B", "actions": {}}], "profile": 5}',
    '{"profile": true}', '{"profile": 1.0}', '{"mount": 90}', '{"mount": 90.0}', '{"mount": "x"}', '{"step": 15.5}',
    '{"step": 40}', '{"enabled": false, "reverse": true, "up_sign": -1}', '{"enabled": 0}', '{"up_sign": -1.0}',
    '{"lang": "en", "mouse": true, "mouse_by": "turn", "mouse_speed": 8}', '{"lang": 5}', '{"switch": "click2"}',
    '{"apps": {"Deadlock": "steam://rungameid/1422450"}, "caps": {"Triki 123": {"up_sign": -1, "mount": 30.0}}}',
    '{"apps": [], "caps": []}', '{"apps": null}', '{"чуже": 1, "foo": null, "bar": [1, 2], "baz": {"x": 1}}',
    '{"zzz": null, "step": 20, "aaa": null}', '{"mount": 0.5, "mouse_speed": 3, "step": 25, "extra": "ї"}',
    '{"profiles": [{"name": "Ігри", "actions": {"click": "Гучність +"}}], "profile": 0, "step": 33}',
    '{"step": 1, "mouse_speed": 99}', '{"step": 15, "step": 20}', '[{"profiles": 1}]', '{"profiles": "x"}',
    '{"profiles": [{"name": "", "actions": {}}, {"name": "", "actions": {}}], "profile": 1}',
    '  {"step": 12}  ', '{"mount": -0.0}', '{"mount": 33.3, "up_sign": 1}',
]


def config_rows():
    rows = []
    with tempfile.TemporaryDirectory() as d:
        path = Path(d) / "config.json"
        for text in CONFIGS:
            if path.exists():
                path.unlink()
            if text is not None:
                path.write_text(text, "utf-8")
            try:
                config = app.load_config(path)
            except TypeError:
                rows.append({"input": text, "crash": True})
                continue
            rows.append({"input": text, "compact": dump(config),
                         "pretty": json.dumps(config, ensure_ascii=False, indent=2)})
    return rows



class Fake:
    def __init__(self):
        self.calls = []

    def move(self, dx, dy):
        pass

    def button(self, right, down):
        self.calls.append(["right" if right else "left", "down" if down else "up"])

    def wheel(self, delta, sideways=False):
        pass


def lean(degrees, toward):
    s, c = math.sin(math.radians(degrees)), math.cos(math.radians(degrees))
    return (-s, 0, c) if toward == "right" else (0, -s, c) if toward == "forward" else (0, 0, 1)


class PS:
    """Кадри для Pointer: [ax, ay, az, button, rate] або "release"."""

    def __init__(self):
        self.steps = []

    def play(self, seconds, accel=(0, 0, 1), button=False, rate=0.0):
        for _ in range(round(seconds * RATE)):
            self.steps.append([float(accel[0]), float(accel[1]), float(accel[2]), int(button), float(rate)])
        return self

    def release(self):
        self.steps.append("release")
        return self


def pointer_scripts():
    out = {}
    out["flat_click"] = PS().play(0.1, button=True).play(0.2)
    out["right_click"] = PS().play(1.3, button=True).play(0.2)
    out["toggle_len"] = PS().play(3.2, button=True).play(0.2)
    out["drag"] = PS().play(0.1, button=True).play(0.5, accel=lean(30, "right"), button=True).play(0.1)
    out["drag_forward"] = PS().play(0.6, accel=lean(35, "forward"), button=True).play(0.3, accel=lean(10, "right")).play(0.3)
    out["drag_release"] = PS().play(0.6, accel=lean(30, "right"), button=True).release().play(0.2)
    out["tilt_levels"] = PS().play(0.1, accel=lean(3, "right")).play(0.1, accel=lean(25, "right")).play(0.1, accel=lean(25, "forward")).play(0.1, accel=(0, 0, -1)).play(0.1, accel=lean(60, "right"))
    out["tilt_big"] = PS().play(0.3, accel=lean(45, "right")).play(0.3, accel=lean(8, "forward")).play(0.3, accel=lean(6.5, "right"))
    out["shaken"] = PS().play(0.1, accel=(0, 0, 1.6)).play(0.1, accel=(0.6, 0, 0.9))
    out["scroll"] = PS().play(15 / 90, rate=90).play(0.05, button=True).play(15 / 90, button=True, rate=-90).play(0.1)
    out["scroll_back"] = PS().play(0.3, rate=-120).play(0.2, button=True, rate=60).play(0.3, button=True, rate=-60).play(0.3, rate=30)
    out["turn"] = PS().play(0.5, rate=60).play(0.5, button=True, rate=-60).play(0.1).play(0.1, button=True).play(0.1)
    out["turn_click_move"] = PS().play(0.2, button=True, rate=20).play(0.1).play(0.1, button=True, rate=300).play(0.3)
    out["settle"] = PS().play(0.3, accel=lean(25, "right"), button=True).play(0.05).play(0.2, accel=lean(25, "right"))
    return out


def pointer_random(rng, n):
    ps = PS()
    for _ in range(n):
        k = rng.choice(["tilt", "tilt", "rot", "btn", "rest", "flip"])
        if k == "tilt":
            ps.play(rng.uniform(0.05, 0.5), accel=lean(rng.uniform(0, 50), rng.choice(["right", "forward"])), button=rng.random() < 0.3)
        elif k == "rot":
            ps.play(rng.uniform(0.05, 0.5), rate=rng.uniform(-200, 200), button=rng.random() < 0.4)
        elif k == "btn":
            ps.play(rng.uniform(0.05, 1.5), button=True, rate=rng.choice([0, 0, rng.uniform(-100, 100)]))
        elif k == "flip":
            ps.play(0.1, accel=(rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-1, 1)))
        else:
            ps.play(rng.uniform(0.05, 0.4))
        if rng.random() < 0.05:
            ps.release()
    return ps


def run_pointer(steps, mode, speed, up_sign, mount):
    fake = Fake()
    p = mouse.Pointer(fake)
    p._closed = True
    p._wake.set()
    p._thread.join()
    p.mode, p.speed, p.up_sign, p.mount = mode, speed, up_sign, mount
    out = []
    for st in steps:
        before = len(fake.calls)
        if st == "release":
            p.release()
            events = []
        else:
            events = p.update(Frame((0, 0, 0), tuple(st[0:3]), bool(st[3])), st[4])
        out.append([[list(e) for e in events], list(p._velocity), list(p._pending), list(p._wheel), p._press,
                    fake.calls[before:]])
    return out


def pointer_rows():
    rng = random.Random(11)
    cases = list(pointer_scripts().items())
    for i in range(14):
        cases.append((f"random_{i}", pointer_random(rng, 40)))
    configs = [("tilt", 5, 1, 0.0), ("turn", 5, 1, 0.0), ("tilt", 10, -1, 90.0), ("turn", 1, -1, 33.3),
               ("tilt", 3, 1, -45.0), ("tilt", 7, -1, 180.0), ("turn", 10, 1, 90.0), ("", 5, 1, 0.0)]
    rows = []
    for name, ps in cases:
        runs = []
        picks = [0, 1] + rng.sample(range(2, len(configs)), 2)
        for c in picks:
            mode, speed, up_sign, mount = configs[c]
            runs.append({"mode": mode, "speed": speed, "up_sign": up_sign, "mount": mount,
                         "out": run_pointer(ps.steps, mode, speed, up_sign, mount)})
        rows.append({"name": name, "steps": ps.steps, "runs": runs})
    return rows


if __name__ == "__main__":
    write("math", math_rows())
    write("gestures", gesture_rows())
    write("parser", parser_rows())
    write("parse", parse_rows())
    write("config", config_rows())
    write("pointer", pointer_rows())
