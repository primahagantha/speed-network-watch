#!/usr/bin/env python3
"""Generate Speed Network Watch brand icons without external Python dependencies.

Writes:
  - assets/icon.ico          (multi-size PNG-compressed ICO: 16, 24, 32, 48, 64, 128, 256)
  - assets/icon.png          (256x256 RGBA PNG)
  - assets/logo.svg          (vector logo used by README)
  - dist/unpacked/icon.ico   (copy used by portable package docs/scripts)

Design: rounded dark-navy square (#0B1220 -> #131E33) with cyan download arrow (left)
and violet upload arrow (right) representing bidirectional throughput.
"""
from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def _chunk(kind: bytes, payload: bytes) -> bytes:
    return (
        struct.pack(">I", len(payload))
        + kind
        + payload
        + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
    )


def encode_png(rgba: bytes, width: int, height: int) -> bytes:
    stride = width * 4
    raw = bytearray()
    for y in range(height):
        raw.append(0)  # filter type 0 (None)
        raw.extend(rgba[y * stride : (y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + _chunk(b"IHDR", ihdr)
        + _chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + _chunk(b"IEND", b"")
    )


def _inside_round_rect(x: float, y: float, size: float, radius: float) -> bool:
    r = radius
    cx = min(max(x, r), size - r)
    cy = min(max(y, r), size - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def _in_polygon(px: float, py: float, poly: list[tuple[float, float]]) -> bool:
    inside = False
    n = len(poly)
    j = n - 1
    for i in range(n):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if ((yi > py) != (yj > py)) and (
            px < (xj - xi) * (py - yi) / ((yj - yi) or 1e-9) + xi
        ):
            inside = not inside
        j = i
    return inside


def render_rgba(size: int) -> bytes:
    s = float(size)
    scale = s / 256.0
    buf = bytearray(size * size * 4)

    # Arrow polygons in 256-space (thick stems + wide heads).
    down_poly = [
        (68, 44), (108, 44), (108, 132), (136, 132),
        (88, 212), (40, 132), (68, 132),
    ]
    up_poly = [
        (148, 44), (188, 44), (188, 124), (216, 124),
        (168, 204 - 140 + 140), (120, 124), (148, 124),
    ]
    # Explicit clean up arrow: tip at (168, 44).
    up_poly = [
        (168, 44), (216, 124), (188, 124),
        (188, 212), (148, 212), (148, 124), (120, 124),
    ]

    # Supersample 4x per pixel edge for anti-aliasing on small tray sizes.
    for y in range(size):
        for x in range(size):
            cov_bg = 0
            cov_down = 0
            cov_up = 0
            cov_border = 0
            for sy in (0.125, 0.375, 0.625, 0.875):
                for sx in (0.125, 0.375, 0.625, 0.875):
                    ux = (x + sx) / scale
                    uy = (y + sy) / scale
                    if _inside_round_rect(ux, uy, 256.0, 52.0):
                        cov_bg += 1
                    inner = _inside_round_rect(ux - 5, uy - 5, 246.0, 47.0)
                    if _inside_round_rect(ux, uy, 256.0, 52.0) and not inner:
                        cov_border += 1
                    if _in_polygon(ux, uy, down_poly):
                        cov_down += 1
                    if _in_polygon(ux, uy, up_poly):
                        cov_up += 1
            total = 16
            a_bg = cov_bg / total
            if a_bg <= 0.0:
                continue
            # Vertical gradient #0F1B33 (top) -> #0B1220 (bottom)
            t = min(max((y + 0.5) / s, 0.0), 1.0)
            r = 15 * (1 - t) + 11 * t
            g = 27 * (1 - t) + 18 * t
            b = 51 * (1 - t) + 32 * t
            # Subtle border #2C436B
            bmix = cov_border / total
            r = r * (1 - bmix * 0.7) + 44 * (bmix * 0.7)
            g = g * (1 - bmix * 0.7) + 67 * (bmix * 0.7)
            b = b * (1 - bmix * 0.7) + 107 * (bmix * 0.7)

            # Composite arrows over background.
            ad = (cov_down / total) * a_bg
            au = (cov_up / total) * a_bg
            if ad > 0:
                r = r * (1 - ad) + 34 * ad
                g = g * (1 - ad) + 211 * ad
                b = b * (1 - ad) + 238 * ad
            if au > 0:
                r = r * (1 - au) + 167 * au
                g = g * (1 - au) + 139 * au
                b = b * (1 - au) + 250 * au

            alpha = int(round(a_bg * 255))
            idx = (y * size + x) * 4
            buf[idx] = int(round(min(255, max(0, r))))
            buf[idx + 1] = int(round(min(255, max(0, g))))
            buf[idx + 2] = int(round(min(255, max(0, b))))
            buf[idx + 3] = alpha
    return bytes(buf)


def build_ico(pngs: list[tuple[int, bytes]]) -> bytes:
    header = struct.pack("<HHH", 0, 1, len(pngs))
    offset = 6 + 16 * len(pngs)
    entries = bytearray()
    body = bytearray()
    for size, data in pngs:
        w = 0 if size >= 256 else size
        h = 0 if size >= 256 else size
        entries.extend(
            struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(data), offset)
        )
        body.extend(data)
        offset += len(data)
    return header + bytes(entries) + bytes(body)


def main() -> None:
    sizes = [16, 24, 32, 48, 64, 128, 256]
    pngs = [(s, encode_png(render_rgba(s), s, s)) for s in sizes]
    ico = build_ico(pngs)

    assets = ROOT / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    (assets / "icon.ico").write_bytes(ico)
    (assets / "icon.png").write_bytes(pngs[-1][1])

    logo_svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#0F1B33"/>
      <stop offset="100%" stop-color="#0B1220"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="256" height="256" rx="52" fill="url(#bg)" stroke="#2C436B" stroke-width="8"/>
  <polygon points="68,44 108,44 108,132 136,132 88,212 40,132 68,132" fill="#22D3EE"/>
  <polygon points="168,44 216,124 188,124 188,212 148,212 148,124 120,124" fill="#A78BFA"/>
</svg>
"""
    (assets / "logo.svg").write_text(logo_svg, encoding="utf-8", newline="\n")

    unpacked = ROOT / "dist" / "unpacked"
    unpacked.mkdir(parents=True, exist_ok=True)
    (unpacked / "icon.ico").write_bytes(ico)

    print(f"Generated icons ({len(pngs)} ICO frames) in assets/ and dist/unpacked/")


if __name__ == "__main__":
    main()
