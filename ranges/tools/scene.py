"""Draw a square of generated blocks obliquely, at walking scale (the small-scale features' contact sheets).

python ranges/tools/scene.py SCENE.txt OUT.png [--px 4] [--from se|sw|ne|nw] [--title TEXT] [--bare] [--floor] [--clear]

SCENE.txt: the output of `scene_probe RES SEED X0 Z0 SIZE` (every column's blocks, top first, down to its ground).
Each block is a cube seen from above one corner (isometric, the sun from the north-west); plants are small tufts,
snow layers and carpets thin slabs. Blocks hidden by their neighbours are skipped. --bare leaves the leaves out
(to see a wood's floor).
"""
import argparse
import hashlib
import sys

from PIL import Image, ImageDraw, ImageFont

C = {
    "grass_block": (98, 148, 58), "dirt": (128, 92, 62), "coarse_dirt": (112, 84, 60), "podzol": (104, 76, 42),
    "rooted_dirt": (125, 90, 65), "mud": (70, 60, 55), "moss_block": (88, 122, 44), "moss_carpet": (92, 128, 48),
    "sand": (222, 208, 160), "red_sand": (190, 102, 48), "sandstone": (214, 200, 150), "red_sandstone": (180, 98, 40),
    "gravel": (140, 129, 121), "stone": (124, 124, 124), "cobblestone": (112, 112, 112),
    "mossy_cobblestone": (100, 118, 92), "mossy_stone_bricks": (104, 118, 96), "andesite": (136, 136, 138),
    "polished_andesite": (140, 142, 142), "granite": (152, 106, 90), "diorite": (192, 192, 192), "tuff": (108, 110, 100),
    "calcite": (230, 230, 224), "deepslate": (80, 80, 84), "cobbled_deepslate": (76, 76, 80), "basalt": (82, 82, 88),
    "smooth_basalt": (62, 62, 68), "blackstone": (44, 38, 44), "dripstone_block": (134, 108, 92),
    "clay": (160, 166, 178), "terracotta": (152, 94, 68), "white_terracotta": (210, 180, 160),
    "orange_terracotta": (162, 84, 38), "yellow_terracotta": (186, 133, 35), "brown_terracotta": (77, 51, 36),
    "red_terracotta": (143, 61, 46), "light_gray_terracotta": (135, 107, 98),
    "water": (52, 96, 196), "ice": (150, 182, 232), "packed_ice": (132, 164, 218), "blue_ice": (104, 150, 230),
    "snow": (244, 248, 252), "snow_block": (236, 242, 246), "powder_snow": (246, 250, 252),
    "oak_log": (108, 84, 52), "spruce_log": (60, 44, 28), "poplar_log": (196, 192, 170), "shelf_mushroom": (150, 110, 70), "birch_log": (210, 206, 196), "jungle_log": (88, 70, 30),
    "acacia_log": (100, 94, 86), "dark_oak_log": (60, 46, 28), "mangrove_log": (90, 54, 44), "cherry_log": (56, 34, 40),
    "pale_oak_log": (90, 82, 78), "stripped_oak_log": (176, 140, 86),
    "oak_leaves": (60, 118, 40), "spruce_leaves": (44, 84, 52), "birch_leaves": (96, 140, 64),
    "jungle_leaves": (48, 128, 28), "acacia_leaves": (88, 124, 36), "dark_oak_leaves": (44, 96, 28),
    "mangrove_leaves": (70, 120, 40), "azalea_leaves": (84, 120, 48), "flowering_azalea_leaves": (110, 120, 80),
    "cherry_leaves": (232, 170, 196), "pale_oak_leaves": (140, 150, 136),
    "mushroom_stem": (200, 196, 184), "red_mushroom_block": (178, 40, 36), "brown_mushroom_block": (148, 110, 80),
    "magma_block": (150, 60, 20), "lava": (240, 110, 20), "obsidian": (20, 16, 30),
    "bone_block": (220, 216, 196), "hay_block": (180, 150, 40), "smooth_quartz": (236, 230, 222),
    "white_concrete_powder": (226, 228, 228), "suspicious_gravel": (132, 126, 122),
}
PLANT = (90, 140, 50)
FLOWER = {"poppy": (200, 40, 30), "dandelion": (230, 210, 40), "cornflower": (70, 100, 210),
          "oxeye_daisy": (230, 230, 220), "azure_bluet": (210, 220, 230), "allium": (170, 100, 200),
          "red_tulip": (200, 50, 40), "orange_tulip": (230, 120, 40), "white_tulip": (230, 230, 230),
          "pink_tulip": (230, 160, 180), "lily_of_the_valley": (230, 230, 230), "blue_orchid": (60, 160, 220),
          "red_mushroom": (190, 40, 36), "brown_mushroom": (150, 110, 80), "dead_bush": (130, 96, 50),
          "sweet_berry_bush": (60, 100, 40), "pink_petals": (230, 160, 190), "wildflowers": (230, 210, 120),
          "sunflower": (230, 200, 40), "lilac": (200, 150, 200), "rose_bush": (190, 40, 40), "peony": (230, 170, 200)}
