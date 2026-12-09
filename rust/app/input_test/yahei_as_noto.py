"""Microsoft YaHei under the name "Noto Sans CJK SC", for the render tests' pictures on Windows.

The test-only windows (SettingsWindow, HistoryWindow, the guests and blacklist pages on their own) ask for
"Noto Sans CJK SC", which Linux CI has and Windows does not. On Windows the font lookup then falls back to a Japanese
font that has no simplified characters (规, 动, 题, 欢, 过, 识...), so those characters were left out of the pictures.
In the app itself these pages sit inside the main window, which asks for Microsoft YaHei (shell::font_family), so the
player always sees them whole. This copy makes the pictures match what the player sees. Run: python yahei_as_noto.py <out>
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTCollection

NAME = "Noto Sans CJK SC"


def renamed(source: str, style: str, out: Path) -> None:
    font = TTCollection(source).fonts[0]  # Microsoft YaHei (the second is Microsoft YaHei UI)
    names = font["name"]
    full = NAME if style == "Regular" else f"{NAME} {style}"
    for record in list(names.names):
        if record.nameID in (1, 16):
            names.setName(NAME, record.nameID, record.platformID, record.platEncID, record.langID)
        elif record.nameID in (2, 17):
            names.setName(style, record.nameID, record.platformID, record.platEncID, record.langID)
        elif record.nameID == 4:
            names.setName(full, 4, record.platformID, record.platEncID, record.langID)
        elif record.nameID == 6:
            names.setName(full.replace(" ", "") + "-YaHei", 6, record.platformID, record.platEncID, record.langID)
    path = out / f"yahei-as-noto-{style.lower()}.ttf"
    font.save(str(path))
    print(path, path.stat().st_size)


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    renamed(r"C:\Windows\Fonts\msyh.ttc", "Regular", out)
    renamed(r"C:\Windows\Fonts\msyhbd.ttc", "Bold", out)


if __name__ == "__main__":
    main()
