package horizons.wilds.client;

import com.mojang.logging.LogUtils;
import horizons.wilds.motes.Motes;
import horizons.wilds.water.Water;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.world.level.ChunkPos;
import org.slf4j.Logger;

/**
 * The water round the player, made again as lib.rs's {@code frame} makes it (its water and far water steps,
 * {@code Shore}), driven by {@link horizons.wilds.Wilds#frame} through {@link WildsHost#water}: the client's chunks
 * under the map copied on the client's thread ({@link ChunkSnapshot}), read column by column and made into a
 * {@link Water.WaterMap} on a thread of its own ({@code wilds water}), and the far map likewise
 * ({@code wilds far water}).
 *
 * <p>The map is made again when the land scan has read chunks since ({@code stale}), the player has gone a dozen
 * blocks, the wind has turned, or the chunks under it have changed (loaded or dropped since, or a block written to in
 * one: {@link #written}, lib.rs's {@code client_chunks_changed}), not more than once a second; the far map when its
 * snapped corner moves, or every four seconds while the chunks under it change. Ranges' current comes in as on
 * Horizon: the {@code Currents} Wilds hears from Ranges' map, copied round the map for its thread ({@code Shore#flow});
 * without Ranges there are none, and the game's own running water says how it runs.
 */
public final class WaterMaps {
	private static final Logger LOG = LogUtils.getLogger();

	private static ExecutorService waterThread, farThread;

	/** What a water job gives back. */
	private record Made(Water.WaterMap map, long nanos, Water.Coverage coverage) {
	}

	private static ClientLevel level;
	private static CompletableFuture<Made> waterJob;
	private static int[] waterAt = {0, 0};
	private static float[] waterWind = {1.0f, 0.0f};
	private static float waterAge;
	private static boolean waterStale = true;
	private static Set<Long> waterChunks;
	private static Water.Coverage waterCoverage;
	private static boolean[] waterLogged = {false, false};
	private static long waterVersion, farVersion;
	/** When the last map was made and how long it took (ns), and when the job making one now started (ns). */
	private static long waterBuilt, waterTook, waterStarted;

	private static CompletableFuture<Water.FarMap> farJob;
	private static int[] farOrigin;
	private static float farAge;
	private static Set<Long> farChunks;
	/** How long the last snapshots took on the client's thread (ms), for the gametest's report. */
	private static double waterCopyMs, farCopyMs;

	private WaterMaps() {
	}

	/** The newest maps made (null: none yet, or none wanted). */
	private static Water.WaterMap map;
	private static Water.FarMap far;
	/** Chunks written to (a block changed in them) since the last map's and far map's snapshots ({@link #written}). */
	private static final Set<Long> writtenMap = java.util.concurrent.ConcurrentHashMap.newKeySet();
	private static final Set<Long> writtenFar = java.util.concurrent.ConcurrentHashMap.newKeySet();

	/** The newest water map, and far map. */
	public static Water.WaterMap map() {
		return map;
	}

	public static Water.FarMap far() {
		return far;
	}

	/**
	 * A block in chunk x z was written to (the client's world: {@code ClientLevelMixin}): the maps over it are made
	 * again (lib.rs's {@code client_chunks_changed}). Any thread.
	 */
	public static void written(int chunkX, int chunkZ) {
		long key = ChunkPos.pack(chunkX, chunkZ);
		writtenMap.add(key);
		writtenFar.add(key);
	}

	/** Forgets the water (another level, another world): lib.rs {@code forget}'s water. */
	private static void forget() {
		map = null;
		far = null;
		waterJob = null;
		waterLogged = new boolean[] {false, false};
		waterChunks = null;
		waterCoverage = null;
		farJob = null;
		farOrigin = null;
		farChunks = null;
	}

