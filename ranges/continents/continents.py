"""Ranges Continents: an offline prototype of continents, climate and rivers, network first.

    python continents.py OUT_DIR [--seed S] [--size N] [--cell M] [--steps T]

A world of large, varied continents in an ocean. Each continent is stretched roughly north-south with a main
mountain spine near its windward (west) coast and lesser ranges inland. The terrain comes from tectonic uplift
against river erosion (the stream-power law, solved implicitly as Braun & Willett 2013 do), so every drop of rain
runs downhill to the sea or a lake and the rivers form true networks. The rainfall that feeds them comes from a
westerly wind carrying ocean moisture: rain on the windward slopes, a rain shadow in their lee. Temperature runs
cold in each continent's north to hot in its south and falls with height, so each continent has hot-wet, hot-dry,
cold-wet and cold-dry country.

The map's centre is the world's origin, and a home continent is always put there, so a new player starts
well inland on a continent. The spawn is chosen on it: temperate lowland near a river.

Writes maps (PNG) and a summary: each continent's climates, its rivers and its lakes, and the spawn.
"""
import argparse, heapq, json, math, time
from pathlib import Path
import numpy as np
from scipy import ndimage
from PIL import Image

ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("--seed", type=int, default=1)
ap.add_argument("--size", type=int, default=1024, help="cells a side")
ap.add_argument("--cell", type=float, default=250.0, help="metres (blocks) a cell")
ap.add_argument("--steps", type=int, default=60, help="erosion steps")
ap.add_argument("--continents", type=int, default=6)
ap.add_argument("--peak", type=float, default=245.0, help="highest summit, blocks above sea level")
args = ap.parse_args()
out = Path(args.out)
out.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(args.seed)
N, CELL = args.size, args.cell
KM = CELL / 1000.0  # km a cell
t0 = time.time()


def log(*a):
    print(f"[{time.time() - t0:6.1f}s]", *a, flush=True)


# ---- noise -----------------------------------------------------------------------------------------------------------

def smooth_noise(period_km, octaves=4, gain=0.5):
    """Fractal value noise, about -1..1, features about period_km across."""
    total = np.zeros((N, N))
    amp, norm = 1.0, 0.0
    period = period_km
    for _ in range(octaves):
        cells = max(2, int(round(N * KM / period)) + 3)
        grid = rng.standard_normal((cells, cells))
        # bicubic upsampling of the random lattice to the map
        coords = np.linspace(1, cells - 2, N)
        zz, xx = np.meshgrid(coords, coords, indexing="ij")
        layer = ndimage.map_coordinates(grid, [zz, xx], order=3, mode="wrap")
        total += amp * layer
        norm += amp
        amp *= gain
        period /= 2.0
    total /= norm
    return total / (np.abs(total).max() + 1e-9)


def ridged(period_km, octaves=4):
    return 1.0 - np.abs(smooth_noise(period_km, octaves))


zc, xc = np.meshgrid(np.arange(N) * KM, np.arange(N) * KM, indexing="ij")  # km
WORLD = N * KM

# ---- continents ------------------------------------------------------------------------------------------------------

log(f"world {WORLD:.0f} km square, {N}x{N} cells of {CELL:.0f} m")
seeds = []
margin = WORLD * 0.1
for _ in range(20000):
    if len(seeds) == args.continents:
        break
    if not seeds:
        # the home continent: one of the largest, at the map's centre, which is the world's origin (0 0), where
        # vanilla's spawn search starts. So a new player always starts well inland on a continent, never at sea.
        p, r, asp = np.array([WORLD / 2, WORLD / 2]), rng.uniform(0.15, 0.16) * WORLD, rng.uniform(1.4, 1.9)
    else:
        p, r, asp = rng.uniform(margin, WORLD - margin, 2), rng.uniform(0.085, 0.16) * WORLD, rng.uniform(1.4, 2.4)
    if all(math.dist(p, s["c"]) > 1.25 * (r + s["r"]) for s in seeds):
        seeds.append({"c": p, "r": r, "aspect": asp,
                      # the long axis: north-south, give or take 35 degrees
                      "angle": math.radians(rng.uniform(-35, 35)),
                      # lobes: peninsulas and bulges, each an ellipse of its own off the main one
                      "lobes": [(rng.uniform(-0.75, 0.75), rng.uniform(-0.9, 0.9), rng.uniform(0.3, 0.6),
                                 rng.uniform(1.0, 2.5), rng.uniform(0, math.pi)) for _ in range(rng.integers(2, 5))]})
