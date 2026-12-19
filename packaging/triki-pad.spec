# Збірка Triki Pad.exe: packaging\build.bat. Тека з exe лежить у dist\Triki Pad.
# Один exe на все: фонова частина, а з прапорцем --window він же відкриває вікно.
from pathlib import Path

from PyInstaller.utils.hooks import collect_submodules

ROOT = Path(SPECPATH).parent
SRC = ROOT / "src"

a = Analysis(
    [str(SRC / "app.py")],
    pathex=[str(SRC)],
    datas=[(str(SRC / "ui"), "ui"), (str(SRC / "icon.ico"), ".")],
    hiddenimports=["app", "window", "backlight", "link", "tray", "mouse", *collect_submodules("bleak.backends.winrt"), *collect_submodules("winrt")],
    excludes=["tkinter", "unittest", "pydoc", "test"],
)
pyz = PYZ(a.pure)
exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="Triki Pad",
    icon=str(SRC / "icon.ico"),
    version=str(Path(SPECPATH) / "version.txt"),
    console=False,
)
coll = COLLECT(exe, a.binaries, a.datas, name="Triki Pad")
