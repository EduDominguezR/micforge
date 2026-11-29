from pathlib import Path
from struct import pack
from zlib import compress, crc32


def write_tile(name, size, pixel):
    def chunk(kind, data):
        return pack(">I", len(data)) + kind + data + pack(">I", crc32(kind + data))

    rows = b"".join(
        b"\0" + bytes(channel for x in range(size) for channel in pixel(x, y))
        for y in range(size)
    )
    out = Path(__file__).resolve().parents[1] / "assets" / "cyberpunk" / name
    out.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", compress(rows))
        + chunk(b"IEND", b"")
    )


write_tile("crt-tile.png", 4, lambda x, y: (0, 0, 0, 26 if y == 0 else 0))
write_tile(
    "edge-solid.png", 16,
    lambda x, y: (255, 255, 255, 255 if 7 <= x + y <= 23 else 0),
)
write_tile(
    "flatline-night.png", 16,
    lambda x, y: (252, 238, 10, 89) if (x + y) % 16 < 8 else (0, 0, 0, 89),
)
write_tile(
    "flatline-edge.png", 16,
    lambda x, y: (255, 46, 136, 89) if (x + y) % 16 < 8 else (159, 103, 255, 89),
)
