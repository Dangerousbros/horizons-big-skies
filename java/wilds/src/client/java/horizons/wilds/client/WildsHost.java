package horizons.wilds.client;

import horizons.wilds.Wilds;
import horizons.wilds.motes.Leaves;
import horizons.wilds.scan.Scan;
import horizons.wilds.water.Water;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.BlockPos;
import net.minecraft.core.particles.ColorParticleOption;
import net.minecraft.core.particles.ParticleTypes;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.material.FluidState;

/**
 * The game for {@link Wilds} (Horizon's {@code Host}, as lib.rs used it), on the client's thread: the player, the
 * camera, the clock and the weather, the biomes, the loaded blocks; the land scan ({@link LandScan}) and the water's
 * maps ({@link WaterMaps}) Wilds drives.
 */
public final class WildsHost implements Wilds.Host {
	private static final int AIR = Block.getId(Blocks.AIR.defaultBlockState());

	private final Minecraft mc;
	final LandScan land = new LandScan();
	private ClientLevel level;

	WildsHost(Minecraft mc) {
		this.mc = mc;
	}

	/** The level shown now (another than the last: everything read of the last is to be forgotten). */
	boolean sameLevel() {
		ClientLevel now = mc.level;
		if (now == level) {
			return true;
		}
		level = now;
		return false;
	}

	@Override
	public double[] feet() {
		LocalPlayer p = mc.player;
		return p == null || mc.level == null ? null : new double[] {p.getX(), p.getY(), p.getZ()};
	}

	@Override
	public double[] eye() {
		var camera = mc.gameRenderer.mainCamera();
		if (camera != null && camera.isInitialized()) {
			var pos = camera.position();
			return new double[] {pos.x, pos.y, pos.z};
		}
		LocalPlayer p = mc.player;
		return new double[] {p.getX(), p.getEyeY(), p.getZ()};
	}

	@Override
	public float yaw() {
		return mc.player == null ? 0.0f : mc.player.getYRot();
	}

	@Override
	public boolean lowEyes() {
		return mc.player != null && mc.player.getEyeHeight() < 0.8f;
	}

	@Override
	public List<Wilds.Seen> entities() {
		List<Wilds.Seen> out = new ArrayList<>();
		LocalPlayer p = mc.player;
		if (mc.level == null || p == null) {
			return out;
		}
		for (Entity e : mc.level.entitiesForRendering()) {
			if (e == p || e.distanceToSqr(p) > 36.0) {
				continue;
			}
			out.add(new Wilds.Seen(BuiltInRegistries.ENTITY_TYPE.getKey(e.getType()).toString(), new double[] {e.getX(), e.getY(), e.getZ()}));
		}
		return out;
	}

	@Override
	public String block(int x, int y, int z) {
		if (mc.level == null || !mc.level.hasChunk(x >> 4, z >> 4)) {
			return "";
		}
		return BuiltInRegistries.BLOCK.getKey(mc.level.getBlockState(new BlockPos(x, y, z)).getBlock()).toString();
	}

	@Override
	public Long gameTime() {
		return mc.level == null ? null : mc.level.getGameTime();
	}

	@Override
	public Long dayTime() {
		return mc.level == null ? null : mc.level.getOverworldClockTime();
	}

	@Override
	public float[] weather() {
		return mc.level == null ? new float[2] : new float[] {mc.level.getRainLevel(1.0f), mc.level.getThunderLevel(1.0f)};
	}

	@Override
	public String biome(int x, int y, int z) {
		ClientLevel l = mc.level;
		if (l == null || !l.hasChunk(x >> 4, z >> 4)) {
			return null;
		}
		var b = l.getBiome(new BlockPos(x, y, z));
		Identifier id = l.registryAccess().lookupOrThrow(Registries.BIOME).getKey(b.value());
		return id == null ? null : id.toString();
	}

	@Override
	public int waterColor(int x, int y, int z) {
		ClientLevel l = mc.level;
		if (l == null || !l.hasChunk(x >> 4, z >> 4)) {
			return -1;
		}
		return l.getBiome(new BlockPos(x, y, z)).value().getWaterColor() & 0xFFFFFF;
	}

	@Override
	public Wilds.Screen screen() {
		var screen = mc.gui.screen();
		return screen == null ? Wilds.Screen.PLAYING : screen instanceof ChatScreen ? Wilds.Screen.CHAT : Wilds.Screen.OTHER;
	}

