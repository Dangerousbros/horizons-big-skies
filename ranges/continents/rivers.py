"""Ranges Continents rivers, designed for Minecraft water: pools, rapids, cascades and waterfalls, and a current.

    python ranges/continents/rivers.py WORLD_DIR

WORLD_DIR is a continents.py output (world.npz). Minecraft water is level: a still pool of source blocks, or
water flowing over an edge for a few blocks. So a river here is a chain of level pools, each one block or more
below the one upstream. Every pool's surface is a whole block. Where the pools meet:

- a drop of 1 or 2 blocks is a rapid: the water spills over a lip and runs a few blocks;
- 3 to 9 blocks is a cascade: a stair of short spills;
- 10 blocks or more is a waterfall, falling into a plunge pool. That's also the height at which Skies would draw mist,
  spray and a rainbow over the pool (and over any vanilla waterfall of 10 blocks or more into water).

On the map, each of a river's drops is at its own cell, into the pool of the next one downstream, 250 blocks on. So a steep
stretch becomes a stair of falls with a pool between each, and a gentle one becomes long pools with a rapid now and
then. A river never rises downstream and always ends in the sea or a lake.

Water in a pool is still, so the current is the Rivers mod's: it pushes boats (and swimmers and items) downstream,
at a speed from the river's size and slope. That works in Horizon now: `world.push-player` pushes the boat a player
rides (engine patch 0013).

Writes rivers.png (the rivers by their current, the waterfalls white, the cascades orange), profile.png (the longest
river from source to sea: the land and the water's stair), falls.png (close-up of the stretch with most falls) and
rivers.json (the counts, each continent's tallest falls, and every waterfall with where it is, for the generator
and for Skies).
"""
import argparse, json, math
from pathlib import Path
import numpy as np
from scipy import ndimage
from PIL import Image, ImageDraw

ap = argparse.ArgumentParser()
ap.add_argument("world")
args = ap.parse_args()
world = Path(args.world)
d = np.load(world / "world.npz")
height, filled, flow = d["height"], d["filled"], d["flow"]
land, lake, owner, rec, area = d["land"], d["lake"], d["owner"], d["receiver"], d["area"]
CELL = float(d["cell"])
N = height.shape[0]
SEA_Y = 63            # the game's sea level: map height 0
STREAM = 4.0          # rain-km2 for a stream (continents.py)
BROOK = 1.0           # rain-km2: a mountain brook, in country steeper than 1 in 50
RAPID, FALL = 3, 10   # blocks: a drop under RAPID is a rapid, under FALL a cascade, else a waterfall

Q = flow.ravel()
h = height.ravel()
fl = filled.ravel()
lake_f = lake.ravel()
land_f = land.ravel()
ocean_f = ~land_f
# the cells a river or lake runs through: streams, and in steep country the brooks that feed them
_gz, _gx = np.gradient(ndimage.uniform_filter(np.maximum(height, 0), max(3, int(round(1000 / CELL)) | 1)), CELL)
steep_land = (np.hypot(_gz, _gx) > 1 / 50).ravel()
water = land_f & ((Q >= STREAM) | lake_f | ((Q >= BROOK) & steep_land))
# and everything downstream of water is water: a brook runs on to its river (upstream cells first)
for c in np.argsort(-fl, kind="stable"):
    if water[c] and land_f[rec[c]]:
        water[rec[c]] = True
