"""Draw geothermal patches from the blocks the generator placed, from above, as a contact sheet
(docs/geothermal/kinds.png).

python ranges/tools/geothermal_sheet.py OUT.png TITLE NOTE DUMP.json [DUMP.json ...] [DUMP.json@close ...] [SECTION.json@section ...]

DUMP.json: one line from `fluid_probe RES SEED dump X Z R` (the top block of each column within R of x z).
Each panel is one patch from straight above, a block P pixels, lit from the north-west by the ground's height, with a
close-up of its middle at 3P beside it. A dump marked @close (a small radius about one feature) is drawn whole at 10
pixels a block, the close-ups side by side in a row at the foot. SECTION.json@section: a slice through a feature from
the side ({"label", "cols": [[x, [[y, block], ...]], ...]}, from `fluid_probe RES SEED stack` along a row, by
tools/stack_section.py), drawn at 14 pixels a block beside the close-ups. NOTE: a line of text under the title.
"""
import json
import sys

from PIL import Image, ImageDraw, ImageFont

P = 2

COLOURS = {
    "grass_block": (100, 150, 60), "dirt": (130, 95, 65), "coarse_dirt": (120, 90, 65), "podzol": (110, 80, 45),
    "moss_block": (90, 125, 45), "sand": (220, 205, 155), "red_sand": (190, 100, 45), "sandstone": (215, 200, 150),
    "gravel": (130, 125, 120), "stone": (125, 125, 125), "andesite": (135, 135, 135), "granite": (150, 105, 90),
    "water": (60, 110, 210), "bubble_column": (120, 190, 235), "lava": (240, 110, 20), "magma_block": (150, 60, 20),
    "basalt": (80, 80, 86), "smooth_basalt": (60, 60, 66), "polished_basalt": (90, 90, 96), "blackstone": (42, 36, 42),
    "tuff": (110, 112, 100), "calcite": (232, 232, 226), "diorite": (190, 190, 190), "white_terracotta": (210, 180, 160),
    "orange_terracotta": (162, 84, 38), "yellow_terracotta": (186, 133, 35), "brown_terracotta": (77, 51, 36),
    "light_blue_terracotta": (114, 108, 138), "white_concrete_powder": (226, 228, 228), "smooth_quartz": (236, 230, 222),
    "sulfur": (220, 200, 60), "snow": (245, 248, 250), "snow_block": (240, 244, 246), "ice": (150, 180, 230),
    "packed_ice": (140, 170, 220), "clay": (160, 165, 178), "mud": (70, 60, 55), "terracotta": (152, 94, 68),
    "red_terracotta": (143, 61, 46), "deepslate": (80, 80, 82), "cobblestone": (115, 115, 115),
    "mud": (62, 52, 50), "packed_mud": (142, 106, 79), "black_concrete_powder": (28, 30, 35),
    "potent_sulfur": (205, 185, 60), "stripped_spruce_log": (116, 90, 52), "stripped_birch_log": (196, 176, 118),
    "hay_block": (166, 136, 38), "campfire": (90, 60, 40),
}
PLANT = (95, 140, 55)
LEAVES = (55, 110, 40)


def colour(name, under):
    # water by what shows through it: deep (water under it) darker, a block over a light bed paler
    if name == "water":
        if under == "water":
            return (35, 75, 175)
        if under in ("calcite", "diorite", "smooth_quartz", "white_concrete_powder"):
            return (110, 180, 220)
    if name in COLOURS:
        return COLOURS[name]
    if name.endswith("_leaves"):
        return LEAVES
    if name.endswith("_log") or name.endswith("_wood"):
        return (100, 75, 45)
    # a plant or a carpet: the ground under it, a little greener
    u = COLOURS.get(under, (120, 120, 110))
    return tuple(int(0.6 * a + 0.4 * b) for a, b in zip(u, PLANT))


def render(d, p):
    r = d["r"]
    side = 2 * r + 1
    hy = {}
    for x, z, y, b, u in d["top"]:
        hy[(x, z)] = (y, b, u)
    im = Image.new("RGB", (side * p, side * p), (245, 243, 236))
    px = im.load()
    for (x, z), (y, b, u) in hy.items():
        c = colour(b, u)
        # lit from the north-west by the height step
        n = hy.get((x - 1, z - 1))
        shade = 1.0 if n is None else max(0.7, min(1.25, 1.0 + 0.06 * (y - n[0])))
        if b in ("water", "bubble_column", "lava"):
            shade = 1.0
        c = tuple(max(0, min(255, int(v * shade))) for v in c)
        for i in range(p):
            for j in range(p):
                px[(x + r) * p + i, (z + r) * p + j] = c
    return im


