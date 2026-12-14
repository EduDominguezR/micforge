from argparse import ArgumentParser
from pathlib import Path

from fontTools.ttLib import TTFont


def main():
    parser = ArgumentParser(description="Inspecciona familias y cobertura Unicode de fuentes.")
    parser.add_argument("fonts", nargs="*", type=Path)
    parser.add_argument("--glyphs", action="store_true", help="Lista los puntos de código Unicode.")
    args = parser.parse_args()
    fonts = args.fonts or sorted(
        (Path(__file__).resolve().parents[1] / "assets" / "fonts").glob("*.ttf")
    )
    for path in fonts:
        with TTFont(path, fontNumber=0) as font:
            names = set()
            for record in font["name"].names:
                if record.nameID == 1:
                    try:
                        names.add(record.toUnicode())
                    except UnicodeError:
                        pass
            print(f"{path.name}: {sorted(names)}")
            if args.glyphs:
                codepoints = sorted(
                    {cp for table in font["cmap"].tables if table.isUnicode() for cp in table.cmap}
                )
                print(" ".join(f"U+{cp:04X}" for cp in codepoints))


if __name__ == "__main__":
    main()
