"""Мови. Кожна мова лежить одним файлом assets/lang/<код>.json (спільні з Rust-версією): "name" (назва мовою самої мови),
"app" (написи фонової частини: стан, іконка біля годинника, помилки) і "ui" (написи вікна).

Нова мова: скопіюй en.json під новим кодом (наприклад pl.json), переклади значення, перезапусти програму.
Ключі не чіпай. Чого бракує в перекладі, те береться з uk.json.
"""
from __future__ import annotations

import json
from pathlib import Path

FOLDER = Path(__file__).resolve().parents[2] / "assets" / "lang"
BASE = "uk"


def _load() -> dict[str, dict]:
    found = {}
    for path in sorted(FOLDER.glob("*.json")):
        try:
            found[path.stem] = json.loads(path.read_text("utf-8"))
        except (OSError, ValueError):
            pass  # зіпсований файл мови не має ламати програму
    return found


_ALL = _load()
LANGS = tuple(sorted(_ALL, key=lambda code: (code != BASE, code)))  # українська перша
NAMES = {code: _ALL[code].get("name", code) for code in LANGS}

current = BASE


def set_lang(lang: str) -> None:
    global current
    current = lang if lang in _ALL else BASE


def tr(key: str, *args) -> str:
    text = _ALL.get(current, {}).get("app", {}).get(key) or _ALL.get(BASE, {}).get("app", {}).get(key, key)
    return text.format(*args)
