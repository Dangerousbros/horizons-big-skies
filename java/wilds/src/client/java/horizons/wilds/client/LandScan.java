package horizons.wilds.client;

import horizons.wilds.scan.Scan;
import horizons.wilds.scan.Scan.ChunkInfo;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.LinkedBlockingQueue;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.world.level.ChunkPos;

/**
 * The worker that reads the land (lib.rs {@code Job}, {@code worker}, {@code State::look_at_the_land}): on the
 * client's thread, every {@link #LOOK_EVERY} ticks, {@link #look} takes the worker's answers and hands it the chunks
 * round the player that are new or have changed, copied into a {@link ChunkSnapshot}; on its own thread
 * ({@code wilds-land}) the worker scans them ({@link Scan#scanChunk}), so the game's thread never waits for it.
 *
 * <p>The chunks read are {@link #chunks()}, kept round the player (two chunks past the reach) and read on the client's
 * thread. A chunk written to is read again when {@link #changed} is told of it (on Horizon the host said which chunks
 * had changed since the last look; a hook on the game's block updates may call it); and, as Java's client has no such
 * list without a hook, the chunks read longest ago round the player are read again a few at a time
 * ({@link #REFRESH_PER_LOOK} every look, none sooner than {@link #REFRESH_AFTER} ticks), so a change is seen within a
 * few seconds anyway.
 */
public final class LandScan {
	/** The undergrowth is the same for everyone in a world, and from one day to the next. */
	public static final int SEED = 0x5749_4C44;
	/** Ticks between looks at the land. */
	public static final int LOOK_EVERY = 10;
	/** Chunks handed to the worker at a time. */
	public static final int SCAN_AT_ONCE = 12;
	/** Chunks read again each look though not known to have changed (Java's stand-in for Horizon's change list). */
	public static final int REFRESH_PER_LOOK = 2;
	/** Ticks a chunk's reading is kept at least before it is read again unasked. */
	public static final int REFRESH_AFTER = 200;

	private record Job(List<Long> chunks, ChunkSnapshot world, byte[] classes, byte[] heard, long level) {
	}

	/** A chunk read (or, {@code info} null, one the worker failed to read: it is asked again later). */
	private record Done(long level, long pos, ChunkInfo info) {
	}

	private final Map<Long, ChunkInfo> chunks = new HashMap<>();
	private final Map<Long, Long> readAt = new HashMap<>();
	private final Set<Long> pending = new HashSet<>();
	private final Set<Long> dirty = new LinkedHashSet<>();
	private final Set<Long> changed = Collections.newSetFromMap(new java.util.concurrent.ConcurrentHashMap<>());
	private final ConcurrentLinkedQueue<Done> done = new ConcurrentLinkedQueue<>();
	private LinkedBlockingQueue<Job> jobs;
	private Thread worker;
	/** The level the jobs are of: an answer for another is dropped. */
	private long level;
	private long ticks;
	/** New readings since these were last taken: the plants and the water to be placed again. */
	private boolean plantsStale, waterStale;

	/** The chunks read so far, by {@link ChunkPos#pack}. Client thread only. */
	public Map<Long, ChunkInfo> chunks() {
		return Collections.unmodifiableMap(chunks);
	}

	/** Chunk x z's reading, or null. */
	public ChunkInfo chunk(int chunkX, int chunkZ) {
		return chunks.get(ChunkPos.pack(chunkX, chunkZ));
	}

	/** Whether chunks were read (or dropped) since this was last asked: the plants are to be placed again. */
	public boolean takePlantsStale() {
		boolean s = plantsStale;
		plantsStale = false;
		return s;
	}

	/** Whether chunks were read since this was last asked: the water is to be mapped again. */
	public boolean takeWaterStale() {
		boolean s = waterStale;
		waterStale = false;
		return s;
	}

	/** Chunk x z was written to: read it again at the next look. Any thread. */
	public void changed(int chunkX, int chunkZ) {
		changed.add(ChunkPos.pack(chunkX, chunkZ));
	}

	/** A new level (or the resources changed): everything read is forgotten, and answers still coming are dropped. */
	public void forget() {
		level++;
		chunks.clear();
		readAt.clear();
		pending.clear();
		dirty.clear();
		changed.clear();
		plantsStale = true;
		waterStale = true;
	}

	/** Stops the worker (the client stopping). */
	public void stop() {
		if (worker != null) {
			worker.interrupt();
		}
		worker = null;
		jobs = null;
		forget();
	}

