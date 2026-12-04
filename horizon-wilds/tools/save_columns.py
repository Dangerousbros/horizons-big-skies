"""Dumps the blocks of a square of a saved world's columns, for the water map's test against the game's own block
states (src/engine_check.rs). Reads the Anvil region files, never writes them.

usage: python -I save_columns.py <region dir> <x> <z> <out file>

The square is the water map's read round block x z (128 columns and a margin of 3 each side: 134 by 134), from y 0
to 127. The file is text: the first line `x0 z0 side y0 height`, then a line `palette <count>` and that many block
states as `name[property=value,...]`, then one line per column (x fastest, then z) of `height` palette indices from
y0 up, separated by spaces, or `-` for a column whose chunk isn't saved."""
import io, os, struct, sys, zlib

region_dir, X, Z, out_path = sys.argv[1], int(float(sys.argv[2])), int(float(sys.argv[3])), sys.argv[4]
SIDE, MARGIN, Y0, HEIGHT = 128, 3, 0, 128
x0, z0 = X - SIDE // 2 - MARGIN, Z - SIDE // 2 - MARGIN
side = SIDE + 2 * MARGIN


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
            n = struct.unpack('>i', buf.read(4))[0]; return list(struct.unpack('>%di' % n, buf.read(4 * n)))
        if t == 12:
            n = struct.unpack('>i', buf.read(4))[0]; return list(struct.unpack('>%dq' % n, buf.read(8 * n)))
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
    if not isinstance(p, dict): return p
    name = p.get('Name') or p.get('id') or p.get('') or '?'
    props = p.get('Properties') or {}
    return name + ('[' + ','.join(f'{k}={v}' for k, v in sorted(props.items())) + ']' if props else '')


def blocks(sec):
    bs = sec.get('block_states')
    if not bs: return None
    pal = [state_text(p) for p in bs['palette']]
    if len(pal) == 1: return [pal[0]] * 4096
    bits = max(4, (len(pal) - 1).bit_length()); per = 64 // bits; mask = (1 << bits) - 1
    out = []
    for v in bs['data']:
        v &= (1 << 64) - 1
        for k in range(per):
            if len(out) == 4096: break
            out.append(pal[(v >> (k * bits)) & mask])
    return out


chunks = {}
def sections(cx, cz):
    if (cx, cz) not in chunks:
        c = chunk(cx, cz)
        chunks[(cx, cz)] = None if c is None else {s['Y']: b for s in c.get('sections', []) for b in [blocks(s)] if b}
    return chunks[(cx, cz)]


palette, index, lines = [], {}, []
def id_of(text):
    if text not in index:
        index[text] = len(palette); palette.append(text)
    return index[text]


air = id_of('minecraft:air')
for z in range(z0, z0 + side):
    for x in range(x0, x0 + side):
        secs = sections(x >> 4, z >> 4)
        if secs is None:
            lines.append('-'); continue
        col = []
        for y in range(Y0, Y0 + HEIGHT):
            b = secs.get(y >> 4)
            col.append(air if b is None else id_of(b[((y & 15) * 16 + (z & 15)) * 16 + (x & 15)]))
        lines.append(' '.join(map(str, col)))
with open(out_path, 'w', encoding='utf-8', newline='\n') as f:
    f.write(f'{x0} {z0} {side} {Y0} {HEIGHT}\n')
    f.write(f'palette {len(palette)}\n')
    for p in palette: f.write(p + '\n')
    for l in lines: f.write(l + '\n')
print(out_path, len(palette), 'states,', sum(l == '-' for l in lines), 'columns not saved')
