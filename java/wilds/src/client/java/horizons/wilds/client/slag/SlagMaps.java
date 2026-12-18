package horizons.wilds.client.slag;

import horizons.wilds.client.BlockClasses;
import horizons.wilds.client.ChunkSnapshot;
import horizons.wilds.client.render.Render;
import horizons.wilds.slag.Slag;
import java.util.concurrent.atomic.AtomicReference;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * The slag round the player as lib.rs's {@code frame} makes it (its slag step), driven by
 * {@link horizons.wilds.Wilds#frame} through {@link horizons.wilds.client.WildsHost#slag}: in the overworld, with the
 * water's look on, deep enough in a cave (the place's own {@code env.under > 0.3}), the slag round the player
 * ({@link Slag.SlagMap}) is made again when the player has moved four blocks or more, or every two seconds while the
 * chunks under it have been written to ({@link #written}, lib.rs's {@code client_chunks_changed}). Its chunks are
 * copied on the client's thread ({@link ChunkSnapshot}) and the map is built on a thread of its own ({@code wilds
 * slag}); a finished map goes to {@code Render.FRAME.slag} with a new version. Outside a cave, outside the overworld or
 * with the look off, the slag is forgotten. How much of it is heard from the eye, and the way to it, go back to Wilds
 * for the place ({@code Env.slag}, {@code Env.slagDir}).
 *
 * <p>The block tables (lib.rs {@code read_resources}'s {@code slag_rim} and {@code aged_copper}: smooth basalt and
 * blackstone; aged waxed copper) are made once from the block registry, as {@link BlockClasses}' are.
 */
public final class SlagMaps {
	/** Seconds between maps while the player stands still (lib.rs's two). */
	static final float REMAKE_AFTER = 2.0f;

	private SlagMaps() {
	}

	private static Slag.SlagMap slag;
	private static final AtomicReference<Slag.SlagMap> done = new AtomicReference<>();
	private static volatile boolean busy;
	private static int[] slagAt;
	private static float slagAge;
	private static long slagVersion;
	private static ClientLevel level;
	/** Generation of the jobs: a job started for an earlier one (another world, the slag forgotten) is dropped. */
	private static volatile int generation;
	private static volatile boolean[] rimTable, agedTable;
	/** Maps made (for the gametest). */
	private static volatile long made;

	/** The slag round the player as last made (null: none). Client thread. */
	public static Slag.SlagMap slag() {
		return slag;
	}

	/** Maps made since the game started (for the gametest). */
	public static long made() {
		return made;
	}

	/** lib.rs {@code read_resources}: each block state a slag stream's rim? aged waxed copper? By its id. */
	private static void tables() {
		if (rimTable != null) {
			return;
		}
		int len = 0;
		for (BlockState state : Block.BLOCK_STATE_REGISTRY) {
			len = Math.max(len, Block.getId(state) + 1);
		}
		boolean[] rim = new boolean[len], aged = new boolean[len];
		for (BlockState state : Block.BLOCK_STATE_REGISTRY) {
			String path = BuiltInRegistries.BLOCK.getKey(state.getBlock()).getPath();
			int id = Block.getId(state);
			rim[id] = Slag.rimBlock(path);
			aged[id] = Slag.agedCopperBlock(path);
		}
		agedTable = aged;
		rimTable = rim;
	}

	/** Chunks written to since the last map's snapshot. */
	private static final java.util.Set<Long> written = java.util.concurrent.ConcurrentHashMap.newKeySet();

	/** A block in chunk x z was written to ({@code ClientLevelMixin}). Any thread. */
	public static void written(int chunkX, int chunkZ) {
		written.add(net.minecraft.world.level.ChunkPos.pack(chunkX, chunkZ));
	}

