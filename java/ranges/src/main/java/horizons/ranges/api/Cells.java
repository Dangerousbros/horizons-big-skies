package horizons.ranges.api;

import java.util.List;

/**
 * A grid read: what was asked and its cells (rows, north to south; an entry is null where the cell was not read). A
 * cell within reach may be null too, while the tiles under it aren't built (it is asked again).
 */
public record Cells(Grid grid, List<Cell> cells) {}
