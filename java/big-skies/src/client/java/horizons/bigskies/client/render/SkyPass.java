package horizons.bigskies.client.render;

import com.mojang.blaze3d.buffers.Std140Builder;
import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.pipeline.RenderTarget;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.GpuFormat;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import com.mojang.renderpearl.api.buffers.GpuBufferSlice;
import com.mojang.renderpearl.api.commands.CommandEncoder;
import com.mojang.renderpearl.api.commands.RenderPass;
import com.mojang.renderpearl.api.device.GpuDevice;
import com.mojang.renderpearl.api.pipeline.BindGroupLayout;
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.api.pipeline.RenderPassLayout;
import com.mojang.renderpearl.api.pipeline.UniformType;
import com.mojang.renderpearl.api.textures.FilterMode;
import com.mojang.renderpearl.api.textures.GpuSampler;
import com.mojang.renderpearl.api.textures.GpuTexture;
import com.mojang.renderpearl.api.textures.GpuTextureView;
import horizons.bigskies.BigSkiesMod;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Optional;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.MappableRingBuffer;
import net.minecraft.client.renderer.RenderPassLayouts;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import net.minecraft.resources.Identifier;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.lwjgl.system.MemoryUtil;

/**
 * Big Skies' pass over the world on Minecraft 26.4 (the port of skies/native/post.rs: Horizon's post pass, rebuilt on
 * Mojang's renderer). Run once the world is drawn and before the hand and the HUD ({@code LevelRendererMixin}, after
 * the level's frame graph), it draws the sky in two stages as on Horizon:
 * <ol>
 *   <li>{@code half}: the sky, clouds, fog and far rain into two RGBA16F pictures half the window's size (the
 *       checkerboard of the Rust's {@code fs_half}), reading the world's depth;</li>
 *   <li>{@code join}: those joined over the world with a depth-aware filter, close rain, lightning and the night sky,
 *       written into the main target ({@code fs_join}).</li>
 * </ol>
 * The world's colour is copied first (the join reads it and writes the target). The mod's words (the grid, the noise
 * volume, the falls, the rain cover, the floors and vents: sim.rs's layout) are a texel buffer of RGBA32_UINT, as
 * Mojang's own terrain vertices are; its sixteen floats ({@code render.set-params}) and the frame are one uniform
 * block, {@code SkiesFrame}, laid out as post.rs's {@code FrameUniform}.
 *
 * <p>Everything here runs on the render thread. The game thread hands over the data and parameters with
 * {@link #setData} and {@link #setParams}.
 */
public final class SkyPass {
	/** The pass's frame block: four mat4s and thirteen vec4s (post.rs FrameUniform, in that order, plus the depth's convention). */
	static final int FRAME_SIZE = 4 * 64 + 13 * 16;

