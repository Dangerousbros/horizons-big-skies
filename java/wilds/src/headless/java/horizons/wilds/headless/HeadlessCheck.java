package horizons.wilds.headless;

import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * The headless proof, run by {@code gradlew check} (task headlessCheck): no game window, no GPU.
 *
 * <ol>
 *   <li>{@link MixinTargetCheck}: every mixin in wilds.client.mixins.json resolves against the real classes on the
 *   classpath (Sodium mc26.4-0.9.4-fabric, Minecraft 26.4): target class, target method and descriptor, the
 *   instruction each injector hooks, and the handler's parameter types.</li>
 *   <li>{@link SodiumLayoutCheck}: what the hooks assume about Sodium's data: the uniform block's size and what
 *   Sodium's own writer fills, the material bits Sodium uses.</li>
 *   <li>{@link ShaderCheck}: patches Sodium's real shaders from its jar and compiles them, patched and unpatched,
 *   with Minecraft's own GLSL compiler (shaderc to SPIR-V, the path every shader takes in 26.4 on both the OpenGL
 *   and Vulkan backends); checks the std140 offsets of the added uniforms.</li>
 *   <li>{@link SwayCheck}: the sway maths (WindMath, the Java twin of wind.glsl) and the wind API.</li>
 *   <li>{@link BankCheck}: every recording's OGG, sounds.json entry and CC0 credit, decoded by the game's decoder.</li>
 *   <li>{@link SamplerCheck}: the beds and one-shots on a stand-in engine, with sampler.rs's tests.</li>
 *   <li>{@link SoundEngineCheck}: what the sound assumes of the game's engine; the echo and the seek on a real OpenAL
 *   device, when there is one.</li>
 *   <li>{@link RoomCheck}, {@link SoundscapeCheck}, {@link SynthCheck}: the soundscape (room.rs, soundscape.rs, synth.rs's
 *   tests), the mix heard through a stand-in engine ({@link MixSim}) with the real recordings.</li>
 *   <li>{@link LimiterCheck}: synth.rs's limiter on the voices' gains, its tests and a minute of everything at once
 *   (and on the OpenAL device, from SoundEngineCheck).</li>
 *   <li>{@link SpritesCheck}: the motes' sheet, byte for byte the Rust's.</li>
 *   <li>{@link MotesCheck}, {@link VolcanoCheck}, {@link LeavesCheck}: motes.rs's, volcano.rs's and wind.rs's leaves'
 *   tests, with their numbers; {@link MotesShaderCheck}: the motes' shaders compiled.</li>
 *   <li>{@link SlagCheck}: slag.rs's tests (with the 1.0.1 fix's) and the slag's shaders compiled.</li>
 * </ol>
 */
public final class HeadlessCheck {
	static final List<String> FAILURES = new ArrayList<>();
	static PrintStream out = System.out;
	private static final StringBuilder REPORT = new StringBuilder();

	public static void main(String[] args) throws Exception {
		section("Mixin targets", MixinTargetCheck::run);
		section("Sodium data layout", SodiumLayoutCheck::run);
		section("Shaders", ShaderCheck::run);
		section("Water shaders", WaterShaderCheck::run);
		section("Sway maths and wind API", SwayCheck::run);
		section("The place: habitat.rs", HabitatCheck::run);
		section("The place: cave.rs", CaveCheck::run);
		section("The place: scan.rs", ScanCheck::run);
		section("The place: env.rs", EnvCheck::run);
		section("The place: flight.rs", FlightCheck::run);
		section("The place: rivers.rs", RiversCheck::run);
		section("The place: wind.rs (the air)", WindCheck::run);
		section("The place: lib.rs block tables on 26.4's blocks", BlockClassesCheck::run);
		section("Sound: the recordings", BankCheck::run);
		section("Sound: the sampler on the engine", SamplerCheck::run);
		section("Sound: the game's engine and OpenAL", SoundEngineCheck::run);
		section("Sound: room.rs", RoomCheck::run);
		section("Sound: soundscape.rs", SoundscapeCheck::run);
		section("Sound: synth.rs, heard through a stand-in engine", SynthCheck::run);
		section("Sound: synth.rs's limiter, on the voices' gains", LimiterCheck::run);
		section("Sound: the mix through OpenAL itself", LoudnessCheck::run);
		section("Motes: the sprite sheet", SpritesCheck::run);
		section("Motes: motes.rs", MotesCheck::run);
		section("Motes: volcano.rs", VolcanoCheck::run);
		section("Motes: wind.rs (the leaves)", LeavesCheck::run);
		section("Motes: the shaders", MotesShaderCheck::run);
		section("Water: water.rs (the map, the far map)", WaterCheck::run);
		section("Water: beach.rs (the finds)", BeachCheck::run);
		section("lib.rs: the place, the tick and the frame", LibCheck::run);
		section("Slag: slag.rs and its shaders", SlagCheck::run);
		section("Undergrowth: lib.rs plant, flora.wgsl and light.wgsl", FloraCheck::run);

		say("");
		if (FAILURES.isEmpty()) {
			say("HEADLESS CHECK PASSED");
		} else {
			say("HEADLESS CHECK FAILED (" + FAILURES.size() + "):");
			for (String f : FAILURES) {
				say("  - " + f);
			}
		}
		String report = System.getProperty("wilds.report");
		if (report != null) {
			Path p = Path.of(report);
			Files.createDirectories(p.getParent());
			Files.writeString(p, REPORT.toString(), StandardCharsets.UTF_8);
		}
		System.exit(FAILURES.isEmpty() ? 0 : 1);
	}

	interface Section {
		void run() throws Exception;
	}

	private static void section(String name, Section s) {
		// (-Dwilds.headless.only=a,b: only the sections whose names hold one of them, to work on one)
		String only = System.getProperty("wilds.headless.only", "");
		if (!only.isEmpty() && java.util.Arrays.stream(only.split(",")).noneMatch(name::contains)) {
			return;
		}
		say("");
		say("== " + name + " ==");
		try {
			s.run();
		} catch (Throwable t) {
			fail(name + " threw " + t);
			t.printStackTrace(out);
		}
	}

	static void say(String line) {
		out.println(line);
		REPORT.append(line).append('\n');
	}

	static void pass(String what) {
		say("  ok    " + what);
	}

	static void fail(String what) {
		say("  FAIL  " + what);
		FAILURES.add(what);
	}

	static void check(boolean ok, String what) {
		if (ok) {
			pass(what);
		} else {
			fail(what);
		}
	}

	static String resource(String path) throws IOException {
		try (InputStream in = HeadlessCheck.class.getClassLoader().getResourceAsStream(path)) {
			if (in == null) {
				throw new IOException("not on the classpath: " + path);
			}
			return new String(in.readAllBytes(), StandardCharsets.UTF_8);
		}
	}

	static byte[] resourceBytes(String path) throws IOException {
		try (InputStream in = HeadlessCheck.class.getClassLoader().getResourceAsStream(path)) {
			if (in == null) {
				throw new IOException("not on the classpath: " + path);
			}
			return in.readAllBytes();
		}
	}
}
