package horizons.wilds.client;

import horizons.wilds.ShaderPatcher;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.ModContainer;
import net.fabricmc.loader.api.VersionParsingException;
import net.fabricmc.loader.api.metadata.version.VersionPredicate;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Whether the wind is wired into Sodium this session, and the state of the shader patch.
 *
 * <p>The mod hooks Sodium internals, so it only does so for the Sodium versions it was checked against
 * ({@link #CHECKED_SODIUM}); the headless check (gradlew check) is what checks a new one. Start the game with
 * {@code -Dwilds.sodium.unchecked=true} to try an unchecked Sodium anyway.
 */
public final class Compat {
	public static final Logger LOG = LoggerFactory.getLogger("wilds");
	/** Sodium versions the hooks and shader anchors were verified against (headless check). */
	public static final String CHECKED_SODIUM = ">=0.9.4 <0.9.5";

	private static boolean decided;
	private static boolean active;
	private static volatile boolean globalsPatched;
	private static volatile String chunkVertexProblem = "chunk_vertex.glsl not seen yet";
	private static volatile boolean vertexPatched;

	private Compat() {
	}

	public static synchronized void decide() {
		if (decided) {
			return;
		}
		decided = true;
		ModContainer sodium = FabricLoader.getInstance().getModContainer("sodium").orElse(null);
		if (sodium == null) {
			LOG.info("[Wilds] Sodium is not loaded: wind in plants is off (it is drawn through Sodium's terrain shader).");
			return;
		}
		String version = sodium.getMetadata().getVersion().getFriendlyString();
		boolean checked;
		try {
			checked = VersionPredicate.parse(CHECKED_SODIUM).test(sodium.getMetadata().getVersion());
		} catch (VersionParsingException e) {
			checked = false;
		}
		if (!checked && !Boolean.getBoolean("wilds.sodium.unchecked")) {
			LOG.warn("[Wilds] Sodium {} has not been checked with this version of Wilds (checked: {}): wind in plants is off.",
					version, CHECKED_SODIUM);
			return;
		}
		active = true;
		LOG.info("[Wilds] Sodium {}: wind in plants is wired into Sodium's terrain shader{}.", version,
				checked ? "" : " (unchecked version, by request)");
	}

	/** The Sodium hooks are in. */
	public static boolean active() {
		decide();
		return active;
	}

	static void globalsPatched(boolean ok) {
		globalsPatched = ok;
	}

	static void chunkVertexChecked(String problem) {
		chunkVertexProblem = problem;
	}

	/** Patch the vertex shader only if its includes were patched and checked first. */
	static String vertexBlocker() {
		if (!active()) {
			return "Sodium hooks are off";
		}
		if (!globalsPatched) {
			return "globals.glsl was not patched";
		}
		return chunkVertexProblem;
	}

	static void vertexPatched(boolean ok) {
		vertexPatched = ok;
	}

	/** Everything is in place: the uniforms are worth writing. */
	public static boolean working() {
		return active && globalsPatched && vertexPatched;
	}

	public static String describe() {
		if (!active) {
			return "off (Sodium hooks not applied)";
		}
		return "globals " + (globalsPatched ? "patched" : "NOT patched") + ", chunk_vertex "
				+ (chunkVertexProblem == null ? "ok" : chunkVertexProblem) + ", vertex shader "
				+ (vertexPatched ? "patched" : "NOT patched");
	}

	/** Called by the shader mixins with the text the game loaded. */
	public static String patchInclude(String namespace, String path, String source) {
		if (!active() || !ShaderPatcher.SODIUM_NAMESPACE.equals(namespace)) {
			return source;
		}
		if (path.endsWith(ShaderPatcher.GLOBALS_INCLUDE_PATH)) {
			ShaderPatcher.Result r = ShaderPatcher.patchGlobals(source);
			globalsPatched(r.patched());
			if (!r.patched()) {
				LOG.warn("[Wilds] Could not patch sodium:{} ({}); wind in plants is off.", path, r.problem());
			}
			return r.source();
		}
		if (path.endsWith(ShaderPatcher.CHUNK_VERTEX_INCLUDE_PATH)) {
			String problem = ShaderPatcher.checkChunkVertex(source);
			chunkVertexChecked(problem);
			if (problem != null) {
				LOG.warn("[Wilds] {}; wind in plants is off.", problem);
			}
		}
		return source;
	}

	public static String patchVertexShader(String source) {
		String blocker = vertexBlocker();
		if (blocker != null) {
			LOG.warn("[Wilds] Not patching Sodium's terrain vertex shader: {}.", blocker);
			vertexPatched(false);
			return source;
		}
		ShaderPatcher.Result r = ShaderPatcher.patchVertex(source);
		boolean was = vertexPatched;
		vertexPatched(r.patched());
		if (r.patched()) {
			if (!was) {
				LOG.info("[Wilds] Patched Sodium's terrain vertex shader: plants sway in the wind.");
			}
		} else {
			LOG.warn("[Wilds] Could not patch Sodium's terrain vertex shader ({}); wind in plants is off.", r.problem());
		}
		return r.source();
	}
}