	private static final BindGroupLayout HALF_LAYOUT = BindGroupLayout.builder()
			.withUniform("SkiesFrame", UniformType.UNIFORM_BUFFER)
			.withUniform("DepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
			.withUniform("SkiesData", UniformType.TEXEL_BUFFER, GpuFormat.RGBA32_UINT)
			.build();
	private static final BindGroupLayout JOIN_LAYOUT = BindGroupLayout.builder()
			.withUniform("SceneSampler", UniformType.COMBINED_IMAGE_SAMPLER)
			.withUniform("HalfPicture", UniformType.COMBINED_IMAGE_SAMPLER)
			.withUniform("HalfExtra", UniformType.COMBINED_IMAGE_SAMPLER)
			.build();
	/** The half-size stage writes two RGBA16F pictures (the sky's colour and transmittance, and its extra). */
	static final RenderPassLayout HALF_PASS = RenderPassLayout.simple("Big Skies half", GpuFormat.RGBA16_FLOAT, GpuFormat.RGBA16_FLOAT);

	static final RenderPipeline HALF = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("big_skies", "pipeline/skies_half"))
			.withVertexShader("core/screentriangle")
			.withFragmentShader(Identifier.fromNamespaceAndPath("big_skies", "post/skies_half"))
			.withBindGroupLayout(HALF_LAYOUT)
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withColorTargetState(0, ColorTargetState.DEFAULT)
			.withColorTargetState(1, ColorTargetState.DEFAULT)
			.build();
	/** Distant Horizons' far land in the world's depth (skies_depth.fsh): only while DH draws. */
	private static final BindGroupLayout DEPTH_LAYOUT = BindGroupLayout.builder()
			.withUniform("SkiesDepth", UniformType.UNIFORM_BUFFER)
			.withUniform("DepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
			.withUniform("DhDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
			.build();
	static final RenderPassLayout DEPTH_PASS = RenderPassLayout.simple("Big Skies depth", GpuFormat.R32_FLOAT);
	static final RenderPipeline DEPTH = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("big_skies", "pipeline/skies_depth"))
			.withVertexShader("core/screentriangle")
			.withFragmentShader(Identifier.fromNamespaceAndPath("big_skies", "post/skies_depth"))
			.withBindGroupLayout(DEPTH_LAYOUT)
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withColorTargetState(ColorTargetState.DEFAULT)
			.build();
	/** SkiesDepth: two vec4s. */
	static final int DEPTH_UBO_SIZE = 2 * 16;

	static final RenderPipeline JOIN = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("big_skies", "pipeline/skies_join"))
			.withVertexShader("core/screentriangle")
			.withFragmentShader(Identifier.fromNamespaceAndPath("big_skies", "post/skies_join"))
			.withBindGroupLayout(HALF_LAYOUT)
			.withBindGroupLayout(JOIN_LAYOUT)
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withColorTargetState(ColorTargetState.DEFAULT)
			.build();

	// ---- handed over by the game thread ----
	private static volatile float[] params = new float[16];
	private static volatile int[] data;
	private static volatile long dataVersion;
	private static volatile boolean live;
	/** The day's tick (0..24000, vanilla's clock) for the frame's time of day. */
	private static volatile long dayTime;

	// ---- the render thread's ----
	private static Matrix4f projection;
	private static MappableRingBuffer frameUbo;
	private static GpuBuffer dataBuffer;
	private static long dataUploaded = -1;
	private static GpuTexture input, half0, half1, merged;
	private static GpuTextureView inputView, half0View, half1View, mergedView;
	private static MappableRingBuffer depthUbo;
	/** DH's depth target as last seen, and the view made of it. */
	private static Object dhTexture;
	private static GpuTextureView dhView;
	/** This frame: DH's far land is in the depth the stages read (its far plane and reach in the frame block). */
	private static boolean distant;
	private static int inputW, inputH, halfW, halfH;
	private static volatile boolean failed;

	/** The frames the pass has drawn (DistantDepth's clock). */
	static long frameCount() {
		return frames;
	}

	/** Whether the pass stopped on an error (logged once). */
	public static boolean failed() {
		return failed;
	}
	private static final long START = System.nanoTime();
	private static long frames;
	/** The pass's recording on the CPU, the last frame (nanoseconds). */
	public static volatile long lastRecordNanos;
	/** Measure the pass's GPU time with timestamp queries (the gametest and {@code /skies} debug turn it on). */
	public static volatile boolean timing;
	private static com.mojang.renderpearl.api.commands.GpuQueryPool queries;
	private static final int ROTATE = 4;
	private static int rotation;
	private static final boolean[] pending = new boolean[ROTATE];
	private static final long[] GPU = new long[4096];
	private static int gpuCount;
	/** Frames the pass ran (for the gametest: it did run). */
	public static volatile long ran;

	private SkyPass() {}

	/** The game thread: whether the pass draws from the next frame on. */
	public static void setLive(boolean on) {
		live = on;
	}

