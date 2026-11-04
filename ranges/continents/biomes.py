"""Which vanilla biomes a Continents world would have: vanilla's own biome choice, simulated on the map.

    python ranges/continents/biomes.py WORLD_DIR [--resources DIR] [--step 2]

WORLD_DIR is a continents.py output (world.npz). Each place's six climate values are set from the map the way the
mod would set them: temperature from its warmth, humidity from its rain, continentalness from its distance to the
coast (and, at sea, from the land), erosion from its height (rugged mountains, flat lowlands) with noise, weirdness
from noise but at the valley value along the rivers (so vanilla's river biome follows them). Then each place's biome
is vanilla's: the entry of the overworld's biome parameter list (prepared from your own Minecraft) nearest those
values (Climate.ParameterList.findValue). The surface is sampled at depth 0, the caves at depths 0.3 to 1.1.

Prints the biomes found, and those that never were, overall and on each continent; writes biomes.png and biomes.json.
"""
import argparse, json, math, os, sys
from pathlib import Path
import numpy as np
from scipy import ndimage
from PIL import Image

ap = argparse.ArgumentParser()
ap.add_argument("world")
ap.add_argument("--resources", help="prepared 26.3 resources (default: the newest the Horizon launcher prepared)")
ap.add_argument("--step", type=int, default=2, help="sample every STEP map cells")
ap.add_argument("--seed", type=int, default=7)
ap.add_argument("--spawn-only", action="store_true", help="only where vanilla's spawn search and the mod's would put "
                "a new player")
args = ap.parse_args()
world = Path(args.world)


def resources():
    if args.resources:
        return Path(args.resources)
    versions = Path(os.environ.get("APPDATA", "")) / "horizon-launcher" / "versions"
    found = sorted(versions.glob("*/.local/horizon-client/26.3/horizon-resources.json"), key=lambda p: p.stat().st_mtime)
    if not found:
        sys.exit("No prepared 26.3 resources found: pass --resources")
    return found[-1].parent


entries = json.loads((resources() / "worldgen" / "biome_parameters" / "overworld.json").read_text())["biomes"]
PARAMS = ["temperature", "humidity", "continentalness", "erosion", "weirdness", "depth"]


def interval(v):
    return (v, v) if isinstance(v, (int, float)) else (v[0], v[1])


lo = np.array([[interval(e["parameters"][p])[0] for p in PARAMS] for e in entries], np.float32)
hi = np.array([[interval(e["parameters"][p])[1] for p in PARAMS] for e in entries], np.float32)
off = np.array([e["parameters"].get("offset", 0.0) for e in entries], np.float32)
names = sorted({e["biome"] for e in entries})
name_of = np.array([names.index(e["biome"]) for e in entries])

d = np.load(world / "world.npz")
s = args.step
height, warmth, rain, flow = (d[k][::s, ::s] for k in ("height", "warmth", "rain", "flow"))
land, lake, owner = d["land"][::s, ::s], d["lake"][::s, ::s], d["owner"][::s, ::s]
n = height.shape[0]
summary = json.loads((world / "summary.json").read_text())
km = summary["world_km"] / n  # km a sample


def smooth_noise(period_km, octaves=4, gain=0.5, key=0):
    rng = np.random.default_rng([args.seed, key])  # each field its own noise, whatever the order
    total, amp, norm, period = np.zeros((n, n)), 1.0, 0.0, period_km
    for _ in range(octaves):
        cells = max(2, int(round(n * km / period)) + 3)
        grid = rng.standard_normal((cells, cells))
        c = np.linspace(1, cells - 2, n)
        zz, xx = np.meshgrid(c, c, indexing="ij")
        total += amp * ndimage.map_coordinates(grid, [zz, xx], order=3, mode="wrap")
        norm += amp
        amp *= gain
        period /= 2
    t = total / norm
    return t / (np.abs(t).max() + 1e-9)


water = ~land | lake
coast_km = ndimage.distance_transform_edt(~water) * km     # on land: how far to water
sea_km = ndimage.distance_transform_edt(~(land & ~lake)) * km  # at sea: how far to land

