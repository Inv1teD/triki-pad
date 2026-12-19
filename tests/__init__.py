"""Тести. Програма лежить у src і імпортує свої модулі просто за назвою, тож src має бути в шляху пошуку."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
