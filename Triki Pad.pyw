"""Запускає Triki Pad без вікна, лише з іконкою біля годинника.

Автозапуск веде сюди, а не на pythonw.exe: інакше Windows підписує його просто «Python».
"""
import subprocess
from pathlib import Path

folder = Path(__file__).resolve().parent
subprocess.Popen([folder / ".venv/Scripts/pythonw.exe", folder / "src/app.py", "--tray"], cwd=folder)
