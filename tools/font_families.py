from pathlib import Path
from fontTools.ttLib import TTFont
for p in sorted(Path(r"C:\mfbuild\assets\fonts").glob("*.ttf")):
    f = TTFont(p, fontNumber=0)
    names = set()
    for rec in f["name"].names:
        if rec.nameID == 1:
            try:
                names.add(rec.toUnicode())
            except Exception:
                pass
    print(f"{p.name}: {sorted(names)}")
