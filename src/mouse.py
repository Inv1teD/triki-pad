"""Режим мишки: кришечка водить курсор. Два способи, перемикаються у вікні.

tilt (нахил): куди нахилив, туди й їде курсор, як джойстик. Поворот крутить колесо.
turn (поворот): поворот веде курсор ліворуч-праворуч, а з затиснутою кнопкою вгору-вниз.
В обох: клік лівий, утримання на секунду правий клік (спрацьовує, коли відпустиш). У нахилі ще можна затиснути й нахилити: це перетягування.

Кадри приходять пачками по 3–4, тож курсор рухає окремий потік 125 разів на секунду, інакше він би смикався.
"""
from __future__ import annotations

import ctypes
import math
import sys
import threading
import time

from actions import INPUT, MOUSEINPUT, _Payload
from gestures import DT

MODES = ("tilt", "turn")
# Жести, які в режимі мишки керують курсором, а не своїми діями.
BUTTON = {"click", "click2", "click3", "hold", "button_held"}
TURNS = {"rot_right", "rot_left", "rot_right_held", "rot_left_held"}
TAKEN = BUTTON | TURNS

MOVE, LEFT_DOWN, LEFT_UP, RIGHT_DOWN, RIGHT_UP, WHEEL, HWHEEL = 0x1, 0x2, 0x4, 0x8, 0x10, 0x800, 0x1000


class WindowsMouse:
    def __init__(self) -> None:
        self._user32 = ctypes.WinDLL("user32", use_last_error=True)

    def _send(self, dx: int, dy: int, data: int, flags: int) -> None:
        item = INPUT(0, _Payload(mi=MOUSEINPUT(dx, dy, data & 0xFFFFFFFF, flags, 0, 0)))
        self._user32.SendInput(1, ctypes.byref(item), ctypes.sizeof(INPUT))

    def move(self, dx: int, dy: int) -> None:
        self._send(dx, dy, 0, MOVE)

    def button(self, right: bool, down: bool) -> None:
        self._send(0, 0, 0, (RIGHT_DOWN if down else RIGHT_UP) if right else (LEFT_DOWN if down else LEFT_UP))

    def wheel(self, delta: int, sideways: bool = False) -> None:
        self._send(0, 0, delta, HWHEEL if sideways else WHEEL)


class NoMouse:
    def move(self, dx: int, dy: int) -> None: ...
    def button(self, right: bool, down: bool) -> None: ...
    def wheel(self, delta: int, sideways: bool = False) -> None: ...


