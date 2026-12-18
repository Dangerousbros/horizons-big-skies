package horizons.bigskies.headless;

import com.mojang.blaze3d.pipeline.GlslCompiler;
import com.mojang.blaze3d.pipeline.ShaderSource;
import com.mojang.renderpearl.api.device.DeviceFeatures;
import com.mojang.renderpearl.api.device.DeviceInfo;
import com.mojang.renderpearl.api.device.HintsAndWorkarounds;
import com.mojang.renderpearl.api.pipeline.ShaderType;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.minecraft.client.renderer.ShaderDefines;
import net.minecraft.resources.Identifier;

/**
 * Big Skies' headless checks (no window, no GPU), run by {@code gradlew :big-skies:check}: the sky's shaders compile
 * with Minecraft 26.4's own GLSL compiler (shaderc, to SPIR-V) for both depth conventions, and the simulation's
 * checks against the Rust ({@link SimCheck}). A failure exits 1.
 */
public final class HeadlessCheck {
	private static final List<String> REPORT = new ArrayList<>();
	private static int failures;

	public static void main(String[] args) throws Exception {
		say("Big Skies headless check");
		shaders();
		SimCheck.run();
		say("land.rs tests");
		check(LandCheck.run(), "land.rs tests (LandCheck)");
		check(SettingsCheck.run(), "the settings page's buttons (SettingsCheck)");
		check(farther(), "a projection's far plane moved out for Distant Horizons (SkyPass.farther) is that projection made farther");
		say(failures == 0 ? "ALL OK" : failures + " FAILED");
		String report = System.getProperty("bigskies.report");
		if (report != null) {
			Path p = Path.of(report);
			Files.createDirectories(p.getParent());
			Files.write(p, REPORT);
		}
		System.exit(failures == 0 ? 0 : 1);
	}

	/** SkyPass.farther against JOML's own perspective with the farther plane, in both depth conventions, reversed too. */
	private static boolean farther() {
		boolean ok = true;
		for (boolean zeroToOne : new boolean[]{false, true}) {
			org.joml.Matrix4f near = new org.joml.Matrix4f().perspective(1.2f, 16f / 9f, 0.05f, 384f, zeroToOne);
			org.joml.Matrix4f want = new org.joml.Matrix4f().perspective(1.2f, 16f / 9f, 0.05f, 6000f, zeroToOne);
			org.joml.Matrix4f got = horizons.bigskies.client.render.SkyPass.farther(near, 0.05f, 384f, 6000f);
			ok &= got.equals(want, 1e-4f);
			// reversed (near 1, far 0): JOML's perspective with near and far swapped
			org.joml.Matrix4f rNear = new org.joml.Matrix4f().perspective(1.2f, 16f / 9f, 384f, 0.05f, zeroToOne);
			org.joml.Matrix4f rWant = new org.joml.Matrix4f().perspective(1.2f, 16f / 9f, 6000f, 0.05f, zeroToOne);
			ok &= horizons.bigskies.client.render.SkyPass.farther(rNear, 0.05f, 384f, 6000f).equals(rWant, 1e-4f);
		}
		return ok;
	}

	public static void say(String s) {
		System.out.println(s);
		REPORT.add(s);
	}

	public static void check(boolean ok, String what) {
		say((ok ? "  ok   " : "  FAIL ") + what);
		if (!ok) {
			failures++;
		}
	}

	static String resource(String path) throws IOException {
		try (InputStream in = HeadlessCheck.class.getClassLoader().getResourceAsStream(path)) {
			if (in == null) {
				throw new IOException("no resource " + path);
			}
			return new String(in.readAllBytes(), StandardCharsets.UTF_8);
		}
	}

	private static void shaders() throws IOException {
		say("Shaders (Minecraft 26.4's GlslCompiler, GLSL to SPIR-V):");
		Path dir = Path.of(System.getProperty("bigskies.shaders"));
		Map<String, String> includes = new java.util.HashMap<>();
		includes.put("minecraft:fullscreen_triangle.glsl", resource("assets/minecraft/shaders/include/fullscreen_triangle.glsl"));
		// every file in include/, as big_skies:<file name>
		try (var files = Files.list(dir.resolve("include"))) {
			for (Path f : files.filter(Files::isRegularFile).sorted().toList()) {
				includes.put("big_skies:" + f.getFileName(), Files.readString(f));
			}
		}
		GlslCompiler compiler = new GlslCompiler();
		DeviceInfo device = new DeviceInfo("headless check", "none", "none", false, "headless", 1.0f, null,
				new DeviceFeatures(false, false, false, false, false, false, false, false, false), Set.of(),
				new HintsAndWorkarounds(false, false, false, false), null);
		String vsh = resource("assets/minecraft/shaders/core/screentriangle.vsh");
		for (Map<String, String> defs : List.of(Map.<String, String>of(), Map.of("RENDERPEARL_DEPTH_IS_ZERO_TO_ONE", ""))) {
			String label = defs.isEmpty() ? "depth -1..1" : "depth 0..1";
			check(compile(compiler, device, "minecraft:core/screentriangle", vsh, ShaderType.VERTEX, defs, includes) != null,
					label + ": core/screentriangle (the vertex stage)");
			try (var files = Files.list(dir.resolve("post"))) {
				for (Path f : files.filter(f -> f.toString().endsWith(".fsh")).sorted().toList()) {
					String name = "big_skies:post/" + f.getFileName().toString().replace(".fsh", "");
					byte[] spv = compile(compiler, device, name, Files.readString(f), ShaderType.FRAGMENT, defs, includes);
					check(spv != null, label + ": " + name + (spv == null ? "" : " (" + spv.length + " bytes of SPIR-V)"));
				}
			}
		}
		compiler.close();
	}

	private static byte[] compile(GlslCompiler compiler, DeviceInfo device, String name, String source, ShaderType type,
			Map<String, String> defines, Map<String, String> includes) {
		ShaderSource src = new ShaderSource() {
			private final List<CachedIncludeSource> made = new ArrayList<>();

			@Override
			public String getShader(Identifier id, ShaderType t) {
				return null;
			}

			@Override
			public CachedIncludeSource getInclude(Identifier id) {
				String text = includes.get(id.toString());
				if (text == null) {
					return null;
				}
				CachedIncludeSource c = CachedIncludeSource.create(id, text);
				made.add(c);
				return c;
			}

			@Override
			public void close() {
				made.forEach(CachedIncludeSource::close);
			}
		};
		try {
			ByteBuffer spv = compiler.compileToSpv(name, source, type, new ShaderDefines(Map.copyOf(defines), Set.of()), src, device);
			byte[] bytes = new byte[spv.remaining()];
			spv.get(bytes);
			org.lwjgl.system.MemoryUtil.memFree(spv);
			return bytes;
		} catch (Throwable t) {
			say("        compile error: " + t.getMessage());
			return null;
		}
	}
}