idx = np.arange(N * N)
zz, xx = idx // N, idx % N
step_len = np.hypot(zz - rec // N, xx - rec % N) * CELL  # blocks to the receiver
wc = np.flatnonzero(water)

# ---- the channel and the current --------------------------------------------------------------------------------------
# Width and depth from the water carried (hydraulic geometry: both grow with the flow); the current from the size and
# the slope of the land the river runs down, averaged over about 2 km, so a pool's current is its stretch's.
q = np.maximum(Q, 1e-3)
width = np.clip(2.5 * q ** 0.45, 3, 80)          # blocks
depth = np.clip(1.0 + 0.8 * q ** 0.3, 2, 12)     # blocks
grad = np.zeros(N * N)
grad[wc] = np.maximum(h[wc] - np.where(ocean_f[rec[wc]], 0.0, h[rec[wc]]), 0) / np.maximum(step_len[wc], 1)
g2 = grad.reshape(N, N)
wm = water.reshape(N, N).astype(float)
k = max(3, int(round(2000 / CELL)) | 1)
slope = np.maximum(0.0, ndimage.uniform_filter(g2 * wm, k) / np.maximum(ndimage.uniform_filter(wm, k), 1e-6)).ravel()
speed = np.clip(0.6 + 0.35 * np.log10(q) + 30.0 * np.sqrt(slope), 0.5, 4.0)  # blocks a second
speed = np.where(lake_f, 0.3, speed)  # a lake only drifts towards its outlet
speed = np.where(water, speed, 0.0)

# ---- the water's surface, pool by pool, from the sea upstream ---------------------------------------------------------
# A lake's surface is where it spills. A river's pool keeps its level upstream, cutting down into the rising land (a
# gorge), until the land stands STEP blocks above it: there the river falls the whole STEP at once. So the drops
# gather into knickpoints, as they do at a band of hard rock: in steep country (over 1 in 50) a waterfall of 10 to 35
# blocks, by the rock; on a moderate slope (1 in 170 to 1 in 50) a cascade of 3 to 8; on a gentle one, 1-block
# rapids. Downstream cells come first: the filled surface rises upstream.
rng = np.random.default_rng(5)
cells = max(2, int(N * CELL / 3000)) + 3          # the rock: hard and soft bands about 3 km across
rock = ndimage.map_coordinates(rng.random((cells, cells)), np.meshgrid(np.linspace(1, cells - 2, N),
                               np.linspace(1, cells - 2, N), indexing="ij"), order=3).ravel()
rock = np.clip((rock - rock.min()) / (np.ptp(rock) + 1e-9), 0, 1)
STEP = np.where(slope > 1 / 50, np.round(10 + 25 * rock),
                np.where(slope > 1 / 170, np.round(3 + 5 * rock), 1)).astype(np.int32)
surface = np.full(N * N, -1, np.int32)
order = np.argsort(fl, kind="stable")
for c in order[water[order]]:
    r = rec[c]
    below = 0 if ocean_f[r] or r == c else surface[r]
    if lake_f[c]:
        surface[c] = max(below, int(round(fl[c])), 0)
        continue
    ground = int(math.floor(max(h[c], 0.0)))
    surface[c] = ground if ground - below >= STEP[c] else below
gorge = np.where(water & ~lake_f, np.maximum(np.floor(np.maximum(h, 0)) - surface, 0), 0)  # blocks cut below the land
drop = np.zeros(N * N, np.int32)
wc = np.flatnonzero(water)
down = np.where(ocean_f[rec[wc]], 0, surface[rec[wc]])
drop[wc] = surface[wc] - down
# every river runs on to the sea or a lake, and never rises on the way
assert (drop[wc] >= 0).all() and (water[rec[wc]] | ocean_f[rec[wc]]).all(), "a river rises, or runs out"

# ---- the steps ------------------------------------------------------------------------------------------------------
is_rapid = water & (drop >= 1) & (drop < RAPID)
is_cascade = water & (drop >= RAPID) & (drop < FALL)
is_fall = water & (drop >= FALL)
rivers = water & ~lake_f
B = lambda i, j: (int(round((j - N // 2) * CELL)), int(round((i - N // 2) * CELL)))  # map cell -> block x, z
falls = []
for c in np.flatnonzero(is_fall):
    r = rec[c]
    x, z = B(zz[c], xx[c])  # the lip: the fall is at the cell, into the next one's pool
    falls.append({"x": x, "z": z, "top_y": int(SEA_Y + surface[c]), "height": int(drop[c]),
                  "into": "the sea" if ocean_f[r] else ("a lake" if lake_f[r] else "a plunge pool"),
                  "flow_km2": round(float(Q[c]), 1), "width": round(float(width[c])),
                  "continent": int(owner.ravel()[c])})
falls.sort(key=lambda f: -f["height"])

# the longest river: from the source furthest (along the river) from the sea
length = np.zeros(N * N)
for c in order[water[order]]:
    r = rec[c]
    if r != c and not ocean_f[r]:
        length[c] = length[r] + step_len[c]
src = int(np.argmax(np.where(water, length, -1)))
path = [src]
while not ocean_f[rec[path[-1]]] and rec[path[-1]] != path[-1]:
    path.append(int(rec[path[-1]]))
path_drops = drop[path]

summary = {
    "river_km": round(float(rivers.sum() * CELL / 1000), 0),
    "rapids": int(is_rapid.sum()), "cascades": int(is_cascade.sum()), "waterfalls": int(is_fall.sum()),
    "waterfalls_over_30": int((drop[is_fall] >= 30).sum()),
    "deepest_gorge": int(gorge.max()),
    "current_blocks_per_s": {p: round(float(np.percentile(speed[rivers], v)), 2)
                             for p, v in (("p10", 10), ("median", 50), ("p90", 90))},
    "longest_river": {"km": round(float(length[src] / 1000), 1), "source_y": int(SEA_Y + surface[src]),
                      "pools": int((path_drops == 0).sum() + 1), "rapids": int(((path_drops >= 1) & (path_drops < RAPID)).sum()),
                      "cascades": int(((path_drops >= RAPID) & (path_drops < FALL)).sum()),
                      "waterfalls": int((path_drops >= FALL).sum()),
                      "source": B(zz[src], xx[src]), "mouth": B(zz[path[-1]], xx[path[-1]])},
    "per_continent": {},
    "waterfalls_list": falls,
}
for i in sorted(set(owner.ravel()[water].tolist())):
    mine = owner.ravel() == i
    fh = drop[is_fall & mine]
    summary["per_continent"][str(i)] = {
        "waterfalls": int(fh.size), "tallest": int(fh.max()) if fh.size else 0,
        "cascades": int((is_cascade & mine).sum()), "rapids": int((is_rapid & mine).sum())}
(world / "rivers.json").write_text(json.dumps(summary, indent=1))
print(f"{summary['river_km']:.0f} km of river: {summary['rapids']} rapids, {summary['cascades']} cascades, "
      f"{summary['waterfalls']} waterfalls ({summary['waterfalls_over_30']} of 30 blocks or more)")
print("current, blocks a second:", summary["current_blocks_per_s"])
print("longest river:", summary["longest_river"])
for i, c in summary["per_continent"].items():
    print(f"  continent {i}: {c['waterfalls']} waterfalls (tallest {c['tallest']}), {c['cascades']} cascades, {c['rapids']} rapids")
print("tallest falls:", [(f["height"], f["x"], f["z"], f["into"]) for f in falls[:6]])

# ---- pictures ---------------------------------------------------------------------------------------------------------
hm = np.maximum(height, 0)
shade = np.clip(1.0 - ((np.roll(hm, -1, 1) - np.roll(hm, 1, 1)) + (np.roll(hm, -1, 0) - np.roll(hm, 1, 0))) / (2 * CELL) * 14, 0.45, 1.5)
t = np.clip(hm / 250.0, 0, 1)[..., None]
base = np.where(land[..., None], ((1 - t) * np.array([120, 150, 95]) + t * np.array([205, 200, 190])) * shade[..., None],
                np.array([28, 52, 100]))
img = base.copy()
img[lake] = [70, 130, 200]
# rivers drawn by their width (at least a pixel), coloured by the current: deep blue slow, pale cyan fast
sp = speed.reshape(N, N)
col = lambda v: np.array([30, 90, 200]) + (np.clip((v - 0.5) / 3.5, 0, 1))[..., None] * np.array([150, 150, 55])
rv = rivers.reshape(N, N)
for grow, at in ((0, 0), (1, 30), (2, 60)):
    m = rv if grow == 0 else ndimage.binary_dilation(rv & (width.reshape(N, N) >= at), iterations=grow) & land & ~lake
    img[m] = col(ndimage.grey_dilation(sp, size=2 * grow + 1))[m]


def dots(im, mask, colour, r):
    zs, xs = np.nonzero(mask)
    for z, x in zip(zs, xs):
        im[max(z - r, 0):z + r + 1, max(x - r, 0):x + r + 1] = colour


dots(img, is_cascade.reshape(N, N), [235, 140, 40], 1)
dots(img, is_fall.reshape(N, N), [255, 255, 255], 2)
Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).save(world / "rivers.png")

# a close-up of the 64 km square with the most waterfalls, at four times the scale
fm = ndimage.uniform_filter(is_fall.reshape(N, N).astype(float), int(64000 / CELL))
cz, cx = np.unravel_index(np.argmax(fm), fm.shape)
half = int(32000 / CELL)
z0, x0 = np.clip(cz - half, 0, N - 2 * half), np.clip(cx - half, 0, N - 2 * half)
Image.fromarray(np.clip(img[z0:z0 + 2 * half, x0:x0 + 2 * half], 0, 255).astype(np.uint8)).resize(
    (8 * half, 8 * half), Image.NEAREST).save(world / "falls.png")

# long profiles: the land along a river (brown) and the water's stair (blue), the waterfalls circled with their height
def down_from(c):
    path = [int(c)]
    while not ocean_f[rec[path[-1]]] and rec[path[-1]] != path[-1]:
        path.append(int(rec[path[-1]]))
    return path


def source_above(c):
    """The furthest source upstream of c (along the largest-flow donors)."""
    donors = {}
    for x in np.flatnonzero(water):
        donors.setdefault(int(rec[x]), []).append(int(x))
    while donors.get(c):
        c = max(donors[c], key=lambda x: Q[x])
    return c


W_, PH, pad = 1400, 470, 50
im = Image.new("RGB", (W_, 2 * PH), (250, 250, 246))
dr = ImageDraw.Draw(im)
tall = falls[0] if falls else None
tall_c = int(np.flatnonzero(is_fall)[np.argmax(drop[is_fall])]) if falls else src
panels = [(path, "The longest river"), (down_from(source_above(tall_c)), "The river with the tallest waterfall")]
for k, (pth, name) in enumerate(panels):
    oy = k * PH
    dd = np.concatenate([[0], np.cumsum(step_len[pth[:-1]])])
    ly, wy, dp = SEA_Y + h[pth], SEA_Y + surface[pth], drop[pth]
    ylo, yhi = min(SEA_Y - 10, float(ly.min())), max(ly.max(), wy.max()) + 15
    X = lambda v: pad + (v / max(dd[-1], 1)) * (W_ - 2 * pad)
    Y = lambda y: oy + PH - pad - (y - ylo) / (yhi - ylo) * (PH - 2 * pad - 20)
    dr.line([(pad, Y(SEA_Y)), (W_ - pad, Y(SEA_Y))], fill=(150, 180, 220), width=1)
    dr.text((W_ - pad - 90, Y(SEA_Y) + 4), "sea level, y 63", fill=(90, 120, 170))
    dr.line([(X(a_), Y(b_)) for a_, b_ in zip(dd, ly)], fill=(150, 110, 70), width=2)
    # a cell's drop is at the cell: from it to the next, the water is at the next cell's level
    pts = [(X(dd[0]), Y(wy[0]))]
    for i in range(len(pth) - 1):
        pts += [(X(dd[i]), Y(wy[i + 1])), (X(dd[i + 1]), Y(wy[i + 1]))]
    dr.line(pts, fill=(30, 90, 210), width=2)
    n_f = 0
    for i in range(len(pth)):
        if dp[i] >= FALL:
            n_f += 1
            x_ = X(dd[i])
            dr.ellipse([x_ - 4, Y(wy[i]) - 4, x_ + 4, Y(wy[i]) + 4], outline=(20, 20, 20), width=2)
            dr.text((x_ + 6, Y(wy[i]) - 14), f"{dp[i]}", fill=(20, 20, 20))
    n_c = int(((dp >= RAPID) & (dp < FALL)).sum())
    n_r = int(((dp >= 1) & (dp < RAPID)).sum())
    dr.text((pad, oy + 14), f"{name}: {dd[-1] / 1000:.1f} km from its source (y {int(wy[0])}) to the sea, {n_f} waterfalls "
            f"(circled, with their height in blocks), {n_c} cascades, {n_r} rapids. Brown: the land along it (below "
            f"sea level: a lake bed, or a drowned valley the sea fills). Blue: the water's surface.", fill=(30, 30, 30))
    for km_ in range(0, int(dd[-1] / 1000) + 1, 5 if dd[-1] < 30000 else 10):
        dr.text((X(km_ * 1000) - 8, oy + PH - pad + 8), f"{km_} km", fill=(90, 90, 90))
    for y_ in range(int(ylo // 40 + 1) * 40, int(yhi), 40):
        dr.text((8, Y(y_) - 6), f"y {y_}", fill=(90, 90, 90))
im.save(world / "profile.png")
print("wrote rivers.png, falls.png, profile.png, rivers.json")
