package horizons.wilds.client.render;

import com.mojang.blaze3d.buffers.Std140Builder;
import com.mojang.blaze3d.pipeline.RenderTarget;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.GpuFormat;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import com.mojang.renderpearl.api.buffers.GpuBufferSlice;
import com.mojang.renderpearl.api.commands.CommandEncoder;
import com.mojang.renderpearl.api.commands.RenderPass;
import com.mojang.renderpearl.api.device.GpuDevice;
import com.mojang.renderpearl.api.textures.FilterMode;
import com.mojang.renderpearl.api.textures.GpuSampler;
import com.mojang.renderpearl.api.textures.GpuTexture;
import com.mojang.renderpearl.api.textures.GpuTextureView;
import horizons.wilds.water.Water;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Optional;
import java.util.OptionalDouble;
import net.minecraft.client.renderer.MappableRingBuffer;
import net.minecraft.client.renderer.RenderPassLayouts;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.joml.Vector4f;

/**
 * Wilds' drawing over the world's picture: render.rs's water side. The {@link Frame} the game's side fills (what to
 * draw this frame), the water's GPU objects (render.rs {@code Gpu}'s water fields: the map's textures, the copy of the
 * picture, the passes' own depth, the uniforms), and the water's part of {@code Gpu::draw}: the map uploaded when it
 * changes, the uniforms written, the picture copied, then the passes in render.rs's order: the water's look over
 * every water pixel ({@link WaterLook}, look.wgsl), then the still water near drawn again moving ({@link SeaMesh},
 * sea.wgsl and mesh.wgsl) over the passes' own depth.
 *
 * <p>Then the slag ({@link SlagPass}, slag.wgsl: the copper caves' lava as molten metal), after the water as in
 * render.rs, so the water's look never takes it for water; then the undergrowth ({@link FloraPass}, flora.wgsl, its
 * light read off the picture first, light.wgsl); then the motes ({@link MotesPass}, motes.wgsl), all over the passes'
 * own depth.
 *
 * <p>Not ported here: the shimmer (off on Horizon too, James's call 2026-11-29), and
 * seen.wgsl's counting of what the water's passes drew (Horizon's {@code /wilds waves status}; a pixel shader writing
 * to a storage buffer has no counterpart in 26.4's pipelines without more plumbing, and nothing in the Java port reads
 * it).
 */
public final class Render {
	/** What moves the water (render.rs's side of it; the map is {@link Frame#water}). */
	public static final class Sea {
		/** The wind over the water: the way it blows (x, z), how hard (0 to 1), and the storm (0 to 1). */
		public float[] wind = {1.0f, 0.0f, 0.0f, 0.0f};
		/** How strongly the sea's swell comes in, 0 to 1 (with none, any wide water still has a little). */
		public float swell;
		/** The foot of the nearest fall (x, y, z), how hard it falls (0 none), and its pool's radius. */
		public double[] fall = new double[4];
		public float pool;
		/** The camera under the water, and how far under its surface (blocks). */
		public boolean under;
		public float underBy;
		/** The rain (0 to 1) and the cloud cover (0 clear to 1 overcast): rings on the water, a flat grey sky in it. */
		public float rain;
		public float cover;

		public Sea copy() {
			Sea s = new Sea();
			s.wind = wind.clone();
			s.swell = swell;
			s.fall = fall.clone();
			s.pool = pool;
			s.under = under;
			s.underBy = underBy;
			s.rain = rain;
			s.cover = cover;
			return s;
		}
	}

	/** render.rs {@code CALM}: no wind, no swell, no fall, over the water, dry and clear. */
	public static Sea calm() {
		return new Sea();
	}

