"""Font subsets for the language tables (plan M31).

    python tools/fonts.py

Downloads the source fonts once (Google Fonts repo, SIL OFL) into target/fontsrc, then writes assets/fonts/:
Fira Mono Regular whole (Latin, Cyrillic: every language's base font), and Noto Sans JP / SC / KR / Arabic at
weight 400 cut down to the characters their table uses (plus every language's own name), so the exe and APK stay
small. Rerun after editing lang/ja.txt, zh.txt, ko.txt or ar.txt; `lang::tests::fonts_cover_every_table` fails
until then. Needs `pip install fonttools`.
"""

import pathlib
import shutil
import urllib.request

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / "target" / "fontsrc"
OUT = ROOT / "assets" / "fonts"
BASE = "https://github.com/google/fonts/raw/main/ofl/"

# output name, source path in the repo, the table it serves, axis pins
NOTO = [
    ("NotoSansJP-subset.ttf", "notosansjp/NotoSansJP%5Bwght%5D.ttf", "ja", {"wght": 400}),
    ("NotoSansSC-subset.ttf", "notosanssc/NotoSansSC%5Bwght%5D.ttf", "zh", {"wght": 400}),
    ("NotoSansKR-subset.ttf", "notosanskr/NotoSansKR%5Bwght%5D.ttf", "ko", {"wght": 400}),
    ("NotoSansArabic-subset.ttf", "notosansarabic/NotoSansArabic%5Bwdth,wght%5D.ttf", "ar", {"wght": 400, "wdth": 100}),
]


def fetch(path):
    dest = SRC / path.split("/")[-1].replace("%5B", "[").replace("%5D", "]")
    if not dest.exists():
        SRC.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(BASE + path) as r:
            dest.write_bytes(r.read())
    return dest


def table_text(code):
    """The translations of lang/<code>.txt (every second line of each block)."""
    text = []
    for block in (ROOT / "lang" / f"{code}.txt").read_text(encoding="utf-8").split("\n\n"):
        lines = [l for l in block.splitlines() if l and not l.startswith("#")]
        if len(lines) == 2:
            text.append(lines[1])
    return "".join(text)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    shutil.copy(fetch("firamono/FiraMono-Regular.ttf"), OUT / "FiraMono-Regular.ttf")
    names = "".join(c for c in (ROOT / "src" / "lang" / "mod.rs").read_text(encoding="utf-8") if ord(c) > 127)
    for out, path, code, pins in NOTO:
        font = instancer.instantiateVariableFont(TTFont(fetch(path)), pins)
        chars = sorted(set(table_text(code) + names + " "))
        opts = subset.Options()
        opts.layout_features = ["*"]
        opts.name_IDs = ["*"]
        opts.notdef_outline = True
        sub = subset.Subsetter(opts)
        sub.populate(unicodes=[ord(c) for c in chars])
        sub.subset(font)
        # The instancer keeps the variable font's default name ("... Thin"); parley looks fonts up by family.
        family = font["name"].getDebugName(16) or font["name"].getDebugName(1)
        for rec in list(font["name"].names):
            if rec.nameID in (16, 17):
                font["name"].removeNames(nameID=rec.nameID)
        font["name"].setName(family, 1, 3, 1, 0x409)
        font["name"].setName("Regular", 2, 3, 1, 0x409)
        font.save(OUT / out)
        print(f"{out}: {len(chars)} characters, {(OUT / out).stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