THIN = ("snow", "moss_carpet", "_carpet", "pink_petals", "leaf_litter", "wildflowers")
WARNED = set()


def base(name):
    if name in C:
        return C[name]
    for k, v in C.items():
        if name.endswith(k):
            return v
    if name not in WARNED:
        WARNED.add(name)
        print("no colour for", name, file=sys.stderr)
    h = hashlib.md5(name.encode()).digest()
    return (80 + h[0] % 120, 80 + h[1] % 120, 80 + h[2] % 120)


def plant(name):
    if any(t in name for t in ("grass", "fern", "bush", "sapling", "roots", "vine", "seagrass", "kelp", "cane",
                               "propagule", "dripleaf", "lichen", "firefly", "cactus_flower", "leaf_litter")):
        return True
    return name in FLOWER or "flower" in name or "tulip" in name or "mushroom" == name[-8:] and "block" not in name


def shade(c, k, jit=0):
    return tuple(max(0, min(255, int(v * k + jit))) for v in c)


def load(path, bare=False, floor=False):
    with open(path) as f:
        pal = f.readline().split()[1:]
        cols = {}
        for line in f:
            p = line.split()
            if len(p) < 2:
                continue
            x, z = int(p[0]), int(p[1])
            col = [(int(a), pal[int(b)]) for a, b in (q.split(":") for q in p[2:]) if not (bare and pal[int(b)].endswith("leaves"))]
            # --floor: a standing trunk (a run of 4 or more logs from the top) left out, to see the forest floor
            if floor:
                n = 0
                while n < len(col) and col[n][1].endswith(("_log", "_stem")):
                    n += 1
                if n < len(col) and col[0][0] - col[n][0] >= 4:
                    col = col[n:]
            cols[(x, z)] = col
    return cols


def rotate(cols, frm):
    n = max(x for x, _ in cols) + 1
    out = {}
    for (x, z), v in cols.items():
        # the camera sits above the +x +z corner after the turn
        if frm == "se":
            k = (x, z)
        elif frm == "sw":
            k = (z, n - 1 - x)
        elif frm == "nw":
            k = (n - 1 - x, n - 1 - z)
        else:
            k = (n - 1 - z, x)
        out[k] = v
    return out


