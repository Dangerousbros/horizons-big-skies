"""Dumps a piece of a saved world for the water's scenes drawn off the game (src/render/scenes.rs, `saved_*`): every
block of a square round block x z (near, exact), and one column every four blocks out to the far map's reach (the
columns the far map reads, and the land drawn coarsely past the near square). Reads the Anvil region files, never
writes them. Needs numpy.

usage: python save_scene.py <region dir> <x> <z> <out file> [near side, default 192]

The file is text. The first line: `scene <near x0> <near z0> <near side> <far x0> <far z0> <far side> <cell> <y0>`.
Then `palette <count>` and that many block states (`name[property=value,...]`). Then the near square's columns (x
fastest, then z), then the far lattice's (the column at far x0 + 4 i + 2, far z0 + 4 j + 2). Each column is a line:
`-` where its chunk isn't saved, else its water's tint (the biome's at the column's top, `rrggbb`) and its blocks from
y0 up as runs `index*count`, the air above its last block left out. Ores and the stone under y 0 are read as stone (the
scenes never see them)."""
import io, os, struct, sys, zlib
import numpy as np

region_dir, X, Z, out_path = sys.argv[1], int(float(sys.argv[2])), int(float(sys.argv[3])), sys.argv[4]
NEAR = int(sys.argv[5]) if len(sys.argv) > 5 else 192
CELL, Y0, Y1 = 4, -64, 320
# the far map's corner (water.rs FarMap::origin_for: 256 cells of 4 blocks, snapped to 64), and one cell ring of 64
# blocks more each side so the scenes may walk
snap = lambda v: (v // 64) * 64
FAR_PAD = 64
far_x0, far_z0 = snap(X) - 512 - FAR_PAD, snap(Z) - 512 - FAR_PAD
far_side = (1024 + 2 * FAR_PAD) // CELL
# (the near square on the far lattice's cells, so each cell is all near or all far)
near_x0, near_z0 = (X - NEAR // 2) // CELL * CELL, (Z - NEAR // 2) // CELL * CELL
NEAR = NEAR // CELL * CELL

# vanilla's water colours by biome (the biome's `water_color`); the rest plain
WATER = {
    'warm_ocean': 0x43D5EE, 'lukewarm_ocean': 0x45ADF2, 'deep_lukewarm_ocean': 0x45ADF2, 'cold_ocean': 0x3D57D6,
    'deep_cold_ocean': 0x3D57D6, 'frozen_ocean': 0x3938C9, 'deep_frozen_ocean': 0x3938C9, 'frozen_river': 0x3938C9,
    'swamp': 0x617B64, 'mangrove_swamp': 0x3A7A6A, 'meadow': 0x0E4ECF, 'cherry_grove': 0x5DB7EF,
    'snowy_plains': 0x3D57D6, 'snowy_taiga': 0x3D57D6, 'snowy_beach': 0x3D57D6, 'ice_spikes': 0x3D57D6,
    'grove': 0x3D57D6, 'snowy_slopes': 0x3D57D6, 'frozen_peaks': 0x3D57D6, 'jagged_peaks': 0x3D57D6,
}
PLAIN = 0x3F76E4


def nbt(buf):
    def read(t):
        if t == 1: return struct.unpack('>b', buf.read(1))[0]
        if t == 2: return struct.unpack('>h', buf.read(2))[0]
        if t == 3: return struct.unpack('>i', buf.read(4))[0]
        if t == 4: return struct.unpack('>q', buf.read(8))[0]
        if t == 5: return struct.unpack('>f', buf.read(4))[0]
        if t == 6: return struct.unpack('>d', buf.read(8))[0]
        if t == 7:
            n = struct.unpack('>i', buf.read(4))[0]; return buf.read(n)
        if t == 8:
            n = struct.unpack('>H', buf.read(2))[0]; return buf.read(n).decode('utf-8', 'replace')
        if t == 9:
            et = buf.read(1)[0]; n = struct.unpack('>i', buf.read(4))[0]
            return [read(et) for _ in range(n)]
        if t == 10:
            d = {}
            while True:
                tt = buf.read(1)[0]
                if tt == 0: return d
                n = struct.unpack('>H', buf.read(2))[0]; name = buf.read(n).decode('utf-8', 'replace')
                d[name] = read(tt)
        if t == 11:
            n = struct.unpack('>i', buf.read(4))[0]; return np.frombuffer(buf.read(4 * n), dtype='>i4')
        if t == 12:
            n = struct.unpack('>i', buf.read(4))[0]; return np.frombuffer(buf.read(8 * n), dtype='>i8')
        raise ValueError(t)
    t = buf.read(1)[0]
    n = struct.unpack('>H', buf.read(2))[0]; buf.read(n)
    return read(t)


regions = {}
def chunk(cx, cz):
    rx, rz = cx >> 5, cz >> 5
    if (rx, rz) not in regions:
        p = os.path.join(region_dir, f'r.{rx}.{rz}.mca')
        regions[(rx, rz)] = open(p, 'rb').read() if os.path.exists(p) else None
    data = regions[(rx, rz)]
    if data is None: return None
    i = 4 * ((cx & 31) + (cz & 31) * 32)
    off = int.from_bytes(data[i:i + 3], 'big') * 4096
    if off == 0: return None
    length, comp = struct.unpack('>iB', data[off:off + 5])
    raw = data[off + 5:off + 4 + length]
    raw = zlib.decompress(raw) if comp == 2 else raw
    return nbt(io.BytesIO(raw))


def state_text(p):
    # (the save writes a state as a name alone, as a compound of its name alone under an empty key, or as `id` and
    # `properties`; older saves `Name` and `Properties`)
    if isinstance(p, str):
        name, props = p, {}
    else:
        name = p.get('id') or p.get('Name') or p.get('') or '?'
        props = p.get('properties') or p.get('Properties') or {}
    if name.endswith('_ore'):
        return 'minecraft:stone'
    return name + ('[' + ','.join(f'{k}={v}' for k, v in sorted(props.items())) + ']' if props else '')


def unpack(data, count, n):
    """`count` indices of `bits` each, packed into longs as the game packs them (none across two longs)."""
    bits = max(4, (count - 1).bit_length()) if n == 4096 else max(1, (count - 1).bit_length())
    per = 64 // bits
    d = data.astype(np.uint64)
    shifts = (np.arange(per, dtype=np.uint64) * np.uint64(bits))
    out = (d[:, None] >> shifts[None, :]) & np.uint64((1 << bits) - 1)
    return out.reshape(-1)[:n].astype(np.int64)


palette, index = [], {}
def id_of(text):
    if text not in index:
        index[text] = len(palette); palette.append(text)
    return index[text]
AIR = id_of('minecraft:air')
STONE = id_of('minecraft:stone')

columns_of = {}
def chunk_columns(cx, cz):
    """The chunk's 256 columns as arrays of palette ids from Y0 up (x fastest), and each column's water tint."""
    if (cx, cz) in columns_of: return columns_of[(cx, cz)]
    c = chunk(cx, cz)
    if c is None:
        columns_of[(cx, cz)] = None; return None
    height = Y1 - Y0
    blocks = np.full((height, 16, 16), AIR, dtype=np.int32)  # y, z, x
    biome_at = {}
    for s in c.get('sections', []):
        sy = s['Y'] * 16 - Y0
        if sy < 0 or sy >= height: continue
        bs = s.get('block_states')
        if bs:
            pal = [id_of(state_text(p)) for p in bs['palette']]
            if len(pal) == 1:
                blocks[sy:sy + 16] = pal[0]
            else:
                idx = unpack(bs['data'], len(pal), 4096)
                blocks[sy:sy + 16] = np.array(pal, dtype=np.int32)[idx].reshape(16, 16, 16)
        bm = s.get('biomes')
        if bm:
            names = [(b if isinstance(b, str) else b.get('id') or b.get('') or '?').split(':')[-1] for b in bm['palette']]
            if len(names) == 1 or 'data' not in bm:
                biome_at[s['Y']] = np.full(64, 0, dtype=np.int64), names
            else:
                biome_at[s['Y']] = unpack(bm['data'], len(names), 64), names
    # (under y 0 everything is stone to the scenes)
    under = blocks[:-Y0]
    under[(under != AIR)] = STONE
    tops = np.full((16, 16), -1, dtype=np.int64)
    solid = blocks != AIR
    any_ = solid.any(axis=0)
    last = height - 1 - np.argmax(solid[::-1], axis=0)
    tops[any_] = last[any_]
    tints = np.full((16, 16), PLAIN, dtype=np.int64)
    for z in range(16):
        for x in range(16):
            if tops[z, x] < 0: continue
            y = tops[z, x] + Y0
            sec = biome_at.get(y >> 4)
            if sec is None: continue
            idx, names = sec
            b = names[idx[((y & 15) >> 2) * 16 + (z >> 2) * 4 + (x >> 2)]]
            tints[z, x] = WATER.get(b, PLAIN)
    columns_of[(cx, cz)] = (blocks, tops, tints)
    return columns_of[(cx, cz)]


def line(x, z):
    got = chunk_columns(x >> 4, z >> 4)
    if got is None: return '-'
    blocks, tops, tints = got
    top = tops[z & 15, x & 15]
    col = blocks[:top + 1, z & 15, x & 15]
    runs, i = [], 0
    while i < len(col):
        j = i
        while j < len(col) and col[j] == col[i]: j += 1
        runs.append(f'{col[i]}*{j - i}' if j - i > 1 else f'{col[i]}')
        i = j
    return f'{tints[z & 15, x & 15]:06x} ' + ' '.join(runs)


lines = []
for z in range(near_z0, near_z0 + NEAR):
    for x in range(near_x0, near_x0 + NEAR):
        lines.append(line(x, z))
    # (let the chunks no longer needed go)
    if (z & 15) == 15:
        for k in [k for k in columns_of if k[1] < (z >> 4)]: del columns_of[k]
columns_of.clear()
for j in range(far_side):
    z = far_z0 + j * CELL + CELL // 2
    for i in range(far_side):
        lines.append(line(far_x0 + i * CELL + CELL // 2, z))
    if (z & 15) >= 12:
        for k in [k for k in columns_of if k[1] <= (z >> 4)]: del columns_of[k]
with open(out_path, 'w', encoding='utf-8', newline='\n') as f:
    f.write(f'scene {near_x0} {near_z0} {NEAR} {far_x0} {far_z0} {far_side} {CELL} {Y0}\n')
    f.write(f'palette {len(palette)}\n')
    for p in palette: f.write(p + '\n')
    for l in lines: f.write(l + '\n')
missing = sum(l == '-' for l in lines)
print(out_path, len(palette), 'states,', missing, 'of', len(lines), 'columns not saved')
