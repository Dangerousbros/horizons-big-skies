package horizons.bigskies.land.ranges;

import horizons.bigskies.SkiesHost;
import horizons.bigskies.land.LandFeed;
import horizons.bigskies.world.LandAsk;
import horizons.bigskies.world.LandCell;
import horizons.bigskies.world.LandFall;
import horizons.bigskies.world.LandGrid;
import horizons.bigskies.world.LandVent;
import horizons.ranges.api.Cell;
import horizons.ranges.api.Cells;
import horizons.ranges.api.Fall;
import horizons.ranges.api.Grid;
import horizons.ranges.api.Hot;
import horizons.ranges.api.Ranges;
import horizons.ranges.api.RangesApi;
import horizons.ranges.api.Senses;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/**
 * The sky's bridge to Ranges (skies/native/api/src/lib.rs {@code Bridge::feed}): each tick, the grids the sky asked
 * for (its climate's cells and the valley floors round the player), the geothermal vents with each geyser's eruption
 * as the game's own geyser block plays it, and the map's waterfalls. Nothing here blocks: Ranges reads its map on a
 * thread of its own and hands back the newest answer. Loaded only when Ranges is installed.
 */
public final class RangesFeed implements LandFeed {
    private final RangesApi.BlockProperty blocks;
    private LandAsk climateAsk, floorsAsk;
    private Cells climate, floors;
    /** Land has been put in (and should be taken out when the world is not Ranges'). */
    private boolean put;
    private volatile State state = State.EMPTY;

    /** {@code blocks} reads the client's world, for the geysers' eruptions. */
    public RangesFeed(RangesApi.BlockProperty blocks) {
        this.blocks = blocks;
    }

    @Override
    public void ask(LandAsk climate, LandAsk floors) {
        climateAsk = climate;
        floorsAsk = floors;
    }

    @Override
    public State state() {
        return state;
    }

    @Override
    public void feed(SkiesHost host) {
        RangesApi api = Ranges.api();
        SkiesHost.Player player = host.player();
        if (player != null && !player.dimension().equals("minecraft:overworld")) {
            player = null;
        }
        if (player == null || api.seed().isEmpty()) {
            if (put) {
                // not a Continents world (or not in its overworld): the sky goes back to the biomes'
                climate = floors = null;
                put = false;
                state = new State(state.grids() + 1, null, null, List.of(), List.of());
            }
            return;
        }
        SkiesHost.Clock clock = host.clock();
        double seconds = (clock == null ? 0 : clock.gameTime()) / 20.0;
        Cells c = read(api, 1, climateAsk);
        Cells f = read(api, 2, floorsAsk);
        // (Ranges hands back the same read until a new one is made: compared by identity, as Rust's Arc::ptr_eq)
        boolean freshClimate = c != climate;
        boolean freshFloors = f != floors;
        climate = c;
        floors = f;
        put = true;
        State s = state;
        LandGrid cg = freshClimate ? gridOf(c) : s.climate();
        LandGrid fg = freshFloors ? gridOf(f) : s.floors();
        long grids = s.grids() + (freshClimate || freshFloors ? 1 : 0);
        Optional<Senses> senses = api.senses(player.x(), player.z());
        if (senses.isEmpty()) {
            state = new State(grids, cg, fg, s.vents(), s.falls());
            return;
        }
        Senses here = senses.get();
        List<LandVent> vents = new ArrayList<>();
        for (Hot v : here.vents()) {
            int kind = switch (v.vent()) {
                case SPRING -> 0;
                case GEYSER -> 1;
                case STEAM -> 2;
                case FISSURE -> 3;
            };
            float strength = kind == 1 ? api.geyser(blocks, v, seconds) : 1.0f;
            vents.add(new LandVent(v.x(), v.y(), v.z(), kind, v.site(), v.size(), strength));
        }
        List<LandFall> falls = new ArrayList<>();
        for (Fall w : here.falls()) {
            falls.add(new LandFall(w.x(), w.y(), w.z(), w.drop(), w.width()));
        }
        state = new State(grids, cg, fg, List.copyOf(vents), List.copyOf(falls));
    }

    private static Cells read(RangesApi api, int key, LandAsk a) {
        if (a == null) {
            return null;
        }
        double half = a.size() * (double) a.n() / 2.0;
        Grid grid = new Grid(a.cornerX(), a.cornerZ(), a.size(), a.n(), a.lattice(), a.cornerX() + half, a.cornerZ() + half, a.reach());
        return api.cells(key, grid).orElse(null);
    }

    private static LandGrid gridOf(Cells c) {
        if (c == null) {
            return null;
        }
        List<LandCell> cells = new ArrayList<>(c.cells().size());
        for (Cell x : c.cells()) {
            cells.add(x == null ? null
                    : new LandCell(x.low(), x.mean(), x.high(), x.sea(), x.water(), x.temperature(), x.wetness(), x.snowLine(), x.arid()));
        }
        Grid g = c.grid();
        return new LandGrid(g.cornerX(), g.cornerZ(), g.size(), g.n(), java.util.Collections.unmodifiableList(cells));
    }
}
