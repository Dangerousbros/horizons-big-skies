"""Encode a 26.3 world_gen_settings.dat with a custom overworld and vanilla Nether and End."""

import gzip
import io
import struct

DATA_VERSION = 5023

# ---- NBT (big-endian, gzip), just the tags world_gen_settings uses ----

def nbt_string(s):
    b = s.encode("utf-8")
    return struct.pack(">H", len(b)) + b


def nbt_payload(tag):
    kind, value = tag
    if kind == 1:
        return struct.pack(">b", value)
    if kind == 3:
        return struct.pack(">i", value)
    if kind == 4:
        return struct.pack(">q", value)
    if kind == 8:
        return nbt_string(value)
    if kind == 10:
        out = b""
        for name, child in value.items():
            out += bytes([child[0]]) + nbt_string(name) + nbt_payload(child)
        return out + b"\x00"
    raise ValueError(kind)


def compound(**items):
    return (10, items)


def text(s):
    return (8, s)


def world_gen_settings(seed, settings):
    def dimension(kind, settings, source):
        return compound(type=text(kind), generator=compound(
            type=text("minecraft:noise"), settings=text(settings), biome_source=source))

    def multi(preset):
        return compound(type=text("minecraft:multi_noise"), preset=text(preset))

    dims = {
        "minecraft:overworld": dimension("minecraft:overworld", settings, multi("minecraft:overworld")),
        "minecraft:the_nether": dimension("minecraft:the_nether", "minecraft:nether", multi("minecraft:nether")),
        "minecraft:the_end": dimension("minecraft:the_end", "minecraft:end", compound(type=text("minecraft:the_end"))),
    }
    data = compound(seed=(4, seed), generate_structures=(1, 1), bonus_chest=(1, 0), dimensions=(10, dims))
    root = compound(data=data, DataVersion=(3, DATA_VERSION))
    raw = bytes([10]) + nbt_string("") + nbt_payload(root)
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0) as z:
        z.write(raw)
    return buf.getvalue()
