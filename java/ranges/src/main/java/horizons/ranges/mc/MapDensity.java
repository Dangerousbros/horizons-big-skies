package horizons.ranges.mc;

import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;
import java.lang.reflect.Field;
import java.util.Locale;
import net.minecraft.util.Interval;
import net.minecraft.world.level.levelgen.RandomState;
import net.minecraft.world.level.levelgen.densityfunction.DensityBuffer;
import net.minecraft.world.level.levelgen.densityfunction.DensityFunction;
import net.minecraft.world.level.levelgen.densityfunction.DensitySampler;
import net.minecraft.world.level.levelgen.densityfunction.DensityVolume;
import net.minecraft.world.level.levelgen.densityfunction.DfRewriteRule;
import net.minecraft.world.level.levelgen.densityfunction.SamplerContext;
import horizons.ranges.map.Arch;
import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Ops;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Restyle;
import horizons.ranges.map.caves.upper.Upper;

/**
 * The density function type {@code ranges:continents} (port of terrain.rs `Field` and `MapSampler`): one field of the
 * map at a block, bound to the world of the seed being generated. Ranges' density functions
 * ({@code data/ranges/worldgen/density_function/continents}, made by DataGen) read the map through it, so vanilla's own
 * noise generator, aquifers, caves, ores and surface follow the map.
 *
 * <p>Binding: Horizon noted the seed in a thread-local as the generator was built. On 26.4 a density function is
 * compiled against the {@code RandomState}'s compile context (its anonymous {@code RandomState$1}), which holds the
 * RandomState itself; the seed is read from it once at compile time. A context that isn't a RandomState's (none in the
 * game) reads 0, as Rust did outside a Continents world. Only Ranges' noise settings name this type, so a vanilla world
 * never compiles it.
 */
public record MapDensity(Kind field) implements DensityFunction {
    public static final MapCodec<MapDensity> CODEC = Kind.CODEC.fieldOf("field").xmap(MapDensity::new, MapDensity::field);

    /** terrain.rs CALM: the factor's floor, the distance from water over which it fades, the low coast's heights. */
    static final float CALM0 = 32.0f;
    static final double CALM1 = 6.0, CALM2 = 20.0, CALM3 = 66.0, CALM4 = 76.0;
    /** terrain.rs COVER (COVER_DEPTH: the enum has a COVER), THROAT (THROAT_DEPTH), THROAT_FLAT, THROAT_FADE, VOLCANO_THROAT. */
    static final double COVER_DEPTH = 12.0, THROAT_DEPTH = 1.0, THROAT_FLAT0 = 1.0, THROAT_FLAT10 = 0.1, THROAT_FLAT11 = 0.4;
    static final double THROAT_FADE0 = 2.0, THROAT_FADE1 = 6.0, VOLCANO_THROAT = 6.0;

    /** What a node reads from the map at a column (terrain.rs `Field`). */
    public enum Kind {
        OFFSET, CONTINENTALNESS, EROSION, WEIRDNESS, TEMPERATURE, HUMIDITY, WATER_LEVEL, WATER_BOTTOM, CURRENT_X,
        CURRENT_Z, ARCH, OPENING, CALM, COVER, THROAT, SOLID,
        /** How much vanilla's big caves are thinned (Restyle.thin): added to their density. */
        THIN;

        static final Codec<Kind> CODEC = Codec.STRING.xmap(s -> Kind.valueOf(s.toUpperCase(Locale.ROOT)),
                k -> k.name().toLowerCase(Locale.ROOT));

        /** The coordinates it depends on (x 1, y 2, z 4). */
        int axes() {
            return switch (this) {
                // the temperature carries Ranges' own biome's code near the surface (ecology)
                case ARCH, OPENING, TEMPERATURE, COVER, THROAT, THIN -> AXIS_X | AXIS_Y | AXIS_Z;
                default -> AXIS_X | AXIS_Z;
            };
        }

