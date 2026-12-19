"""Triki Pad: кришечка Triki як пульт для Windows.

Тут фонова частина: зв'язок, жести, дії та іконка біля годинника. Вікно живе окремим процесом (window.py)
і займає пам'ять лише доти, доки відкрите.
"""
from __future__ import annotations

import json
import os
import queue
import subprocess
import sys
import threading
import traceback
from pathlib import Path

from actions import CHOOSE, MOUSE, NEXT, NOTHING, PRESETS, RUN, Sender, parse
from gestures import GESTURES, Recognizer
from lang import LANGS, NAMES, set_lang, tr
from mouse import BUTTON, MODES, TAKEN, Pointer

CONFIG = Path(os.environ.get("APPDATA") or Path.home() / ".config") / "TrikiPad" / "config.json"
DEFAULTS = {
    "enabled": True, "step": 15, "reverse": False, "up_sign": 1, "lang": "uk",
    "mount": 0.0,  # на скільки градусів літера Т повернута відносно осей датчика, лише для 3D-моделі
    "profiles": [{"name": "",  # поки не названо, показуємо «Основний» вибраною мовою
                  "actions": {"click": "F13", "rot_right_held": "Гучність +", "rot_left_held": "Гучність −"}}],
    "profile": 0,  # який із них зараз діє
    "switch": "",  # жест, що вмикає наступний профіль: однаковий у всіх, інакше з котрогось не було б виходу
    "mouse": False,  # кришечка водить курсор, а кнопка й поворот стають кнопками мишки
    "mouse_by": "tilt",  # як саме: "tilt" нахилом або "turn" поворотом
    "mouse_speed": 5,  # 1..10
    "apps": {},  # вибрані програми: назва -> що запускати
    "caps": {},  # ім'я кришечки -> її up_sign і mount: датчик у кожній може стояти по-своєму
}
MOST_PROFILES, LONGEST_NAME = 6, 20  # більше не вміститься в ряд над кришечкою
SWITCH = ("profile",)  # замість клавіш у жеста, що перемикає профілі
MOUSE_TOGGLE = ("mouse",)  # замість клавіш у жеста, що вмикає й вимикає мишку
BUTTON_ONLY = {"click", "click2", "click3", "hold"}  # не діють, коли призначено «Поки кнопка затиснута»


def load_config(path: Path) -> dict:
    config = json.loads(json.dumps(DEFAULTS))
    try:
        saved = json.loads(path.read_text("utf-8"))
        if "profiles" not in saved and "actions" in saved:  # збережено до появи профілів
            saved["profiles"] = [{"name": "", "actions": saved["actions"]}]
        config.update({k: v for k, v in saved.items() if type(v) is type(DEFAULTS.get(k))})
    except (OSError, ValueError, AttributeError):
        pass
    config["profiles"] = [p for p in config["profiles"] if isinstance(p, dict)
                          and isinstance(p.get("name"), str) and isinstance(p.get("actions"), dict)] or DEFAULTS["profiles"]
    config["profile"] = min(max(config["profile"], 0), len(config["profiles"]) - 1)
    return json.loads(json.dumps(config))