	/**
	 * What the game's thread gives the renderer's: the latest of everything to draw (render.rs {@code Frame}, its
	 * water's fields and those the water's shaders read). Filled by {@link #fill} from Wilds' frame.
	 */
	public static final class Frame {
		/** Nothing is drawn while this is false (the mod is off, no world is shown). */
		public boolean on;
		public float seconds;
		/** The way the wind blows (x, z), how hard, and the gust of the moment. */
		public float[] wind = {1.0f, 0.0f, 0.0f, 0.0f};
		/** The player's feet. */
		public double[] player = new double[3];
		/** The way to the sun (a unit vector) and the daylight, 0 to 1. */
		public float[] sun = {0.0f, 1.0f, 0.0f, 1.0f};
		/**
		 * The waves (the setting), the water round the player they move (uploaded again when {@code waterVersion}
		 * changes), and what moves it.
		 */
		public boolean waves = true;
		/** The water's own look (the setting "Water look"): deep, clear, mirroring, white where it runs fast. */
		public boolean look = true;
		public Water.WaterMap water;
		public long waterVersion;
		/**
		 * The water out to the render distance, coarsely, for the look past the map (uploaded again when
		 * {@code farVersion} changes).
		 */
		public Water.FarMap far;
		public long farVersion;
		public Sea sea = calm();
		/**
		 * The block the water's patterns are measured from (a multiple of 1024 near the map), moved on only when no
		 * one sees them jump (lib.rs); null: the map's corner wrapped at 1024.
		 */
		public int[] noiseAnchor;
		/** Deep in a cave, its biome's water colour (rgb; w 1, else 0). */
		public float[] caveTint = new float[4];
		/** The player is in the overworld. Elsewhere, the Nether and the End, no water is drawn. */
		public boolean overworld = true;
		/** How far the wind's gusts have travelled (wind.rs), and whether the wind in plants blows (render.rs {@code breeze}). */
		public float travel;
		public boolean breezeOn;
		/**
		 * The slag round the player (the lava of the overworld's copper caves, slag.rs), uploaded again when
		 * {@code slagVersion} changes: drawn as molten metal with the water's look on (slag.fsh), only in the
		 * overworld. Filled by {@code SlagMaps}, as Wilds' frame asks for it.
		 */
		public volatile horizons.wilds.slag.Slag.SlagMap slag;
		public volatile long slagVersion;
		/** The motes (and the falling leaves and the beach's finds) as they are drawn this frame. */
		public java.util.List<horizons.wilds.motes.Motes.Drawn> motes = new java.util.ArrayList<>();
		/** The undergrowth, placed from {@code anchor} (a block): uploaded again when {@code plantsVersion} changes. */
		public java.util.List<horizons.wilds.Wilds.Plant> plants = java.util.List.of();
		public long plantsVersion;
		public int[] anchor = new int[3];
		/** How far the undergrowth reaches, in blocks (nearer in fog). */
		public float reach = 48.0f;
	}

	public static final Frame FRAME = new Frame();
	/** A sea to draw in place of the place's (the gametest's storm); null: the place's, from Wilds' frame. */
	public static volatile Sea seaOverride;

	private Render() {
	}

	// ---- the frame from Wilds' (lib.rs `frame`'s end, filling render.rs `FRAME`)

	/** The map last handed over, and the far map, to tell a new one (its version moved on). */
	private static Water.WaterMap lastWater;
	private static Water.FarMap lastFar;

	/**
	 * The frame from what {@link horizons.wilds.Wilds#frame} made of the place this frame (lib.rs fills
	 * {@code render::FRAME} at its frame's end): the clock, the wind, the sun, the water's maps, what moves the water,
	 * the motes. A sea set in place of the weather's ({@link #seaOverride}, the gametest's storm) moves the water
	 * instead, the camera's being under it still the map's.
	 */
	public static void fill(horizons.wilds.Wilds.Out o) {
		Frame f = FRAME;
		f.on = o.on;
		f.seconds = o.seconds;
		f.wind = o.wind.clone();
		f.travel = o.travel;
		f.breezeOn = o.breezeOn;
		f.player = o.player.clone();
		f.sun = o.sun.clone();
		f.waves = o.waves;
		f.look = o.look;
		f.overworld = o.overworld;
		f.noiseAnchor = o.noiseAnchor;
		f.caveTint = o.caveTint.clone();
		f.motes = o.motes;
		f.plants = o.plants;
		f.plantsVersion = o.plantsVersion;
		f.anchor = o.anchor.clone();
		f.reach = o.reach;
		if (o.water != lastWater) {
			lastWater = o.water;
			f.water = o.water;
			f.waterVersion++;
		}
		if (o.far != lastFar) {
			lastFar = o.far;
			f.far = o.far;
			f.farVersion++;
		}
		Sea override = seaOverride;
		Sea sea = override != null ? override.copy() : new Sea();
		if (override == null) {
			sea.wind = o.seaWind.clone();
			sea.swell = o.swell;
			sea.fall = o.fall.clone();
			sea.pool = o.pool;
			sea.rain = o.rain;
			sea.cover = o.cover;
		}
		sea.under = o.under;
		sea.underBy = o.underBy;
		f.sea = sea;
	}

