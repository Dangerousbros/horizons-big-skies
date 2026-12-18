package horizons.bigskies.world;

/** A land grid the sky asks for (horizon_sdk.rs {@code LandAsk}): corner, cell size, cells a side, the lattice each cell is read on, and how far round its centre it is read. */
public record LandAsk(int cornerX, int cornerZ, int size, int n, int lattice, double reach) {}
