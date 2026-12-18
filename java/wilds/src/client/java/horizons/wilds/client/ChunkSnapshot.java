package horizons.wilds.client;

import horizons.wilds.env.Habitat;
import horizons.wilds.scan.Scan;
import it.unimi.dsi.fastutil.longs.Long2ObjectOpenHashMap;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.Holder;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.level.chunk.status.ChunkStatus;

/**
 * A snapshot of some of the client's chunks, copied on the client's thread and read on a worker's (lib.rs
 * {@code Snapshot} over Horizon's {@code NativeClientChunks}): each chunk's sections copied
 * ({@code LevelChunkSection.copy}, blocks and biomes), so the worker never touches the live level. Implements
 * {@link Scan.World}: block states by their id, biomes by the biome registry's id, a column's top (one above its
 * chunk's highest section that isn't all air) and the world's bottom. A place outside the snapshot reads as air, no
 * biome, and a top at the bottom (not loaded).
 */
public final class ChunkSnapshot implements Scan.World {
	private static final int AIR = Block.getId(Blocks.AIR.defaultBlockState());

	/** A chunk's sections, bottom up, and its top (one above its highest section that isn't all air). */
	private record Copy(LevelChunkSection[] sections, int top) {
	}

	private final Long2ObjectOpenHashMap<Copy> chunks = new Long2ObjectOpenHashMap<>();
	private final int minY, minSection;
	private final Registry<Biome> biomes;

	private ChunkSnapshot(ClientLevel level) {
		this.minY = level.getMinY();
		this.minSection = level.getMinSectionY();
		this.biomes = level.registryAccess().lookupOrThrow(Registries.BIOME);
	}

	/** The loaded chunks from {@code min} to {@code max} (chunk x z, both included). Client thread only. */
	public static ChunkSnapshot of(ClientLevel level, int minX, int minZ, int maxX, int maxZ) {
		ChunkSnapshot s = new ChunkSnapshot(level);
		for (int cz = minZ; cz <= maxZ; cz++) {
			for (int cx = minX; cx <= maxX; cx++) {
				s.add(level, cx, cz);
			}
		}
		return s;
	}

	/** The loaded chunks of {@code keys} ({@link ChunkPos#pack}). Client thread only. */
	public static ChunkSnapshot of(ClientLevel level, Iterable<Long> keys) {
		ChunkSnapshot s = new ChunkSnapshot(level);
		for (long k : keys) {
			s.add(level, ChunkPos.getX(k), ChunkPos.getZ(k));
		}
		return s;
	}

	private void add(ClientLevel level, int cx, int cz) {
		long key = ChunkPos.pack(cx, cz);
		if (chunks.containsKey(key) || !level.hasChunk(cx, cz)) {
			return;
		}
		LevelChunk chunk = level.getChunkSource().getChunk(cx, cz, ChunkStatus.FULL, false);
		if (chunk == null) {
			return;
		}
		LevelChunkSection[] live = chunk.getSections();
		LevelChunkSection[] copy = new LevelChunkSection[live.length];
		int top = minY;
		for (int i = 0; i < live.length; i++) {
			LevelChunkSection s = live[i];
			if (s == null) {
				continue;
			}
			copy[i] = s.copy();
			if (!s.hasOnlyAir()) {
				top = (minSection + i + 1) * 16;
			}
		}
		chunks.put(key, new Copy(copy, top));
	}

	/** Whether chunk x z is in the snapshot (lib.rs {@code world.loaded}). */
	public boolean loaded(int chunkX, int chunkZ) {
		return chunks.containsKey(ChunkPos.pack(chunkX, chunkZ));
	}

	private LevelChunkSection section(int x, int y, int z) {
		Copy c = chunks.get(ChunkPos.pack(x >> 4, z >> 4));
		if (c == null) {
			return null;
		}
		int i = (y >> 4) - minSection;
		return i >= 0 && i < c.sections().length ? c.sections()[i] : null;
	}

	@Override
	public int block(int x, int y, int z) {
		LevelChunkSection s = section(x, y, z);
		return s == null ? AIR : Block.getId(s.getBlockState(x & 15, y & 15, z & 15));
	}

	@Override
	public int biome(int x, int y, int z) {
		Copy c = chunks.get(ChunkPos.pack(x >> 4, z >> 4));
		if (c == null || c.sections().length == 0) {
			return NO_BIOME;
		}
		// (above or below the world: its top or bottom section's)
		int i = Math.clamp((y >> 4) - minSection, 0, c.sections().length - 1);
		LevelChunkSection s = c.sections()[i];
		if (s == null) {
			return NO_BIOME;
		}
		Holder<Biome> b = s.getBiome((x & 15) >> 2, (y & 15) >> 2, (z & 15) >> 2);
		int id = biomes.getId(b.value());
		return id < 0 ? NO_BIOME : id;
	}

	@Override
	public int top(int x, int z) {
		Copy c = chunks.get(ChunkPos.pack(x >> 4, z >> 4));
		return c == null ? minY : c.top();
	}

	@Override
	public int bottom() {
		return minY;
	}

	/** Biome {@code id}'s name ({@code minecraft:plains}), or null. */
	public String biomeName(int id) {
		Biome b = biomes.byId(id);
		if (b == null) {
			return null;
		}
		Identifier key = biomes.getKey(b);
		return key == null ? null : key.toString();
	}

	/** Biome {@code id}'s water colour (0xRRGGBB, the biome's own, unblended), or -1 where none is known. */
	public int waterColor(int id) {
		Biome b = id < 0 ? null : biomes.byId(id);
		return b == null ? -1 : b.getWaterColor() & 0xFFFFFF;
	}

	/** The keys ({@link ChunkPos#pack}) of the chunks in the snapshot. */
	public java.util.Set<Long> keys() {
		return new java.util.HashSet<>(chunks.keySet());
	}

	/**
	 * The biomes' facts for a scan (lib.rs {@code worker}'s {@code facts}): each biome's habitat by its name (kept
	 * once read), and its grass and foliage colours at the column.
	 */
	public Scan.Biomes facts() {
		Map<Integer, Habitat> habitats = new HashMap<>();
		return (id, x, z) -> {
			Biome b = biomes.byId(id);
			Habitat h = habitats.computeIfAbsent(id, k -> {
				String name = biomeName(k);
				return Habitat.habitat(name == null ? "" : name);
			});
			if (b == null) {
				return new Scan.BiomeFacts(h, 0x91BD59, 0x77AB2F);
			}
			return new Scan.BiomeFacts(h, b.getGrassColor(x, z) & 0xFFFFFF, b.getFoliageColor() & 0xFFFFFF);
		};
	}
}