# temperature: the sea-level warmth (vanilla's biome climate doesn't cool with height: snow on the heights is the
# game's own, by altitude) over vanilla's -1..1 (frozen below -0.45, hot above 0.55)
sea_level_warmth = warmth + np.maximum(height, 0) / 600.0
T = np.clip((sea_level_warmth - 0.5) * 2.3, -1, 1)
# humidity: the rain, ranked over the land so every band of vanilla's (-0.35, -0.1, 0.1, 0.3) is used
order = np.argsort(np.argsort(rain[land]))
H = np.full((n, n), 0.0)
H[land] = (order / max(len(order) - 1, 1)) * 2 - 1
H = np.where(land, H, np.clip(rain / max(rain.max(), 1e-9) * 2 - 1, -1, 1))
H = np.clip(H + 0.12 * smooth_noise(20, 3, key=1), -1, 1)
# continentalness: the land by its distance to the coast (coast -0.19..-0.11, near -0.11..0.03, mid 0.03..0.3,
# far 0.3..1), the sea by its distance from land (ocean -0.455..-0.19, deep -1.05..-0.455, mushroom below -1.05 far
# from any land)
Cland = np.interp(coast_km, [0, 0.4, 1.2, 4, 12, 30], [-0.18, -0.16, -0.11, 0.03, 0.3, 0.9])
Csea = np.interp(sea_km, [0, 3, 12, 40], [-0.2, -0.4, -0.6, -1.0])
# mushroom islands: rare patches of the remotest ocean
Csea = np.where((sea_km > 35) & (smooth_noise(25, 3, key=2) > 0.55), -1.1, Csea)
# and always one, at the ocean's remotest place, so no map is without them
Csea = np.where(sea_km >= max(0.9 * sea_km.max(), 15.0), -1.1, Csea)
C = np.where(land & ~lake, Cland, Csea)
# erosion: mountains rugged (-1), lowlands flat (up to 1, swamps), with noise for vanilla's variety
gz, gx = np.gradient(np.maximum(height, 0), km * 1000.0)
steep = np.hypot(gz, gx)  # blocks per block
E = np.clip(0.4 - 1.5 * np.clip(height / 200.0, 0, 1) - 8.0 * steep + 0.5 * smooth_noise(15, 4, key=3), -1, 1)
# a coast is as rugged as the land a few km behind it: cliffs (vanilla's stony shore) where hills meet the sea
behind = ndimage.minimum_filter(np.where(land & ~lake, E, 1.0), size=max(3, int(round(4.0 / km)) | 1))
E = np.where(land & ~lake & (coast_km < 1.5), np.minimum(E, behind + 0.15), E)
# weirdness: vanilla's peaks and valleys from noise, off the valley value (|w| < 0.05) except along the rivers
W = smooth_noise(12, 4, key=4)
# finer in the mountains, so each range has both of vanilla's peaks (jagged where it is below 0, frozen above)
W = np.clip(W + 0.7 * smooth_noise(4, 3, key=5) * np.clip(height / 150.0, 0, 1), -1, 1)
W = np.sign(W + 1e-9) * np.maximum(np.abs(W), 0.06)
river = (flow >= 25.0) & land & ~lake
W = np.where(river, 0.0, W)


def vanilla_spawn():
    """NoiseSpawnFinder.findSpawnPosition on this map (its centre the world's origin): from 0 0, rings 512 blocks
    apart out to 2048, then 32 apart out to 512 round the best, keeping the column that best fits vanilla's
    spawn_target (inland, continentalness >= -0.11; off the valleys, |weirdness| >= 0.16), ties to the nearest."""
    bpk = km * 1000.0  # blocks a sample

    def fit(x, z):
        i, j = int(round(n / 2 + z / bpk)), int(round(n / 2 + x / bpk))
        if not (0 <= i < n and 0 <= j < n):
            return math.inf
        dc, dw = max(-0.11 - C[i, j], 0.0), max(0.16 - abs(W[i, j]), 0.0)
        return (round(dc * 10000) ** 2 + round(dw * 10000) ** 2) * 2048 * 2048 + x * x + z * z

    best = (fit(0, 0), 0, 0)
    for max_r, inc in ((2048.0, 512.0), (512.0, 32.0)):
        x0, z0 = best[1], best[2]
        angle, radius = 0.0, inc
        while radius <= max_r:
            x, z = x0 + int(math.sin(angle) * radius), z0 + int(math.cos(angle) * radius)
            f = fit(x, z)
            if f < best[0]:
                best = (f, x, z)
            angle += inc / radius
            if angle > 2 * math.pi:
                angle, radius = 0.0, radius + inc
    x, z = best[1], best[2]
    return x, z, int(round(n / 2 + z / bpk)), int(round(n / 2 + x / bpk))


