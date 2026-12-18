package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import com.mojang.blaze3d.audio.Channel;
import com.mojang.blaze3d.audio.SoundBuffer;
import horizons.wilds.client.audio.Echo;
import horizons.wilds.client.audio.Seek;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.util.Locale;
import javax.sound.sampled.AudioFormat;
import org.lwjgl.openal.AL;
import org.lwjgl.openal.AL10;
import org.lwjgl.openal.AL11;
import org.lwjgl.openal.ALC;
import org.lwjgl.openal.ALC10;
import org.lwjgl.openal.ALCCapabilities;
import org.lwjgl.openal.EXTEfx;
import org.lwjgl.system.MemoryUtil;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;

/**
 * What Wilds' sound assumes of the game's sound engine (26.4) and of OpenAL, checked without the game:
 *
 * <ol>
 *   <li>the fields its accessors read and the call its seek hooks (ChannelMixin's injector is checked with the others,
 *   in "Mixin targets"); that a sound instance can start silent and that static sounds are what the engine plays from
 *   a buffer; that 26.4's sound instances have no stream of their own to give;</li>
 *   <li>EFX in LWJGL on the classpath; then, on the computer's own default sound device if it has one (opened for a
 *   moment, every source at gain 0: nothing is heard), Wilds' echo made and applied (Echo), and a voice started part way
 *   through its buffer both ways Seek does it.</li>
 * </ol>
 */
final class SoundEngineCheck {
	private SoundEngineCheck() {
	}

	static void run() throws Exception {
		engineShape();
		openAl();
	}

	private static void engineShape() throws Exception {
		ClassNode channel = MixinTargetCheck.node("com/mojang/blaze3d/audio/Channel");
		FieldNode source = MixinTargetCheck.field(channel, "source");
		check(source != null && source.desc.equals("I"), "Channel.source is the OpenAL source (int)");
		ClassNode engine = MixinTargetCheck.node("net/minecraft/client/sounds/SoundEngine");
		FieldNode map = MixinTargetCheck.field(engine, "instanceToChannel");
		check(map != null && map.desc.equals("Ljava/util/Map;"), "SoundEngine.instanceToChannel is a Map (SoundEngineAccessor)");
		ClassNode manager = MixinTargetCheck.node("net/minecraft/client/sounds/SoundManager");
		FieldNode eng = MixinTargetCheck.field(manager, "soundEngine");
		check(eng != null && eng.desc.equals("Lnet/minecraft/client/sounds/SoundEngine;"), "SoundManager.soundEngine (SoundManagerAccessor)");

		MethodNode play = MixinTargetCheck.method(engine, "play", "(Lnet/minecraft/client/resources/sounds/SoundInstance;)Lnet/minecraft/client/sounds/SoundEngine$PlayResult;");
		boolean silent = false, complete = false;
		if (play != null) {
			for (AbstractInsnNode insn : play.instructions) {
				if (insn instanceof MethodInsnNode mi) {
					silent |= mi.name.equals("canStartSilent");
					complete |= mi.name.equals("getCompleteBuffer");
				}
			}
		}
		check(silent, "the engine plays a voice at gain 0 when it says it may start silent (canStartSilent)");
		check(complete, "the engine plays a static sound from its whole decoded buffer (getCompleteBuffer)");
		// (the static sound's attach-and-play runs on the sound thread, in a lambda of play: Seek's two ways)
		boolean attachThenPlay = false;
		for (MethodNode m : engine.methods) {
			if (m.name.startsWith("lambda$play$")) {
				boolean attach = false;
				for (AbstractInsnNode insn : m.instructions) {
					if (insn instanceof MethodInsnNode mi && mi.owner.equals("com/mojang/blaze3d/audio/Channel")) {
						if (mi.name.equals("attachStaticBuffer")) {
							attach = true;
						} else if (mi.name.equals("play") && attach) {
							attachThenPlay = true;
						}
					}
				}
			}
		}
		check(attachThenPlay, "a static sound's buffer is attached, then Channel.play called (where ChannelMixin seeks)");
		ClassNode instance = MixinTargetCheck.node("net/minecraft/client/resources/sounds/SoundInstance");
		check(MixinTargetCheck.method(instance, "getStream", null) == null,
				"26.4's sound instances give no stream of their own (so a bed can't be a stream that starts part way)");
		// the streaming pool: at most 8 channels for every stream (music and records too)
		ClassNode library = MixinTargetCheck.node("com/mojang/blaze3d/audio/Library");
		MethodNode init = MixinTargetCheck.method(library, "init", null);
		boolean eight = false;
		if (init != null) {
			for (AbstractInsnNode insn = init.instructions.getFirst(); insn != null; insn = insn.getNext()) {
				if (insn instanceof MethodInsnNode mi && mi.name.equals("clamp") && mi.owner.equals("java/lang/Math")) {
					AbstractInsnNode prev = insn.getPrevious();
					if (prev != null && prev.getOpcode() == org.objectweb.asm.Opcodes.BIPUSH
							&& ((org.objectweb.asm.tree.IntInsnNode) prev).operand == 8) {
						eight = true;
					}
				}
			}
		}
		check(eight, "the engine streams on at most 8 channels for everything (why Wilds' beds are static sounds)");
	}

