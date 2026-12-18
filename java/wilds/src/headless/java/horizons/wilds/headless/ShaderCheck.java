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
import horizons.wilds.ShaderPatcher;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.minecraft.client.renderer.ShaderDefines;
import net.minecraft.resources.Identifier;

/**
 * Patches Sodium's real terrain shaders (read from the Sodium jar on the classpath) and compiles them with
 * Minecraft 26.4's own GlslCompiler: GLSL to SPIR-V through shaderc, on the CPU. In 26.4 every shader takes this
 * path on both backends (the OpenGL backend turns the SPIR-V back into GLSL with SPIRV-Cross), so a shader that
 * compiles here is one the game accepts.
 */
final class ShaderCheck {
	private static final String SODIUM_SHADERS = "assets/sodium/shaders/";

	private ShaderCheck() {
	}

	static void run() throws Exception {
		String globals = resource(SODIUM_SHADERS + "include/globals.glsl");
		String chunkVertex = resource(SODIUM_SHADERS + "include/chunk_vertex.glsl");
		String vsh = resource(SODIUM_SHADERS + "blocks/block_layer_opaque.vsh");
		String fsh = resource(SODIUM_SHADERS + "blocks/block_layer_opaque.fsh");
		String wind = resource("assets/wilds/shaders/include/wind.glsl");

		// --- the text patches
		ShaderPatcher.Result g = ShaderPatcher.patchGlobals(globals);
		check(g.patched(), "globals.glsl patched" + (g.problem() == null ? "" : ": " + g.problem()));
		String ck = ShaderPatcher.checkChunkVertex(chunkVertex);
		check(ck == null, "chunk_vertex.glsl declares what wind.glsl reads" + (ck == null ? "" : ": " + ck));
		ShaderPatcher.Result v = ShaderPatcher.patchVertex(vsh);
		check(v.patched(), "block_layer_opaque.vsh patched" + (v.problem() == null ? "" : ": " + v.problem()));
		int pos = v.source().indexOf("vec3 position = ");
		int add = v.source().indexOf("position += wilds_offset(position);");
		int gl = v.source().indexOf("gl_Position = ");
		check(pos > 0 && add > pos && gl > add, "the offset is added after 'vec3 position = ...' and before gl_Position, fog distance and fade read it");
		check(add < v.source().indexOf("v_FragDistance = getFragDistance(position);"), "  ...including the fog distance");
		check(ShaderPatcher.patchVertex(v.source()).source().equals(v.source()), "patching twice changes nothing");
		ShaderPatcher.Result broken = ShaderPatcher.patchVertex(vsh.replace("vec3 position =", "vec3 pos ="));
		check(!broken.patched() && broken.source().equals(vsh.replace("vec3 position =", "vec3 pos =")),
				"a moved anchor leaves the shader untouched and says why (" + broken.problem() + ")");
		check(!ShaderPatcher.patchGlobals("// nothing").patched(), "a missing u_Globals block leaves globals.glsl untouched");

		// --- the uniform block layout
		Map<String, Integer> before = Std140.layout(globals, "u_Globals");
		Map<String, Integer> after = Std140.layout(g.source(), "u_Globals");
		say("  u_Globals: Sodium's members end at byte " + before.get("__end") + "; with Wilds': " + after);
		check(before.get("__end") <= ShaderPatcher.OFFSET_WIND, "Sodium's members end before byte " + ShaderPatcher.OFFSET_WIND);
		check(after.get("u_WildsWind") == ShaderPatcher.OFFSET_WIND && after.get("u_WildsClock") == ShaderPatcher.OFFSET_CLOCK
						&& after.get("u_WildsCamera") == ShaderPatcher.OFFSET_CAMERA && after.get("__end") == ShaderPatcher.END,
				"Wilds' vec4s sit at 208, 224, 240 and end at 256, where WildsUniforms writes them");
		for (Map.Entry<String, Integer> e : before.entrySet()) {
			if (!e.getKey().equals("__end") && !after.get(e.getKey()).equals(e.getValue())) {
				fail("Sodium's member " + e.getKey() + " moved");
			}
		}

		// --- compile with Minecraft's compiler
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

		Map<String, String> plain = includes(false, globals);
		Map<String, String> patched = includes(true, g.source());
		patched.put("wilds:wind.glsl", wind);

		List<Map<String, String>> vertexVariants = List.of(Map.of(), Map.of("OIT_ALPHA_ONLY", ""), Map.of("USE_SPHERICAL_FOG", ""));
		for (Map<String, String> defs : vertexVariants) {
			String label = "vertex " + (defs.isEmpty() ? "(no defines)" : defs.keySet());
			byte[] a = compile(compiler, device, "sodium:blocks/block_layer_opaque", vsh, ShaderType.VERTEX, defs, plain);
			byte[] b = compile(compiler, device, "sodium:blocks/block_layer_opaque", v.source(), ShaderType.VERTEX, defs, patched);
			check(a != null, label + ": Sodium's own shader compiles (" + (a == null ? "failed" : a.length + " bytes of SPIR-V") + ")");
			check(b != null, label + ": the patched shader compiles (" + (b == null ? "failed" : b.length + " bytes of SPIR-V") + ")");
			if (b != null) {
				String spv = new String(b, StandardCharsets.ISO_8859_1);
				check(spv.contains("wilds_offset") && spv.contains("u_WildsWind") && spv.contains("u_WildsCamera"),
						label + ": the SPIR-V has wilds_offset and the new uniforms in it");
			}
		}
		List<Map<String, String>> fragmentVariants = List.of(Map.of("ALPHA_CUTOUT", "0.5"), Map.of(), Map.of("ALPHA_CUTOUT", "0.01", "CHECK_WATER_MASK", ""));
		for (Map<String, String> defs : fragmentVariants) {
			String label = "fragment " + (defs.isEmpty() ? "(no defines)" : defs.keySet());
			byte[] a = compile(compiler, device, "sodium:blocks/block_layer_opaque", fsh, ShaderType.FRAGMENT, defs, plain);
			byte[] b = compile(compiler, device, "sodium:blocks/block_layer_opaque", fsh, ShaderType.FRAGMENT, defs, patched);
			check(a != null && b != null, label + ": compiles with Sodium's globals and with Wilds' (the block is shared)");
		}
		compiler.close();
	}

	private static Map<String, String> includes(boolean wilds, String globals) throws IOException {
		Map<String, String> m = new LinkedHashMap<>();
		m.put("sodium:globals.glsl", globals);
		for (String name : new String[]{"fog.glsl", "chunk_vertex.glsl", "chunk_material.glsl"}) {
			m.put("sodium:" + name, resource(SODIUM_SHADERS + "include/" + name));
		}
		m.put("minecraft:oit.glsl", resource("assets/minecraft/shaders/include/oit.glsl"));
		return m;
	}

	private static final List<String> ERRORS = new ArrayList<>();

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
			ShaderDefines defs = new ShaderDefines(Map.copyOf(defines), Set.of());
			ByteBuffer spv = compiler.compileToSpv(name, source, type, defs, src, device);
			byte[] bytes = new byte[spv.remaining()];
			spv.get(bytes);
			org.lwjgl.system.MemoryUtil.memFree(spv);
			return bytes;
		} catch (Throwable t) {
			say("        compile error: " + t.getMessage());
			ERRORS.add(String.valueOf(t.getMessage()));
			return null;
		}
	}
}
