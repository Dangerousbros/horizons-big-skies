package horizons.ranges.map;

/** One block of a plan (Rust's {@code ([i32; 3], &'static str)}): where, and the block's state string, as Rust names it. */
public record Placed(int x, int y, int z, String block) {}
