package horizons.wilds;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Patches Sodium's own terrain shaders, as text, when the game loads them: three vec4s are added to the end of
 * Sodium's {@code u_Globals} uniform block, and its vertex shader gains one include and one line,
 * {@code position += wilds_offset(position);}, right after it works out the vertex's camera-relative position.
 *
 * <p>Pure string work, no game classes, so the headless check can run it on the shaders in the Sodium jar. Every
 * anchor is looked for first; if one is missing (a Sodium update moved things), the source is returned untouched
 * and the reason said, so the game keeps Sodium's shader and simply has no wind.
 */
public final class ShaderPatcher {
	/** Sodium's terrain vertex and fragment shader (both stages share it): {@code sodium:blocks/block_layer_opaque}. */
	public static final String SODIUM_NAMESPACE = "sodium";
	public static final String TERRAIN_SHADER_PATH = "blocks/block_layer_opaque";
	/** The include with Sodium's uniform block: {@code #include <sodium:globals.glsl>}. */
	public static final String GLOBALS_INCLUDE_PATH = "globals.glsl";
	/** Wilds' own include, {@code assets/wilds/shaders/include/wind.glsl}. */
	public static final String WIND_INCLUDE = "#include <wilds:wind.glsl>";

	/** What is added to u_Globals. Sodium fills 200 bytes of a 256-byte block; these take bytes 208 to 255. */
	public static final String GLOBALS_ADDITION =
			"    // Horizon Wilds (wind in plants)\n" +
			"    vec4 u_WildsWind;\n" +
			"    vec4 u_WildsClock;\n" +
			"    vec4 u_WildsCamera;\n";
	/** Byte offsets of the three in the std140 block (checked against Sodium's real block by the headless check). */
	public static final int OFFSET_WIND = 208;
	public static final int OFFSET_CLOCK = 224;
	public static final int OFFSET_CAMERA = 240;
	public static final int END = 256;

	private static final Pattern GLOBALS_BLOCK = Pattern.compile("uniform\\s+u_Globals\\s*\\{([^}]*)\\}\\s*;");
	private static final Pattern MAIN = Pattern.compile("void\\s+main\\s*\\(\\s*\\)\\s*\\{");
	private static final Pattern POSITION = Pattern.compile("\\bvec3\\s+position\\s*=[^;]*;");

	private ShaderPatcher() {
	}

	/** The outcome: the source to use, and why not if it couldn't be patched. */
	public record Result(String source, boolean patched, String problem) {
		static Result ok(String source) {
			return new Result(source, true, null);
		}

		static Result fail(String original, String problem) {
			return new Result(original, false, problem);
		}
	}

	/** Adds Wilds' uniforms to the end of Sodium's u_Globals block. */
	public static Result patchGlobals(String src) {
		if (src.contains("u_WildsWind")) {
			return Result.ok(src);
		}
		Matcher m = GLOBALS_BLOCK.matcher(src);
		if (!m.find()) {
			return Result.fail(src, "no 'uniform u_Globals { ... };' block in globals.glsl");
		}
		int close = m.end(1); // just before the closing brace
		String body = m.group(1);
		String sep = body.endsWith("\n") ? "" : "\n";
		return Result.ok(src.substring(0, close) + sep + GLOBALS_ADDITION + src.substring(close));
	}

	/** Includes wind.glsl before main() and displaces the vertex right after its position is worked out. */
	public static Result patchVertex(String src) {
		if (src.contains("wilds_offset(")) {
			return Result.ok(src);
		}
		for (String needed : new String[]{"#include <sodium:globals.glsl>", "#include <sodium:chunk_vertex.glsl>",
				"_vert_init()"}) {
			if (!src.contains(needed)) {
				return Result.fail(src, "vertex shader no longer has '" + needed + "'");
			}
		}
		Matcher main = MAIN.matcher(src);
		if (!main.find()) {
			return Result.fail(src, "no 'void main() {' in the vertex shader");
		}
		Matcher pos = POSITION.matcher(src);
		if (!pos.find(main.end())) {
			return Result.fail(src, "no 'vec3 position = ...;' inside main()");
		}
		if (pos.find(pos.end())) {
			return Result.fail(src, "more than one 'vec3 position = ...;' in main(); not sure which to follow");
		}
		pos.find(main.end());
		String indent = indentOf(src, pos.start());
		StringBuilder out = new StringBuilder(src.length() + 256);
		out.append(src, 0, main.start());
		out.append("// Horizon Wilds: wind in plants\n");
		int debug = Integer.getInteger("wilds.debug", 0);
		if (debug != 0) {
			out.append("#define WILDS_DEBUG ").append(debug).append("\n");
		}
		out.append(WIND_INCLUDE).append("\n\n");
		out.append(src, main.start(), pos.end());
		out.append("\n").append(indent).append("position += wilds_offset(position); // Horizon Wilds");
		int end = src.lastIndexOf('}');
		out.append(src, pos.end(), end);
		if (debug != 0) {
			out.append(indent).append("WILDS_DEBUG_TINT(v_Color);\n");
		}
		out.append(src, end, src.length());
		return Result.ok(out.toString());
	}

	/** The include declaring Sodium's vertex inputs: {@code #include <sodium:chunk_vertex.glsl>}. */
	public static final String CHUNK_VERTEX_INCLUDE_PATH = "chunk_vertex.glsl";

	/**
	 * Whether Sodium's chunk_vertex.glsl still declares what wind.glsl reads. Checked on the text the game loads,
	 * before the vertex shader is patched, so a renamed variable means no wind rather than a shader that won't
	 * compile.
	 */
	public static String checkChunkVertex(String src) {
		for (String needed : new String[]{"uint _material_params", "vec2 _vert_tex_diffuse_coord_bias", "vec2 _vert_tex_light_coord",
				"_material_params = a_LightAndData[2]"}) {
			if (!src.contains(needed)) {
				return "chunk_vertex.glsl no longer has '" + needed + "'";
			}
		}
		return null;
	}

	private static String indentOf(String src, int at) {
		int lineStart = src.lastIndexOf('\n', at - 1) + 1;
		int i = lineStart;
		while (i < at && (src.charAt(i) == ' ' || src.charAt(i) == '\t')) {
			i++;
		}
		return src.substring(lineStart, i);
	}
}
