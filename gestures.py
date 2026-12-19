"""Байти з кришечки -> кадри датчика -> жести. Без Bluetooth, Windows чи вікон, тому легко тестується."""
from __future__ import annotations

import math
import struct
from dataclasses import dataclass

RATE = 52.0  # кадрів за секунду, так просить команда START у link.py
DT = 1.0 / RATE

# Усі жести: ідентифікатор -> назва у вікні.
GESTURES = {
    "click": "Клік",
    "click2": "Подвійний клік",
    "click3": "Потрійний клік",
    "hold": "Утримання (пів секунди)",
    "button_held": "Поки кнопка затиснута",
    "rot_right": "Поворот праворуч",
    "rot_left": "Поворот ліворуч",
    "rot_right_held": "Поворот праворуч із кнопкою",
    "rot_left_held": "Поворот ліворуч із кнопкою",
    "flip_down": "Перевернув догори дном",
    "flip_up": "Повернув назад",
    "shake": "Струснув",
}


@dataclass
class Frame:
    gyro: tuple[float, float, float]   # градуси за секунду
    accel: tuple[float, float, float]  # g
    button: bool


class FrameParser:
    """Склеює шматки по 20 байтів і дістає кадри: 22 | стан | gyro xyz | accel xyz (int16 LE)."""

    def __init__(self) -> None:
        self._buf = bytearray()

    def feed(self, data: bytes) -> list[Frame]:
        self._buf += data
        frames = []
        i = 0
        while i < len(self._buf):
            kind = self._buf[i]
            if kind == 0x22:
                if len(self._buf) - i < 14:
                    break
                v = struct.unpack_from("<6h", self._buf, i + 2)
                frames.append(Frame(
                    gyro=tuple(x * 0.07 for x in v[:3]),
                    accel=tuple(x / 2048 for x in v[3:]),
                    button=bool(self._buf[i + 1] & 1),
                ))
                i += 14
            elif kind == 0x21:  # "готовий", 5 байтів
                if len(self._buf) - i < 5:
                    break
                i += 5
            else:
                i += 1
        del self._buf[:i]
        return frames


