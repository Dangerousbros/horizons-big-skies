package horizons.ranges.api;

/**
 * A grid of cells asked for: its north-west corner (x z), each cell's size (blocks), cells a side, the lattice each
 * is read on, and which are read (the rest left empty): those whose middle lies within {@code reach} of
 * {@code centre} (x z).
 */
public record Grid(int cornerX, int cornerZ, int size, int n, int lattice, double centreX, double centreZ,
        double reach) {}