	/** Why the waves are not drawn in {@code frame}, if they are not (render.rs {@code waves_not_drawn}). */
	public static String wavesNotDrawn(Frame frame) {
		if (!frame.waves) {
			return "the waves are off";
		} else if (frame.sea.under) {
			return "the camera is under water";
		} else if (frame.water == null) {
			return "no map of the water yet";
		} else if (!frame.water.wet) {
			return "no water in the map";
		}
		return null;
	}

	/**
	 * The eye from the camera, by the world's projection back ({@code inverse}): where every ray through the picture
	 * starts. The camera itself, unless the game's view bobbing has moved the eye off it (render.rs {@code eye_of}).
	 */
	static Vector3f eyeOf(Matrix4f inverse) {
		// (the eye is what the projection takes to (0, 0, z, 0): the point its rays all meet at)
		Vector4f e = inverse.transform(new Vector4f(0.0f, 0.0f, 1.0f, 0.0f));
		return Math.abs(e.w) < 1.0e-12f ? new Vector3f() : new Vector3f(e.x / e.w, e.y / e.w, e.z / e.w);
	}

	// ---- the GPU's side (render.rs `Gpu`'s water fields)

	/** std140 sizes: common.glsl's WildsGlobals (two mat4s and nine vec4s) and water.glsl's WildsWater (nine vec4s). */
	static final int GLOBALS_SIZE = 2 * 64 + 9 * 16, WATER_SIZE = 9 * 16;

	private static MappableRingBuffer globals, waterUniform;
	/** The water's map as last uploaded (its version, its four halves), and the far map. */
	private static GpuTexture[] mapTextures;
	private static GpuTextureView[] mapViews;
	private static long mapVersion = -1;
	private static GpuTexture farTexture;
	private static GpuTextureView farView;
	private static long farVersion = -1;
	private static boolean farUploaded, mapUploaded;
	/** The map's stand-ins where there is none: a column each, nothing in it; and the far map's. */
	private static GpuTextureView[] noMap;
	private static GpuTextureView noFar;
	/** The copy of the world's picture the passes read, and the passes' own depth, at the picture's size. */
	private static GpuTexture sceneCopy, depth;
	private static GpuTextureView sceneCopyView, depthView;

	/** The bindings every water pass has (water.glsl's), for this frame. */
	record Bindings(GpuTextureView scene, GpuTextureView sceneDepth, GpuTextureView a, GpuTextureView b, GpuTextureView c,
			GpuTextureView d, GpuTextureView far, GpuBuffer globals, GpuBuffer water, GpuSampler smooth, GpuSampler sharp) {
		void bind(RenderPass pass) {
			pass.setUniform("WildsGlobals", globals);
			pass.setUniform("SceneSampler", scene, smooth);
			pass.setUniform("SceneDepthSampler", sceneDepth, sharp);
			pass.setUniform("WaterASampler", a, sharp);
			pass.setUniform("WaterBSampler", b, sharp);
			pass.setUniform("WildsWater", water);
			pass.setUniform("WaterCSampler", c, sharp);
			pass.setUniform("WaterFarSampler", far, sharp);
			pass.setUniform("WaterDSampler", d, sharp);
		}
	}

	private static GpuTextureView one(GpuDevice device, CommandEncoder encoder, String label, float[] texel) {
		GpuTexture t = device.createTexture(() -> label, GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING, GpuFormat.RGBA32_FLOAT, 1, 1, 1, 1);
		ByteBuffer data = ByteBuffer.allocateDirect(16).order(ByteOrder.nativeOrder());
		data.asFloatBuffer().put(texel);
		encoder.writeToTexture(t, data, 0, 0, 0, 0, 1, 1);
		return device.createTextureView(t);
	}

	private static void upload(CommandEncoder encoder, GpuTexture texture, float[] texels, int side) {
		ByteBuffer data = ByteBuffer.allocateDirect(side * side * 16).order(ByteOrder.nativeOrder());
		data.asFloatBuffer().put(texels, 0, side * side * 4);
		encoder.writeToTexture(texture, data, 0, 0, 0, 0, side, side);
	}