        Interval range() {
            return switch (this) {
                case OFFSET -> Interval.of(-1.5f, 1.5f);
                case CONTINENTALNESS -> Interval.of(-1.2f, 1.0f);
                case ARCH, OPENING -> Interval.of(-64.0f, 64.0f);
                case WATER_LEVEL, WATER_BOTTOM -> Interval.of(Column.DRY, 400.0f);
                case CURRENT_X, CURRENT_Z -> Interval.of(-16.0f, 16.0f);
                case TEMPERATURE -> Interval.of(-1.0f, 8.0f);
                case CALM -> Interval.of(0.0f, CALM0);
                case COVER -> Interval.of(-8.0f, 8.0f);
                case THROAT -> Interval.of(0.0f, (float) (THROAT_DEPTH + THROAT_FLAT0 + VOLCANO_THROAT));
                case SOLID -> Interval.of(-1.5f, 0.5f);
                case THIN -> Interval.of(0.0f, (float) Restyle.THIN);
                default -> Interval.of(-1.0f, 1.0f);
            };
        }

        /** terrain.rs `Field::column_value`. */
        float columnValue(Column c, int y) {
            return switch (this) {
                case OFFSET -> (float) Ops.clamp((c.ground - 128.0f) / 128.0f, -1.5, 1.5);
                case CONTINENTALNESS -> c.continentalness;
                case EROSION -> c.erosion;
                case WEIRDNESS -> c.weirdness;
                case TEMPERATURE -> c.temperature;
                case HUMIDITY -> c.humidity;
                case WATER_LEVEL -> c.water;
                case WATER_BOTTOM -> c.bottom;
                case CURRENT_X -> Math.clamp(c.currentX, -16.0f, 16.0f);
                case CURRENT_Z -> Math.clamp(c.currentZ, -16.0f, 16.0f);
                case CALM -> {
                    double nearWater = 1.0 - Ops.smooth(CALM1, CALM2, c.toWater);
                    double lowCoast = 1.0 - Ops.smooth(CALM3, CALM4, c.ground);
                    yield (float) (CALM0 * Math.max(nearWater, lowCoast));
                }
                case COVER -> {
                    // (in a volcano the cover reaches down to y 0: no big cave in the cone, faded over its foot)
                    double w = Upper.volcanoSolid(c);
                    double cover = COVER_DEPTH + w * Math.max((double) c.ground - COVER_DEPTH, 0.0);
                    yield (float) Ops.clamp(((double) c.ground - ((double) y + 0.5)) * (1.5625 / cover), -8.0, 8.0);
                }
                case THROAT -> {
                    double d = (double) c.ground - ((double) y + 0.5);
                    if (d <= 2.0) yield 0.0f;
                    // (in a volcano the entrances are shut too, down to y 0)
                    double w = Upper.volcanoSolid(c);
                    double shut = w * VOLCANO_THROAT * Math.min((d - 2.0) / 2.0, 1.0) * Ops.smooth(-8.0, 0.0, y);
                    if (d >= COVER_DEPTH) yield (float) shut;
                    double room = Ops.smooth(THROAT_FADE0, THROAT_FADE1, c.toWater);
                    double flat = 1.0 - Ops.smooth(THROAT_FLAT10, THROAT_FLAT11, c.slope);
                    yield (float) ((THROAT_DEPTH + THROAT_FLAT0 * flat) * Math.min((d - 2.0) / 2.0, 1.0) * (1.0 - d / COVER_DEPTH) * room + shut);
                }
                case SOLID -> (float) (2.0 * Upper.volcanoSolid(c) - 1.5);
                case ARCH, OPENING, THIN -> throw new IllegalStateException(this + " reads the world, not a column");
            };
        }
    }

    @Override
    public DensitySampler compileSampler(CompileContext context) {
        return new Sampler(field, worldOf(context));
    }

    @Override
    public DensityFunction rewriteChildren(DfRewriteRule rule) {
        return this;
    }

    @Override
    public Interval range() {
        return field.range();
    }

    @Override
    public int domainAxes() {
        return field.axes();
    }

    @Override
    public MapCodec<? extends DensityFunction> codec() {
        return CODEC;
    }

    // ---- binding ------------------------------------------------------------------------------------------------------

    private static volatile Field OUTER;

    /** The world of the RandomState whose compile context this is, or null. */
    static World worldOf(CompileContext context) {
        try {
            Field f = OUTER;
            if (f == null || f.getDeclaringClass() != context.getClass()) {
                f = context.getClass().getDeclaredField("this$0");
                f.setAccessible(true);
                OUTER = f;
            }
            if (f.get(context) instanceof RandomState state) return World.of(state.seed());
        } catch (ReflectiveOperationException | RuntimeException e) {
            World.warnOnce("Ranges: can't find the seed of a density function's compile context (" + context.getClass().getName()
                    + "): " + e + "; the map reads 0 there");
        }
        return null;
    }

