"""Stage 6's variety audit: contact sheets of 1 km squares from `ranges-preview audit` dumps (docs/status.md).

    python tools/audit.py OUT.png NAME=DUMP.bin [NAME=DUMP.bin ...] [--eulyxian PATH.png]

Each square gets three panels: the relief (height colour, hillshade, contours every 16 blocks, water: the same
colouring as eulyxian-analysis/crop.py, so the two can be set side by side), the ground cover (the surface rule's cover
codes, coloured by kind) and the palette biomes with the groves over them.
"""
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw

COVER = {
    -2: (45, 95, 200),     # water
    -1: (120, 170, 90),    # the biome's own ground
    1: (70, 140, 60),      # moss
    3: (150, 150, 150),    # gravel
    4: (225, 210, 150),    # sand
    5: (160, 160, 180),    # clay
    6: (95, 75, 60),       # mud
    7: (110, 110, 110),    # rock
    8: (130, 95, 60),      # dirt
    9: (150, 115, 80),     # coarse dirt
    10: (110, 80, 50),     # podzol
    11: (140, 105, 75),    # rooted dirt
    12: (125, 125, 125),   # cobblestone
    13: (90, 120, 90),     # mossy cobblestone
    14: (150, 190, 240),   # packed ice
    15: (200, 110, 50),    # red sand
    16: (215, 200, 140),   # sandstone
    17: (170, 90, 60),     # terracotta
    18: (135, 135, 135),   # outcrop
    19: (220, 90, 20),     # magma
    20: (70, 70, 75),      # basalt top
    21: (110, 160, 255),   # blue ice
    22: (95, 95, 95),      # a landform's rock
    23: (60, 60, 65),      # a landform's basalt
}


def load(path):
    raw = open(path, 'rb').read()
    n = struct.unpack('<i', raw[:4])[0]
    a = np.frombuffer(raw[4:], dtype='<f4').reshape(n, n, 6)
    return a


def relief(a, step):
    g, w = a[..., 0], a[..., 1]
    wet = (w > g) | (g < 63)
    gy, gx = np.gradient(g / step)
    sh = np.clip(0.75 + 0.5 * (-gx - gy), 0.25, 1.4)
    h = np.clip((g - 63) / 200, 0, 1)
    rgb = np.stack([110 + 140 * h, 150 + 70 * h - 60 * h * h, 90 + 130 * h], -1) * sh[..., None]
    c = (np.floor(g / 16) != np.floor(np.roll(g, 1, 0) / 16)) | (np.floor(g / 16) != np.floor(np.roll(g, 1, 1) / 16))
    rgb[c & ~wet] *= 0.8
    rgb[wet & ((w <= 64) | (g < 63))] = [45, 95, 200]
    rgb[wet & (w > 64)] = [0, 220, 255]
    rgb[a[..., 5] > 0] = [200, 40, 40]
    return np.clip(rgb, 0, 255).astype(np.uint8)


def cover(a):
    code = np.round(a[..., 2]).astype(int)
    rgb = np.zeros(code.shape + (3,), np.uint8)
    for k, col in COVER.items():
        rgb[code == k] = col
    unknown = ~np.isin(code, list(COVER))
    rgb[unknown] = (255, 0, 255)
    return rgb


def biomes(a):
    b = np.round(a[..., 3]).astype(int)
    rng = np.random.default_rng(3)
    pal = rng.integers(60, 230, size=(64, 3))
    rgb = pal[np.clip(b, 0, 63)].astype(np.float32)
    rgb[b < 0] = (45, 95, 200)
    grove = a[..., 4]
    rgb = rgb * (1 - 0.55 * grove[..., None])
    return np.clip(rgb, 0, 255).astype(np.uint8)


def main():
    out = sys.argv[1]
    rows = []
    eul = None
    args = sys.argv[2:]
    if '--eulyxian' in args:
        i = args.index('--eulyxian')
        eul = Image.open(args[i + 1]).convert('RGB')
        args = args[:i] + args[i + 2:]
    for spec in args:
        name, path = spec.split('=', 1)
        a = load(path)
        n = a.shape[0]
        step = max(1, 1024 // n)
        panels = [Image.fromarray(relief(a, step)), Image.fromarray(cover(a)), Image.fromarray(biomes(a))]
        size = 340
        panels = [p.resize((size, size), Image.NEAREST) for p in panels]
        row = Image.new('RGB', (size * 3 + 16, size + 18), (255, 255, 255))
        for k, p in enumerate(panels):
            row.paste(p, (k * (size + 8), 18))
        ImageDraw.Draw(row).text((4, 3), name, fill=(0, 0, 0))
        rows.append(row)
    if eul is not None:
        e = eul.resize((340, 340), Image.LANCZOS)
        row = Image.new('RGB', (340 * 3 + 16, 358), (255, 255, 255))
        row.paste(e, (0, 18))
        ImageDraw.Draw(row).text((4, 3), 'Eulyxian 1 km (eulyxian-analysis/eulyxian-streams-1km.png)', fill=(0, 0, 0))
        rows.insert(0, row)
    W = max(r.width for r in rows)
    sheet = Image.new('RGB', (W, sum(r.height for r in rows)), (255, 255, 255))
    y = 0
    for r in rows:
        sheet.paste(r, (0, y))
        y += r.height
    sheet.save(out)


if __name__ == '__main__':
    main()
