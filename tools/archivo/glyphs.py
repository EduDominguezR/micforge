from fontTools.ttLib import TTFont
f = TTFont(r"C:\mfbuild\assets\fonts\cyber-jp.ttf")
cps = sorted({c for t in f["cmap"].tables for c in t.cmap})
print(" ".join(f"U+{c:04X}" for c in cps))