warp_x = smooth_noise(WORLD / 5, 4) * WORLD * 0.07
warp_z = smooth_noise(WORLD / 5, 4) * WORLD * 0.07
fine_x, fine_z = smooth_noise(WORLD / 30, 3) * WORLD * 0.012, smooth_noise(WORLD / 30, 3) * WORLD * 0.012
warp_x, warp_z = warp_x + fine_x, warp_z + fine_z
# the warp moves each continent; the home continent's centre is moved with it, so it stays on the origin
seeds[0]["c"] = seeds[0]["c"] + np.array([warp_z[N // 2, N // 2], warp_x[N // 2, N // 2]])
coast = smooth_noise(WORLD / 12, 7, 0.62) + 0.6 * smooth_noise(WORLD / 45, 5, 0.6)
shape = np.full((len(seeds), N, N), -9.0)
along = np.zeros((len(seeds), N, N))
across = np.zeros((len(seeds), N, N))
for i, s in enumerate(seeds):
    dz, dx = zc + warp_z - s["c"][0], xc + warp_x - s["c"][1]
    ca, sa = math.cos(s["angle"]), math.sin(s["angle"])
    a = dz * ca + dx * sa      # along the long axis (north-south), km
    b = -dz * sa + dx * ca     # across it (west-east), km
    half_long, half_wide = s["r"] * math.sqrt(s["aspect"]), s["r"] / math.sqrt(s["aspect"])
    an, bn = a / half_long, b / half_wide
    d = np.sqrt(an ** 2 + bn ** 2)
    sh = 1.0 - d
    for la, lb, lr, lasp, lang in s["lobes"]:
        # a lobe: centred at (la, lb) of the main ellipse, lr of its size, its own stretch and angle
        pa, pb = (an - la) / lr, (bn - lb) / lr
        cl, sl = math.cos(lang), math.sin(lang)
        u, v = pa * cl + pb * sl, -pa * sl + pb * cl
        sh = np.maximum(sh, (1.0 - np.sqrt((u / math.sqrt(lasp)) ** 2 + (v * math.sqrt(lasp)) ** 2)) * lr)
    shape[i] = sh + 0.3 * coast
    along[i], across[i] = an, bn
    s["half_long"], s["half_wide"] = half_long, half_wide
best = shape.max(0)
owner = shape.argmax(0)
land = best > 0
# a few islands off the coasts
isles = (smooth_noise(WORLD / 40, 4) > 0.62) & (best > -0.35)
land |= isles
# no land at the world's edge
edge = np.minimum.reduce([zc, xc, WORLD - zc, WORLD - xc]) < WORLD * 0.03
land &= ~edge
land = ndimage.binary_opening(land, iterations=1)
ocean = ~land
coast_km = ndimage.distance_transform_edt(land) * KM
sea_km = ndimage.distance_transform_edt(ocean) * KM
log(f"{len(seeds)} continents, land {land.mean() * 100:.0f}%")

# ---- uplift: the mountain belts --------------------------------------------------------------------------------------

U = np.zeros((N, N))
ridges = ridged(WORLD / 30, 4)
hills = smooth_noise(WORLD / 25, 5, 0.55)
for i, s in enumerate(seeds):
    mine = (owner == i) & land
    a, b = along[i], across[i]
    # the main spine: near the windward (west) coast, bending as it runs
    bend = 0.2 * smooth_noise(WORLD / 8, 2)
    spine_at = -0.42 + bend
    width = rng.uniform(0.13, 0.2)
    spine = np.exp(-((b - spine_at) / width) ** 2) * np.clip(1.2 - np.abs(a), 0, 1) ** 0.5
    # a lesser range inland, at an angle
    ang = rng.uniform(-0.9, 0.9)
    off = rng.uniform(0.15, 0.55)
    second = np.exp(-(((b - off) - ang * a) / (width * 1.4)) ** 2) * np.clip(0.95 - np.abs(a), 0, 1) ** 0.5
    belt = np.maximum(spine * (0.7 + 0.3 * ridges), rng.uniform(0.35, 0.6) * second * (0.55 + 0.45 * ridges))
    # hill country and plateaus inland, broad lowlands along the coasts
    base = (0.03 + 0.06 * np.clip(coast_km / 15.0, 0, 1)) * (0.4 + 0.9 * (hills + 1) / 2)
    u = base + belt
    # basins that sink as the land around them rises: lakes, a few to a continent, some in the mountains' foothills
    for _ in range(rng.integers(2, 6)):
        la, lb = rng.uniform(-0.75, 0.75), rng.uniform(-0.6, 0.7)
        lr = rng.uniform(0.07, 0.15)
        u = u - 0.45 * np.exp(-(((a - la) / (lr * 1.6)) ** 2 + ((b - lb) / lr) ** 2))
    U[mine] = u[mine]
U *= np.clip(coast_km / 2.0, 0, 1) ** 0.7
U[ocean] = 0.0

# ---- the drainage: priority flood, receivers, stack --------------------------------------------------------------------

NB = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)]
NB_D = np.array([math.hypot(dz, dx) for dz, dx in NB]) * CELL
ocean_f = ocean.ravel()
EPS = 1e-4


def flood(h):
    """Depressions filled to their spill point, with a tiny slope so every land cell drains (Barnes et al. 2014)."""
    hf = h.ravel()
    filled = hf.copy()
    done = ocean_f.copy()
    heap = []
    # the coast: ocean cells next to land
    border = ndimage.binary_dilation(land, iterations=1) & ocean
    for c in np.flatnonzero(border.ravel()):
        heap.append((hf[c], int(c)))
    heapq.heapify(heap)
    while heap:
        lvl, c = heapq.heappop(heap)
        cz, cx = divmod(c, N)
        for dz, dx in NB:
            z, x = cz + dz, cx + dx
            if 0 <= z < N and 0 <= x < N:
                i = z * N + x
                if not done[i]:
                    done[i] = True
                    v = hf[i] if hf[i] > lvl + EPS else lvl + EPS
                    filled[i] = v
                    heapq.heappush(heap, (v, i))
    return filled


pad_idx = np.arange(N * N).reshape(N, N)


def receivers(filled):
    """Each cell's steepest-descent neighbour on the filled surface (itself for the ocean)."""
    f = filled.reshape(N, N)
    best_s = np.zeros((N, N))
    rec = pad_idx.copy()
    dist = np.full((N, N), CELL)
    for k, (dz, dx) in enumerate(NB):
        nb = np.roll(np.roll(f, -dz, 0), -dx, 1)
        nidx = np.roll(np.roll(pad_idx, -dz, 0), -dx, 1)
        s = (f - nb) / NB_D[k]
        better = s > best_s
        best_s = np.where(better, s, best_s)
        rec = np.where(better, nidx, rec)
        dist = np.where(better, NB_D[k], dist)
    rec = rec.ravel()
    rec[ocean_f] = np.flatnonzero(ocean_f)
    return rec, dist.ravel()


def accumulate(rec, order, weight):
    q = weight.copy()
    for c in order[::-1]:
        r = rec[c]
        if r != c:
            q[r] += q[c]
    return q


# ---- climate -----------------------------------------------------------------------------------------------------------

WARM_NOISE = smooth_noise(WORLD / 10, 4)
RAIN_NOISE = smooth_noise(WORLD / 9, 4)


def warmth_of(h):
    """0 freezing .. 1 tropical: each continent cold in the north, hot in the south, colder with height, milder by
    the sea."""
    w = np.full((N, N), 0.5)
    for i, s in enumerate(seeds):
        mine = owner == i
        # 'along' runs with the long axis; its north end (smaller z) is cold
        north_is_minus = math.cos(s["angle"]) > 0
        lat = along[i] if north_is_minus else -along[i]
        w = np.where(mine, 0.5 + 0.46 * np.clip(lat, -1.1, 1.1), w)
    # the oceans by the world's own latitude
    w = np.where(ocean, 0.15 + 0.7 * zc / WORLD, w)
    w = ndimage.gaussian_filter(w, 2.0 / KM) + 0.07 * WARM_NOISE
    # milder by the sea, colder with height (about 0.1 per 60 blocks)
    w = w + (0.5 - w) * 0.2 * np.exp(-coast_km / 8.0)
    return w - np.maximum(h, 0) / 600.0


def rainfall(h, warm):
    """A westerly wind carrying the ocean's moisture east: rain where the ground rises under it (windward slopes),
    little in the lee; warm air carries more. Swept column by column."""
    hs = ndimage.gaussian_filter(np.maximum(h, 0), 1.0 / KM)
    M = np.ones(N)
    rain = np.zeros((N, N))
    prev = hs[:, 0]
    refill = 1.0 - math.exp(-KM / 5.0)       # the sea refills the air over about 5 km
    for x in range(N):
        col_ocean = ocean[:, x]
        cap = 0.5 + 0.8 * np.clip(warm[:, x], 0, 1.2)         # warm air holds more
        rise = np.maximum(hs[:, x] - prev, 0)                  # blocks the ground rose under the wind
        rate = np.where(col_ocean, 0.02 * KM, np.minimum(0.35, 0.05 * KM + 0.01 * rise))
        p = M * cap * rate
        rain[:, x] = p / KM                                    # per km of path
        M = M - 0.6 * p / cap                                  # the rest comes back as the land breathes
        M = np.where(col_ocean, M + refill * (1.0 - M), M)
        M = ndimage.gaussian_filter1d(np.clip(M, 0, 1), 3.0 / KM)  # air mixes north and south
        prev = hs[:, x]
    rain = ndimage.gaussian_filter(rain, 1.5 / KM) * (1.0 + 0.35 * RAIN_NOISE)
    return rain / np.percentile(rain[land], 95)


# ---- the simulation: uplift against river erosion ----------------------------------------------------------------------

h = np.where(land, 2.0 + 3.0 * (smooth_noise(WORLD / 20, 5) + 1), -40.0 - 0.6 * np.minimum(sea_km, 120) * 1.5)
K, M_EXP, DT, D_HILL = 0.08, 0.5, 1.0, 0.18
UMAX = 10.0  # uplift per step at the highest belt, in blocks before the final rescale (sets the time scale)
area = np.full(N * N, CELL * CELL / 1e6)  # km2
warm = warmth_of(h)
rain = rainfall(h, warm)
for step in range(args.steps):
    filled = flood(h)
    rec, dist = receivers(filled)
    order = np.argsort(filled, kind="stable")
    if step % 10 == 0:
        warm = warmth_of(h)
        rain = rainfall(h, warm)
    q = accumulate(rec, order, area * (0.25 + rain.ravel()))
    h0 = h.ravel()
    lakecell = filled > h0 + 0.5
    hf = h0.copy()
    up = (U * UMAX * DT).ravel()
    F = K * DT * (q * 1e6) ** M_EXP / dist
    for c in order:
        if ocean_f[c]:
            continue
        if lakecell[c]:
            hf[c] = h0[c] + up[c]      # under water: it only rises or sinks with the crust
            continue
        r = rec[c]
        base = filled[r] if lakecell[r] else hf[r]
        hf[c] = (h0[c] + up[c] + F[c] * base) / (1.0 + F[c])
    h2 = hf.reshape(N, N)
    # hillslope creep rounds the ridges
    lap = ndimage.laplace(h2)
    h2 = np.where(land, h2 + D_HILL * lap, h)
    h = h2
    if step % 10 == 0 or step == args.steps - 1:
        log(f"step {step:3d}: highest {h[land].max():7.1f}, median land {np.median(h[land]):6.1f}, lake cells {int(lakecell.sum())}, sinking cells {int((U < 0).sum())}")

# ---- the final world ---------------------------------------------------------------------------------------------------

# heights to blocks above sea level: the highest summit at --peak, with a gentle curve so lowlands stay low
hl = np.maximum(h, 0)
top = hl[land].max()
h_final = np.where(land, np.where(h > 0, args.peak * (hl / top) ** 1.15 + 1.0, 1.0 + h * args.peak / top), h)
filled = flood(h_final)
rec, dist = receivers(filled)
order = np.argsort(filled, kind="stable")
warm = warmth_of(h_final)
rain = rainfall(h_final, warm)
q_rain = accumulate(rec, order, area * rain.ravel())   # the river's water, in rain-km2
q_area = accumulate(rec, order, area)
lake = ((filled - h_final.ravel()) > 0.5).reshape(N, N) & land
Q = q_rain.reshape(N, N)
RIVER = 25.0     # a river: at least this much rain-km2 above it
STREAM = 4.0
river = (Q >= RIVER) & land
stream = (Q >= STREAM) & land

# the longest way water runs to the sea, from each cell
length = np.zeros(N * N)
for c in order:
    r = rec[c]
    if r != c:
        length[c] = length[r] + dist[c]
# climate classes
HOT = 0.5
WET = float(np.percentile(rain[land], 50))
alpine = land & (warm < 0.06) & (h_final > 120)
klass = np.full((N, N), -1)
klass[land & (warm >= HOT) & (rain >= WET)] = 0   # hot wet
klass[land & (warm >= HOT) & (rain < WET)] = 1    # hot dry
klass[land & (warm < HOT) & (rain >= WET)] = 2    # cold wet
klass[land & (warm < HOT) & (rain < WET)] = 3     # cold dry
NAMES = ["hot wet", "hot dry", "cold wet", "cold dry"]

summary = {"world_km": WORLD, "land_pct": round(float(land.mean() * 100), 1), "continents": []}
mouths = np.flatnonzero((river.ravel()) & ocean_f[rec])
for i, s in enumerate(seeds):
    mine = (owner == i) & land
    if not mine.any():
        continue
    a_km2 = float(mine.sum() * KM * KM)
    share = {NAMES[k]: round(float(((klass == k) & mine).sum() / mine.sum() * 100), 1) for k in range(4)}
    my_mouths = [m for m in mouths if (owner.ravel()[m] == i)]
    big = sorted(my_mouths, key=lambda m: -q_rain[m])
    summary["continents"].append({
        "continent": i, "area_km2": round(a_km2), "highest": round(float(h_final[mine].max())),
        "climates_pct": share, "alpine_pct": round(float((alpine & mine).sum() / mine.sum() * 100), 1),
        "river_mouths": len(my_mouths),
        "biggest_basins_km2": [round(float(q_area[m])) for m in big[:5]],
        "lakes_km2": round(float((lake & mine).sum() * KM * KM), 1),
        "longest_river_km": round(float(length[(owner.ravel() == i) & river.ravel()].max() / 1000), 1)
        if (river & mine).any() else 0.0,
    })

# ---- the spawn ------------------------------------------------------------------------------------------------------
# The map's centre is the world's origin. The landmass there must be a continent (the home continent is put there),
# and the mod's spawn is the nearest place to the origin on it that is good to start in: temperate lowland a few km
# from the sea, by a river but not in it, not in a lake, not on a steep slope. If no place meets all of that, the
# demands ease one by one; the last resort is the landmass's most inland point.
masses, _ = ndimage.label(land & ~lake)
mass_km2 = np.bincount(masses.ravel()) * KM * KM
mass_km2[0] = 0
oz = ox = N // 2
from_origin = np.hypot(zc - WORLD / 2, xc - WORLD / 2)
home = masses[oz, ox] or masses.ravel()[np.argmin(np.where(masses.ravel() > 0, from_origin.ravel(), np.inf))]
on_home = masses == home
river_km = ndimage.distance_transform_edt(~river) * KM
inland_km = ndimage.distance_transform_edt(land & ~lake) * KM
gz, gx = np.gradient(h_final, CELL)
slope = np.hypot(gz, gx)
demands = [
    ("inland", inland_km >= 3.0), ("temperate", (warm >= 0.38) & (warm <= 0.68)),
    ("lowland", (h_final >= 2) & (h_final <= 90)), ("gentle", slope < 0.15),
    ("by a river", (river_km > 0) & (river_km <= 2.0)),
]
spawn_note = "none"
ok = on_home
for k in range(len(demands), -1, -1):
    ok = on_home.copy()
    for _, m in demands[:k]:
        ok &= m
    if ok.any():
        spawn_note = "all" if k == len(demands) else "eased: " + ", ".join(nm for nm, _ in demands[k:])
        break
sz, sx = np.unravel_index(np.argmin(np.where(ok, from_origin, np.inf)), (N, N))
summary["spawn"] = {
    "x": int(round((sx - N // 2) * CELL)), "z": int(round((sz - N // 2) * CELL)),
    "km_from_origin": round(float(from_origin[sz, sx]), 1), "height": round(float(h_final[sz, sx])),
    "warmth": round(float(warm[sz, sx]), 2), "km_to_sea": round(float(coast_km[sz, sx]), 1),
    "km_to_river": round(float(river_km[sz, sx]), 1), "landmass_km2": round(float(mass_km2[home])),
    "largest_landmass_km2": round(float(mass_km2.max())), "origin_on_land": bool(masses[oz, ox]),
    "origin_km_to_sea": round(float(coast_km[oz, ox]), 1), "demands_met": spawn_note,
}
log(f"spawn: {summary['spawn']}")
(out / "summary.json").write_text(json.dumps(summary, indent=2))
log("summary:")
for c in summary["continents"]:
    log(f"  continent {c['continent']}: {c['area_km2']} km2, peak {c['highest']}, climates {c['climates_pct']}, "
        f"alpine {c['alpine_pct']}%, {c['river_mouths']} river mouths, biggest basins {c['biggest_basins_km2']} km2, "
        f"longest river {c['longest_river_km']} km, lakes {c['lakes_km2']} km2")

# ---- pictures ----------------------------------------------------------------------------------------------------------

def shade(hm):
    dx = np.roll(hm, -1, 1) - np.roll(hm, 1, 1)
    dz = np.roll(hm, -1, 0) - np.roll(hm, 1, 0)
    return np.clip(1.0 - (dx + dz) / (2 * CELL) * 14.0, 0.4, 1.5)


def save(name, rgb):
    Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8)).save(out / name)


light = shade(np.maximum(h_final, 0))
ocean_rgb = np.stack([np.interp(-h_final, [0, 200], [70, 20]), np.interp(-h_final, [0, 200], [120, 45]),
                      np.interp(-h_final, [0, 200], [200, 120])], -1)
# biomes: by warmth and rain, then height
COL = {
    "jungle": [40, 120, 45], "savanna": [170, 160, 80], "desert": [220, 200, 140], "forest": [70, 130, 60],
    "plains": [140, 170, 90], "taiga": [50, 95, 75], "tundra": [160, 160, 140], "snow": [245, 245, 250],
    "rock": [130, 125, 120],
}
biome = np.zeros((N, N, 3))
wt, rn = warm, rain


def put(mask, col):
    biome[mask] = col


put(land, COL["plains"])
put(land & (wt >= 0.62) & (rn >= WET * 1.2), COL["jungle"])
put(land & (wt >= 0.62) & (rn < WET * 1.2) & (rn >= WET * 0.6), COL["savanna"])
put(land & (wt >= 0.62) & (rn < WET * 0.6), COL["desert"])
put(land & (wt >= 0.38) & (wt < 0.62) & (rn >= WET), COL["forest"])
put(land & (wt >= 0.38) & (wt < 0.62) & (rn < WET), COL["plains"])
put(land & (wt < 0.38) & (rn >= WET * 0.8), COL["taiga"])
put(land & (wt < 0.38) & (rn < WET * 0.8), COL["tundra"])
put(land & (h_final > 170) & (wt >= 0.06), COL["rock"])
put(alpine, COL["snow"])
rgb = np.where(land[..., None], biome * light[..., None], ocean_rgb)
water = np.array([40, 90, 210])
rgb[lake] = [70, 140, 210]
# rivers drawn by the water they carry: a thread for a stream, broader down to the big rivers' mouths
for q_at, grow, mix in ((STREAM, 0, 0.55), (RIVER, 0, 0.8), (RIVER * 6, 1, 0.9), (RIVER * 30, 2, 1.0)):
    m = (Q >= q_at) & land
    if grow:
        m = ndimage.binary_dilation(m, iterations=grow) & land
    m &= ~lake
    rgb[m] = rgb[m] * (1 - mix) + water * mix


def mark_spawn(img):
    """A red dot in a white ring where the player starts."""
    d = np.hypot(zc - zc[sz, sx], xc - xc[sz, sx])  # km from the spawn
    img[(d >= 1.6) & (d < 2.6)] = [255, 255, 255]
    img[d < 1.1] = [220, 30, 30]


mark_spawn(rgb)
save("map.png", rgb)
save("map_big.png", np.kron(rgb, np.ones((2, 2, 1))))
# a close-up of the largest continent, at twice the scale
big_i = int(np.argmax([((owner == i) & land).sum() for i in range(len(seeds))]))
zz, xx = np.nonzero((owner == big_i) & land)
z0, z1, x0, x1 = max(zz.min() - 8, 0), min(zz.max() + 8, N), max(xx.min() - 8, 0), min(xx.max() + 8, N)
save("closeup.png", np.kron(rgb[z0:z1, x0:x1], np.ones((2, 2, 1))))

# climate classes
kc = np.array([[30, 130, 40], [225, 190, 110], [40, 90, 140], [175, 165, 150]])
crgb = np.where(land[..., None], 0, ocean_rgb * 0.6)
for k in range(4):
    crgb[klass == k] = kc[k]
crgb[alpine] = [250, 250, 255]
crgb[river] = [20, 50, 200]
save("climate.png", crgb * np.where(land, light, 1.0)[..., None])
rr = np.clip(rain / rain[land].max(), 0, 1)
save("rain.png", np.where(land[..., None], np.stack([255 * (1 - rr), 200 * (1 - rr) + 55, 255 * rr], -1), ocean_rgb * 0.5))
np.savez_compressed(out / "world.npz", height=h_final.astype(np.float32), warmth=warm.astype(np.float32),
                    rain=rain.astype(np.float32), flow=Q.astype(np.float32), lake=lake, owner=owner.astype(np.int8),
                    land=land,
                    # the drainage: each cell's downhill neighbour (its index; itself at sea), the surface water
                    # fills hollows to (a lake's level), and the area it drains, km2
                    receiver=rec.astype(np.int32), filled=filled.reshape(N, N).astype(np.float32),
                    area=q_area.reshape(N, N).astype(np.float32), cell=np.float32(CELL),
                    spawn=np.array([sz, sx], np.int32))
log("wrote", out)
