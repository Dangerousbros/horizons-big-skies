package horizons.ranges.map.caves;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.Surface;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.Region;
import horizons.ranges.map.caves.upper.Desert;
import horizons.ranges.map.caves.upper.Karst;
import horizons.ranges.map.caves.upper.Upper;
import java.util.List;

/**
 * Vanilla's caves inside the upper tier's special regions, made part of the region (not in the Rust: where the Java port
 * goes its own way, docs/java-ranges.md). James found the desert caves at his seed read as sandstone ledges inside a
 * grey vanilla cave: vanilla's noise caves and carvers run through a region as through any other ground.
 * <ul>
 *   <li><b>Thinned</b> ({@link #thin}): the map's {@code thin} field, added to vanilla's big (cheese) caves' density
 *       (DataGen), shrinks them inside the desert caves' and the karst's country, so the region's own caves are what a
 *       player finds there. Full from the surface down to the tier line, gone under it (the deep tier's regions widen
 *       vanilla's caves on purpose: deep/Region). Vanilla's narrow tunnels (spaghetti, noodles) and its carvers are
 *       left: they are the ways between.
 *   <li><b>Restyled</b> ({@link #decorate}, at the caves' decoration): in the desert caves' country, the rock that
 *       vanilla's cave air (or water) bares takes the region's palette: the desert's banded sandstone on walls and roofs,
 *       sand on the floors (sandstone where nothing holds the sand up); under badlands the red sandstone and terracotta's
 *       bands and red sand. Only the plain rock vanilla leaves (stone, deepslate, tuff, granite, diorite, andesite and
 *       their dirt and gravel pockets): never ore, never a block the caves or anything else set. Across the region's edge
 *       it thins out in broad patches, as the tier's palettes fade into vanilla's stone (upper/Blend).
 * </ul>
 * The other special regions already restyle vanilla's caves: the karst's flowstone and dripstone (upper/Karst), the
 * cold country's ice (upper/Ice), the ice caverns' and lava tubes' fade (upper/Blend), the deep regions (deep/Region).
 * Nothing is opened (a volcano lies outside every province, and stays as solid as it was), and no block but vanilla's.
 */
public final class Restyle {
    private Restyle() {}

    /** How much vanilla's big caves' density is raised at a special region's full strength. */
    public static final double THIN = 0.3;

    /** How strongly column x z ({@code c}) is the desert caves' country: 0 to 1. */
    public static double desert(World world, int x, int z, Column c) {
        return Ops.smooth(0.3, 0.6, Desert.province(world, x, z, c));
    }

    /** How strongly column x z ({@code c}) is karst country: 0 to 1. */
    public static double karst(World world, int x, int z, Column c) {
        return Ops.smooth(0.4, 0.6, Karst.province(world, x, z, c));
    }

    /** The thinning of vanilla's big caves under column x z at the tier's full strength (0 to THIN). */
    public static double thinColumn(World world, int x, int z) {
        if (!Caves.on("upper")) return 0.0;
        Column c = world.cachedColumn(x, z);
        double w = desert(world, x, z, c);
        if (w < 1.0) w = Math.max(w, karst(world, x, z, c));
        return THIN * w;
    }

    /** The thinning at height y of a column whose {@link #thinColumn} is {@code column}: fading out over the tier line. */
    public static double thin(double column, int y) {
        return column <= 0.0 ? 0.0 : column * Caves.tierWeight(y)[0];
    }

    // ---- the restyling ---------------------------------------------------------------------------------------------

    /** What a block is to the restyling. */
    public static final int OPEN = 0, WATER = 1, ROCK = 2, OTHER = 3;

    /** The kinds of the region's blocks (x y z: {@link #OPEN}, {@link #WATER}, {@link #ROCK} or {@link #OTHER}). */
    @FunctionalInterface
    public interface Look {
        int at(int x, int y, int z);
    }