	/**
	 * Takes the worker's answers, and gives it the chunks round {@code at} (a block x z) within {@code reach} blocks
	 * that are new or have changed. Client thread, once every {@link #LOOK_EVERY} ticks.
	 */
	public void look(ClientLevel world, int atX, int atZ, float reach) {
		ticks += LOOK_EVERY;
		for (Done d; (d = done.poll()) != null; ) {
			long pos = d.pos();
			pending.remove(pos);
			if (d.level() == level && d.info() != null) {
				chunks.put(pos, d.info());
				readAt.put(pos, ticks);
				plantsStale = true;
				waterStale = true;
			}
		}
		int cx = atX >> 4, cz = atZ >> 4;
		int radius = (int) Math.ceil(reach / 16.0f) + 1;
		// what was written to since the last look (kept until it is read again), and what has come into reach since
		for (Long c : changed) {
			changed.remove(c);
			if (chunks.containsKey(c) || pending.contains(c)) {
				dirty.add(c);
			}
		}
		// (and, with no list of what changed, the chunks read longest ago, a few at a time)
		List<Long> old = new ArrayList<>();
		for (Map.Entry<Long, Long> e : readAt.entrySet()) {
			if (ticks - e.getValue() >= REFRESH_AFTER && near(e.getKey(), cx, cz) <= radius && !pending.contains(e.getKey())) {
				old.add(e.getKey());
			}
		}
		old.sort(Comparator.comparingLong(readAt::get));
		for (int i = 0; i < Math.min(REFRESH_PER_LOOK, old.size()); i++) {
			dirty.add(old.get(i));
		}
		List<Long> wanted = new ArrayList<>(dirty);
		for (int dz = -radius; dz <= radius; dz++) {
			for (int dx = -radius; dx <= radius; dx++) {
				long c = ChunkPos.pack(cx + dx, cz + dz);
				if (!chunks.containsKey(c) && !wanted.contains(c)) {
					wanted.add(c);
				}
			}
		}
		wanted.removeIf(c -> near(c, cx, cz) > radius || pending.contains(c));
		// (a chunk no longer there takes its plants with it)
		wanted.removeIf(c -> {
			boolean loaded = world.hasChunk(ChunkPos.getX(c), ChunkPos.getZ(c));
			if (!loaded && chunks.remove(c) != null) {
				readAt.remove(c);
				plantsStale = true;
			}
			return !loaded;
		});
		chunks.keySet().removeIf(c -> {
			boolean far = near(c, cx, cz) > radius + 2;
			if (far) {
				readAt.remove(c);
			}
			return far;
		});
		dirty.removeIf(c -> near(c, cx, cz) > radius + 2 || !(chunks.containsKey(c) || pending.contains(c)));
		wanted.sort(Comparator.comparingInt(c -> near(c, cx, cz)));
		if (wanted.size() > SCAN_AT_ONCE) {
			wanted = new ArrayList<>(wanted.subList(0, SCAN_AT_ONCE));
		}
		if (!wanted.isEmpty() && pending.size() < SCAN_AT_ONCE * 2) {
			if (worker != null && !worker.isAlive()) {
				// (the worker is gone: a new one, and what it was asked is asked again)
				worker = null;
				jobs = null;
				pending.clear();
			}
			if (jobs == null) {
				LinkedBlockingQueue<Job> q = new LinkedBlockingQueue<>();
				Thread t = new Thread(() -> worker(q, done), "wilds-land");
				t.setDaemon(true);
				try {
					t.start();
					jobs = q;
					worker = t;
				} catch (RuntimeException | OutOfMemoryError e) {
					org.slf4j.LoggerFactory.getLogger("wilds").warn("[wilds] no worker to read the land: {}", e.toString());
					return;
				}
			}
			pending.addAll(wanted);
			wanted.forEach(dirty::remove);
			// the snapshot: each chunk to read and the chunks round it (the scan looks a block or two past its edge)
			Set<Long> copy = new LinkedHashSet<>();
			for (long c : wanted) {
				int x = ChunkPos.getX(c), z = ChunkPos.getZ(c);
				for (int dz = -1; dz <= 1; dz++) {
					for (int dx = -1; dx <= 1; dx++) {
						copy.add(ChunkPos.pack(x + dx, z + dz));
					}
				}
			}
			BlockClasses.Tables tables = BlockClasses.tables();
			jobs.add(new Job(wanted, ChunkSnapshot.of(world, copy), tables.classes(), tables.heard(), level));
		}
	}

	private static int near(long c, int cx, int cz) {
		return Math.max(Math.abs(ChunkPos.getX(c) - cx), Math.abs(ChunkPos.getZ(c) - cz));
	}

	/** The worker: each job's chunks scanned over its snapshot, each answer handed back as it is done. */
	private static void worker(LinkedBlockingQueue<Job> jobs, ConcurrentLinkedQueue<Done> done) {
		try {
			while (true) {
				Job job = jobs.take();
				Scan.Biomes facts = job.world().facts();
				for (long c : job.chunks()) {
					int[] chunk = {ChunkPos.getX(c), ChunkPos.getZ(c)};
					ChunkInfo info = null;
					try {
						info = Scan.scanChunk(job.world(), job.classes(), job.heard(), chunk, facts, SEED);
					} catch (RuntimeException e) {
						org.slf4j.LoggerFactory.getLogger("wilds").warn("[wilds] chunk {} {} not read", chunk[0], chunk[1], e);
					}
					done.add(new Done(job.level(), c, info));
				}
			}
		} catch (InterruptedException e) {
			Thread.currentThread().interrupt();
		}
	}
}