	@Override
	public void addParticle(boolean drop, double x, double y, double z, int tint) {
		if (mc.level == null) {
			return;
		}
		if (drop) {
			mc.level.addParticle(ParticleTypes.DRIPPING_WATER, x, y, z, 0.0, 0.0, 0.0);
		} else {
			mc.level.addParticle(ColorParticleOption.create(ParticleTypes.TINTED_LEAVES, ((tint >> 16) & 255) / 255.0f, ((tint >> 8) & 255) / 255.0f,
					(tint & 255) / 255.0f), x, y, z, 0.0, 0.0, 0.0);
		}
	}

	@Override
	public Optional<String> blockProperty(int x, int y, int z, String property) {
		ClientLevel l = mc.level;
		if (l == null || !l.hasChunk(x >> 4, z >> 4)) {
			return Optional.empty();
		}
		BlockState state = l.getBlockState(new BlockPos(x, y, z));
		for (Property<?> p : state.getProperties()) {
			if (p.getName().equals(property)) {
				return Optional.of(state.getValue(p).toString());
			}
		}
		return Optional.empty();
	}

	@Override
	public boolean lookAtTheLand(int[] at, float reach) {
		if (mc.level == null) {
			return false;
		}
		land.look(mc.level, at[0], at[2], reach);
		plantsStale |= land.takePlantsStale();
		return land.takeWaterStale();
	}

	/** Chunks read or dropped since the undergrowth was last placed. */
	private boolean plantsStale = true;

	@Override
	public boolean takePlantsStale() {
		boolean s = plantsStale;
		plantsStale = false;
		return s;
	}

	/** What the resource packs said of the plants, and the sprite it was read with (a new one: they changed). */
	private Wilds.PlantResources plantResources;
	private net.minecraft.client.renderer.texture.TextureAtlasSprite plantResourcesFrom;

	/**
	 * lib.rs {@code read_resources}' part for the undergrowth: which of the plants' textures the block atlas has, and
	 * each ground's top texture averaged (its first frame, its opaque pixels), read again when the atlas is made anew
	 * (a resource pack turned on or off).
	 */
	@Override
	public Wilds.PlantResources plantResources() {
		net.minecraft.client.renderer.texture.TextureAtlas atlas;
		try {
			atlas = mc.getAtlasManager().getAtlasOrThrow(net.minecraft.data.AtlasIds.BLOCKS);
		} catch (RuntimeException e) {
			return plantResources;
		}
		var species = horizons.wilds.env.Habitat.SPECIES;
		var probe = atlas.getSprite(Identifier.withDefaultNamespace(species[0].texture()));
		if (probe == plantResourcesFrom && plantResources != null) {
			return plantResources;
		}
		plantResourcesFrom = probe;
		boolean[] drawn = new boolean[species.length];
		for (int i = 0; i < species.length; i++) {
			var sprite = atlas.getSprite(Identifier.withDefaultNamespace(species[i].texture()));
			drawn[i] = sprite != null && sprite != atlas.missingSprite();
		}
		var grounds = horizons.wilds.env.Habitat.Ground.values();
		float[][] albedo = new float[grounds.length][];
		for (int g = 0; g < grounds.length; g++) {
			albedo[g] = averageColour(Identifier.withDefaultNamespace("textures/" + grounds[g].texture() + ".png"));
		}
		plantResources = new Wilds.PlantResources(drawn, albedo);
		return plantResources;
	}

	/** A texture's average colour, rgb 0 to 1 (an animated one's first frame; only its opaque pixels), or null. */
	private float[] averageColour(Identifier id) {
		var resource = mc.getResourceManager().getResource(id);
		if (resource.isEmpty()) {
			return null;
		}
		try (java.io.InputStream in = resource.get().open();
				com.mojang.blaze3d.platform.NativeImage image = com.mojang.blaze3d.platform.NativeImage.read(in)) {
			int w = image.getWidth(), h = Math.min(image.getWidth(), image.getHeight());
			double[] sum = new double[3];
			int n = 0;
			for (int y = 0; y < h; y++) {
				for (int x = 0; x < w; x++) {
					int argb = image.getPixel(x, y);
					if ((argb >>> 24) > 127) {
						sum[0] += (argb >> 16 & 255) / 255.0;
						sum[1] += (argb >> 8 & 255) / 255.0;
						sum[2] += (argb & 255) / 255.0;
						n++;
					}
				}
			}
			return n == 0 ? null : new float[] {(float) (sum[0] / n), (float) (sum[1] / n), (float) (sum[2] / n)};
		} catch (java.io.IOException | RuntimeException e) {
			return null;
		}
	}