    /** What a block's name (no properties) is to the restyling. */
    public static int kind(String name) {
        String n = name.startsWith("minecraft:") ? name.substring(10) : name;
        return switch (n) {
            case "air", "cave_air" -> OPEN;
            case "water" -> WATER;
            case "stone", "deepslate", "tuff", "granite", "diorite", "andesite", "dirt", "gravel" -> ROCK;
            default -> OTHER;
        };
    }

    /** The restyling stops this far under the map's ground: the surface's own blocks (its sand, its terracotta) stay. */
    static final int UNDER = 5;
    /** The cold country's caves are iced this far under the ground (upper/Ice's ICED), fading out over FADE more. */
    static final int ICED = 24, ICE_FADE = 8;

    private static final int[][] SIDES = {{1, 0, 0}, {-1, 0, 0}, {0, 0, 1}, {0, 0, -1}};

    /** Whether a block is in vanilla's deep dark (its biome). */
    @FunctionalInterface
    public interface Dark {
        boolean at(int x, int y, int z);
    }

    /** One column's palettes: the heights each holds and how strongly. */
    private static final class Col {
        double desert, karst, cold;
        boolean red;
        int ground, darkTop;
        Region.Owner deep;
    }

    /**
     * The restyling of the chunk at x0 z0 (its own columns, reading round them through {@code look}): before the tiers'
     * own decoration, which may set its blocks over these.
     */
    public static void decorate(World world, int x0, int z0, Look look, Dark dark, List<Placed> plan) {
        long seed = world.seed();
        boolean upper = Caves.on("upper"), deepOn = Caves.on("deep");
        if (!upper && !deepOn) return;
        Col k = new Col();
        java.util.List<Region> regions = deepOn ? Region.regionsIn(world, x0, z0, x0 + 15, z0 + 15) : List.of();
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                Column c = Caves.column(world, x, z);
                // (never in a volcano's cone: it stays as it is, unhollowed and unlined)
                if (Upper.volcanoSolid(c) > 0.0) continue;
                k.ground = (int) Math.floor(c.ground);
                k.desert = upper ? desert(world, x, z, c) : 0.0;
                k.karst = upper && k.desert <= 0.0 ? karst(world, x, z, c) : 0.0;
                double snow = Surface.snowLine((double) c.temperature) - 12.0;
                k.cold = upper ? Ops.smooth(snow - 8.0, snow + 4.0, (double) c.ground) : 0.0;
                k.red = k.desert > 0.0 && Desert.red(world, x, z, c);
                k.deep = regions.isEmpty() ? null : Region.owner(world, regions, x, z);
                k.darkTop = deepOn ? Region.darkTop(c) : Integer.MIN_VALUE;
                if (k.desert <= 0.0 && k.karst <= 0.0 && k.cold <= 0.0 && k.deep == null && k.darkTop < -58) continue;
                int top = k.ground - UNDER;
                int bottom = -60;
                // (a column at a time, bottom up: the block, the one under it and the one over it in hand)
                int under = look.at(x, bottom - 1, z), here = look.at(x, bottom, z);
                for (int y = bottom; y < top; y++) {
                    int over = look.at(x, y + 1, z);
                    if (here == ROCK) {
                        int way = open(over) ? 0 : open(under) ? 1 : -1;
                        int sx = 0, sz = 0;
                        if (way < 0) {
                            for (int[] s : SIDES) {
                                if (open(look.at(x + s[0], y, z + s[2]))) {
                                    way = 2;
                                    sx = s[0];
                                    sz = s[2];
                                    break;
                                }
                            }
                        }
                        if (way >= 0) {
                            String b = face(world, seed, k, look, dark, x, y, z, way, under, sx, sz);
                            if (b != null) plan.add(new Placed(x, y, z, b));
                        }
                    }
                    under = here;
                    here = over;
                }
            }
        }
    }

    /** Whether a share is met at x y z: broad patches against it (all of them at full strength), a little grain. */
    private static boolean patch(long seed, int x, int y, int z, double share) {
        if (share <= 0.0) return false;
        double fx = x, fy = y, fz = z;
        double n = 0.5 + 0.5 * Ops.perlin(seed ^ 0x5E57L, fx / 7.0 + fy / 11.0, fz / 7.0 - fy / 13.0);
        return n + 0.1 * (Upper.hash(seed ^ 0x5E58L, x, y, z) - 0.5) < share * 1.2;
    }

    /** The region's block for a bare rock face at x y z (way 0 a floor, 1 a roof, 2 a wall), null to leave it. */
    private static String face(World world, long seed, Col k, Look look, Dark dark, int x, int y, int z, int way, int under,
            int sx, int sz) {
        double fx = x, fy = y, fz = z;
        double tier = Caves.tierWeight(y)[0];
        // the desert caves' country (and its oases): banded sandstone, sand on the floors
        if (k.desert > 0.0 && y >= (int) Caves.DEEP_FULL) {
            if (!patch(seed, x, y, z, k.desert * tier)) return null;
            if (way == 0) {
                boolean held = under != OPEN && under != WATER;
                double drift = Ops.perlin(seed ^ 0x5E59L, fx / 5.0, fz / 5.0 + fy);
                return held && drift > -0.35 ? (k.red ? "minecraft:red_sand" : "minecraft:sand")
                        : (k.red ? "minecraft:red_sandstone" : "minecraft:sandstone");
            }
            return (k.red ? Upper.Mat.RED_WALL : Upper.Mat.SAND_WALL).block(seed, x, y, z);
        }
        int depth = k.ground - y;
        // the cold country: its caves iced under the ground (upper/Ice), never a face open to the sky
        if (k.cold > 0.0 && depth >= 3 && depth < ICED + ICE_FADE && y >= (int) Upper.FLOOR_MIN) {
            double share = k.cold * (1.0 - Ops.smooth(ICED, ICED + ICE_FADE, depth));
            if (!patch(seed, x, y, z, share) || bySky(look, x + sx, way == 0 ? y + 1 : way == 1 ? y - 1 : y, z + sz, k.ground)) return null;
            if (way == 0) return Ops.perlin(seed ^ 0x5E5BL, fx / 4.0, fz / 4.0 + fy) > -0.2 ? "minecraft:snow_block" : "minecraft:packed_ice";
            String b = Upper.Mat.ICE_WALL.block(seed, x, y, z);
            return b.equals("minecraft:stone") ? null : b;
        }
        // the karst: flowstone (calcite) in sheets down the walls and over the floors, dripstone in the roofs
        if (k.karst > 0.0 && y >= (int) Upper.FLOOR_MIN && y < k.ground - (int) Upper.COVER) {
            if (!patch(seed, x, y, z, k.karst)) return null;
            double sheet = Ops.perlin(seed ^ 0x5E5AL, (fx + fz) / 6.0, fy / 19.0);
            if (way == 0) return sheet > -0.3 ? "minecraft:calcite" : "minecraft:dripstone_block";
            if (way == 1) return sheet > -0.2 ? "minecraft:dripstone_block" : "minecraft:calcite";
            return sheet > 0.0 ? "minecraft:calcite" : sheet < -0.35 ? "minecraft:dripstone_block" : null;
        }
        // a deep region: its own rock (deep/Region)
        if (k.deep != null && y >= k.deep.lo() && y <= Deep.TOP) {
            if (!patch(seed, x, y, z, k.deep.at(y))) return null;
            return k.deep.region().face(x, y, z, way);
        }
        // vanilla's deep dark: its sculk spread over the deepslate
        if (y <= k.darkTop && dark.at(x, y, z)) {
            double n = Ops.perlin(seed ^ 0x5E5CL, fx / 6.0 + fy / 9.0, fz / 6.0);
            return n > -0.25 ? "minecraft:sculk" : null;
        }
        return null;
    }

    /** Whether the air at x y z is open to the sky (a cliff's, not a cave's): nothing but air up past the ground. */
    private static boolean bySky(Look look, int x, int y, int z, int ground) {
        for (int yy = y + 1; yy <= ground + 16; yy++) if (look.at(x, yy, z) != OPEN) return false;
        return true;
    }

    private static boolean open(int k) {
        return k == OPEN || k == WATER;
    }
}
