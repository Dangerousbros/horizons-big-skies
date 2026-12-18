package horizons.ranges.mc.client;

import horizons.ranges.map.Column;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Deep;
import java.util.concurrent.LinkedBlockingQueue;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.vehicle.boat.AbstractBoat;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.Vec3;

/**
 * The rivers' current (glue.rs {@code rivers}, {@code carry} and the "ranges rivers" worker): in a Ranges world the
 * player, or the boat they ride, is carried a little downstream while in a river's water, by the map's current at
 * their column (and in a deep cave river's channel, by its own). The map is read on a thread of its own: the tick
 * asks for where the player is and takes the newest answer, never waiting.
 */
final class RiverCurrent {
    private RiverCurrent() {}

    /** Ticks between reads while the player stays in one column (a new column is read at once). */
    static final int READ_EVERY = 4;
    /** The push a tick for a current of one block a second (a boat keeps ~0.9 of its speed a tick: ~9p a tick). */
    static final float PUSH_PER_SPEED = 1.0f / 180.0f;
    /** How far below and above the river's surface the feet may be to be carried. */
    static final double BELOW = 2.5, ABOVE = 0.6;
    /** flow.rs DEEP_Y: the deep caves' rivers run under this. */
    static final int DEEP_Y = FlowMap.DEEP_Y;
    /** The current drawn round the player: cells a side and blocks a cell (512 blocks across), and how far the player
     * goes before it is read again round them. */
    static final int FLOW_CELLS = 64, FLOW_STEP = 8, FLOW_MOVE = 64;

    /** A new current for the renderer, and the loaded sections round the rivers it or the last one ran through meshed
     * again (glue.rs draw), on the client thread. */
    static void draw(FlowMap map) {
        Minecraft mc = Minecraft.getInstance();
        mc.execute(() -> {
            FlowMap old = FlowMap.get();
            FlowMap.set(map);
            var level = mc.level;
            if (level == null || mc.player == null) return;
            int s0 = (40 - level.getMinY()) >> 4, s1 = (260 - level.getMinY()) >> 4;
            int deep0 = level.getMinY() >> 4, deep1 = FlowMap.DEEP_Y >> 4;
            int r = mc.options.getEffectiveRenderDistance();
            int pcx = mc.player.blockPosition().getX() >> 4, pcz = mc.player.blockPosition().getZ() >> 4;
            for (int cz = pcz - r; cz <= pcz + r; cz++)
                for (int cx = pcx - r; cx <= pcx + r; cx++) {
                    int bx = cx * 16, bz = cz * 16;
                    boolean near = (old != null && old.runsNear(bx, bz, bx + 15, bz + 15, 1)) || (map != null && map.runsNear(bx, bz, bx + 15, bz + 15, 1));
                    if (!near) continue;
                    level.setSectionRangeDirty(cx, (level.getMinY() >> 4) + Math.max(0, s0), cz, cx, (level.getMinY() >> 4) + s1, cz);
                    if ((old != null && old.deep().length > 0) || (map != null && map.deep().length > 0))
                        level.setSectionRangeDirty(cx, deep0, cz, cx, deep1, cz);
                }
        });
    }

    /** What the worker read round a column: 3 x 3 water levels and currents (x fastest), and a deep channel under it. */
    record Here(int x, int z, float[] level, float[] cx, float[] cz, Deep.Channel deep) {}

    private static volatile Worker worker;
    private static volatile Here here;
    private static int ticks, askedX = Integer.MIN_VALUE, askedZ;

    /** The client plays the Ranges world of {@code seed} (null: none). */
    static synchronized void seed(Long seed) {
        if (worker != null) worker.stop();
        if (seed == null && FlowMap.get() != null) draw(null);
        worker = seed == null ? null : new Worker(seed);
        here = null;
        askedX = Integer.MIN_VALUE;
    }

    static void register() {
        ClientTickEvents.END_CLIENT_TICK.register(RiverCurrent::tick);
    }

    private static final class Worker implements Runnable {
        final LinkedBlockingQueue<int[]> asks = new LinkedBlockingQueue<>();
        final long seed;
        volatile boolean stopped;
        final Thread thread;

        Worker(long seed) {
            this.seed = seed;
            thread = new Thread(this, "ranges rivers");
            thread.setDaemon(true);
            thread.setPriority(Thread.MIN_PRIORITY);
            thread.start();
        }

        void stop() {
            stopped = true;
            thread.interrupt();
        }

