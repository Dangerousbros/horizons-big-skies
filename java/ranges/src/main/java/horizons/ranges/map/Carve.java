package horizons.ranges.map;

import static horizons.ranges.map.Ops.smooth;

/**
 * Port of continents/carve.rs: undercuts (stage 6), what a heightfield can't hold, air under rock.
 *
 * <p>{@code column()} is a heightfield, so an undercut is carried as a hollow in the column: air from a floor up to a
 * roof under the column's own ground (Column {@code hollowLo}/{@code hollowHi}). A column with too little rock over
 * the hollow for a roof has its ground cut back to the floor instead. Alcoves and shallow caves at the foot of the
 * strata's walls; sea caves at the waterline of a cliffed headland, the floor under the sea.
 */
public final class Carve {
    private Carve() {}

    /** What {@code column()} knows of a column when it carves. */
    public record At(double px, double pz, double ground, double toStream, double toMouth, double mapSlope, double cliffy,
            double shoreHeight) {}

    static final double ALCOVE_DEPTH0 = 3.0, ALCOVE_DEPTH1 = 9.0;
    static final double ALCOVE_HEIGHT0 = 4.0, ALCOVE_HEIGHT1 = 8.0;
    static final double ALCOVE_GATE = 0.05;
    static final double SEA_DEPTH0 = 6.0, SEA_DEPTH1 = 16.0;
    static final double SEA_HEIGHT0 = 5.0, SEA_HEIGHT1 = 9.0;
    static final double SEA_FLOOR = 61.0;

    /**
     * The hollow under a column: {@code roofed} air from {@code lo} to {@code hi} under rock (Rust's
     * {@code Hollow::Roofed}), or else the ground cut down to {@code lo} (Rust's {@code Hollow::Open}).
     */
    public record Hollow(boolean roofed, double lo, double hi) {}

    /**
     * The hollow under a column, or null. {@code wall}: the strata's wall the column lies on (null, or one with
     * {@code hasWall} false, for Rust's None).
     */
    public static Hollow hollow(long seed, At at, Beds.Stepped wall) {
        if (!Landform.on("all")) return null;
        if (wall != null && wall.hasWall && Landform.on("rock") && at.toStream > 10.0) {
            double n = Ops.fbm(seed ^ 0xA1C0L, at.px, at.pz, 56.0, 2);
            if (n > ALCOVE_GATE && wall.height > 10.0) {
                double run = wall.rise / Math.max(at.mapSlope, 0.04);
                double dIn = wall.u * run;
                double k = smooth(ALCOVE_GATE, 0.45, n);
                double depth = (ALCOVE_DEPTH0 + (ALCOVE_DEPTH1 - ALCOVE_DEPTH0) * k)
                        * (1.0 + 0.3 * Ops.perlin(seed ^ 0xA1C1L, at.px / 7.0, at.pz / 7.0));
                double floor = 63.0 + wall.foot + 0.5;
                double face = 63.0 + wall.foot + wall.height * wall.u * wall.u * (3.0 - 2.0 * wall.u);
                if (dIn < depth && floor > 66.0 && Math.abs(at.ground - face) < 4.0) {
                    double q = dIn / depth;
                    double height = Math.min(ALCOVE_HEIGHT0 + (ALCOVE_HEIGHT1 - ALCOVE_HEIGHT0) * k, 0.45 * wall.height)
                            * (0.8 + 0.2 * Ops.fbm(seed ^ 0xA1C2L, at.px, at.pz, 9.0, 1))
                            * (1.0 - 0.35 * (q * q));
                    double fl = Math.floor(floor), roof = Math.floor(floor) + Ops.round(height);
                    if (height < 3.0) return null;
                    return face >= roof + 3.0 && at.ground >= roof + 3.0 ? new Hollow(true, fl, roof) : new Hollow(false, fl, fl);
                }
            }
        }
        if (at.cliffy > 0.5 && at.toMouth > 40.0 && Landform.on("coast")) {
            double n = Ops.fbm(seed ^ 0x5CA0L, at.px, at.pz, 80.0, 2);
            if (n > -0.05) {
                double k = smooth(-0.05, 0.4, n);
                double depth = (SEA_DEPTH0 + (SEA_DEPTH1 - SEA_DEPTH0) * k)
                        * (1.0 + 0.35 * Ops.perlin(seed ^ 0x5CA1L, at.px / 6.0, at.pz / 6.0));
                double dIn = at.shoreHeight / Math.max(at.mapSlope, 0.04);
                double height = SEA_HEIGHT0 + (SEA_HEIGHT1 - SEA_HEIGHT0) * k;
                if (at.shoreHeight > 0.0 && dIn < depth && at.ground > SEA_FLOOR + height + 3.0) {
                    double q = dIn / depth;
                    double h = height * (1.0 - 0.4 * (q * q));
                    return new Hollow(true, SEA_FLOOR, Ops.round(SEA_FLOOR + h));
                }
            }
        }
        return null;
    }
}