	private static void openAl() throws Exception {
		boolean calls = true;
		for (String name : new String[]{"alGenAuxiliaryEffectSlots", "alGenEffects", "alEffecti", "alEffectf", "alGenFilters",
				"alFilteri", "alFilterf", "alAuxiliaryEffectSloti", "alAuxiliaryEffectSlotf"}) {
			boolean found = false;
			for (Method m : EXTEfx.class.getMethods()) {
				found |= m.getName().equals(name);
			}
			calls &= found;
		}
		check(calls, "LWJGL's EFX calls are on the game's classpath (EXTEfx: effect slots, reverb, low-pass filters)");

		long device;
		try {
			device = ALC10.alcOpenDevice((ByteBuffer) null);
		} catch (Throwable t) {
			say("  (skipped: OpenAL's natives didn't load here: " + t + ")");
			return;
		}
		if (device == 0) {
			say("  (skipped: no sound device on this computer)");
			return;
		}
		long context = 0;
		try {
			ALCCapabilities alc = ALC.createCapabilities(device);
			context = ALC10.alcCreateContext(device, (java.nio.IntBuffer) null);
			ALC10.alcMakeContextCurrent(context);
			AL.createCapabilities(alc);
			say("  on " + ALC10.alcGetString(device, ALC10.ALC_DEVICE_SPECIFIER) + " (EFX: " + alc.ALC_EXT_EFX + ")");

			// the echo, as Echo makes and applies it
			Echo.setRoom(2.0f, 3.0f, 0.5f, 0.05f);
			boolean ready = Echo.ready();
			check(ready || !alc.ALC_EXT_EFX, "Echo makes its reverb slot and filters on the device" + (ready ? "" : " (no EFX: dry, as designed)"));

			Constructor make = new Constructor();
			Channel a = make.channel();
			int sa = make.source(a);
			AL10.alSourcef(sa, AL10.AL_GAIN, 0.0f);
			Echo.apply(sa, Sampler3k.AIR, 0.4f);
			if (ready) {
				check(Echo.errors() == 0 && AL10.alGetError() == AL10.AL_NO_ERROR,
						"a voice's air (a low-pass on its direct path) and echo send set with no OpenAL error");
			}

			// a voice started part way through its file: armed before its buffer is there, sought as it plays
			SoundBuffer buffer = make.buffer(4.0f);
			Seek.arm(a, sa, 1.5f);
			a.attachStaticBuffer(buffer);
			Seek.beforePlay(a, sa);
			a.play();
			Thread.sleep(60);
			float at = AL10.alGetSourcef(sa, AL11.AL_SEC_OFFSET);
			check(at >= 1.5f && at < 2.5f, String.format(Locale.ROOT, "a voice armed before its buffer starts there (at %.2f s, armed 1.50)", at));

			// ... and armed after it already plays (the file decoded before): moved there at once
			Channel b = make.channel();
			int sb = make.source(b);
			AL10.alSourcef(sb, AL10.AL_GAIN, 0.0f);
			b.attachStaticBuffer(buffer);
			b.play();
			Seek.arm(b, sb, 2.0f);
			Thread.sleep(60);
			float bt = AL10.alGetSourcef(sb, AL11.AL_SEC_OFFSET);
			check(bt >= 2.0f && bt < 3.0f, String.format(Locale.ROOT, "a voice armed as it plays moves there (at %.2f s, armed 2.00)", bt));
			a.destroy();
			b.destroy();
			buffer.discardAlBuffer();

			// many voices at once through the limiter (LimiterCheck)
			LimiterCheck.throughOpenAl();
		} finally {
			ALC10.alcMakeContextCurrent(0);
			if (context != 0) {
				ALC10.alcDestroyContext(context);
			}
			ALC10.alcCloseDevice(device);
		}
	}

	/** The air of a voice far off (3 kHz). */
	private static final class Sampler3k {
		static final float AIR = 3000.0f;
	}

	/** The game's own channel and buffer, made as the engine makes them (Channel.create is the engine's own). */
	private static final class Constructor {
		Channel channel() throws Exception {
			Method create = Channel.class.getDeclaredMethod("create");
			create.setAccessible(true);
			return (Channel) create.invoke(null);
		}

		int source(Channel c) throws Exception {
			Field f = Channel.class.getDeclaredField("source");
			f.setAccessible(true);
			return f.getInt(c);
		}

		/** {@code seconds} of silence, 16-bit mono at 44.1 kHz. */
		SoundBuffer buffer(float seconds) {
			int frames = (int) (seconds * 44_100);
			ByteBuffer data = MemoryUtil.memCalloc(frames * 2);
			return new SoundBuffer(data, new AudioFormat(44_100.0f, 16, 1, true, false));
		}
	}
}
