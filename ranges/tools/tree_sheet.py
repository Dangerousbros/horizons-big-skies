"""Draw trees from the blocks the generator placed, side by side, as a contact sheet (docs/trees/new-forms.png).

python ranges/tools/tree_sheet.py DUMPS.jsonl OUT.png PAIRS.json [TITLE]

DUMPS.jsonl: lines from `tree_probe RES SEED dump X Z PART` (a tree's blocks and the ground under it).
PAIRS.json: [[species, old form, "biomes"(, label)], ...]: each species (from two sides, a quarter turn apart) beside an
old form of the same biome (or anything else: the label, "old" unless given, names the first panel).
Isometric, every tree at the same scale (a block is S pixels), seen from the south-east.
"""
import json
import sys

from PIL import Image, ImageDraw, ImageFont

S = 5  # a block's edge in pixels

COLOURS = {
    # leaves
    "oak_leaves": (72, 128, 40), "birch_leaves": (118, 150, 70), "spruce_leaves": (52, 88, 58),
    "dark_oak_leaves": (48, 96, 30), "jungle_leaves": (60, 140, 30), "acacia_leaves": (110, 130, 40),
    "cherry_leaves": (236, 170, 200), "mangrove_leaves": (80, 130, 40), "pale_oak_leaves": (160, 168, 160),
    "azalea_leaves": (90, 130, 50), "flowering_azalea_leaves": (150, 120, 160),
    # wood
    "oak_log": (110, 85, 50), "birch_log": (220, 220, 210), "spruce_log": (70, 50, 30), "dark_oak_log": (60, 42, 25),
    "jungle_log": (95, 75, 35), "acacia_log": (100, 95, 88), "cherry_log": (55, 30, 40), "mangrove_log": (85, 55, 40),
    "pale_oak_log": (90, 80, 76),
    "oak_wood": (100, 78, 46), "birch_wood": (215, 215, 205), "spruce_wood": (66, 47, 28), "dark_oak_wood": (58, 40, 24),
    "jungle_wood": (90, 72, 34), "acacia_wood": (110, 104, 96), "cherry_wood": (55, 30, 40), "mangrove_wood": (92, 48, 38),
    "pale_oak_wood": (128, 120, 112), "pale_oak_log": (128, 120, 112), "stripped_spruce_wood": (150, 112, 64),
    "pale_hanging_moss": (150, 160, 138), "hanging_roots": (150, 110, 90),
    "stripped_oak_log": (200, 165, 105), "stripped_acacia_log": (190, 100, 55), "stripped_birch_log": (205, 180, 120),
    "stripped_spruce_log": (140, 105, 60), "stripped_birch_wood": (205, 180, 120),
    # on trees
    "vine": (40, 100, 20), "cocoa": (150, 90, 40), "bee_nest": (210, 170, 70), "moss_carpet": (90, 120, 45),
    "shelf_mushroom": (180, 120, 70), "hanging_roots": (150, 110, 90), "mangrove_roots": (80, 60, 40),
    "red_mushroom": (190, 40, 40), "brown_mushroom": (150, 110, 80),
    # ground
    "grass_block": (100, 150, 60), "dirt": (130, 95, 65), "coarse_dirt": (120, 90, 65), "podzol": (110, 80, 45),
    "rooted_dirt": (135, 100, 70), "moss_block": (90, 125, 45), "sand": (220, 205, 155), "red_sand": (190, 100, 45),
    "gravel": (130, 125, 120), "stone": (125, 125, 125), "water": (60, 90, 200), "mud": (70, 60, 55),
    "snow_block": (240, 245, 250), "snow": (240, 245, 250), "terracotta": (150, 90, 65), "clay": (160, 165, 180),
    "mycelium": (120, 100, 110), "andesite": (135, 135, 135), "diorite": (190, 190, 190), "granite": (150, 105, 90),
    "tuff": (110, 110, 100), "calcite": (220, 220, 215), "sandstone": (215, 200, 150),
}


def colour(name):
    if name in COLOURS:
        return COLOURS[name]
    for k, v in COLOURS.items():
        if name.endswith(k):
            return v
    if "terracotta" in name:
        return COLOURS["terracotta"]
    return (150, 150, 150)


def shade(c, f):
    return tuple(max(0, min(255, int(v * f))) for v in c)


def project(x, y, z):
    # seen from +x +z: screen x grows with x - z, screen y falls with height and grows with x + z
    return ((x - z) * S * 0.866, (x + z) * S * 0.5 - y * S)