def section(d, p=14):
    cols = d["cols"]
    ys = [y for _, c in cols for y, b in c if b != "air"]
    y0, y1 = min(ys), max(ys) + 2
    im = Image.new("RGB", (len(cols) * p, (y1 - y0 + 1) * p), (215, 230, 245))
    dr = ImageDraw.Draw(im)
    for i, (_, c) in enumerate(cols):
        # under the blocks read (the probe reads each column from 4 over its top down 10): the paper, not sky
        low = min(y for y, _ in c)
        dr.rectangle((i * p, (y1 - low + 1) * p, i * p + p - 1, im.size[1]), fill=(250, 248, 242))
        for y, b in c:
            if b == "air" or y < y0:
                continue
            col = colour(b, "")
            if b == "potent_sulfur":
                col = (240, 215, 40)
            if b == "water":
                col = (60, 110, 210)
            top = (y1 - y) * p
            dr.rectangle((i * p, top, i * p + p - 1, top + p - 1), fill=col)
            if b in ("potent_sulfur", "magma_block", "lava", "bubble_column"):
                dr.rectangle((i * p, top, i * p + p - 1, top + p - 1), outline=(20, 20, 20))
    return im


def wrap(text, width, font, dr):
    lines, line = [], ""
    for w in text.split():
        if line and dr.textlength(line + " " + w, font=font) > width:
            lines.append(line)
            line = w
        else:
            line = (line + " " + w).strip()
    return lines + [line]


def main():
    out, title, note, dumps = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
    data = [json.loads(open(f).readline()) for f in dumps if "@" not in f]
    close = [(f, json.loads(open(f[:-6]).readline())) for f in dumps if f.endswith("@close")]
    font = ImageFont.load_default()
    closes = [(d, render(d, 10)) for _, d in close]
    closes += [(json.loads(open(f[:-8]).readline()), None) for f in dumps if f.endswith("@section")]
    closes = [(d, im if im is not None else section(d)) for d, im in closes]
    panels = []
    for d in data:
        whole = render(d, P)
        # the middle, closer
        r = d["r"]
        w = whole.size[0]
        k = w // 3
        mid = whole.crop((w // 2 - k // 2, w // 2 - k // 2, w // 2 + k // 2, w // 2 + k // 2)).resize((w, w), Image.NEAREST)
        panels.append((d, whole, mid))
    pw = max(p[1].size[0] for p in panels)
    W = max(2 * pw + 30, 10 + sum(im.size[0] + 10 for _, im in closes))
    H = 60 + sum(p[1].size[1] + 40 for p in panels) + (max(im.size[1] for _, im in closes) + 80 if closes else 0)
    sheet = Image.new("RGB", (W, H), (250, 248, 242))
    dr = ImageDraw.Draw(sheet)
    dr.text((10, 8), title, fill=(30, 30, 30), font=font)
    dr.text((10, 26), note, fill=(70, 70, 70), font=font)
    y = 50
    for d, whole, mid in panels:
        at = d["at"]
        dr.text((10, y), "%s, at %d %d %d (%d blocks across; right: its middle, 3x)" % (d["kind"], at[0], at[1], at[2], 2 * d["r"] + 1),
                fill=(30, 30, 30), font=font)
        sheet.paste(whole, (10, y + 16))
        sheet.paste(mid, (20 + pw, y + 16))
        y += whole.size[1] + 40
    xx = 10
    for d, im in closes:
        at = d["at"]
        if "cols" in d:
            text = "side slice: %s, %s (from the engine's blocks)" % (d["label"], d.get("range") or "x %d to %d at z %d" % (d["cols"][0][0], d["cols"][-1][0], at[2]))
        else:
            text = "from above: %s at %d %d (%d blocks across)" % (d.get("label", d["kind"]), at[0], at[2], 2 * d["r"] + 1)
        lines = wrap(text, max(im.size[0], 200), font, dr)
        for k, line in enumerate(lines):
            dr.text((xx, y + 12 * k), line, fill=(30, 30, 30), font=font)
        sheet.paste(im, (xx, y + 12 * len(lines) + 6))
        xx += max(im.size[0], 200) + 16
    sheet.save(out)
    print("%s: %d panels" % (out, len(panels)))


main()