class Pointer:
    HOLD = 1.0           # с: утримання без руху = правий клік...
    TOGGLE = 3.0         # с: ...а таке довге вже вимикає керування, це робить розпізнавач
    DRAG = 10            # px: стільки проїхати із затиснутою кнопкою, щоб це стало перетягуванням
    SETTLE = 0.12        # с після відпускання кнопки курсор стоїть: натиск трохи хитає кришечку
    DEAD = math.sin(math.radians(6))    # нахил, менший за цей, нічого не робить
    FULL = math.sin(math.radians(40))   # за такого нахилу курсор їде найшвидше
    TOO_FAR = 0.45       # z у g: кришечку майже поставили на ребро чи перевертають, курсор стоїть
    FASTEST = 1500.0     # px/с за швидкості 5 із 10
    PX_PER_DEGREE = 5.0  # у повороті, за швидкості 5
    WHEEL_PER_DEGREE = 8.0  # 120 = один щабель колеса на 15°
    TICK = 0.008         # с між рухами курсора

    def __init__(self, backend=None) -> None:
        self.backend = backend or (WindowsMouse() if sys.platform == "win32" else NoMouse())
        self.mode = ""       # "", "tilt" або "turn"
        self.speed = 5       # 1..10
        self.up_sign = 1
        self.mount = 0.0     # градуси, як у налаштуваннях
        self._lock = threading.Lock()
        self._velocity = (0.0, 0.0)   # px/с від нахилу
        self._pending = [0.0, 0.0]    # px, які ще треба проїхати: поворот приходить пачками
        self._wheel = [0.0, 0.0]      # колесо: вертикальне й бокове
        self._fresh = 0.0             # коли прийшов останній кадр
        self._t = 0.0
        self._press = None            # стан кнопки: None, "wait", "drag", "used"
        self._pressed_at = 0.0
        self._travel = 0.0
        self._held = [0.0, 0.0]       # рух, поки не ясно, клік це чи перетягування
        self._settle_until = 0.0
        self._events: list[tuple[str, str]] = []  # що зробила кнопка, назвами жестів: вікно їх підсвітить
        self._wake = threading.Event()
        self._closed = False
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()

    # --- потік Bluetooth ---

    def update(self, f, rate: float) -> list[tuple[str, str]]:
        """Кадр датчика. rate: °/с повороту з розпізнавача, додатне праворуч, у мертвій зоні 0.

        Повертає, що зробила кнопка: ("click", "tap") лівий клік, ("hold", "tap") правий,
        ("button_held", "down"/"up") перетягування.
        """
        if not self.mode:
            return []
        with self._lock:
            self._t += DT
            self._fresh = time.monotonic()
            gain = self.speed / 5
            dx = dy = 0.0
            if self.mode == "tilt":
                self._velocity = self._tilt(f.accel, gain)
                if self._press is None or self._press == "used":
                    self._wheel[self._press == "used"] += rate * DT * self.WHEEL_PER_DEGREE * (1 if self._press else -1)
                elif rate:  # крутять із затиснутою кнопкою: прокрутка вбік, а не клік
                    self._press = "used"
            else:
                step = rate * DT * self.PX_PER_DEGREE * gain
                if f.button:
                    dy = step
                else:
                    dx = step
            self._button(f.button, dx, dy)
            self._wake.set()
            events, self._events = self._events, []
            return events

    def _tilt(self, accel, gain: float) -> tuple[float, float]:
        x, y, z = accel
        if self.up_sign < 0:  # датчик у корпусі догори дном: півоберта навколо X
            y, z = -y, -z
        g = math.sqrt(x * x + y * y + z * z)
        if z < self.TOO_FAR or abs(g - 1) > 0.35:  # перевертають чи трусять
            return 0.0, 0.0
        m = math.radians(self.mount)
        if self.up_sign < 0:
            m = math.pi - m
        # Верх літери Т дивиться від тебе. Нахилив його вниз: курсор угору.
        forward = (-math.sin(m) * x + math.cos(m) * y) / g
        right = (math.cos(m) * x + math.sin(m) * y) / g
        lean = math.hypot(forward, right)
        if lean <= self.DEAD:
            return 0.0, 0.0
        power = min(1.0, (lean - self.DEAD) / (self.FULL - self.DEAD)) ** 1.8
        speed = self.FASTEST * gain * power / lean
        return -right * speed, forward * speed

    def _button(self, pressed: bool, dx: float, dy: float) -> None:
        if pressed and self._press is None:
            self._press, self._pressed_at, self._travel, self._held = "wait", self._t, 0.0, [0.0, 0.0]
        if self._press == "wait":
            if self.mode == "tilt":
                vx, vy = self._velocity
                dx, dy = vx * DT, vy * DT
                self._velocity = (0.0, 0.0)  # поки не ясно, що це, курсор стоїть
            self._held[0] += dx
            self._held[1] += dy
            self._travel += math.hypot(dx, dy)
            if self._travel > self.DRAG:
                if self.mode == "tilt":  # тиснемо там, де почали, і доганяємо
                    self.backend.button(False, True)
                    self._press = "drag"
                    self._events.append(("button_held", "down"))
                else:
                    self._press = "used"
                self._pending[0] += self._held[0]
                self._pending[1] += self._held[1]
            elif not pressed:
                held = self._t - self._pressed_at
                right = held >= self.HOLD
                if held < self.TOGGLE:
                    self.backend.button(right, True)
                    self.backend.button(right, False)
                    self._events.append(("hold" if right else "click", "tap"))
        else:
            self._pending[0] += dx
            self._pending[1] += dy
        if not pressed and self._press:
            if self._press == "drag":
                self.backend.button(False, False)
                self._events.append(("button_held", "up"))
            self._press = None
            self._settle_until = self._t + self.SETTLE
        if self._t < self._settle_until:
            self._velocity = (0.0, 0.0)

    def release(self) -> None:
        """Зв'язок зник або режим вимкнули: нічого не лишати затиснутим."""
        with self._lock:
            if self._press == "drag":
                self.backend.button(False, False)
            self._press = None
            self._velocity = (0.0, 0.0)
            self._pending = [0.0, 0.0]
            self._wheel = [0.0, 0.0]

    def close(self) -> None:
        self.release()
        self._closed = True
        self._wake.set()
        self._thread.join(timeout=1)

    # --- свій потік: плавний рух ---

    def _loop(self) -> None:
        rest = [0.0, 0.0]
        last = time.monotonic()
        while not self._closed:
            if not self.mode:
                self._wake.wait()
                self._wake.clear()
                last = time.monotonic()
                continue
            time.sleep(self.TICK)
            now = time.monotonic()
            dt, last = min(0.05, now - last), now
            with self._lock:
                if now - self._fresh > 0.3:  # кадри перестали приходити
                    self._velocity = (0.0, 0.0)
                vx, vy = self._velocity
                move = [vx * dt, vy * dt]
                for i in (0, 1):  # пачку повороту розтягуємо приблизно на час до наступної
                    part = self._pending[i] * min(1.0, dt / 0.06)
                    self._pending[i] -= part
                    move[i] += part
                wheel = [int(w) for w in self._wheel]
                self._wheel = [w - n for w, n in zip(self._wheel, wheel)]
            dx, dy = (int(m + r) for m, r in zip(move, rest))
            rest = [m + r - d for m, r, d in zip(move, rest, (dx, dy))]
            if dx or dy:
                self.backend.move(dx, dy)
            if wheel[0]:
                self.backend.wheel(wheel[0])
            if wheel[1]:
                self.backend.wheel(wheel[1], sideways=True)
