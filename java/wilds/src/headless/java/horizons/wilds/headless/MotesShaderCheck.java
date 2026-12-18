package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.fail;
import static horizons.wilds.headless.HeadlessCheck.resource;

import com.mojang.blaze3d.pipeline.GlslCompiler;
import com.mojang.renderpearl.api.device.DeviceFeatures;
import com.mojang.renderpearl.api.device.DeviceInfo;
import com.mojang.renderpearl.api.device.HintsAndWorkarounds;
import com.mojang.renderpearl.api.pipeline.ShaderType;
import horizons.wilds.motes.Sprites;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The motes' shaders (data/motes.wgsl as wilds' core/motes) compiled with Minecraft 26.4's own GlslCompiler, in both
 * depth conventions; and the sheet's layout in the shader the same as {@link Sprites}'.
 */
final class MotesShaderCheck {
	private static final String SHADERS = "assets/wilds/shaders/";

	private MotesShaderCheck() {
	}

	static void run() throws Exception {
		String fragment = resource(SHADERS + "core/motes.fsh");
		check(fragment.contains("const float CELLS = " + Sprites.CELLS + ".0;") && fragment.contains("const float SOFT_FROM = " + Sprites.SOFT_FROM + ".0;")
						&& fragment.contains("const float LEAF_FROM = " + Sprites.Leaf.FROM + ".0;"),
				"the shader's sheet: " + Sprites.CELLS + " cells, soft from " + Sprites.SOFT_FROM + ", leaves from " + Sprites.Leaf.FROM + ", as Sprites'");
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
		Map<String, String> includes = Map.of("wilds:common.glsl", resource(SHADERS + "include/common.glsl"));
		for (Map<String, String> defs : List.of(Map.<String, String>of(), Map.of("RENDERPEARL_DEPTH_IS_ZERO_TO_ONE", ""))) {
			String depth = defs.isEmpty() ? "depth -1 to 1" : "depth 0 to 1";
			for (ShaderType type : new ShaderType[] {ShaderType.VERTEX, ShaderType.FRAGMENT}) {
				String file = SHADERS + "core/motes" + (type == ShaderType.VERTEX ? ".vsh" : ".fsh");
				byte[] spv = WaterShaderCheck.compile(compiler, device, "wilds:core/motes", resource(file), type, defs, includes);
				check(spv != null, "motes " + type.name().toLowerCase() + " compiles (" + depth + ", "
						+ (spv == null ? "failed" : spv.length + " bytes of SPIR-V") + ")");
			}
		}
		compiler.close();
	}
}