	/**
	 * lib.rs {@code frame}'s slag step, once a frame: a map finished since taken, and the next begun when due round
	 * {@code here} (a block) while {@code wanted}; {heard, way x, way z} from {@code eye}. Client thread.
	 */
	public static float[] step(ClientLevel world, boolean wanted, int[] here, double[] eye, float elapsed) {
		if (world != level) {
			level = world;
			forget();
		}
		// (a map finished since: drawn from the next frame)
		Slag.SlagMap finished = done.getAndSet(null);
		if (finished != null) {
			slag = finished;
			slagVersion++;
			Render.FRAME.slag = finished;
			Render.FRAME.slagVersion = slagVersion;
		}
		if (world == null) {
			return null;
		}
		slagAge += Math.min(elapsed, 1.0f);
		if (wanted) {
			boolean moved = slagAt == null || Math.abs(slagAt[0] - here[0]) >= 4 || Math.abs(slagAt[1] - here[1]) >= 4
					|| Math.abs(slagAt[2] - here[2]) >= 4;
			boolean due = moved || slagAge >= REMAKE_AFTER && changed(here);
			if (due && !busy) {
				written.clear();
				start(world, here);
			}
		} else if (slag != null || busy) {
			forget();
		}
		// (heard: the slag bubbling, from where it is)
		if (slag == null) {
			return null;
		}
		Slag.Heard heard = slag.heard(eye);
		return new float[] {heard.amount(), heard.way()[0], heard.way()[1]};
	}

	/** Whether a chunk under the map round {@code here} was written to since its snapshot. */
	private static boolean changed(int[] here) {
		int[] origin = Slag.SlagMap.originFor(new int[] {here[0], here[2]});
		int lx = origin[0] >> 4, lz = origin[1] >> 4, hx = (origin[0] + Slag.SIDE - 1) >> 4, hz = (origin[1] + Slag.SIDE - 1) >> 4;
		for (long k : written) {
			int x = net.minecraft.world.level.ChunkPos.getX(k), z = net.minecraft.world.level.ChunkPos.getZ(k);
			if (x >= lx && x <= hx && z >= lz && z <= hz) {
				return true;
			}
		}
		return false;
	}

	/** The map round {@code here} begun: its chunks copied now, built on the slag's own thread. */
	private static void start(ClientLevel world, int[] here) {
		tables();
		int[] origin = Slag.SlagMap.originFor(new int[]{here[0], here[2]});
		int span = Slag.SIDE;
		ChunkSnapshot snapshot = ChunkSnapshot.of(world, origin[0] >> 4, origin[1] >> 4, (origin[0] + span - 1) >> 4, (origin[1] + span - 1) >> 4);
		byte[] classes = BlockClasses.classesOf();
		byte[] lava = BlockClasses.lavaOf();
		boolean[] rim = rimTable, aged = agedTable;
		int job = generation;
		busy = true;
		slagAt = here;
		slagAge = 0.0f;
		Thread t = new Thread(() -> {
			try {
				java.util.Map<Integer, Boolean> biomes = new java.util.HashMap<>();
				Slag.SlagMap map = Slag.SlagMap.build(snapshot, classes,
						id -> id >= 0 && id < lava.length ? lava[id] & 0xFF : 0,
						id -> id >= 0 && id < rim.length && rim[id],
						id -> id >= 0 && id < aged.length && aged[id],
						b -> biomes.computeIfAbsent(b, k -> Slag.BIOME.equals(snapshot.biomeName(k))),
						here);
				if (generation == job) {
					done.set(map);
					made++;
				}
			} finally {
				if (generation == job) {
					busy = false;
				}
			}
		}, "wilds slag");
		t.setDaemon(true);
		t.start();
	}

	/** The slag forgotten (lib.rs's {@code state.slag = None} and the rest): nothing drawn, the job dropped. */
	private static void forget() {
		generation++;
		busy = false;
		done.set(null);
		slag = null;
		slagAt = null;
		slagAge = 0.0f;
		slagVersion++;
		Render.FRAME.slag = null;
		Render.FRAME.slagVersion = slagVersion;
	}
}
