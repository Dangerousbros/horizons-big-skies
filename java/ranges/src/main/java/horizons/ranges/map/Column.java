package horizons.ranges.map;

/**
 * What one column of the world is, from the map (port of mod.rs `Column`). Rust's `Copy` struct: a Column handed out
 * by {@link World#cachedColumn} is shared and must not be changed; use {@link #copy()} to keep a changed one.
 */
public final class Column {
    public static final float DRY = -10000.0f;

    /** The ground's height (an absolute y: the blocks under it are ground), with fine detail. */
    public float ground;
    /** A tropical island's land (isles.rs), and whether it is a mushroom island. */
    public boolean isle, mushroom;
    public float temperature, humidity, continentalness, erosion, weirdness;
    /** Water fills the blocks under {@code water}, down to {@code bottom} (DRY where none). */
    public float water = DRY, bottom = DRY;
    /** The channel is cut block by block as the chunk is generated. */
    public boolean cut;
    /** Rust {@code current[0]}, {@code current[1]}: blocks a second east and south. */
    public float currentX, currentZ;
    /** GRAVEL, SAND, CLAY, MUD, STONE, DIRT or COARSE_DIRT (World constants); 0 for no bed. */
    public int bed;
    /** The channel's link index in its tile, or -1 (Rust u32::MAX). */
    public int channel = -1;
    public float toWater, slope, aspect, toSea, tier, raised;
    /** Rust {@code dry[0]}, {@code dry[1]}. */
    public float dryT = 0f, dryH = 1f;
    /** Rust {@code hollow[0]}, {@code hollow[1]}: an undercut (carve.rs), none unless lo < hi. */
    public float hollowLo, hollowHi;
    public float trough;
    /** A peak raised here (peaks.rs): 0 none, 1 a horn's or pyramid's, 2 a volcano's. */
    public int peak;
    /** Where in a volcano it lies (peaks.rs `At`). */
    public Peaks.At volcano = Peaks.At.NONE;

    void reset() {
        ground = 0f;
        isle = mushroom = false;
        temperature = humidity = continentalness = erosion = weirdness = 0f;
        water = bottom = DRY;
        cut = false;
        currentX = currentZ = 0f;
        bed = 0;
        channel = -1;
        toWater = slope = aspect = toSea = tier = raised = 0f;
        dryT = 0f;
        dryH = 1f;
        hollowLo = hollowHi = 0f;
        trough = 0f;
        peak = 0;
        volcano = Peaks.At.NONE;
    }

    public void copyFrom(Column o) {
        ground = o.ground;
        isle = o.isle;
        mushroom = o.mushroom;
        temperature = o.temperature;
        humidity = o.humidity;
        continentalness = o.continentalness;
        erosion = o.erosion;
        weirdness = o.weirdness;
        water = o.water;
        bottom = o.bottom;
        cut = o.cut;
        currentX = o.currentX;
        currentZ = o.currentZ;
        bed = o.bed;
        channel = o.channel;
        toWater = o.toWater;
        slope = o.slope;
        aspect = o.aspect;
        toSea = o.toSea;
        tier = o.tier;
        raised = o.raised;
        dryT = o.dryT;
        dryH = o.dryH;
        hollowLo = o.hollowLo;
        hollowHi = o.hollowHi;
        trough = o.trough;
        peak = o.peak;
        volcano = o.volcano;
    }

    public Column copy() {
        Column c = new Column();
        c.copyFrom(this);
        return c;
    }
}