	/** Draws the water's part of {@code frame} over the world's picture (render.rs {@code Gpu::draw}'s water). */
	static void draw(CommandEncoder encoder, RenderTarget main, View view, Frame frame) {
		if (!frame.on) {
			return;
		}
		GpuDevice device = RenderSystem.getDevice();
		if (globals == null) {
			globals = new MappableRingBuffer(() -> "Wilds frame", GpuBuffer.USAGE_UNIFORM | GpuBuffer.USAGE_MAP_WRITE, GLOBALS_SIZE);
			waterUniform = new MappableRingBuffer(() -> "Wilds water", GpuBuffer.USAGE_UNIFORM | GpuBuffer.USAGE_MAP_WRITE, WATER_SIZE);
			float[] plain = Water.PLAIN_TINT;
			noMap = new GpuTextureView[]{
					one(device, encoder, "Wilds no water a", new float[]{-1.0e4f, -Water.SHORE_REACH, 0.0f, 0.0f}),
					one(device, encoder, "Wilds no water b", new float[4]),
					one(device, encoder, "Wilds no water c", new float[]{plain[0], plain[1], plain[2], 0.45f}),
					one(device, encoder, "Wilds no water d", new float[4])};
			noFar = one(device, encoder, "Wilds no far water", new float[]{-1.0e4f, 0.0f, 0.0f, 0.0f});
		}
		double camX = view.x(), camY = view.y(), camZ = view.z();
		// the map, for the waves (not under the water) and the water's look (anywhere)
		// (and for the look, a map with no water but its land's ground: water deep in a cave under it, `land_over`)
		// (no water drawn outside the overworld: `Frame::overworld`)
		boolean frameWaves = frame.waves && frame.overworld, frameLook = frame.look && frame.overworld;
		Water.WaterMap water = frame.water;
		if (water != null && !(water.wet && (frameWaves && !frame.sea.under || frameLook) || water.caved && frameLook)) {
			water = null;
		}
		if (water != null && (!mapUploaded || mapVersion != frame.waterVersion)) {
			int side = Water.SIDE;
			if (mapTextures == null) {
				mapTextures = new GpuTexture[4];
				mapViews = new GpuTextureView[4];
				String[] names = {"a", "b", "c", "d"};
				for (int h = 0; h < 4; h++) {
					String label = "Wilds water " + names[h];
					mapTextures[h] = device.createTexture(() -> label, GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
							GpuFormat.RGBA32_FLOAT, side, side, 1, 1);
					mapViews[h] = device.createTextureView(mapTextures[h]);
				}
			}
			upload(encoder, mapTextures[0], water.a, side);
			upload(encoder, mapTextures[1], water.b, side);
			upload(encoder, mapTextures[2], water.c, side);
			upload(encoder, mapTextures[3], water.d, side);
			mapVersion = frame.waterVersion;
			mapUploaded = true;
		}
		// the water out to the render distance, coarsely, for the look past the map
		// (even with no water in it: where it knows the land, lava's tops included, the look's guess at the game's
		// water by its height, 8/9 up a block, is never made; RC8)
		Water.FarMap far = frameLook ? frame.far : null;
		if (far != null && (!farUploaded || farVersion != frame.farVersion)) {
			if (farTexture == null) {
				farTexture = device.createTexture(() -> "Wilds far water", GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
						GpuFormat.RGBA32_FLOAT, Water.FAR_SIDE, Water.FAR_SIDE, 1, 1);
				farView = device.createTextureView(farTexture);
			}
			upload(encoder, farTexture, far.cells, Water.FAR_SIDE);
			farVersion = frame.farVersion;
			farUploaded = true;
		}
		boolean farDrawn = far != null && farUploaded;
		// the moving surface over the map's still water; the water's look (and the waves' far off, and on running
		// water) over every water pixel, the map's or not
		boolean waves = frameWaves && !frame.sea.under && water != null && water.wet && mapUploaded;
		boolean looked = frameLook || waves;
		boolean mapped = water != null && mapUploaded;
		// (and the slag, the overworld's copper caves' lava, nowhere else's: its map uploaded when it changes; and the
		// motes, after the water)
		horizons.wilds.slag.Slag.SlagMap slag = SlagPass.upload(encoder, frame);
		boolean motes = MotesPass.on() && frame.motes != null && !frame.motes.isEmpty();
		// (and the undergrowth, uploaded when it changes; none without the game's block textures)
		int plants = FloraPass.upload(encoder, frame);
		if (!looked && !motes && slag == null && plants == 0) {
			return;
		}

		// the frame
		Matrix4f inverse = view.invViewProj();
		Vector3f right = at(inverse, 1, 0).sub(at(inverse, -1, 0)).normalize();
		Vector3f up = at(inverse, 0, 1).sub(at(inverse, 0, -1)).normalize();
		Vector3f eye = eyeOf(inverse);
		int w = main.width, h = main.height;
		GpuBuffer globalsBuffer = globals.currentBuffer();
		int[] anchor = frame.anchor;
		try (GpuBufferSlice.MappedView mappedView = globalsBuffer.map(false, true)) {
			Std140Builder.intoBuffer(mappedView.data())
					.putMat4f(view.viewProj())
					.putMat4f(inverse)
					.putVec4((float) (anchor[0] - camX), (float) (anchor[1] - camY), (float) (anchor[2] - camZ), frame.seconds)
					.putVec4(frame.wind[0], frame.wind[1], frame.wind[2], frame.wind[3])
					.putVec4((float) (frame.player[0] - camX), (float) (frame.player[1] - camY), (float) (frame.player[2] - camZ), frame.reach)
					.putVec4(w, h, w, h)
					.putVec4(right.x, right.y, right.z, 0.0f)
					.putVec4(up.x, up.y, up.z, frame.travel)
					.putVec4(frame.sun[0], frame.sun[1], frame.sun[2], frame.sun[3])
					.putVec4(plants, frame.breezeOn ? 1.0f : 0.0f, Math.floorMod(anchor[0], horizons.wilds.WindMath.PLACE_WRAP),
							Math.floorMod(anchor[2], horizons.wilds.WindMath.PLACE_WRAP))
					.putVec4(eye.x, eye.y, eye.z, DistantWater.fadeTo(net.minecraft.client.Minecraft.getInstance()));
		}
		Sea sea = frame.sea;
		// (without a map, one far off, a column across: nothing on it)
		int[] origin;
		float side;
		if (mapped) {
			origin = water.origin;
			side = Water.SIDE;
		} else {
			origin = new int[]{(int) Math.floor(camX) + 1_000_000, (int) Math.floor(camZ) + 1_000_000};
			side = 1.0f;
		}
		float[] tint = water != null ? water.tint : Water.PLAIN_TINT;
		float seaLevel = mapped && water.sea != null ? (float) (water.sea - camY) : -1.0e4f;
		// (the map's corner, wrapped, for the noise: so it keeps its place in the world as the map moves)
		int[] noiseAt = mapped && frame.noiseAnchor != null
				? new int[]{origin[0] - frame.noiseAnchor[0], origin[1] - frame.noiseAnchor[1]}
				: new int[]{Math.floorMod(origin[0], 1024), Math.floorMod(origin[1], 1024)};
		GpuBuffer waterBuffer = waterUniform.currentBuffer();
		try (GpuBufferSlice.MappedView mappedView = waterBuffer.map(false, true)) {
			Std140Builder b = Std140Builder.intoBuffer(mappedView.data())
					.putVec4((float) (origin[0] - camX), (float) (origin[1] - camZ), (float) camY, side)
					.putVec4(sea.wind[0], sea.wind[1], sea.wind[2], sea.wind[3])
					.putVec4(noiseAt[0], noiseAt[1], sea.swell, frame.seconds)
					.putVec4((float) (sea.fall[0] - camX), (float) (sea.fall[1] - camY), (float) (sea.fall[2] - camZ), (float) sea.fall[3])
					.putVec4(sea.pool, frameWaves && mapped && water.wet ? 1.0f : 0.0f, frame.sun[3], frameLook ? 1.0f : 0.0f)
					.putVec4(sea.under ? Math.max(sea.underBy, 0.001f) : 0.0f, sea.rain, sea.cover, (float) (camY - Math.floor(camY)))
					.putVec4(tint[0], tint[1], tint[2], seaLevel);
			// (the far map's corner from the camera, its cell, its side; none: side 0)
			if (farDrawn) {
				b.putVec4((float) (far.origin[0] - camX), (float) (far.origin[1] - camZ), Water.FAR_CELL, Water.FAR_SIDE);
			} else {
				b.putVec4(0.0f, 0.0f, Water.FAR_CELL, 0.0f);
			}
			b.putVec4(frame.caveTint[0], frame.caveTint[1], frame.caveTint[2], frame.caveTint[3]);
		}

		// the picture as it is now, to read, and a depth of the passes' own
		if (sceneCopy == null || sceneCopy.getWidth(0) != w || sceneCopy.getHeight(0) != h) {
			if (sceneCopy != null) {
				sceneCopyView.close();
				sceneCopy.close();
				depthView.close();
				depth.close();
			}
			sceneCopy = device.createTexture(() -> "Wilds picture", GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
					GpuFormat.RGBA8_UNORM, w, h, 1, 1);
			sceneCopyView = device.createTextureView(sceneCopy);
			depth = device.createTexture(() -> "Wilds depth", GpuTexture.USAGE_RENDER_ATTACHMENT, GpuFormat.D32_FLOAT, w, h, 1, 1);
			depthView = device.createTextureView(depth);
		}
		encoder.copyTextureToTexture(main.getColorTexture(), sceneCopy, 0, 0, 0, 0, 0, w, h);
		// the light on every plant's ground, read off the picture before anything is drawn over it (light.wgsl)
		if (plants > 0) {
			FloraPass.light(encoder, globalsBuffer, sceneCopyView, main.getDepthTextureView(), plants);
		}

		GpuTextureView[] m = mapped ? mapViews : noMap;
		Bindings bindings = new Bindings(sceneCopyView, main.getDepthTextureView(), m[0], m[1], m[2], m[3],
				farDrawn ? farView : noFar, globalsBuffer, waterBuffer,
				RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR),
				RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		// every water pixel over the game's own (no depth of its own): running water, still water past the moving
		// surface, the falls, the surface from under it; then the still water near drawn again, moving: a grid of
		// half-block cells over the whole map, made in the vertex shader
		boolean seaDrawn = looked && waves && SeaMesh.on();
		if (looked) {
			if (WaterLook.on()) {
				try (RenderPass pass = encoder.createRenderPass(() -> "Wilds water look", RenderPassLayouts.COLOR_ONLY,
						main.getColorTextureView(), Optional.empty())) {
					WaterLook.draw(pass, bindings);
				}
			}
			// (and past the game's chunks, Distant Horizons' far water with the look, where DH drew it)
			DistantWater.draw(encoder, main, view, bindings, frameLook);
			if (seaDrawn) {
				try (RenderPass pass = encoder.createRenderPass(() -> "Wilds sea", RenderPassLayouts.COLOR_DEPTH,
						main.getColorTextureView(), Optional.empty(), depthView, OptionalDouble.of(0.0))) {
					SeaMesh.draw(pass, bindings, Water.SIDE * 2);
				}
			}
		}
		// (the passes' own depth: the moving sea's when it was drawn this frame, else cleared by the first pass after)
		boolean depthReady = seaDrawn;
		// the slag over the game's lava, and the air over it shimmering (after the water: its look never takes the slag
		// for water), over the passes' own depth
		if (slag != null) {
			GpuBuffer slagUniform = SlagPass.writeUniform(slag, view, frame.seconds);
			try (RenderPass pass = encoder.createRenderPass(() -> "Wilds slag", RenderPassLayouts.COLOR_DEPTH,
					main.getColorTextureView(), Optional.empty(), depthView, depthReady ? OptionalDouble.empty() : OptionalDouble.of(0.0))) {
				SlagPass.draw(pass, globalsBuffer, sceneCopyView, main.getDepthTextureView(), slagUniform);
			}
			depthReady = true;
		}
		// the undergrowth, every plant two crossed quads of the game's own block textures, lit by its ground's light,
		// over the passes' own depth (written: the plants sort among themselves), the world's read in the shader
		if (plants > 0) {
			try (RenderPass pass = encoder.createRenderPass(() -> "Wilds undergrowth", RenderPassLayouts.COLOR_DEPTH,
					main.getColorTextureView(), Optional.empty(), depthView, depthReady ? OptionalDouble.empty() : OptionalDouble.of(0.0))) {
				FloraPass.draw(pass, globalsBuffer, sceneCopyView, main.getDepthTextureView(), plants);
			}
			depthReady = true;
		}
		// the motes, every one a quad facing the camera (foam lying flat on the water), over the passes' own depth, the
		// world's read in the shader
		if (motes) {
			int n = MotesPass.upload(encoder, frame.motes, camX, camY, camZ);
			if (n > 0) {
				try (RenderPass pass = encoder.createRenderPass(() -> "Wilds motes", RenderPassLayouts.COLOR_DEPTH,
						main.getColorTextureView(), Optional.empty(), depthView, depthReady ? OptionalDouble.empty() : OptionalDouble.of(0.0))) {
					MotesPass.draw(pass, globalsBuffer, sceneCopyView, main.getDepthTextureView(), n);
				}
			}
		}
		globals.rotate();
		waterUniform.rotate();
		SlagPass.rotate();
	}

	/** The point the inverse projection takes the screen's (x, y) to, at a middling depth. */
	private static Vector3f at(Matrix4f inverse, float x, float y) {
		Vector4f p = inverse.transform(new Vector4f(x, y, 0.5f, 1.0f));
		return new Vector3f(p.x / p.w, p.y / p.w, p.z / p.w);
	}
}