	/**
	 * lib.rs {@code frame}'s water steps, once a frame: the maps taken when done, and made again when due. {@code wantMap}:
	 * the map round {@code here} for the waves, the look and the beach's finds; {@code wantFar}: the far map, for the
	 * look; {@code wind} the way it blows; {@code stale}: the land scan has read chunks since (lib.rs
	 * {@code water_stale}). {@code here} null: the level left, everything forgotten. Client thread.
	 */
	public static void step(ClientLevel now, boolean wantMap, boolean wantFar, int[] here, float[] wind, boolean stale, float elapsed) {
		if (now != level) {
			level = now;
			forget();
		}
		if (now == null || here == null) {
			if (here == null) {
				forget();
			}
			return;
		}
		waterStale |= stale;
		// the water round the player, for the waves: made again, on a thread of its own, when the land has changed,
		// the player has gone a way or the wind has turned (not more than once a second, so a stream of new chunks
		// doesn't make it over and over)
		waterAge += Math.min(elapsed, 1.0f);
		if (waterJob != null && waterJob.isDone()) {
			Made made = waterJob.getNow(null);
			waterJob = null;
			if (made != null) {
				Water.WaterMap m = made.map();
				if (!waterLogged[0] || (!waterLogged[1] && m.wet)) {
					LOG.info("[wilds] waves: the first map of the water here{} made in {} ms, round {} {}: {}", waterLogged[0] ? " with water on it" : "",
							made.nanos() / 1_000_000, m.origin[0] + Water.SIDE / 2, m.origin[1] + Water.SIDE / 2, describe(m, made.coverage()));
					waterLogged = new boolean[] {true, waterLogged[1] || m.wet};
				}
				waterCoverage = made.coverage();
				waterBuilt = System.nanoTime();
				waterTook = made.nanos();
				map = m;
				++waterVersion;
			}
		}
		// (the map for the waves, and for the water's look: its depth, its tint, how it runs; and for the beach's finds)
		if (wantMap) {
			boolean moved = Math.max(Math.abs(here[0] - waterAt[0]), Math.abs(here[1] - waterAt[1])) >= 12;
			boolean turned = wind[0] * waterWind[0] + wind[1] * waterWind[1] < 0.94f;
			int margin = Water.SIDE / 2 + 4;
			int[] lo = {(here[0] - margin) >> 4, (here[1] - margin) >> 4}, hi = {(here[0] + margin) >> 4, (here[1] + margin) >> 4};
			boolean due = map == null
					|| (waterAge >= 1.0f && (waterStale || moved || turned || waterJob == null && changed(now, waterChunks, writtenMap, lo, hi)));
			if (due && waterJob == null) {
				BlockClasses.Tables tables = BlockClasses.tables();
				long t0 = System.nanoTime();
				// the client's own chunks under the map, read on the thread column by column
				writtenMap.clear();
				ChunkSnapshot snapshot = ChunkSnapshot.of(now, lo[0], lo[1], hi[0], hi[1]);
				waterCopyMs = (System.nanoTime() - t0) / 1e6;
				waterChunks = snapshot.keys();
				int[] at = here.clone();
				float[] w = wind.clone();
				// Ranges' current as heard (lib.rs passes the water's thread the currents: how a river runs shapes its
				// waves and its foam), copied here on the render thread that hears it
				Motes.Currents currents = WildsClient.wilds().currents.near(at[0], at[1], Water.SIDE);
				waterStarted = System.nanoTime();
				waterJob = CompletableFuture.supplyAsync(() -> {
					long started = System.nanoTime();
					Water.Read read = new Water.Read(snapshot, tables.classes(), at);
					Water.WaterMap m = Water.WaterMap.build(new Shore(read, snapshot, currents), at, w);
					return new Made(m, System.nanoTime() - started, read.coverage());
				}, waterThread()).exceptionally(t -> {
					LOG.warn("[wilds] the water map could not be made", t);
					return null;
				});
				waterAt = at;
				waterWind = w;
				waterAge = 0.0f;
				waterStale = false;
			}
		} else if (map != null || waterJob != null) {
			map = null;
			waterJob = null;
		}
		// (and the water out to the render distance, coarsely, for the look past the map: made again when the player
		// has gone far enough that its snapped corner moves, or every few seconds while chunks under it change)
		farAge += Math.min(elapsed, 1.0f);
		if (farJob != null && farJob.isDone()) {
			Water.FarMap f = farJob.getNow(null);
			farJob = null;
			if (f != null) {
				far = f;
				++farVersion;
			}
		}
		if (wantFar) {
			int[] origin = Water.FarMap.originFor(here);
			int span = Water.FAR_SIDE * Water.FAR_CELL;
			int[] lo = {origin[0] >> 4, origin[1] >> 4}, hi = {(origin[0] + span - 1) >> 4, (origin[1] + span - 1) >> 4};
			boolean due = farOrigin == null || farOrigin[0] != origin[0] || farOrigin[1] != origin[1]
					|| (farAge >= 4.0f && changed(now, farChunks, writtenFar, lo, hi));
			if (due && farJob == null) {
				BlockClasses.Tables tables = BlockClasses.tables();
				long t0 = System.nanoTime();
				writtenFar.clear();
				ChunkSnapshot snapshot = ChunkSnapshot.of(now, lo[0], lo[1], hi[0], hi[1]);
				farCopyMs = (System.nanoTime() - t0) / 1e6;
				farChunks = snapshot.keys();
				int[] at = here.clone();
				farJob = CompletableFuture.supplyAsync(() -> Water.FarMap.build(snapshot, tables.classes(), at, p -> tint(snapshot, p[0], p[1], p[2])),
						farThread()).exceptionally(t -> {
							LOG.warn("[wilds] the far water map could not be made", t);
							return null;
						});
				farOrigin = origin;
				farAge = 0.0f;
			}
		} else if (far != null || farJob != null) {
			far = null;
			farJob = null;
			farOrigin = null;
		}
	}