	@Override
	public Map<Long, Scan.ChunkInfo> chunks() {
		return land.chunks();
	}

	@Override
	public void forgetTheLand() {
		land.forget();
	}

	/** The client's blocks, read live (lib.rs read a snapshot taken at the look; here the client's thread reads them). */
	private final Scan.World world = new Scan.World() {
		@Override
		public int block(int x, int y, int z) {
			ClientLevel l = mc.level;
			if (l == null || !l.hasChunk(x >> 4, z >> 4)) {
				return AIR;
			}
			return Block.getId(l.getBlockState(new BlockPos(x, y, z)));
		}

		@Override
		public int biome(int x, int y, int z) {
			return NO_BIOME;
		}

		@Override
		public int top(int x, int z) {
			ClientLevel l = mc.level;
			if (l == null) {
				return 0;
			}
			LevelChunk chunk = l.hasChunk(x >> 4, z >> 4) ? l.getChunkSource().getChunk(x >> 4, z >> 4, ChunkStatus.FULL, false) : null;
			if (chunk == null) {
				return l.getMinY();
			}
			int i = chunk.getHighestFilledSectionIndex();
			return i < 0 ? l.getMinY() : (l.getMinSectionY() + i + 1) * 16;
		}

		@Override
		public int bottom() {
			return mc.level == null ? 0 : mc.level.getMinY();
		}
	};

	@Override
	public Scan.World world() {
		return world;
	}

	@Override
	public boolean loaded(int x, int z) {
		return mc.level != null && mc.level.hasChunk(x >> 4, z >> 4);
	}

	@Override
	public byte[] classes() {
		return BlockClasses.classesOf();
	}

	@Override
	public byte[] heard() {
		return BlockClasses.heardClassesOf();
	}

	@Override
	public boolean[] natural() {
		return BlockClasses.naturalOf();
	}

	@Override
	public void readBlocks(Leaves.Breeze breeze) {
		if (breeze.hasBlocks()) {
			return;
		}
		List<Leaves.Breeze.Named> names = new ArrayList<>();
		for (BlockState state : Block.BLOCK_STATE_REGISTRY) {
			names.add(new Leaves.Breeze.Named(Block.getId(state), BuiltInRegistries.BLOCK.getKey(state.getBlock()).toString()));
		}
		breeze.readBlocks(Block.BLOCK_STATE_REGISTRY.size(), names);
	}

	@Override
	public void water(boolean map, boolean far, int[] here, float[] wind, boolean stale, float elapsed) {
		WaterMaps.step(mc.level, map, far, here, wind, stale, elapsed);
	}

	@Override
	public Water.WaterMap waterMap() {
		return WaterMaps.map();
	}

	@Override
	public Water.FarMap farMap() {
		return WaterMaps.far();
	}

	@Override
	public float[] slag(boolean wanted, int[] here, double[] eye, float elapsed) {
		return horizons.wilds.client.slag.SlagMaps.step(mc.level, wanted, here, eye, elapsed);
	}

	@Override
	public String surfaceUnder(int x, int z) {
		ClientLevel l = mc.level;
		if (l == null) {
			return "no client world";
		}
		int bottom = world.bottom();
		int y = world.top(x, z) - 1;
		BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
		while (y >= bottom && l.getBlockState(pos.set(x, y, z)).isAir()) {
			y--;
		}
		if (y < bottom) {
			return "all air";
		}
		BlockState state = l.getBlockState(pos.set(x, y, z));
		FluidState fluid = state.getFluidState();
		Scan.Why why = BlockClasses.why(state);
		int id = Block.getId(state);
		byte[] classes = BlockClasses.classesOf();
		String held = id >= classes.length ? " (past the mod's table)"
				: classes[id] == why.cls() ? "" : " (the mod's table says " + Scan.Class.label(classes[id]) + ")";
		return BuiltInRegistries.BLOCK.getKey(state.getBlock()) + " at y " + y + ", fluid " + BuiltInRegistries.FLUID.getKey(fluid.getType())
				+ (fluid.isEmpty() ? "" : fluid.isSource() ? " (source)" : " (amount " + fluid.getAmount() + ")") + ", collides "
				+ BlockClasses.collides(state) + ": " + Scan.Class.label(why.cls()) + " because " + why.why() + held;
	}
}