masses, _ = ndimage.label(land & ~lake)
mass_km2 = np.bincount(masses.ravel()) * km * km
shore_km = ndimage.distance_transform_edt(land) * km  # to the sea (not a lake)
spawns = {"vanilla": vanilla_spawn()}
if "spawn" in summary:
    sp = summary["spawn"]
    spawns["mod"] = (sp["x"], sp["z"], int(round(n / 2 + sp["z"] / (km * 1000))), int(round(n / 2 + sp["x"] / (km * 1000))))
for who, (x, z, i, j) in spawns.items():
    m = masses[i, j]
    print(f"{who} spawn: x {x} z {z}: " + (f"on land, a landmass of {mass_km2[m]:.0f} km2 (the largest "
          f"{mass_km2[1:].max():.0f}), {shore_km[i, j]:.1f} km from the sea" if m else "AT SEA"))
if args.spawn_only:
    sys.exit()


def choose(depth):
    v = np.stack([T, H, C, E, W, np.full((n, n), depth)], -1).reshape(-1, 6).astype(np.float32)
    out = np.empty(len(v), np.int64)
    for a in range(0, len(v), 2048):
        x = v[a:a + 2048, None, :]
        dist = (np.maximum(lo[None] - x, 0) + np.maximum(x - hi[None], 0)) ** 2
        fit = dist.sum(-1) + off[None] ** 2
        out[a:a + 2048] = name_of[fit.argmin(1)]
    return out.reshape(n, n)


surface = choose(0.0)
caves = [choose(dp) for dp in (0.3, 0.6, 1.1)]
found = {names[i] for i in np.unique(surface)} | {names[i] for c in caves for i in np.unique(c)}
missing = [b for b in names if b not in found]
print(f"{len(found)} of {len(names)} biomes; never: {', '.join(m.split(':')[1] for m in missing) or 'none'}")
for who, (x, z, i, j) in spawns.items():
    print(f"{who} spawn biome: {names[surface[i, j]].split(':')[1]}")
counts = {names[i]: int((surface == i).sum()) for i in np.unique(surface)}
for k in sorted(counts, key=lambda k: -counts[k]):
    print(f"  {k.split(':')[1]:28s} {counts[k] * km * km:9.0f} km2")
cave_counts = {}
for c in caves:
    for i in np.unique(c):
        cave_counts[names[i]] = cave_counts.get(names[i], 0) + int((c == i).sum())
print("underground:", ", ".join(f"{k.split(':')[1]}" for k in sorted(cave_counts) if k not in counts))
per = {}
for c in summary["continents"]:
    i = c["continent"]
    mine = (owner == i) & land
    have = sorted({names[j].split(":")[1] for j in np.unique(surface[mine])})
    per[i] = have
    print(f"continent {i}: {len(have)} surface biomes: {' '.join(have)}")
(world / "biomes.json").write_text(json.dumps({"found": sorted(found), "missing": missing, "surface_km2": {
    k: round(v * km * km) for k, v in counts.items()}, "per_continent": per}, indent=2))

# a picture: each biome its own colour
rs = np.random.default_rng(3)
pal = rs.integers(40, 230, (len(names), 3))
FIX = {"ocean": (40, 80, 170), "deep_ocean": (25, 55, 140), "warm_ocean": (40, 120, 190), "lukewarm_ocean": (40, 100,
       180), "cold_ocean": (45, 70, 150), "frozen_ocean": (120, 150, 200), "river": (60, 110, 230),
       "desert": (225, 205, 140), "jungle": (30, 120, 40), "plains": (140, 185, 90), "forest": (60, 130, 55),
       "taiga": (50, 100, 80), "snowy_plains": (235, 240, 245), "savanna": (180, 170, 90), "badlands": (200, 100, 50),
       "swamp": (70, 90, 60), "beach": (230, 220, 170), "mushroom_fields": (170, 60, 170)}
for k, c in FIX.items():
    if f"minecraft:{k}" in names:
        pal[names.index(f"minecraft:{k}")] = c
Image.fromarray(pal[surface].astype(np.uint8)).resize((n * 2, n * 2), Image.NEAREST).save(world / "biomes.png")
print("wrote", world / "biomes.png")
