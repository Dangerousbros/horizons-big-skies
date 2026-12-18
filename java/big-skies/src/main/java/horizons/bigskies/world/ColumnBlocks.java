package horizons.bigskies.world;

import java.util.List;

/**
 * A column read's answer (horizon_sdk.rs {@code ColumnBlocks}): for each column asked, its base (the heightmap's
 * height; null where the column isn't loaded) and {@code span} blocks from {@code below} under the base, as indexes
 * into {@code palette} (block ids, "minecraft:water"); and three tints a column (unused by the sky).
 */
public record ColumnBlocks(int tag, List<String> palette, Integer[] bases, int[] blocks, int[] tints) {}