	/**
	 * Whether the pass draws now: on, and no shader pack in use (Iris): a shader pack draws its own sky, clouds and
	 * fog, and the pass would be drawn over them (and vanilla's fog and rain are left alone for it).
	 */
	public static boolean live() {
		return live && !ShaderPacks.inUse();
	}

	/** The game thread: the sixteen floats (lib.rs push_params). */
	public static void setParams(float[] p) {
		params = p.clone();
	}

	/** The game thread: the mod's words (lib.rs render::set_data), copied. */
	public static void setData(int[] words) {
		data = words.clone();
		dataVersion++;
	}

	public static void setDayTime(long t) {
		dayTime = t;
	}

	/** GameRendererMixin: the level's projection, bob and nausea included, as the world is drawn with it. */
	public static void captureProjection(Matrix4f p) {
		projection = new Matrix4f(p);
	}

	/**
	 * For the gametest only: a step's bob, multiplied into the level's projection where the game puts its own (the
	 * world is drawn with it), so a still frame can be held mid-step. Null in play.
	 */
	public static volatile Matrix4f testBob;


	/** For the gametest: the level's projection of the last frame (null before the first). */
	public static Matrix4f lastProjection() {
		return projection == null ? null : new Matrix4f(projection);
	}

	/** LevelRendererMixin: once the level's frame graph has run (the world is in the main target, the hand is not). */
	public static void afterLevel(CameraRenderState camera) {
		if (!live() || failed || projection == null || data == null) {
			return;
		}
		long t0 = System.nanoTime();
		try {
			draw(camera);
			ran++;
		} catch (Throwable t) {
			failed = true;
			BigSkiesMod.LOG.error("[mod big_skies] the sky's pass failed; it is off until the game restarts", t);
		}
		lastRecordNanos = System.nanoTime() - t0;
	}

	private static void draw(CameraRenderState camera) {
		Minecraft mc = Minecraft.getInstance();
		RenderTarget main = mc.gameRenderer.mainRenderTarget();
		GpuDevice device = RenderSystem.getDevice();
		int w = main.width, h = main.height;
		ensureTextures(device, w, h);
		uploadData(device);
		CommandEncoder encoder = device.createCommandEncoder();
		int slot = -1;
		if (timing) {
			if (queries == null) {
				queries = device.createTimestampQueryPool(ROTATE * 2);
			}
			collectTimes(device);
			slot = rotation;
			rotation = (rotation + 1) % ROTATE;
			if (!pending[slot]) {
				encoder.writeTimestamp(queries, slot * 2);
			} else {
				slot = -1;
			}
		}
		encoder.copyTextureToTexture(main.getColorTexture(), input, 0, 0, 0, 0, 0, w, h);
		GpuSampler nearest = RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST);
		// with Distant Horizons drawing: its far land put into the depth the stages read (and the frame's far plane)
		GpuTextureView depth = main.getDepthTextureView();
		GpuTextureView dh = DistantDepth.thisFrame() ? dhView(device) : null;
		distant = dh != null;
		if (distant) {
			DistantDepth.used++;
		}
		float bigFar = 0f;
		if (distant) {
			float mcFar = Math.max(camera.depthFar, 1f);
			bigFar = Math.max(mcFar, DistantDepth.far);
			try (GpuBufferSlice.MappedView v = depthUbo.currentBuffer().map(false, true)) {
				Std140Builder b = Std140Builder.intoBuffer(v.data());
				b.putVec4(0.05f, mcFar, bigFar, 0f);
				b.putVec4(DistantDepth.reversed ? 1f : 0f, DistantDepth.zeroToOne ? 1f : 0f, DistantDepth.projA, DistantDepth.projB);
			}
			try (RenderPass pass = encoder.createRenderPass(() -> "Big Skies depth", DEPTH_PASS, mergedView)) {
				pass.setPipeline(RenderSystem.getCompiledPipeline(DEPTH, pass.activeSubpass()));
				pass.setUniform("SkiesDepth", depthUbo.currentBuffer());
				pass.setUniform("DepthSampler", depth, nearest);
				pass.setUniform("DhDepthSampler", dh, nearest);
				pass.draw(3, 1, 0, 0);
			}
			depthUbo.rotate();
			depth = mergedView;
			if (DistantDepth.probeWanted) {
				probe(device, encoder, camera, w, h, bigFar, dh);
			}
		}
		writeFrame(camera, w, h, bigFar);