	/**
	 * Whether the chunks under {@code lo} to {@code hi} changed since the snapshot: loaded or dropped since
	 * ({@code were}: those loaded then; null, none read yet: changed), or written to ({@code written}).
	 */
	private static boolean changed(ClientLevel level, Set<Long> were, Set<Long> written, int[] lo, int[] hi) {
		if (were == null) {
			return true;
		}
		Set<Long> loaded = new HashSet<>();
		for (int cz = lo[1]; cz <= hi[1]; cz++) {
			for (int cx = lo[0]; cx <= hi[0]; cx++) {
				if (level.hasChunk(cx, cz)) {
					loaded.add(ChunkPos.pack(cx, cz));
				}
			}
		}
		if (!loaded.equals(were)) {
			return true;
		}
		for (long k : written) {
			int x = ChunkPos.getX(k), z = ChunkPos.getZ(k);
			if (x >= lo[0] && x <= hi[0] && z >= lo[1] && z <= hi[1]) {
				return true;
			}
		}
		return false;
	}

	/** The biome's water tint at a block, 0 to 1, where it is known. */
	private static float[] tint(ChunkSnapshot snapshot, int x, int y, int z) {
		int rgb = snapshot.waterColor(snapshot.biome(x, y, z));
		return rgb < 0 ? null : new float[] {(rgb >> 16 & 0xFF) / 255.0f, (rgb >> 8 & 0xFF) / 255.0f, (rgb & 0xFF) / 255.0f};
	}

	/** The water map's land, read straight from the client's chunks (lib.rs {@code Shore}), and the biomes' tint. */
	private record Shore(Water.Read read, ChunkSnapshot chunks, Motes.Currents currents) implements Motes.Terrain {
		@Override
		public float[] flow(double x, double z) {
			// (a point off the stream on its dry bank doesn't outvote the stream: only one on water, or one unread)
			return currents.at(x, z, (px, pz) -> {
				Motes.Column c = read.column(px, pz);
				return c == null || c.water();
			});
		}