class App:
    """Усе, що змінює налаштування чи стан, проходить через inbox і виконується в одному потоці: run()."""

    def __init__(self, make_link, sender: Sender | None = None, path: Path = CONFIG,
                 make_tray=None, make_window=None, pointer: Pointer | None = None) -> None:
        self.path = path
        self.config = load_config(path)
        self.inbox: queue.Queue = queue.Queue()
        self.keys: dict[str, tuple] = {}
        self.problems: dict[str, str] = {}  # жест -> чому його дія не працює
        self.state = ("searching", "")  # останнє, що повідомив зв'язок
        self.last_z = 1.0
        self.recognizer = Recognizer()
        self.sender = sender or Sender(on_error=lambda text: self.inbox.put(("note", text)))
        self.pointer = pointer or Pointer()
        # Для налаштування порогів: TRIKI_RECORD=шлях пише кожен кадр датчика й розпізнані жести у файл.
        record = os.environ.get("TRIKI_RECORD")
        self._record = open(record, "a", encoding="utf-8", buffering=1) if record else None
        self._frames = 0
        self._apply()
        self.window = make_window and make_window(lambda message: self.inbox.put(("window", message)))
        self.tray = make_tray and make_tray(lambda: self.inbox.put(("show", None)),
                                            lambda: self.inbox.put(("toggle", None)),
                                            lambda: self.inbox.put(("quit", None)))
        self.link = make_link(self.on_frame, self.on_status)

    # --- потік Bluetooth ---

    def on_frame(self, frame) -> None:
        self.last_z = frame.accel[2]
        keys = self.keys
        mouse = bool(self.pointer.mode)
        # У режимі мишки повороти з кнопкою теж рахуємо: так вікно підсвітить, що курсор їде вгору-вниз чи вбік.
        mapped = set(keys) - TAKEN | {"rot_right_held", "rot_left_held"} if mouse else set(keys)
        events = self.recognizer.update(frame, mapped)
        if mouse:  # кнопку тепер розуміє мишка, а повороти лишаються від розпізнавача
            events = [e for e in events if e[0] not in BUTTON] + self.pointer.update(frame, self.recognizer.rate)
        if self.window:
            self.window.frame(frame, self.recognizer.angle)
        if self._record:
            self._frames += 1
            self._record.write(" ".join([f"{self._frames}", *(f"{v:.1f}" for v in frame.gyro),
                                         *(f"{v:.3f}" for v in frame.accel), str(int(frame.button)),
                                         *(f"{n}:{p}" for n, p in events)]) + "\n")
        for name, phase in events:
            if name == "control":  # три секунди утримання: не жест, а вимикач
                self.inbox.put(("control", None))
                continue
            if mouse and name in TAKEN:  # це вже зробила мишка
                self._tell({"type": "gesture", "name": name, "phase": phase, "sent": True})
                continue
            sent = name in keys and self.config["enabled"]
            if sent and keys[name] in (SWITCH, MOUSE_TOGGLE):
                if phase != "up":
                    self.inbox.put(("next" if keys[name] == SWITCH else "mouse", None))
            elif sent:
                self.sender.send(keys[name], phase)
            self._tell({"type": "gesture", "name": name, "phase": phase, "sent": sent})

    def on_status(self, state: str, details: str) -> None:
        if state != "connected":  # зв'язку немає: не лишати клавішу затиснутою
            self.recognizer.reset()
            self.sender.release_all()
            self.pointer.release()
        self.inbox.put(("status", (state, details)))

    # --- головний потік ---

    def run(self) -> None:
        self.link.start()
        while self.handle(*self.inbox.get()):
            pass
        for part in (self.tray, self.window, self.link, self.sender, self.pointer, self._record):
            if part:
                part.close()

    def handle(self, kind: str, value) -> bool:
        """False: час завершувати роботу."""
        if kind == "status":
            self.state = value
            if value[0] == "connected":
                self._recall_cap()
            self._show_state()
        elif kind == "window":
            self._from_window(value)
        elif kind == "next":
            self._next_profile()
        elif kind == "control":
            self.config["enabled"] = not self.config["enabled"]
            self._changed()
            self._tell({"type": "note", "text": tr("control_on" if self.config["enabled"] else "control_off")})
        elif kind == "mouse":
            self.config["mouse"] = not self.config["mouse"]
            self._changed()
        elif kind == "toggle":
            self._toggle()
        elif kind == "show" and self.window:
            self.window.show()
        elif kind == "note":
            self._tell({"type": "note", "text": value})
        return kind != "quit"

    def _from_window(self, message: dict) -> None:
        do = message.get("do")
        if do == "ready":
            self._tell({"type": "hello", "gestures": GESTURES, "nothing": NOTHING, "run": RUN, "next": NEXT,
                        "mouse": MOUSE, "mouse_taken": sorted(TAKEN), "most_profiles": MOST_PROFILES, "langs": NAMES,
                        "presets": [p for p in PRESETS if p not in (NOTHING, CHOOSE)], **self._settings()})
            self._show_state()
        elif do == "toggle":
            self._toggle()
        elif do == "action" and message["gesture"] in GESTURES:
            self._assign(message["gesture"], message["value"], message.get("target"))
        elif do in ("profile", "profile_add", "profile_name", "profile_delete"):
            self._edit_profiles(do, message)
        elif do == "set":
            for key in {"enabled", "reverse", "step", "mount", "lang", "mouse", "mouse_by", "mouse_speed"} & set(message):
                self.config[key] = type(DEFAULTS[key])(message[key])
            if self.config["lang"] not in LANGS:
                self.config["lang"] = DEFAULTS["lang"]
            if self.config["mouse_by"] not in MODES:
                self.config["mouse_by"] = DEFAULTS["mouse_by"]
            self._changed()
        elif do in ("upright", "flip"):  # кришечка зараз лежить літерою догори / модель показано навпаки
            z = self.last_z if do == "upright" else -self.config["up_sign"]
            self.config["up_sign"] = 1 if z >= 0 else -1
            self.recognizer.reset()  # інакше зміна правильного боку виглядала б як перевертання
            self.sender.release_all()
            self._changed()

    def _assign(self, gesture: str, value: str, target: str | None) -> None:
        if value == NEXT:
            self.config["switch"] = gesture
        else:
            if target:  # програма зі списку: запам'ятати, що саме запускати
                self.config["apps"][value] = target
                value = RUN + value
            if self.config["switch"] == gesture:
                self.config["switch"] = ""
            self._profile()["actions"][gesture] = value.strip() or NOTHING
        self._changed()

    def _profile(self) -> dict:
        return self.config["profiles"][self.config["profile"]]

    def _next_profile(self) -> None:
        count = len(self.config["profiles"])
        if count == 1:
            self._tell({"type": "note", "text": tr("one_profile")})
            return
        self.config["profile"] = (self.config["profile"] + 1) % count
        self._changed()

    def _edit_profiles(self, do: str, message: dict) -> None:
        profiles = self.config["profiles"]
        index = message.get("index", self.config["profile"])
        if do == "profile_add":
            if len(profiles) >= MOST_PROFILES:
                return
            names = {p["name"] for p in profiles}
            number = next(n for n in range(len(profiles) + 1, 99) if tr("profile_n", n) not in names)
            profiles.append({"name": tr("profile_n", number), "actions": {}})
            self.config["profile"] = len(profiles) - 1
        elif not 0 <= index < len(profiles):  # вікно ще не знає, що профілів уже менше
            return
        elif do == "profile":
            self.config["profile"] = index
        elif do == "profile_name":
            profiles[index]["name"] = " ".join(message["name"].split())[:LONGEST_NAME] or profiles[index]["name"]
        elif len(profiles) > 1:
            del profiles[index]
            if self.config["profile"] >= max(index, 1):
                self.config["profile"] -= 1
        self._changed()

    def _settings(self) -> dict:
        return {"config": self.config, "problems": self.problems}

    def _tell(self, message: dict) -> None:
        if self.window:
            self.window.send(message)

    def _recall_cap(self) -> None:
        sensor = self.config["caps"].setdefault(self.link.name, self._sensor())
        if sensor != self._sensor():
            self.config.update(sensor)
            self._changed()

    def _sensor(self) -> dict:
        return {key: self.config[key] for key in ("up_sign", "mount")}

    def _changed(self) -> None:
        self._apply()
        if self.state[0] == "connected":
            self.config["caps"][self.link.name] = self._sensor()
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            self.path.write_text(json.dumps(self.config, ensure_ascii=False, indent=2), "utf-8")
        except OSError as e:
            self._tell({"type": "note", "text": tr("no_save", e)})
        self._tell({"type": "settings", **self._settings()})
        self._show_state()  # могли змінитися мова або назва профілю в підказці іконки

    def _apply(self) -> None:
        set_lang(self.config["lang"])
        keys, self.problems = {}, {}
        actions, switch = self._profile()["actions"], self.config["switch"]
        for name in GESTURES:
            if name == switch:
                keys[name] = SWITCH
                continue
            if actions.get(name) == MOUSE:
                keys[name] = MOUSE_TOGGLE
                continue
            try:
                if parsed := parse(actions.get(name, ""), self.config["apps"]):
                    keys[name] = parsed
            except ValueError as e:
                self.problems[name] = str(e)
        if switch in BUTTON_ONLY and "button_held" in keys:
            self.problems[switch] = tr("blocked")
        self.config["step"] = min(90, max(5, self.config["step"]))
        self.config["mouse_speed"] = min(10, max(1, self.config["mouse_speed"]))
        if self.config["mouse_by"] not in MODES:
            self.config["mouse_by"] = DEFAULTS["mouse_by"]
        mode = self.config["mouse_by"] if self.config["mouse"] and self.config["enabled"] else ""
        if mode != self.pointer.mode:
            self.pointer.release()
            self.recognizer.reset()  # інакше напівзроблений жест доробився б уже в іншому режимі
            self.sender.release_all()
        self.pointer.speed = self.config["mouse_speed"]
        self.pointer.up_sign = 1 if self.config["up_sign"] >= 0 else -1
        self.pointer.mount = float(self.config["mount"])
        self.pointer.mode = mode
        if not self.config["enabled"] or keys != self.keys:
            self.sender.release_all()
        self.keys = keys
        self.recognizer.step = float(self.config["step"])
        self.recognizer.reverse = self.config["reverse"]
        self.recognizer.up_sign = 1 if self.config["up_sign"] >= 0 else -1

    def _toggle(self) -> None:
        self.link.paused = not self.link.paused
        self._show_state()

    def _show_state(self) -> None:
        state, details = self.state
        paused = self.link.paused
        if paused != (state == "paused"):  # зв'язок відгукнеться за мить, а натиск видно одразу
            state, details = ("paused", "") if paused else ("searching", "")
        connected = state == "connected"
        battery = int(details[:-1]) if connected and details else None
        text = tr(state) + (f": {details}" if details and not connected else "")
        toggle = tr("resume" if paused else "pause")
        self._tell({"type": "state", "state": state, "text": text, "toggle": toggle,
                    "name": self.link.name if connected else "", "battery": battery})
        if self.tray:
            profile = (self._profile()["name"] or tr("profile_main")) if len(self.config["profiles"]) > 1 else ""
            self.tray.show(connected, battery, text, toggle, profile)


