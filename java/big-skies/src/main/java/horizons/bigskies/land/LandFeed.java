package horizons.bigskies.land;

import horizons.bigskies.SkiesHost;
import horizons.bigskies.world.LandAsk;
import horizons.bigskies.world.LandFall;
import horizons.bigskies.world.LandGrid;
import horizons.bigskies.world.LandVent;
import java.util.List;

/**
 * The land from the pack's terrain mod, as the sky takes it (horizon_sdk.rs {@code world::ask_land},
 * {@code with_land}; skies/native/api's bridge feeds it): the mod asks for its grids, and reads the newest the terrain
 * mod has. Without Ranges there is none ({@link #NONE}).
 */
public interface LandFeed {
    /**
     * The land as last said: how many times its grids changed (so a reader knows a new one came), the climate's grid
     * and the valley floors' (null: none), the geothermal vents near the player and the map's waterfalls.
     */
    record State(long grids, LandGrid climate, LandGrid floors, List<LandVent> vents, List<LandFall> falls) {
        public static final State EMPTY = new State(0, null, null, List.of(), List.of());
    }

    /** The grids the sky wants (null: none), for the terrain mod to answer. */
    void ask(LandAsk climate, LandAsk floors);

    /** One tick of the bridge (the player and clock from {@code host}). */
    void feed(SkiesHost host);

    State state();

    LandFeed NONE = new LandFeed() {
        @Override
        public void ask(LandAsk climate, LandAsk floors) {}

        @Override
        public void feed(SkiesHost host) {}

        @Override
        public State state() {
            return State.EMPTY;
        }
    };
}