		@Override
		public Integer bed(int x, int z) {
			return read.bed(x, z);
		}

		@Override
		public Motes.Column column(int x, int z) {
			return read.column(x, z);
		}

		@Override
		public Float bedLight(int x, int z) {
			return read.bedLight(x, z);
		}

		@Override
		public Motes.Covered covered(int x, int z) {
			return read.covered(x, z);
		}

		@Override
		public float[] waterTint(int x, int z) {
			Motes.Column c = read.column(x, z);
			return c == null ? null : tint(chunks, x, c.groundTop(), z);
		}

		@Override
		public boolean caveBiome(int x, int y, int z) {
			String name = chunks.biomeName(chunks.biome(x, y, z));
			return name != null && UNDERGROUND.computeIfAbsent(name, n -> horizons.wilds.env.Habitat.habitat(n).underground());
		}
	}

	/** Each biome's name, whether it is a cave's ({@link Shore#caveBiome}). */
	private static final java.util.concurrent.ConcurrentHashMap<String, Boolean> UNDERGROUND = new java.util.concurrent.ConcurrentHashMap<>();

	/** The map's columns in words, for the log (lib.rs {@code water_columns}). */
	public static String describe(Water.WaterMap map, Water.Coverage v) {
		Water.Columns c = map.columns();
		String read = v == null ? "read from the scan's chunks"
				: String.format(Locale.ROOT, "%d of %d columns read (%.0f%%; %d of %d chunks loaded)", v.read(), v.columns(),
						100.0f * v.read() / Math.max(v.columns(), 1), v.chunksRead(), v.chunks());
		return String.format(Locale.ROOT,
				"%s; %d still water, %d running, %d shore (%d soft, %d hard), %d land near it, %d unread taken for open sea, %d far from water or unread; wet %s",
				read, c.still(), c.running(), c.soft() + c.hard(), c.soft(), c.hard(), c.land(), c.guessed(), c.unknown(), map.wet);
	}

	/** The last map's coverage (null: none yet), and the client thread's cost of the last snapshots, for the gametest. */
	public static Water.Coverage coverage() {
		return waterCoverage;
	}

	public static String copyCost() {
		return String.format(Locale.ROOT, "snapshots on the client's thread: map %.1f ms, far map %.1f ms", waterCopyMs, farCopyMs);
	}

	/**
	 * The map and its making in words (lib.rs {@code waves_status}'s middle): where it is, its columns, when it was
	 * made and in how long, and whether one is being made.
	 */
	public static String status(double[] player, int chunksRead) {
		long now = System.nanoTime();
		String m = map == null ? "no map"
				: String.format(Locale.ROOT, "map round %d %d (player %.0f %.0f): %s; made %.1fs ago in %d ms; the scan holds %d chunks",
						map.origin[0] + Water.SIDE / 2, map.origin[1] + Water.SIDE / 2, player[0], player[2], describe(map, waterCoverage),
						(now - waterBuilt) / 1e9, waterTook / 1_000_000, chunksRead);
		String making = waterJob != null ? String.format(Locale.ROOT, "making one for %.1fs", (now - waterStarted) / 1e9) : "not making one";
		return m + "; " + making;
	}

	/** Whether a map is being made. */
	public static boolean busy() {
		return waterJob != null || farJob != null;
	}

	private static synchronized ExecutorService waterThread() {
		if (waterThread == null) {
			waterThread = Executors.newSingleThreadExecutor(r -> daemon(r, "wilds water"));
		}
		return waterThread;
	}

	private static synchronized ExecutorService farThread() {
		if (farThread == null) {
			farThread = Executors.newSingleThreadExecutor(r -> daemon(r, "wilds far water"));
		}
		return farThread;
	}

	private static Thread daemon(Runnable r, String name) {
		Thread t = new Thread(r, name);
		t.setDaemon(true);
		return t;
	}
}
