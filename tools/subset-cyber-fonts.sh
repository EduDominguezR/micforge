#!/usr/bin/env bash
set -euo pipefail
# Input: original fonts and OFL licenses from google/fonts, named as below.
src=${1:?Indica la carpeta con las fuentes OFL originales}
out="$(cd "$(dirname "$0")/../assets/fonts" && pwd)"
for family in rajdhani sharetechmono orbitron notosansjp; do
  cp "$src/$family-OFL.txt" "$out/$family-OFL.txt"
done
for family in orbitron notosansjp; do
  source=$(find "$src" -maxdepth 1 -name "$family-*.ttf" -print -quit)
  fonttools varLib.instancer "$source" wght=700 --output="$out/$family-static.ttf"
done
common=U+0020-007E,U+00A0-00FF,U+2010-203A,U+2212,U+25A0-25FF
pyftsubset "$src/rajdhani-Rajdhani-Bold.ttf" --unicodes="$common" --output-file="$out/cyber-rajdhani.ttf"
pyftsubset "$src/sharetechmono-ShareTechMono-Regular.ttf" --unicodes="$common" --output-file="$out/cyber-mono.ttf"
pyftsubset "$out/orbitron-static.ttf" --unicodes="$common" --output-file="$out/cyber-orbitron.ttf"
pyftsubset "$out/notosansjp-static.ttf" --text-file="$(dirname "$0")/cyber-glyphs.txt" --output-file="$out/cyber-jp.ttf"
rm "$out/"{orbitron,notosansjp}-static.ttf
python3 - "$out" <<'PY'
from pathlib import Path
from sys import argv
from fontTools.ttLib import TTFont

for suffix, family in {
    "rajdhani": "MicForge Tactical", "mono": "MicForge Terminal",
    "orbitron": "MicForge Wide", "jp": "MicForge Kana",
}.items():
    path = Path(argv[1]) / f"cyber-{suffix}.ttf"
    font = TTFont(path)
    names = font["name"]
    style = "Regular" if suffix == "mono" else "Bold"
    values = {1: family, 2: style, 3: family + " " + style,
              4: family + " " + style, 6: family.replace(" ", "") + "-" + style,
              16: family, 17: style}
    names.names = [n for n in names.names if n.nameID not in values]
    for identifier, value in values.items():
        names.setName(value, identifier, 3, 1, 0x409)
        names.setName(value, identifier, 1, 0, 0)
    font.save(path)
PY
