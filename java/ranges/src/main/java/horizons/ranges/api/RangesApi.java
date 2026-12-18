package horizons.ranges.api;

import java.util.Optional;
import java.util.OptionalLong;

/**
 * What Ranges offers the pack's other mods: the Java side of `ranges/native/api/src/lib.rs`. Get it with
 * {@link Ranges#api()}. Every method may be called from any thread and none blocks.
 */
public interface RangesApi {
    /** The seed of the Continents world this client plays, once its server has said; empty for any other world. */
    OptionalLong seed();

    /**
     * What the map says round block x z (asked for afresh once the place has moved 10 blocks, or a few seconds on
     * while the tiles round it aren't built): the newest answer, which may be for a place a little way back; empty
     * before the first, and off a Continents world.
     */
    Optional<Senses> senses(double x, double z);

    /**
     * {@code grid} summed up cell by cell, for the caller {@code key} (each caller its own key): asked for when it
     * changes (and a few seconds on while some of its cells lie on tiles not built), and the newest read handed back,
     * which may be of the grid asked for before this one (its {@link Cells#grid()} says). Empty before the first read,
     * and off a Continents world.
     */
    Optional<Cells> cells(int key, Grid grid);

    /**
     * How hard the geyser {@code vent} plays now ({@code seconds} of the world's clock, game time / 20): 0 between
     * eruptions, 1 while the game's own geyser block erupts (read through {@code blocks}, the block's
     * {@code potent_sulfur_state}), a fall and a tail of steam after; 1 always for a steady one. One watch for the
     * whole pack: every mod asking about the same geyser in the same tick hears the same answer, and it is the game's
     * eruption, not a clock of the pack's own.
     */
    float geyser(BlockProperty blocks, Hot vent, double seconds);

    /**
     * For a mod's work on the server thread: run {@code read} at column x z of the world of {@code seed} only where
     * Ranges' map round it is built, reading only (a Continents world), so that no map tile is ever built on the
     * server thread nor waited for; true if it ran and read the map's own. Any other world: run as it is (and false).
     * (Big Skies' climate answer.)
     */
    boolean readBuilt(long seed, int x, int z, Runnable read);

    /**
     * A block property read from the client's world, as Horizon's {@code Host::block_property}: the value of
     * {@code property} of the block at x y z, or empty where there is no such property or nothing is loaded.
     */
    @FunctionalInterface
    interface BlockProperty {
        Optional<String> at(int x, int y, int z, String property);
    }
}
