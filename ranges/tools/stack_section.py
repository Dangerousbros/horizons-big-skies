"""A side slice for the geothermal sheet (tools/geothermal_sheet.py @section) from `fluid_probe RES SEED stack X Z ...` along
a row of columns at one z.

python ranges/tools/stack_section.py STACK.txt OUT.json LABEL X Z [RANGE]   (RANGE: the slice's extent in words, for
a slice along z)
"""
import json
import re
import sys

src, out, label, x, z = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
extent = sys.argv[6] if len(sys.argv) > 6 else None
cols, cur = [], None
for line in open(src, encoding="utf-8"):
    m = re.match(r"column (-?\d+) (-?\d+):", line)
    if m:
        cur = [int(m.group(1)), []]
        cols.append(cur)
        continue
    m = re.match(r"\s+y (-?\d+): minecraft:([a-z_]+)", line)
    if m and cur is not None:
        cur[1].append([int(m.group(1)), m.group(2)])
json.dump({"label": label, "at": [x, 0, z], "cols": cols, "range": extent}, open(out, "w"))
print(out, len(cols), "columns")