    // ---- sampling (terrain.rs `MapSampler`) ---------------------------------------------------------------------------

    /** The undercut in a column (carve.rs) as a density: negative (air) in it. */
    static float hollowValue(Column c, int y) {
        float lo = c.hollowLo, hi = c.hollowHi;
        if (lo >= hi) return 64.0f;
        float fy = y + 0.5f;
        return Math.clamp(Math.max(lo - fy, fy - hi) / 8.0f, -64.0f, 64.0f);
    }

    static float archValue(Kind field, Arch arch, int x, int y, int z) {
        if (arch == null) return field == Kind.ARCH ? -64.0f : 64.0f;
        double px = x + 0.5, py = y + 0.5, pz = z + 0.5;
        double density = field == Kind.ARCH ? arch.solid(px, py, pz) : -arch.opening(px, py, pz);
        return (float) Ops.clamp(density / 8.0, -64.0, 64.0);
    }

    record Sampler(Kind field, World world) implements DensitySampler {
        @Override
        public float sampleValue(SamplerContext ctx, int x, int y, int z) {
            if (world == null) return 0.0f;
            return switch (field) {
                case ARCH -> archValue(field, Arch.near(world, x, z), x, y, z);
                case OPENING -> Math.min(archValue(field, Arch.near(world, x, z), x, y, z), hollowValue(world.cachedColumn(x, z), y));
                case TEMPERATURE -> Biomes.temperatureAt(world, x, y, z);
                case THIN -> (float) Restyle.thin(Restyle.thinColumn(world, x, z), y);
                default -> field.columnValue(world.cachedColumn(x, z), y);
            };
        }

        @Override
        public void sampleVolume(SamplerContext ctx, DensityBuffer buffer, DensityVolume v) {
            int sx = v.sizeX(), sy = v.sizeY(), sz = v.sizeZ();
            if (world == null) {
                for (int i = 0; i < v.size(); i++) buffer.set(i, 0.0f);
                return;
            }
            for (int iz = 0; iz < sz; iz++)
                for (int ix = 0; ix < sx; ix++) {
                    int x = v.blockX(ix), z = v.blockZ(iz);
                    switch (field) {
                        case ARCH, OPENING -> {
                            Arch arch = Arch.near(world, x, z);
                            // (the opening: an arch's hole and the column's undercut)
                            Column column = field == Kind.OPENING ? world.cachedColumn(x, z) : null;
                            boolean hollow = column != null && column.hollowLo < column.hollowHi;
                            if (arch == null && !hollow) {
                                float value = archValue(field, null, x, 0, z);
                                for (int iy = 0; iy < sy; iy++) buffer.set(v.indexUnchecked(ix, iy, iz), value);
                            } else {
                                for (int iy = 0; iy < sy; iy++) {
                                    int y = v.blockY(iy);
                                    float value = archValue(field, arch, x, y, z);
                                    if (column != null) value = Math.min(value, hollowValue(column, y));
                                    buffer.set(v.indexUnchecked(ix, iy, iz), value);
                                }
                            }
                        }
                        case TEMPERATURE -> Biomes.temperatureColumn(world, x, z, v, ix, iz, buffer);
                        case THIN -> {
                            double col = Restyle.thinColumn(world, x, z);
                            for (int iy = 0; iy < sy; iy++)
                                buffer.set(v.indexUnchecked(ix, iy, iz), (float) Restyle.thin(col, v.blockY(iy)));
                        }
                        default -> {
                            Column c = world.cachedColumn(x, z);
                            if (field.axes() == (AXIS_X | AXIS_Z)) {
                                float value = field.columnValue(c, 0);
                                for (int iy = 0; iy < sy; iy++) buffer.set(v.indexUnchecked(ix, iy, iz), value);
                            } else {
                                for (int iy = 0; iy < sy; iy++)
                                    buffer.set(v.indexUnchecked(ix, iy, iz), field.columnValue(c, v.blockY(iy)));
                            }
                        }
                    }
                }
        }
    }
}