		GpuSampler linear = RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR);
		GpuBufferSlice dataSlice = dataBuffer.slice();
		try (RenderPass pass = encoder.createRenderPass(() -> "Big Skies half", HALF_PASS, half0View, half1View)) {
			pass.setPipeline(RenderSystem.getCompiledPipeline(HALF, pass.activeSubpass()));
			pass.setUniform("SkiesFrame", frameUbo.currentBuffer());
			pass.setUniform("DepthSampler", depth, nearest);
			pass.setUniform("SkiesData", dataSlice);
			pass.draw(3, 1, 0, 0);
		}
		try (RenderPass pass = encoder.createRenderPass(() -> "Big Skies join", RenderPassLayouts.COLOR_ONLY,
				main.getColorTextureView(), Optional.empty())) {
			pass.setPipeline(RenderSystem.getCompiledPipeline(JOIN, pass.activeSubpass()));
			pass.setUniform("SkiesFrame", frameUbo.currentBuffer());
			pass.setUniform("DepthSampler", depth, nearest);
			pass.setUniform("SkiesData", dataSlice);
			pass.setUniform("SceneSampler", inputView, nearest);
			pass.setUniform("HalfPicture", half0View, nearest);
			pass.setUniform("HalfExtra", half1View, linear);
			pass.draw(3, 1, 0, 0);
		}
		if (slot >= 0) {
			encoder.writeTimestamp(queries, slot * 2 + 1);
			pending[slot] = true;
		}
		frameUbo.rotate();
		frames++;
	}

	/** The GPU times of earlier frames that are ready (nanoseconds each, the copy, both stages). */
	private static void collectTimes(GpuDevice device) {
		for (int i = 0; i < ROTATE; i++) {
			if (!pending[i]) {
				continue;
			}
			java.util.OptionalLong[] t = queries.getValues(i * 2, 2);
			if (t[0].isPresent() && t[1].isPresent()) {
				long ns = (long) ((t[1].getAsLong() - t[0].getAsLong()) * (double) device.getDeviceInfo().timestampPeriod());
				synchronized (GPU) {
					GPU[gpuCount % GPU.length] = ns;
					gpuCount++;
				}
				pending[i] = false;
			}
		}
	}

	/** Resets the GPU timings (any thread). */
	public static void resetTimes() {
		synchronized (GPU) {
			gpuCount = 0;
		}
	}

	/** The pass's GPU time since {@link #resetTimes}: mean, median and 95th percentile (ms), and the frames counted. */
	public static double[] gpuTimes() {
		long[] d;
		synchronized (GPU) {
			d = java.util.Arrays.copyOf(GPU, Math.min(gpuCount, GPU.length));
		}
		if (d.length == 0) {
			return new double[]{0, 0, 0, 0};
		}
		java.util.Arrays.sort(d);
		double sum = 0;
		for (long v : d) {
			sum += v;
		}
		return new double[]{sum / d.length / 1e6, d[d.length / 2] / 1e6, d[(int) (d.length * 0.95)] / 1e6, d.length};
	}

	private static void ensureTextures(GpuDevice device, int w, int h) {
		if (depthUbo == null) {
			depthUbo = new MappableRingBuffer(() -> "Big Skies depth block", GpuBuffer.USAGE_UNIFORM | GpuBuffer.USAGE_MAP_WRITE, DEPTH_UBO_SIZE);
		}
		if (frameUbo == null) {
			frameUbo = new MappableRingBuffer(() -> "Big Skies frame", GpuBuffer.USAGE_UNIFORM | GpuBuffer.USAGE_MAP_WRITE, FRAME_SIZE);
		}
		if (input == null || inputW != w || inputH != h) {
			closeTextures();
			int usage = GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING;
			input = device.createTexture("Big Skies scene", usage, GpuFormat.RGBA8_UNORM, w, h, 1, 1);
			inputView = device.createTextureView(input);
			halfW = (w + 1) / 2;
			halfH = (h + 1) / 2;
			int target = GpuTexture.USAGE_RENDER_ATTACHMENT | GpuTexture.USAGE_TEXTURE_BINDING;
			half0 = device.createTexture("Big Skies half picture", target, GpuFormat.RGBA16_FLOAT, halfW, halfH, 1, 1);
			half1 = device.createTexture("Big Skies half extra", target, GpuFormat.RGBA16_FLOAT, halfW, halfH, 1, 1);
			merged = device.createTexture("Big Skies depth with DH", target | GpuTexture.USAGE_COPY_SRC, GpuFormat.R32_FLOAT, w, h, 1, 1);
			mergedView = device.createTextureView(merged);
			half0View = device.createTextureView(half0);
			half1View = device.createTextureView(half1);
			inputW = w;
			inputH = h;
		}
	}

	private static void closeTextures() {
		for (AutoCloseable c : new AutoCloseable[]{inputView, input, half0View, half0, half1View, half1, mergedView, merged}) {
			if (c != null) {
				try {
					c.close();
				} catch (Exception ignored) {
				}
			}
		}
		input = half0 = half1 = merged = null;
		inputView = half0View = half1View = mergedView = null;
	}

	/** A view of DH's depth target (made again when DH makes a new one), or null if it is of an unknown kind. */
	private static GpuTextureView dhView(GpuDevice device) {
		Object t = DistantDepth.target;
		if (t instanceof GpuTextureView v) {
			return v;
		}
		if (!(t instanceof GpuTexture tex) || tex.isClosed()) {
			return null;
		}
		if (t != dhTexture || dhView == null) {
			if (dhView != null) {
				dhView.close();
			}
			dhView = device.createTextureView(tex);
			dhTexture = t;
		}
		return dhView;
	}

	/** The mod's words to the GPU when they are new (a texel buffer of RGBA32_UINT: four words a texel). */
	private static void uploadData(GpuDevice device) {
		long version = dataVersion;
		int[] words = data;
		if (version == dataUploaded && dataBuffer != null) {
			return;
		}
		int texels = (words.length + 3) / 4;
		long bytes = texels * 16L;
		if (dataBuffer == null || dataBuffer.size() != bytes) {
			if (dataBuffer != null) {
				dataBuffer.close();
			}
			dataBuffer = device.createBuffer(() -> "Big Skies data", GpuBuffer.USAGE_UNIFORM_TEXEL_BUFFER | GpuBuffer.USAGE_COPY_DST, bytes);
		}
		ByteBuffer b = MemoryUtil.memAlloc((int) bytes).order(ByteOrder.nativeOrder());
		try {
			b.asIntBuffer().put(words);
			b.position(0).limit((int) bytes);
			device.createCommandEncoder().writeToBuffer(dataBuffer.slice(), b);
		} finally {
			MemoryUtil.memFree(b);
		}
		dataUploaded = version;
	}

	/** The frame block (post.rs {@code FrameUniform}), from the camera the world was drawn with. */
	/**
	 * For the DH gametest: the merged depth read back to the CPU as distances along the view (blocks; 0 for sky), with
	 * the camera that made it, so the test can hold them against the world's own surface.
	 */
	private static void probe(GpuDevice device, CommandEncoder encoder, CameraRenderState camera, int w, int h, float bigFar,
			GpuTextureView dh) {
		DistantDepth.probeWanted = false;
		// DH's own depth too, raw, where it allows a copy
		GpuTexture dt = dh.texture();
		GpuBuffer dhBuf = null;
		int dw = dt.getWidth(0), dhH = dt.getHeight(0);
		if ((dt.usage() & GpuTexture.USAGE_COPY_SRC) != 0) {
			dhBuf = device.createBuffer(() -> "Big Skies DH depth probe", GpuBuffer.USAGE_MAP_READ | GpuBuffer.USAGE_COPY_DST,
					(long) dw * dhH * dt.getFormat().blockSize());
			encoder.copyTextureToBuffer(dt, dhBuf, 0, 0);
		}
		final GpuBuffer dhRead = dhBuf;
		final String dhFormat = dt.getFormat() + " " + dw + "x" + dhH + ((dt.usage() & GpuTexture.USAGE_COPY_SRC) != 0 ? "" : " (no copy allowed)");
		GpuBuffer buf = device.createBuffer(() -> "Big Skies depth probe", GpuBuffer.USAGE_MAP_READ | GpuBuffer.USAGE_COPY_DST, (long) w * h * 4);
		encoder.copyTextureToBuffer(merged, buf, 0, 0);
		Matrix4f proj = new Matrix4f(projection);
		Matrix4f view = new Matrix4f(camera.viewRotationMatrix);
		double[] pos = {camera.pos.x, camera.pos.y, camera.pos.z};
		float near = 0.05f;
		RenderSystem.queueFencedTask(() -> {
			float[] u = new float[w * h];
			try (GpuBufferSlice.MappedView v = buf.map(true, false)) {
				java.nio.FloatBuffer f = v.data().order(java.nio.ByteOrder.nativeOrder()).asFloatBuffer();
				for (int i = 0; i < u.length; i++) {
					float d = f.get(i);
					u[i] = d > 0f ? near * bigFar / (d * (bigFar - near) + near) : 0f;
				}
			}
			buf.close();
			float[] raw = null;
			if (dhRead != null) {
				raw = new float[dw * dhH];
				try (GpuBufferSlice.MappedView v = dhRead.map(true, false)) {
					java.nio.FloatBuffer f = v.data().order(java.nio.ByteOrder.nativeOrder()).asFloatBuffer();
					for (int i = 0; i < raw.length && i < f.capacity(); i++) {
						raw[i] = f.get(i);
					}
				}
				dhRead.close();
			}
			DistantDepth.probe = new DistantDepth.Probe(w, h, u, proj, view, pos, dw, dhH, raw, dhFormat);
		});
	}

	private static void writeFrame(CameraRenderState camera, int w, int h, float bigFar) {
		Matrix4f view = new Matrix4f(camera.viewRotationMatrix);
		Matrix4f proj = new Matrix4f(projection);
		double cx = camera.pos.x, cy = camera.pos.y, cz = camera.pos.z;
		float near = 0.05f, far = Math.max(camera.depthFar, 1f);
		float reach = Minecraft.getInstance().options.getEffectiveRenderDistance() * 16f;
		// the stretch over which the world's far edge melts into what lies beyond: vanilla fog's last tenth (4 to 64
		// blocks), or over DH's land the last quarter of its reach, as DH's own fog (off while the sky draws) hid it
		float edge = Math.clamp(reach * 0.1f, 4f, 64f);
		if (bigFar > far) {
			// DH's far land is in the depth: the same projection with its far plane out to DH's, and the world's edge
			// (where the shader melts it into the land and sky beyond) where DH's land ends
			proj = farther(proj, near, far, bigFar);
			far = bigFar;
			reach = Math.max(reach, DistantDepth.reach);
			edge = Math.max(edge, reach * 0.25f);
		}
		float partial = camera.cameraEntityPartialTicks;
		float dayFraction = ((dayTime % 24000L) + partial) / 24000f;
		// toward the sun, as Horizon's frame has it: vanilla's sun angle turned about the x axis (0 sunrise, 0.25 noon)
		float sunAngle = (float) (sunAngle(dayFraction) * Math.PI * 2.0);
		Vector3f sun = new Vector3f(0f, (float) Math.cos(sunAngle), (float) -Math.sin(sunAngle));
		float[] p = params;
		try (GpuBufferSlice.MappedView v = frameUbo.currentBuffer().map(false, true)) {
			Std140Builder b = Std140Builder.intoBuffer(v.data());
			b.putMat4f(view);
			b.putMat4f(proj);
			b.putMat4f(new Matrix4f(view).invert());
			b.putMat4f(new Matrix4f(proj).invert());
			b.putVec4((float) cx, (float) cy, (float) cz, 0f);
			b.putVec4(w, h, 1f / w, 1f / h);
			b.putVec4((System.nanoTime() - START) / 1e9f, frames, dayFraction, partial);
			b.putVec4(sun.x, sun.y, sun.z, sunAngle);
			// the game's own sky and fog colours, as Horizon's frame gives them (post.rs capture): the sky colour from the
			// camera's environment (the rain's darkening and a lightning flash in it), the fog colour as setupFog left it
			org.joml.Vector3fc sky = skyColor(partial);
			b.putVec4(sky.x(), sky.y(), sky.z(), 1f);
			b.putVec4(fogColor.x, fogColor.y, fogColor.z, 1f);
			b.putVec4(near, far, reach,
					(float) Math.toRadians(Minecraft.getInstance().options.fov().get()));
			for (int i = 0; i < 4; i++) {
				b.putVec4(p[i * 4], p[i * 4 + 1], p[i * 4 + 2], p[i * 4 + 3]);
			}
			b.putVec4(rest(cx), rest(cy), rest(cz), edge);
		}
	}

	/** The fog colour of the frame, as FogRenderer.setupFog worked it out (FogRendererMixin). */
	public static final org.joml.Vector4f fogColor = new org.joml.Vector4f(0.7f, 0.8f, 1f, 1f);

	/** Vanilla's sky colour now (SkyRenderer's sky disc: the camera's environment attribute), a pale blue if unknown. */
	private static org.joml.Vector3fc skyColor(float partial) {
		try {
			return Minecraft.getInstance().gameRenderer.mainCamera().attributeProbe()
					.getValue(net.minecraft.world.attribute.EnvironmentAttributes.SKY_COLOR, partial);
		} catch (RuntimeException e) {
			return new org.joml.Vector3f(0.47f, 0.65f, 1f);
		}
	}

	/**
	 * A perspective projection with its far plane moved from {@code far} to {@code bigFar}, all else kept (its depth
	 * convention included): its depth row is solved again so the near plane keeps its depth and {@code bigFar} takes
	 * the depth {@code far} had.
	 */
	public static Matrix4f farther(Matrix4f p, float near, float far, float bigFar) {
		// clip z = m22 z + m32, clip w = -z: depth at distance u is -m22 + m32 / u
		float a = p.m22(), b = p.m32();
		float atNear = -a + b / near, atFar = -a + b / far;
		float b2 = (atNear - atFar) / (1f / near - 1f / bigFar);
		float a2 = b2 / near - atNear;
		return new Matrix4f(p).m22(a2).m32(b2);
	}

	/** What the f32 camera position leaves out (post.rs camera_rest). */
	private static float rest(double v) {
		return (float) (v - (double) (float) v);
	}

	/** Vanilla's sun angle (0..1 of a turn) at a day fraction (0 = tick 0): DimensionType's timeOfDay curve. */
	static double sunAngle(float dayFraction) {
		double d = (dayFraction - 0.25) - Math.floor(dayFraction - 0.25);
		double e = 0.5 - Math.cos(d * Math.PI) / 2.0;
		return (d * 2.0 + e) / 3.0;
	}
}
