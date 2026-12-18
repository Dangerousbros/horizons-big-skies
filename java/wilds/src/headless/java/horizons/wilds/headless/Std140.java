package horizons.wilds.headless;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** std140 offsets, for a GLSL uniform block's members and for Mojang's Std140Builder calls. */
final class Std140 {
	private Std140() {
	}

	/** {align, size} of a std140 scalar/vector/matrix type. */
	static int[] alignSize(String type) {
		return switch (type) {
			case "float", "int", "uint", "bool" -> new int[]{4, 4};
			case "vec2", "ivec2", "uvec2", "bvec2" -> new int[]{8, 8};
			case "vec3", "ivec3", "uvec3", "bvec3" -> new int[]{16, 12};
			case "vec4", "ivec4", "uvec4", "bvec4" -> new int[]{16, 16};
			case "mat4" -> new int[]{16, 64};
			default -> throw new IllegalArgumentException("std140 type not handled: " + type);
		};
	}

	/** Member name to offset, plus "__end" for the end of the last member, for the block named {@code block}. */
	static Map<String, Integer> layout(String glsl, String block) {
		Matcher m = Pattern.compile("uniform\\s+" + block + "\\s*\\{([^}]*)\\}").matcher(glsl);
		if (!m.find()) {
			throw new IllegalArgumentException("no uniform block " + block);
		}
		String body = m.group(1).replaceAll("//[^\\n]*", "");
		Map<String, Integer> out = new LinkedHashMap<>();
		int offset = 0;
		for (String decl : body.split(";")) {
			String d = decl.trim();
			if (d.isEmpty()) {
				continue;
			}
			String[] parts = d.split("\\s+");
			int[] as = alignSize(parts[0]);
			offset = (offset + as[0] - 1) / as[0] * as[0];
			out.put(parts[1], offset);
			offset += as[1];
		}
		out.put("__end", offset);
		return out;
	}

	/** The end offset after a sequence of Std140Builder put calls ("putVec3(FFF)" etc.). */
	static int simulateBuilder(List<String> puts) {
		int offset = 0;
		for (String p : puts) {
			String name = p.substring(0, p.indexOf('('));
			String type = switch (name) {
				case "putFloat" -> "float";
				case "putInt" -> "int";
				case "putVec2", "putIVec2" -> "vec2";
				case "putVec3", "putIVec3" -> "vec3";
				case "putVec4", "putIVec4" -> "vec4";
				case "putMat4f" -> "mat4";
				default -> throw new IllegalArgumentException("Std140Builder call not handled: " + p);
			};
			int[] as = alignSize(type);
			offset = (offset + as[0] - 1) / as[0] * as[0] + as[1];
		}
		return offset;
	}
}