        @Override
        public void run() {
            World world = World.of(seed);
            int[] drawn = null;
            try {
                while (!stopped) {
                    int[] p = asks.take();
                    // only the newest place matters
                    for (int[] q; (q = asks.poll()) != null; ) p = q;
                    float[] level = new float[9], cx = new float[9], cz = new float[9];
                    for (int i = 0; i < 9; i++) {
                        Column c = world.cachedColumn(p[0] + i % 3 - 1, p[1] + i / 3 - 1);
                        level[i] = c.water;
                        cx[i] = c.currentX;
                        cz[i] = c.currentZ;
                    }
                    Deep.Channel deep = Deep.channel(world, p[0], p[1]);
                    if (!stopped) here = new Here(p[0], p[1], level, cx, cz, deep);
                    // the current drawn round the player (Q6), read again once they have gone FLOW_MOVE
                    int half = FLOW_CELLS * FLOW_STEP / 2;
                    int x0 = Math.floorDiv(p[0], FLOW_STEP) * FLOW_STEP - half, z0 = Math.floorDiv(p[1], FLOW_STEP) * FLOW_STEP - half;
                    if (drawn != null && Math.abs(drawn[0] - x0) < FLOW_MOVE && Math.abs(drawn[1] - z0) < FLOW_MOVE) continue;
                    drawn = new int[] {x0, z0};
                    float[] flow = new float[FLOW_CELLS * FLOW_CELLS * 2];
                    for (int j = 0; j < FLOW_CELLS; j++)
                        for (int i = 0; i < FLOW_CELLS; i++) {
                            Column c = world.column(x0 + i * FLOW_STEP + FLOW_STEP / 2, z0 + j * FLOW_STEP + FLOW_STEP / 2);
                            flow[(j * FLOW_CELLS + i) * 2] = c.currentX;
                            flow[(j * FLOW_CELLS + i) * 2 + 1] = c.currentZ;
                        }
                    // the deep caves' rivers: each cell's current where a channel crosses it (sampled every 2 blocks)
                    float[] deepFlow = new float[0];
                    int span = FLOW_CELLS * FLOW_STEP;
                    if (Deep.riversIn(world, x0, z0, x0 + span, z0 + span)) {
                        deepFlow = new float[FLOW_CELLS * FLOW_CELLS * 2];
                        for (int j = 0; j < FLOW_CELLS; j++)
                            for (int i = 0; i < FLOW_CELLS; i++)
                                for (int k = 0; k < FLOW_STEP * FLOW_STEP / 4; k++) {
                                    Deep.Channel ch = Deep.channel(world, x0 + i * FLOW_STEP + (k % 4) * 2, z0 + j * FLOW_STEP + (k / 4) * 2);
                                    if (ch == null) continue;
                                    deepFlow[(j * FLOW_CELLS + i) * 2] = ch.currentX();
                                    deepFlow[(j * FLOW_CELLS + i) * 2 + 1] = ch.currentZ();
                                    break;
                                }
                    }
                    if (!stopped) draw(new FlowMap(x0, z0, FLOW_STEP, FLOW_CELLS, flow, deepFlow));
                }
            } catch (InterruptedException e) {
                // left the world
            }
        }
    }

    private static void tick(Minecraft mc) {
        Worker w = worker;
        LocalPlayer player = mc.player;
        if (w == null || player == null || player.isSpectator() || player.level().dimension() != Level.OVERWORLD) return;
        ticks++;
        int bx = (int) Math.floor(player.getX()), bz = (int) Math.floor(player.getZ());
        if (ticks % READ_EVERY == 0 || bx != askedX || bz != askedZ) {
            w.asks.offer(new int[] {bx, bz});
            askedX = bx;
            askedZ = bz;
        }
        // carried only in water: the boat they ride on or in it, else the player touching it
        Entity vehicle = player.getVehicle();
        Entity carried = vehicle instanceof AbstractBoat ? vehicle : player;
        if (!carried.isInWater()) return;
        Here h = here;
        if (h == null) return;
        double y = player.getY();
        float px, pz;
        if (h.deep() != null && h.x() == bx && h.z() == bz && y <= DEEP_Y + ABOVE + 1.0) {
            double level = h.deep().level() + 1.0;
            if (y < level - BELOW || y > level + ABOVE) return;
            px = h.deep().currentX() * PUSH_PER_SPEED;
            pz = h.deep().currentZ() * PUSH_PER_SPEED;
        } else {
            int dx = bx - h.x(), dz = bz - h.z();
            if (dx < -1 || dx > 1 || dz < -1 || dz > 1) return;
            int i = (dz + 1) * 3 + dx + 1;
            if (h.level()[i] <= Column.DRY) return;
            double level = h.level()[i];
            if (y < level - BELOW || y > level + ABOVE || (h.cx()[i] == 0f && h.cz()[i] == 0f)) return;
            px = h.cx()[i] * PUSH_PER_SPEED;
            pz = h.cz()[i] * PUSH_PER_SPEED;
        }
        Vec3 v = carried.getDeltaMovement();
        carried.setDeltaMovement(v.x + px, v.y, v.z + pz);
    }
}