def draw_tree(blocks, turn=0):
    """An image of the blocks (list of (x, y, z, name, ground)), and the pixel of the tree's foot; `turn`: quarter
    turns about the trunk (a second view)."""
    cells = {}
    for b in blocks:
        x, y, z, name = b[0], b[1], b[2], b[3]
        for _ in range(turn):
            x, z = z, -x
        ground = len(b) > 4
        if (x, y, z) in cells and not ground:
            continue
        cells[(x, y, z)] = (name, ground)
    pts = [project(x + dx, y + dy, z + dz) for (x, y, z) in cells for dx in (0, 1) for dy in (0, 1) for dz in (0, 1)]
    minx, maxx = min(p[0] for p in pts), max(p[0] for p in pts)
    miny, maxy = min(p[1] for p in pts), max(p[1] for p in pts)
    w, h = int(maxx - minx) + 4, int(maxy - miny) + 4
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    ox, oy = -minx + 2, -miny + 2

    def poly(corners, fill):
        d.polygon([(project(*c)[0] + ox, project(*c)[1] + oy) for c in corners], fill=fill)

    for (x, y, z) in sorted(cells, key=lambda p: (p[0] + p[2], p[1])):
        name, ground = cells[(x, y, z)]
        c = colour(name)
        if ground:
            c = shade(c, 0.8)
        if name == "water":
            c = (*c, 150)
        top = name in ("grass_block",) and (90, 140, 55) or c
        if (x, y + 1, z) not in cells:
            poly([(x, y + 1, z), (x + 1, y + 1, z), (x + 1, y + 1, z + 1), (x, y + 1, z + 1)], shade(top, 1.0))
        if (x + 1, y, z) not in cells:
            poly([(x + 1, y, z), (x + 1, y + 1, z), (x + 1, y + 1, z + 1), (x + 1, y, z + 1)], shade(c, 0.8))
        if (x, y, z + 1) not in cells:
            poly([(x, y, z + 1), (x + 1, y, z + 1), (x + 1, y + 1, z + 1), (x, y + 1, z + 1)], shade(c, 0.62))
    foot = project(0.5, 0, 0.5)
    return img, (foot[0] + ox, foot[1] + oy)


def main():
    dumps, out, pairs = sys.argv[1], sys.argv[2], json.load(open(sys.argv[3]))
    trees = {}
    for line in open(dumps):
        line = line.strip()
        if line.startswith("{"):
            t = json.loads(line)
            if not t.get("missing"):
                trees.setdefault(t["form"].replace("ranges:tree/", ""), t)
    font = ImageFont.load_default(size=13)
    small = ImageFont.load_default(size=11)
    cell_w, cell_h, label = 210, 380, 44
    panels = 3  # the old form, the species, the species turned
    per_row = 2  # species a row
    rows = (len(pairs) + per_row - 1) // per_row
    sheet = Image.new("RGB", (cell_w * panels * per_row + 20 * (per_row - 1), rows * (cell_h + label) + 40),
                      (245, 243, 236))
    d = ImageDraw.Draw(sheet)
    title = sys.argv[4] if len(sys.argv) > 4 else (
        "Ranges: tree species (two views, a quarter turn apart) beside an old form of the same biome, "
        "drawn from the blocks the generator placed, seed 20261112, all at one scale")
    d.text((10, 10), title, fill=(30, 30, 30), font=font)
    for k, pair in enumerate(pairs):
        new, old, biomes = pair[:3]
        tag = pair[3] if len(pair) > 3 else "old"
        r, c = divmod(k, per_row)
        x0 = c * (cell_w * panels + 20)
        y0 = 40 + r * (cell_h + label)
        d.rectangle([x0, y0, x0 + cell_w * panels - 1, y0 + cell_h + label - 6], outline=(200, 196, 185))
        for j, (form, turn) in enumerate(((old, 0), (new, 0), (new, 1))):
            t = trees.get(form)
            cx = x0 + j * cell_w
            name = (form.removeprefix("before/") + f"  ({tag})") if j == 0 else (form.split("/")[-1].replace("_", " ") if j == 1 else "turned")
            d.text((cx + 6, y0 + 4), name, fill=(20, 20, 20) if j else (110, 110, 110), font=font)
            if not t:
                d.text((cx + 6, y0 + 40), "(not found)", fill=(160, 40, 40), font=small)
                continue
            img, (fx, fy) = draw_tree(t["blocks"], turn)
            px, py = int(cx + cell_w / 2 - fx), int(y0 + cell_h - 40 - fy)
            sheet.paste(img, (px, py), img)
            at = t["at"]
            d.text((cx + 6, y0 + cell_h - 6), f"{at[0]} {at[1]} {at[2]}", fill=(110, 110, 110), font=small)
        d.text((x0 + 6, y0 + 20), biomes, fill=(60, 90, 60), font=small)
    sheet.save(out)
    print(f"{out}: {len(pairs)} pairs, {len(trees)} trees")


if __name__ == "__main__":
    main()
