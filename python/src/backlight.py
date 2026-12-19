"""Яскравість підсвітки клавіатури: NuPhy Air75 V3 і клавіатури з VIA, зокрема IQUNIX MQ80.

NuPhy: той самий канал налаштувань, яким користується NuPhyIO.

Fn+стрілку клавіатура обробляє сама, Windows про неї не знає, тож натиснути її програмно неможливо.
Пакет має 64 байти: 0x55, команда, 0, сума, довжина, зсув (2), режим, дані. Від довжини й далі все йде через XOR
з ключем, який обираємо ми. Відповідь починається з 0xAA і повторює команду та заголовок.
Надсилаємо лише чотири команди, що нижче: серед інших є скидання налаштувань і вхід у режим прошивки.
Протокол описали автори nuphy-mcp, keylight і nuphy-air75-v3-ctl на GitHub.

VIA: окремий HID-інтерфейс (usage page 0xFF60, usage 0x61), звіти по 32 байти. Команди ті, що шле usevia.app:
0x08 прочитати й 0x07 записати значення (канал 3 підсвітка, значення 1 яскравість), 0x09 зберегти канал.
Шкала яскравості в кожної клавіатури своя, її беремо з JSON, який виробник дає для VIA.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes

from lang import tr

VENDOR = 0x19F5
PRODUCTS = 0x1028, 0x1029, 0x102A, 0x2620  # кабелем: ANSI, JIS, ISO; далі приймач 2.4 ГГц
GET_BASE, GET_LIGHT, SET_LIGHT, SET_KEY = 0xA0, 0xD5, 0xD6, 0xEE
# Клавіатури з VIA: (vendor, product) -> найбільша яскравість. Лише перевірені: чужі значення можуть означати інше.
VIA = {(0x320F, 0x5055): 9}  # IQUNIX MQ80 кабелем
VIA_GET, VIA_SET, VIA_SAVE, VIA_LIGHT, VIA_BRIGHTNESS = 0x08, 0x07, 0x09, 3, 1
BRIGHTNESS, COLOUR = 1, 6  # місця в блоці світла: яскравість 0..100 і три байти кольору
KEY = 0x5A
WAIT = 400  # мс на одну відповідь
IO_PENDING = 997

_P = ctypes.c_void_p
_hid = ctypes.WinDLL("hid")
_setup = ctypes.WinDLL("setupapi")
_kernel = ctypes.WinDLL("kernel32", use_last_error=True)


class _Guid(ctypes.Structure):
    _fields_ = [("bytes", ctypes.c_ubyte * 16)]


class _Interface(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("guid", _Guid), ("flags", wintypes.DWORD), ("reserved", ctypes.c_size_t)]


class _Overlapped(ctypes.Structure):
    _fields_ = [("internal", ctypes.c_size_t), ("high", ctypes.c_size_t), ("offset", ctypes.c_uint64),
                ("event", wintypes.HANDLE)]


_setup.SetupDiGetClassDevsW.restype = _P
_setup.SetupDiGetClassDevsW.argtypes = [_P, wintypes.LPCWSTR, _P, wintypes.DWORD]
_setup.SetupDiEnumDeviceInterfaces.argtypes = [_P, _P, _P, wintypes.DWORD, _P]
_setup.SetupDiGetDeviceInterfaceDetailW.argtypes = [_P, _P, _P, wintypes.DWORD, _P, _P]
_setup.SetupDiDestroyDeviceInfoList.argtypes = [_P]
_kernel.CreateFileW.restype = _kernel.CreateEventW.restype = _P
_kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, _P, wintypes.DWORD, wintypes.DWORD, _P]
_kernel.CreateEventW.argtypes = [_P, wintypes.BOOL, wintypes.BOOL, wintypes.LPCWSTR]
_kernel.CloseHandle.argtypes = [_P]
_kernel.ReadFile.argtypes = _kernel.WriteFile.argtypes = [_P, _P, wintypes.DWORD, _P, _P]
_kernel.GetOverlappedResultEx.argtypes = [_P, _P, _P, wintypes.DWORD, wintypes.BOOL]
_kernel.GetOverlappedResult.argtypes = [_P, _P, _P, wintypes.BOOL]
_kernel.CancelIoEx.argtypes = [_P, _P]


class LightError(OSError):
    pass


def packet(command: int, length: int, offset: int = 0, mode: int = 0, data: bytes = b"") -> bytes:
    raw = bytearray(64)
    body = bytes((length, offset & 0xFF, offset >> 8, mode)) + data
    raw[0], raw[1] = 0x55, command
    raw[4:4 + len(body)] = bytes(b ^ KEY for b in body)
    raw[3] = sum(raw[4:]) & 0xFF
    return bytes(raw)


def key_packet() -> bytes:
    raw = bytearray(64)
    raw[0], raw[1], raw[28] = 0x55, SET_KEY, KEY  # цей пакет іде відкрито
    raw[3] = sum(raw[4:]) & 0xFF
    return bytes(raw)


def _all_paths() -> list[str]:
    guid = _Guid()
    _hid.HidD_GetHidGuid(ctypes.byref(guid))
    infos = _setup.SetupDiGetClassDevsW(ctypes.byref(guid), None, None, 0x12)  # лише підключені
    found = []
    try:
        interface, index = _Interface(size=ctypes.sizeof(_Interface)), 0
        while _setup.SetupDiEnumDeviceInterfaces(infos, None, ctypes.byref(guid), index, ctypes.byref(interface)):
            index += 1
            need = wintypes.DWORD()
            _setup.SetupDiGetDeviceInterfaceDetailW(infos, ctypes.byref(interface), None, 0, ctypes.byref(need), None)
            detail = ctypes.create_string_buffer(need.value)
            ctypes.cast(detail, ctypes.POINTER(wintypes.DWORD))[0] = 8  # розмір заголовка структури на x64
            if _setup.SetupDiGetDeviceInterfaceDetailW(infos, ctypes.byref(interface), detail, need, None, None):
                found.append(ctypes.wstring_at(ctypes.addressof(detail) + 4).lower())
    finally:
        _setup.SetupDiDestroyDeviceInfoList(infos)
    return found


def paths() -> list[str]:
    """Канали налаштувань підключених NuPhy, кабель першим."""
    found = _all_paths()
    return [path for product in PRODUCTS for path in found if f"vid_{VENDOR:04x}&pid_{product:04x}&mi_03" in path]


def via_paths() -> list[tuple[str, int]]:
    """Канали VIA підключених клавіатур зі списку VIA і їхня найбільша яскравість."""
    return [(path, top) for (vendor, product), top in VIA.items() for path in _all_paths()
            if f"vid_{vendor:04x}&pid_{product:04x}&mi_" in path and _is_via(path)]


class _Caps(ctypes.Structure):
    _fields_ = [("usage", ctypes.c_ushort), ("page", ctypes.c_ushort), ("rest", ctypes.c_ushort * 43)]


_hid.HidD_GetPreparsedData.argtypes = [_P, ctypes.POINTER(_P)]
_hid.HidD_FreePreparsedData.argtypes = [_P]
_hid.HidP_GetCaps.argtypes = [_P, ctypes.POINTER(_Caps)]


def _is_via(path: str) -> bool:
    file = _kernel.CreateFileW(path, 0, 3, None, 3, 0, None)  # без доступу: лише подивитися, що це за інтерфейс
    if file in (None, _P(-1).value):
        return False
    try:
        data, caps = _P(), _Caps()
        if not _hid.HidD_GetPreparsedData(file, ctypes.byref(data)):
            return False
        _hid.HidP_GetCaps(data, ctypes.byref(caps))
        _hid.HidD_FreePreparsedData(data)
        return (caps.page, caps.usage) == (0xFF60, 0x61)
    finally:
        _kernel.CloseHandle(file)


class Keyboard:
    SIZE = 65  # байт у звіті разом із номером звіту

    def __init__(self, path: str) -> None:
        # читання й запис, спільно з іншими програмами, асинхронно: інакше мовчазна клавіатура завісила б нас
        self._file = _kernel.CreateFileW(path, 0xC0000000, 3, None, 3, 0x40000000, None)
        if self._file in (None, _P(-1).value):
            raise LightError("Клавіатура не відкрилася")
        self._event = _kernel.CreateEventW(None, True, False, None)
        try:
            self.ask(key_packet(), same_header=False)
            self.mode = self.ask(packet(GET_BASE, 8))[0]  # 0 Mac, 1 Windows: світло в кожного своє
            if self.mode > 1:
                raise LightError("Клавіатура відповіла незрозуміло")
        except LightError:
            self.close()
            raise

    def __enter__(self) -> Keyboard:
        return self

    def __exit__(self, *_) -> None:
        self.close()

    def close(self) -> None:
        _kernel.CloseHandle(self._file)
        _kernel.CloseHandle(self._event)

    def _transfer(self, call, buffer) -> None:
        work, done = _Overlapped(event=self._event), wintypes.DWORD()
        if not call(self._file, buffer, self.SIZE, None, ctypes.byref(work)) and ctypes.get_last_error() != IO_PENDING:
            raise LightError("Клавіатуру відключено")
        if not _kernel.GetOverlappedResultEx(self._file, ctypes.byref(work), ctypes.byref(done), WAIT, False):
            _kernel.CancelIoEx(self._file, ctypes.byref(work))
            _kernel.GetOverlappedResult(self._file, ctypes.byref(work), ctypes.byref(done), True)
            raise LightError("Клавіатура не відповідає")

    def ask(self, request: bytes, same_header: bool = True) -> bytes:
        self._transfer(_kernel.WriteFile, ctypes.create_string_buffer(b"\0" + request, 65))
        for _ in range(20):  # перед відповіддю можуть прийти інші звіти, наприклад «світло змінилося»
            buffer = ctypes.create_string_buffer(65)
            self._transfer(_kernel.ReadFile, buffer)
            answer = buffer.raw[1:]
            if answer[0] == 0xAA and answer[1] == request[1] and (not same_header or answer[4:8] == request[4:8]):
                if answer[2] == 0xFF:  # так відповідає приймач, коли клавіатура на іншому зв'язку
                    raise LightError("Клавіатура відмовила")
                return bytes(b ^ KEY for b in answer[8:])
        raise LightError("Клавіатура не відповідає")

    def read(self) -> bytes:
        light = self.ask(packet(GET_LIGHT, 17, 0, self.mode))[:17]
        if light[BRIGHTNESS] > 100:
            raise LightError("Клавіатура відповіла незрозуміло")
        return light

    def write(self, offset: int, data: bytes) -> None:
        self.ask(packet(SET_LIGHT, len(data), offset, self.mode, data))


class ViaKeyboard(Keyboard):
    SIZE = 33

    def __init__(self, path: str) -> None:  # без привітання NuPhy: VIA відповідає одразу
        self._file = _kernel.CreateFileW(path, 0xC0000000, 3, None, 3, 0x40000000, None)
        if self._file in (None, _P(-1).value):
            raise LightError("Клавіатура не відкрилася")
        self._event = _kernel.CreateEventW(None, True, False, None)

    def ask(self, *command: int) -> bytes:
        self._transfer(_kernel.WriteFile, ctypes.create_string_buffer(bytes((0, *command)), self.SIZE))
        for _ in range(20):
            buffer = ctypes.create_string_buffer(self.SIZE)
            self._transfer(_kernel.ReadFile, buffer)
            answer = buffer.raw[1:]
            if answer[0] == 0xFF:  # «не знаю такої команди»
                raise LightError("Клавіатура відмовила")
            if answer[:len(command[:3])] == bytes(command[:3]):  # відповідь повторює команду
                return answer
        raise LightError("Клавіатура не відповідає")

    def brightness(self) -> int:
        return self.ask(VIA_GET, VIA_LIGHT, VIA_BRIGHTNESS)[3]

    def set_brightness(self, level: int) -> None:
        self.ask(VIA_SET, VIA_LIGHT, VIA_BRIGHTNESS, level)
        self.ask(VIA_SAVE, VIA_LIGHT)  # інакше після перепідключення повернеться стара


def via_level(now: int, top: int, percent: int) -> int:
    """Відсотки кроку -> рівень на шкалі 0..top. Навіть малий крок рухає хоча б на один рівень."""
    step = round(percent * top / 100) or (1 if percent > 0 else -1)
    return min(top, max(0, now + step))


def changes(light: bytes, percent: int) -> list[tuple[int, bytes]]:
    """Що записати, щоб змінити яскравість. На межі нічого: кожен запис зношує пам'ять клавіатури."""
    now, colour = light[BRIGHTNESS], light[COLOUR:COLOUR + 3]
    wanted = min(100, max(0, now + percent))
    if wanted == now:
        return []
    writes = [(BRIGHTNESS, bytes((wanted,)))]
    # Колір буває збережено вже притемненим, і тоді клавіатура губить його, пройшовши через 0%. Повний колір вона тримає.
    if 0 < now < 100 and abs(max(colour) - now * 2.55) < 2:
        writes.append((COLOUR, bytes(round(c * 255 / max(colour)) for c in colour)))
    return writes


def turn(percent: int) -> None:
    """Змінити яскравість від тієї, що є зараз."""
    for path in paths():
        try:
            with Keyboard(path) as keyboard:
                for offset, data in changes(keyboard.read(), percent):
                    keyboard.write(offset, data)
                return
        except LightError:
            continue
    for path, top in via_paths():
        try:
            with ViaKeyboard(path) as keyboard:
                now = keyboard.brightness()
                if (wanted := via_level(now, top, percent)) != now:
                    keyboard.set_brightness(wanted)
                return
        except LightError:
            continue
    raise LightError(tr("no_light"))
