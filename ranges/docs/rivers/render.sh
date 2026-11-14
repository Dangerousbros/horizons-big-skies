#!/bin/sh
# Renders the river valley and waterfall images in this folder: ./render.sh before|after (from the repo root, after
# building the preview crate in release).
set -e
E=ranges/tools/preview/target/release/ranges-preview.exe
D=ranges/docs/rivers
W=$1
S=20261112
# Falls 1: a stream falling 37 blocks at -20338 788, running west
$E river-section $S -20348 690 -20348 890 90 165 3 $D/$W-falls-across.png
$E river-section $S -20230 796 -20470 778 90 165 3 $D/$W-falls-along.png
$E profile $S -20338 788 2 2 $D/$W-falls-profile.png
# close up across the same stream above the fall, 6 pixels a block: the engine's 4x8x4 interpolation filled its
# narrow channel before
$E river-section $S -20150 730 -20150 820 125 160 6 $D/$W-stream-across.png
# a lowland river (107 rain-km2, soft rock) through low hills at -980 4454, running south-west
$E river-section $S -1292 4202 -668 4706 60 140 1 $D/$W-lowland-across.png
$E profile $S -980 4454 3 3 $D/$W-lowland-profile.png