class Window:
    """Процес вікна: запускається, коли вікно відкривають, і зникає разом з ним.

    Спілкуються рядками JSON через його stdin і stdout, тож жодних відкритих портів.
    """

    # Зібраний у exe: той самий файл із прапорцем. Інакше той самий Python із window.py.
    COMMAND = ([sys.executable, "--window"] if getattr(sys, "frozen", False)
               else [sys.executable, str(Path(__file__).with_name("window.py"))])
    BEHIND = 100  # стільки непрочитаних повідомлень означає, що вікно не встигає: кадри можна пропустити

    def __init__(self, on_message) -> None:
        self._on_message = on_message
        self._process: subprocess.Popen | None = None
        self._out: queue.Queue = queue.Queue()

    def show(self) -> None:
        if self._process:
            self.send({"type": "show"})
            return
        self._out = queue.Queue()
        self._process = subprocess.Popen(
            self.COMMAND, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        for work in (self._write, self._read):
            threading.Thread(target=work, args=(self._process, self._out), daemon=True).start()

    def send(self, message: dict) -> None:
        if self._process:
            self._out.put(message)

    def frame(self, frame, angle: float) -> None:
        if self._process and self._out.qsize() < self.BEHIND:
            self._out.put([*(round(v, 2) for v in frame.gyro), *(round(v, 3) for v in frame.accel),
                           int(frame.button), round(angle, 1)])

    def close(self) -> None:
        if process := self._process:
            self._out.put(None)  # stdin закриється, і вікно завершиться саме
            try:
                process.wait(3)
            except subprocess.TimeoutExpired:
                process.kill()

    @staticmethod
    def _write(process, out: queue.Queue) -> None:
        try:
            while (item := out.get()) is not None:
                process.stdin.write(json.dumps(item, ensure_ascii=False).encode() + b"\n")
                if out.empty():
                    process.stdin.flush()
            process.stdin.close()
        except OSError:  # вікно вже зникло
            pass

    def _read(self, process, out: queue.Queue) -> None:
        for line in process.stdout:
            message = json.loads(line)
            if message["do"] == "closed":  # процес ще мить завершується, але нове вікно вже можна відкривати
                break
            self._on_message(message)
        self._process = None
        out.put(None)
        process.wait()
        process.stdout.close()


class SingleCopy:
    """Друга копія ніколи не знайшла б кришечку, бо її тримає перша. Тож друга лише просить першу показатися."""

    def __init__(self) -> None:
        import ctypes
        self._kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        self._kernel32.CreateEventW.restype = ctypes.c_void_p
        ctypes.set_last_error(0)
        self._event = ctypes.c_void_p(self._kernel32.CreateEventW(None, False, False, "Local\\TrikiPadShow"))
        self.first = ctypes.get_last_error() != 183  # ERROR_ALREADY_EXISTS
        if not self.first:
            ctypes.windll.user32.AllowSetForegroundWindow(-1)
            self._kernel32.SetEvent(self._event)

    def listen(self, show) -> None:
        def wait() -> None:
            while self._kernel32.WaitForSingleObject(self._event, -1) == 0:
                show()
        threading.Thread(target=wait, daemon=True).start()


def show_error(title: str, text: str) -> None:
    """Запускаємось без консолі, тож інакше помилки ніхто не побачить."""
    if sys.platform == "win32":
        import ctypes
        ctypes.windll.user32.MessageBoxW(None, text, title, 0x10)
    else:
        print(title, text, sep="\n", file=sys.stderr)


def main() -> None:
    if "--window" in sys.argv:  # exe запустив сам себе як вікно
        import window
        window.main()
        return
    if sys.platform == "win32":
        copy = SingleCopy()
        if not copy.first:
            return
    try:
        from link import Link
        from tray import Tray
        app = App(Link, make_tray=Tray, make_window=Window)
        if sys.platform == "win32":
            copy.listen(lambda: app.inbox.put(("show", None)))
    except Exception:
        show_error("Triki Pad не запустився", traceback.format_exc())
        raise SystemExit(1)
    if "--tray" not in sys.argv:  # автозапуск: без вікна, лише іконка біля годинника
        app.inbox.put(("show", None))
    app.run()


if __name__ == "__main__":
    main()
