#!/usr/bin/env python3
"""Convierte las capturas PPM del renderer software a PNG para revisarlas."""
import sys
import zlib
from pathlib import Path


def read_ppm(path: Path):
    data = path.read_bytes()
    if not data.startswith(b"P6"):
        raise SystemExit(f"{path}: no es P6")
    fields = []
    index = 2
    while len(fields) < 3:
        while data[index : index + 1].isspace():
            index += 1
        if data[index : index + 1] == b"#":
            while data[index : index + 1] != b"\n":
                index += 1
            continue
        start = index
        while not data[index : index + 1].isspace():
            index += 1
        fields.append(int(data[start:index]))
    index += 1
    width, height, _ = fields
    return width, height, data[index : index + width * height * 3]


def write_png(path: Path, width: int, height: int, rgb: bytes):
    stride = width * 3
    raw = b"".join(
        b"\x00" + rgb[row * stride : (row + 1) * stride] for row in range(height)
    )

    def chunk(kind: bytes, payload: bytes) -> bytes:
        return (
            len(payload).to_bytes(4, "big")
            + kind
            + payload
            + zlib.crc32(kind + payload).to_bytes(4, "big")
        )

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", width.to_bytes(4, "big") + height.to_bytes(4, "big") + b"\x08\x02\x00\x00\x00")
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    path.write_bytes(png)


source = Path(sys.argv[1])
for ppm in sorted(source.glob("*.ppm")):
    width, height, rgb = read_ppm(ppm)
    write_png(ppm.with_suffix(".png"), width, height, rgb)
    print(f"{ppm.name} -> {ppm.with_suffix('.png').name} ({width}x{height})")