def draw(cols, px, title, marks=(), clear=False, flat=0.5):
    blocks = {}
    for (x, z), v in cols.items():
        for y, b in v:
            blocks[(x, y, z)] = b
    # a steep column's side down to its lowest neighbour's ground, in its deepest block (the dump stops 4 into it)
    low = {k: v[-1][0] for k, v in cols.items() if v}
    for (x, z), v in cols.items():
        if not v:
            continue
        floor = min(low.get((x + dx, z + dz), v[-1][0]) for dx, dz in ((1, 0), (0, 1), (-1, 0), (0, -1)))
        for y in range(floor, v[-1][0]):
            blocks[(x, y, z)] = v[-1][1]
    solid = {k for k, b in blocks.items() if not plant(b) and not any(t in b for t in THIN) and b != "water"}
    ys = [y for (_, y, _) in blocks]
    ylo, yhi = min(ys), max(ys)
    n = max(x for x, _ in cols) + 1
    a, h = px, px * 1.15
    W = int(2 * n * a) + 4 * px
    H = int(2 * n * a * flat + (yhi - ylo) * h + 6 * px) + (26 if title else 0)
    img = Image.new("RGB", (W, H), (236, 238, 242))
    d = ImageDraw.Draw(img)
    ox, oy = n * a + 2 * px, (yhi - ylo) * h + 3 * px + (26 if title else 0)

    def P(x, y, z):
        return (ox + (x - z) * a, oy + (x + z) * a * flat - (y - ylo) * h)

    order = sorted(blocks, key=lambda k: (k[0] + k[2], k[1]))
    for (x, y, z) in order:
        b = blocks[(x, y, z)]
        c = base(b) if not plant(b) else FLOWER.get(b, PLANT)
        jit = (hash((x, y, z)) % 13) - 6
        if b == "gravel":
            # (gravel is speckled: drawn warmer and rougher than the stone about it, as it reads in the game)
            jit = (hash((x, y, z)) % 23) - 11
        if plant(b):
            if (x + 1, y, z) in solid and (x, y, z + 1) in solid:
                continue
            t, l, r = P(x + 0.5, y + 0.6, z + 0.5), P(x + 0.5, y, z + 0.5), P(x + 0.5, y, z + 0.5)
            d.line([P(x + 0.3, y, z + 0.7), P(x + 0.5, y + 0.55, z + 0.5), P(x + 0.7, y, z + 0.3)],
                   fill=shade(c, 0.95, jit), width=max(1, px // 2))
            continue
        top_h = 0.15 if any(t in b for t in THIN) else 1.0
        y1 = y + top_h
        if (x, y + 1, z) not in solid or top_h < 1:
            k = 1.0 if b != "water" else 1.05
            if clear and b == "water":
                # --clear: shallow water (2 blocks or less) shows its bed through it, tinted
                for dy in (1, 2):
                    bed = blocks.get((x, y - dy, z))
                    if bed is not None and bed != "water":
                        c = tuple(int(0.55 * u + 0.45 * w) for u, w in zip(base(bed), c))
                        break
            d.polygon([P(x, y1, z), P(x + 1, y1, z), P(x + 1, y1, z + 1), P(x, y1, z + 1)], fill=shade(c, k, jit))
        if (x + 1, y, z) not in solid and b != "water":
            d.polygon([P(x + 1, y, z), P(x + 1, y1, z), P(x + 1, y1, z + 1), P(x + 1, y, z + 1)], fill=shade(c, 0.78, jit))
        if (x, y, z + 1) not in solid and b != "water":
            d.polygon([P(x, y, z + 1), P(x + 1, y, z + 1), P(x + 1, y1, z + 1), P(x, y1, z + 1)], fill=shade(c, 0.6, jit))
    # rings round the marked columns' tops (what a close-up is of)
    for (x, z) in marks:
        if (x, z) in cols and cols[(x, z)]:
            cx, cy = P(x + 0.5, cols[(x, z)][0][0] + 1, z + 0.5)
            r = 1.8 * px
            d.ellipse([cx - r, cy - r / 2, cx + r, cy + r / 2], outline=(220, 30, 30), width=max(2, px // 4))
    if title:
        try:
            f = ImageFont.truetype("C:/Windows/Fonts/arial.ttf", 16)
        except OSError:
            f = ImageFont.load_default()
        d.text((8, 4), title, fill=(30, 30, 30), font=f)
    return img


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scene")
    ap.add_argument("out")
    ap.add_argument("--px", type=int, default=4)
    ap.add_argument("--from", dest="frm", default="se")
    ap.add_argument("--title", default="")
    ap.add_argument("--bare", action="store_true")
    ap.add_argument("--clear", action="store_true", help="shallow water shows its bed (tinted)")
    ap.add_argument("--floor", action="store_true", help="leave standing trunks out (4+ logs), to see the forest floor")
    ap.add_argument("--flat", type=float, default=0.5, help="how far the ground recedes (0.5 the usual view; lower: a lower camera)")
    ap.add_argument("--mark", default="", help="columns to ring, x,z;x,z (the dump's own coordinates)")
    a = ap.parse_args()
    raw = load(a.scene, a.bare, a.floor)
    cols = rotate(raw, a.frm)
    marks = []
    if a.mark:
        pts = [tuple(int(v) for v in m.split(",")) for m in a.mark.split(";") if m]
        turned = rotate({**{k: None for k in raw}, **{p: "mark" for p in pts}}, a.frm)
        marks = [k for k, v in turned.items() if v == "mark"]
    img = draw(cols, a.px, a.title, marks, a.clear, a.flat)
    bbox = Image.eval(img, lambda v: 255 - v if v < 230 else 0).getbbox()
    if bbox:
        img = img.crop((max(0, bbox[0] - 6), 0, min(img.width, bbox[2] + 6), min(img.height, bbox[3] + 6)))
    img.save(a.out)


if __name__ == "__main__":
    main()
