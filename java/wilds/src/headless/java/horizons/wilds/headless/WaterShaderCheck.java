package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.fail;
import static horizons.wilds.headless.HeadlessCheck.resource;
import static horizons.wilds.headless.HeadlessCheck.say;

import com.mojang.blaze3d.pipeline.GlslCompiler;
import com.mojang.blaze3d.pipeline.ShaderSource;
import com.mojang.renderpearl.api.device.DeviceFeatures;
import com.mojang.renderpearl.api.device.DeviceInfo;
import com.mojang.renderpearl.api.device.HintsAndWorkarounds;
import com.mojang.renderpearl.api.pipeline.ShaderType;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.minecraft.client.renderer.ShaderDefines;
import net.minecraft.resources.Identifier;

/**
 * The water's shaders (the port of render.rs's water passes: common.wgsl, water.wgsl, sea.wgsl, mesh.wgsl and
 * look.wgsl as wilds' common.glsl, water.glsl, sea.glsl, core/water_sea and core/water_look) compiled with
 * Minecraft 26.4's own GlslCompiler (shaderc to SPIR-V, the path every shader takes on both backends), with the depth
 * in 0 to 1 and in -1 to 1; and their uniform blocks' std140 layout against what {@code Render} writes.
 */
final class WaterShaderCheck {
	private static final String SHADERS = "assets/wilds/shaders/";

	private WaterShaderCheck() {
	}

	static void run() throws Exception {
		Map<String, String> includes = new LinkedHashMap<>();
		for (String name : new String[]{"common.glsl", "water.glsl", "sea.glsl"}) {
			includes.put("wilds:" + name, resource(SHADERS + "include/" + name));
		}

		// --- the uniform blocks, as Render writes them (Std140Builder: mat4s, then vec4s in order)
		Map<String, Integer> globals = Std140.layout(includes.get("wilds:common.glsl"), "WildsGlobals");
		Map<String, Integer> water = Std140.layout(includes.get("wilds:water.glsl"), "WildsWater");
		say("  WildsGlobals: " + globals);
		say("  WildsWater: " + water);
		check(globals.get("view_proj") == 0 && globals.get("inv_view_proj") == 64 && globals.get("anchor") == 128
						&& globals.get("eye") == 128 + 8 * 16 && globals.get("__end") == 2 * 64 + 9 * 16,
				"WildsGlobals: two mat4s then nine vec4s, as render.rs's Globals and Render's writer");
		String[] order = {"map", "wind", "sea", "fall", "more", "look", "tint", "far", "cave"};
		boolean inOrder = true;
		for (int i = 0; i < order.length; i++) {
			inOrder &= water.get(order[i]) == i * 16;
		}
		check(inOrder && water.get("__end") == order.length * 16, "WildsWater: nine vec4s in render.rs's WaterUniform order");

		// --- compile
		GlslCompiler compiler;
		try {
			compiler = new GlslCompiler();
		} catch (Throwable t) {
			fail("could not start Minecraft's GlslCompiler (shaderc natives?): " + t);
			return;
		}
		DeviceInfo device = new DeviceInfo("headless check", "none", "none", false, "headless", 1.0f, null,
				new DeviceFeatures(false, false, false, false, false, false, false, false, false), Set.of(),
				new HintsAndWorkarounds(false, false, false, false), null);
		for (Map<String, String> defs : List.of(Map.<String, String>of(), Map.of("RENDERPEARL_DEPTH_IS_ZERO_TO_ONE", ""))) {
			String depth = defs.isEmpty() ? "depth -1 to 1" : "depth 0 to 1";
			for (String name : new String[]{"water_look", "water_sea"}) {
				for (ShaderType type : new ShaderType[]{ShaderType.VERTEX, ShaderType.FRAGMENT}) {
					String file = SHADERS + "core/" + name + (type == ShaderType.VERTEX ? ".vsh" : ".fsh");
					byte[] spv = compile(compiler, device, "wilds:core/" + name, resource(file), type, defs, includes);
					check(spv != null, name + " " + type.name().toLowerCase() + " compiles (" + depth + ", "
							+ (spv == null ? "failed" : spv.length + " bytes of SPIR-V") + ")");
				}
			}
			// (RC4: Distant Horizons' far water, water_look's fragment shader with WILDS_FAR; and DH's land's copy)
			Map<String, String> far = new java.util.HashMap<>(defs);
			far.put("WILDS_FAR", "");
			byte[] spv = compile(compiler, device, "wilds:core/water_look", resource(SHADERS + "core/water_look.fsh"), ShaderType.FRAGMENT, far, includes);
			check(spv != null, "water_look fragment with WILDS_FAR (DH's far water) compiles (" + depth + ")");
			spv = compile(compiler, device, "wilds:core/dh_land", resource(SHADERS + "core/dh_land.fsh"), ShaderType.FRAGMENT, defs, includes);
			check(spv != null, "dh_land fragment (DH's land's depth) compiles (" + depth + ")");
		}
		compiler.close();
	}

	static byte[] compile(GlslCompiler compiler, DeviceInfo device, String name, String source, ShaderType type,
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
			ShaderDefines defs = new ShaderDefines(Map.copyOf(defines), Set.of());
			ByteBuffer spv = compiler.compileToSpv(name, source, type, defs, src, device);
			byte[] bytes = new byte[spv.remaining()];
			spv.get(bytes);
			org.lwjgl.system.MemoryUtil.memFree(spv);
			return bytes;
		} catch (Throwable t) {
			say("        compile error: " + t.getMessage());
			return null;
		} finally {
			src.close();
		}
	}
}