class Recognizer:
    """Кадри -> події (жест, фаза). Фаза "tap" для звичайних жестів, "down"/"up" для button_held.

    Час рахується за кадрами, а не за годинником: Bluetooth віддає їх пачками.
    """

    HOLD = 0.5           # с: довше вже утримання, а не клік
    CLICK_GAP = 0.35     # с: скільки чекати наступного кліку в серії
    DEADZONE = 15.0      # °/с: повільніше вважаємо, що кришечка стоїть
    FACE = 0.7           # g: наскільки впевнено вона лежить на боці "верх" або "низ"
    FACE_TIME = 0.3      # с: скільки має так пролежати
    JOLT = 0.8           # g: відхилення від спокою, яке рахуємо за ривок
    JOLTS = 4            # стільки ривків...
    JOLT_WINDOW = 1.0    # ...за стільки секунд = струснув
    SHAKE_PAUSE = 0.5    # с спокою, після яких можна струснути ще раз

    def __init__(self) -> None:
        self.step = 15.0     # градусів на один крок обертання
        self.reverse = False # поміняти ліво і право місцями
        self.up_sign = 1     # знак осі Z, коли кришечка лежить нормально
        self.reset()

    def reset(self) -> None:
        self._t = 0.0
        self._down = False
        self._down_at = 0.0
        self._used = False        # натискання вже використане, кліком не стане
        self._holding = False     # надіслано button_held "down"
        self._clicks = 0
        self._released_at = 0.0
        self.angle = 0.0          # скільки повернуто від останнього кроку; додатне: праворуч
        self._still = 0.0
        self._face_down = None
        self._face_time = 0.0
        self._swing = False       # ривок триває: чекаємо, доки він ослабне вдвічі
        self._swing_peak = 0.0
        self._swing_low = 0.0
        self._jolts: list[float] = []
        self._shake_until = 0.0

    def update(self, f: Frame, mapped: set[str]) -> list[tuple[str, str]]:
        """mapped: жести, яким щось призначено. Решта не має гальмувати чи ламати потрібні."""
        self._t += DT
        out: list[tuple[str, str]] = []
        self._button(f.button, mapped, out)
        jolt = abs(math.hypot(*f.accel) - 1)
        shaken = jolt > self.JOLT
        self._shake(jolt, out)
        self._flip(f.accel[2] * self.up_sign, out)
        self._rotate(f.gyro, shaken, mapped, out)
        return out

    def _button(self, pressed: bool, mapped: set[str], out: list) -> None:
        if pressed and not self._down:
            self._down, self._down_at, self._used = True, self._t, False
            self.angle = 0.0
            if "button_held" in mapped:
                self._holding = self._used = True
                out.append(("button_held", "down"))
        elif not pressed and self._down:
            self._down = False
            self.angle = 0.0
            if self._holding:
                self._holding = False
                out.append(("button_held", "up"))
            # Якщо довге натискання нічого не означає, то повільний клік теж клік.
            slow_matters = mapped & {"hold", "rot_right_held", "rot_left_held"}
            if not self._used and (not slow_matters or self._t - self._down_at < self.HOLD):
                self._clicks += 1
                self._released_at = self._t
        if self._down and not self._used and "hold" in mapped and self._t - self._down_at >= self.HOLD:
            self._used = True
            self._clicks = 0
            out.append(("hold", "tap"))
        # Чекаємо на другий і третій клік, лише якщо їм щось призначено: інакше клік спрацює одразу.
        longest = 3 if "click3" in mapped else 2 if "click2" in mapped else 1
        if self._clicks and (self._clicks >= longest
                             or (not self._down and self._t - self._released_at > self.CLICK_GAP)):
            out.append((("click", "click2", "click3")[self._clicks - 1], "tap"))
            self._clicks = 0

    def _rotate(self, gyro: tuple, shaken: bool, mapped: set[str], out: list) -> None:
        # Дивимось на кришечку зверху: додатне обертання довкола Z іде проти годинникової стрілки.
        rate = -gyro[2] * self.up_sign * (-1 if self._face_down else 1) * (-1 if self.reverse else 1)
        if shaken or abs(gyro[2]) < 0.7 * math.hypot(*gyro):  # струс або перевертання, а не поворот
            self.angle = 0.0
            return
        if abs(rate) < self.DEADZONE:
            self._still += DT
            if self._still > 0.25:
                self.angle = 0.0
            return
        self._still = 0.0
        if rate * self.angle < 0:
            self.angle = 0.0
        self.angle += rate * DT
        while abs(self.angle) >= self.step:
            right = self.angle > 0
            self.angle -= math.copysign(self.step, self.angle)
            name = "rot_right" if right else "rot_left"
            if not self._down:
                out.append((name, "tap"))
            elif name + "_held" in mapped:
                self._used = True  # крутив із кнопкою, тож відпускання не буде кліком
                out.append((name + "_held", "tap"))

    def _flip(self, z: float, out: list) -> None:
        side = True if z < -self.FACE else False if z > self.FACE else None
        if side is None or side == self._face_down:
            self._face_time = 0.0
            return
        self._face_time += DT
        if self._face_time >= self.FACE_TIME:
            if self._face_down is not None:  # перше визначення положення не подія
                out.append(("flip_down" if side else "flip_up", "tap"))
            self._face_down = side
            self._face_time = 0.0

    def _shake(self, jolt: float, out: list) -> None:
        # Коли трусять по-справжньому, між ривками прискорення не падає до спокою, а лише слабшає.
        # Тому новий ривок: прискорення впало вдвічі від піку, а тоді знову зросло вдвічі.
        if self._swing:
            self._swing_peak = max(self._swing_peak, jolt)
            if jolt < self._swing_peak / 2:
                self._swing, self._swing_low = False, jolt
            started = False
        else:
            self._swing_low = min(self._swing_low, jolt)
            started = jolt > max(self.JOLT, self._swing_low * 2)
            if started:
                self._swing, self._swing_peak = True, jolt
        if self._t < self._shake_until:
            if jolt > self.JOLT:  # ще трусять: це той самий жест
                self._shake_until = self._t + self.SHAKE_PAUSE
        elif started:
            self._jolts = [t for t in self._jolts if self._t - t < self.JOLT_WINDOW] + [self._t]
            if len(self._jolts) >= self.JOLTS:
                self._jolts = []
                self._shake_until = self._t + self.SHAKE_PAUSE
                out.append(("shake", "tap"))
