# Water in the existing cirques

> **Superseded.** Tarns landed in `c9b9022` with their own planner (`cirque::plan`): round hollows,
> rock thresholds, a dense rim check and the `tarns_hold_their_water` preview test. This patch is kept for
> reference only; its flood-fill leak check is the idea to borrow if a tarn ever leaks in game.

The [unapplied patch](cirque-tarns.patch) uses the cirques on local main `90e8328`. It leaves
their shape and position intact. The earlier alpine-tarns proposal created independent bowls
and is superseded for this use.

For every accepted cirque, sample rays through the front of the moraine. On each ray, take the
highest final effective ground along the crest strip. Use the lowest of those crest samples as
the spill height. The proposed surface is `floor(spill) - 1`. Reject the site if the central
column has less than two blocks of water.

Flood outward from the centre on the actual world block grid using eight neighbours. A column
within one block of the proposed surface still needs a dry barrier. Reject the entire site if
this connected fill encounters a river, lake or river wall, leaves the inner bowl, or reaches
the edge of the survey. This catches side gaps and low points between rays. Only cells below
the level get water, with `Column.bottom` rounded down to the effective ground and zero
current. The existing post-load filler fills air in that interval and does not need a new
hook. Drainage validation uses the map's final terrain profile. Density caves and individual
worldgen blocks can still differ from it and need separate live verification before enabling.

Plans are deterministic per map cell. They are computed from columns with the tarn overlay
disabled, then cached per generation worker, including misses. The catchment scan adds
cold-site work and should be profiled before applying. The design intentionally leaves many
steep cirques dry.

| Seed | Cirques within 30 km | Passing tarn sites |
|---|---:|---:|
| 20261112 | 112 | 6 |
| 42 | 227 | 2 |
| −7 | 96 | 2 |

| Seed | World X | World Z | Water surface | Wet columns |
|---|---:|---:|---:|---:|
| 20261112 | −20769 | −9798 | 160 | 501 |
| 20261112 | −19924 | −8712 | 170 | 1218 |
| 20261112 | −17507 | 2449 | 193 | 1500 |
| 42 | −7260 | −10289 | 177 | 1543 |
| −7 | −9768 | 7905 | 193 | 1495 |

The patch adds `tools/preview/tests/cirque_tarns.rs` with a known wet site. It checks still
water and depth, then walks the connected sublevel terrain to verify every reachable column
has the same water level and remains inside the bowl.
