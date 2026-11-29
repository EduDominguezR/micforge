#!/usr/bin/env python3
"""Regenera las fuentes OFL de Aura y Aero desde un checkout de google/fonts."""
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

source = Path(sys.argv[1])
destination = Path(__file__).resolve().parents[1] / "assets/fonts"
families = [
    ("chakrapetch", "ChakraPetch", "Forge Circuit", [(500, "Medium"), (700, "Bold")]),
    ("barlowcondensed", "BarlowCondensed", "Forge Condensed", [(600, "SemiBold"), (700, "Bold")]),
    ("teko", "Teko", "Forge Numeric", [(500, "Medium"), (600, "SemiBold")]),
    ("plusjakartasans", "PlusJakartaSans", "Forge Aura", [(500, "Medium"), (700, "Bold")]),
    ("spacegrotesk", "SpaceGrotesk", "Forge Reading", [(500, "Medium"), (600, "SemiBold")]),
]
for slug, original, renamed, weights in families:
    directory = source / "ofl" / slug
    license_lines = (directory / "OFL.txt").read_text(encoding="utf-8").splitlines()
    (destination / f"{slug}-OFL.txt").write_text("\n".join(line.rstrip() for line in license_lines) + "\n", encoding="utf-8")
    for weight, style in weights:
        static = directory / f"{original}-{style}.ttf"
        font = TTFont(static if static.exists() else directory / f"{original}[wght].ttf")
        if "fvar" in font:
            font = instantiateVariableFont(font, {"wght": weight})
        names = font["name"]
        for record in list(names.names):
            if record.nameID in (1, 2, 3, 4, 6, 16, 17, 18, 21, 22, 25):
                names.removeNames(record.nameID, record.platformID, record.platEncID, record.langID)
        postscript = renamed.replace(" ", "") + "-" + style
        for ident, value in {1: renamed, 2: style,
                             3: postscript, 4: renamed + " " + style, 6: postscript, 16: renamed, 17: style}.items():
            names.setName(value, ident, 3, 1, 0x409)
        options = subset.Options()
        options.hinting = False
        options.glyph_names = True
        options.layout_features = ["*"]
        options.notdef_outline = True
        sub = subset.Subsetter(options=options)
        sub.populate(unicodes=list(range(32, 127)) + list(range(160, 256)) + [0x2026, 0x2192, 0x2212, 0x221e, 0x22ef, 0x2715])
        sub.subset(font)
        if slug == "plusjakartasans":
            # El espacio original (0.173 em) pega las palabras en las etiquetas
            # españolas; conservamos el resto de métricas y lo llevamos a 0.25 em.
            width = round(font["head"].unitsPerEm * 0.25)
            cmap = font.getBestCmap()
            for codepoint in (0x20, 0xA0):
                glyph = cmap.get(codepoint)
                if glyph is not None:
                    font["hmtx"][glyph] = (width, font["hmtx"][glyph][1])
        font.save(destination / f"{slug}-{weight}.ttf")
