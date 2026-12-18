package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;
import static horizons.wilds.headless.MixinTargetCheck.field;
import static horizons.wilds.headless.MixinTargetCheck.method;
import static horizons.wilds.headless.MixinTargetCheck.node;

import horizons.wilds.ShaderPatcher;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldInsnNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.IntInsnNode;
import org.objectweb.asm.tree.LdcInsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.objectweb.asm.tree.VarInsnNode;

/** What the hooks assume about Sodium's data, read from Sodium's own classes. */
final class SodiumLayoutCheck {
	static final String SODIUM = "net/caffeinemc/mods/sodium/client/";

	private SodiumLayoutCheck() {
	}

	static void run() throws Exception {
		// the uniform block's slot size
		ClassNode ubm = node(SODIUM + "render/chunk/UniformBufferManager");
		FieldNode size = field(ubm, "GLOBAL_UNIFORM_SIZE");
		int slot = size != null && size.value instanceof Integer i ? i : -1;
		say("  UniformBufferManager.GLOBAL_UNIFORM_SIZE = " + slot);
		check(slot >= ShaderPatcher.END, "Sodium's uniform slot (" + slot + " bytes) holds Wilds' additions up to byte " + ShaderPatcher.END);
		// the slot size is what the storage is created with
		MethodNode ctor = method(ubm, "<init>", null);
		boolean storageUsesSlot = false;
		for (AbstractInsnNode insn : ctor.instructions) {
			if (insn instanceof MethodInsnNode mi && mi.name.equals("<init>") && mi.owner.endsWith("DynamicGpuDataStorageMapped")) {
				// the block size is the second constructor argument: (label, blockSize, usage, capacity)
				AbstractInsnNode p = prev(prev(prev(mi)));
				storageUsesSlot = p instanceof IntInsnNode ii && ii.operand == slot;
			}
		}
		check(storageUsesSlot, "the uniform storage is built with " + slot + "-byte blocks");

		// what Sodium's own writer fills
		ClassNode gu = node(SODIUM + "render/chunk/UniformBufferManager$GlobalUniforms");
		MethodNode write = method(gu, "write", "(Ljava/nio/ByteBuffer;)V");
		List<String> puts = new ArrayList<>();
		for (AbstractInsnNode insn : write.instructions) {
			if (insn instanceof MethodInsnNode mi && mi.owner.equals("com/mojang/blaze3d/buffers/Std140Builder") && mi.name.startsWith("put")) {
				puts.add(mi.name + mi.desc.substring(0, mi.desc.indexOf(')') + 1));
			}
		}
		int end = Std140.simulateBuilder(puts);
		say("  GlobalUniforms.write: " + puts.size() + " Std140Builder puts, ending at byte " + end);
		check(end > 0 && end <= ShaderPatcher.OFFSET_WIND, "Sodium writes " + end + " bytes, before Wilds' first vec4 at " + ShaderPatcher.OFFSET_WIND);
		check(gu.superName.equals("java/lang/Record"), "GlobalUniforms is a record (equals compares fields; Wilds forces it unequal)");

		// run Sodium's real writer on a 256-byte slot, then Wilds' writer after it, as the mixin does in game.
		// Sodium's Std140Builder.get() flips the buffer (limit = bytes written), so Wilds must write past the limit.
		Class<?> guClass = Class.forName("net.caffeinemc.mods.sodium.client.render.chunk.UniformBufferManager$GlobalUniforms");
		java.lang.reflect.Constructor<?> guCtor = guClass.getDeclaredConstructors()[0];
		guCtor.setAccessible(true);
		Object[] args = new Object[guCtor.getParameterCount()];
		Class<?>[] types = guCtor.getParameterTypes();
		for (int i = 0; i < args.length; i++) {
			args[i] = types[i] == float.class ? (Object) 0.5f : types[i] == int.class ? (Object) 1 : new org.joml.Matrix4f();
		}
		Object uniforms = guCtor.newInstance(args);
		java.nio.ByteBuffer slotBuf = java.nio.ByteBuffer.allocateDirect(slot).order(java.nio.ByteOrder.nativeOrder());
		Method guWrite = guClass.getMethod("write", java.nio.ByteBuffer.class);
		guWrite.setAccessible(true);
		guWrite.invoke(uniforms, slotBuf);
		say("  after GlobalUniforms.write the slot buffer has position " + slotBuf.position() + ", limit " + slotBuf.limit()
				+ ", capacity " + slotBuf.capacity());
		float[] wind4 = {0.25f, -0.5f, 0.75f, 0.125f}, clock4 = {12.5f, 3.0f, 1.0f, 0.0f};
		boolean wrote = horizons.wilds.client.WildsUniforms.put(slotBuf, 0, wind4, clock4, 1030.25, 70.0, -3.5);
		java.nio.ByteBuffer all = slotBuf.duplicate().clear().order(java.nio.ByteOrder.nativeOrder());
		boolean same = wrote && all.getFloat(ShaderPatcher.OFFSET_WIND + 8) == 0.75f
				&& all.getFloat(ShaderPatcher.OFFSET_CLOCK + 8) == 1.0f
				&& all.getFloat(ShaderPatcher.OFFSET_CAMERA) == 6.25f
				&& all.getFloat(ShaderPatcher.OFFSET_CAMERA + 8) == 1020.5f;
		check(same, "Wilds' writer, run after Sodium's (which leaves the limit at " + slotBuf.limit()
				+ "), puts the wind, clock and camera at bytes 208-255 of the slot");

		// the material bits Sodium uses
		Class<?> params = Class.forName("net.caffeinemc.mods.sodium.client.render.chunk.terrain.material.parameters.MaterialParameters");
		Class<?> cutoff = Class.forName("net.caffeinemc.mods.sodium.client.render.chunk.terrain.material.parameters.AlphaCutoffParameter");
		Method pack = params.getMethod("pack", cutoff, boolean.class);
		int max = 0;
		for (Object c : cutoff.getEnumConstants()) {
			for (boolean mip : new boolean[]{false, true}) {
				max |= (Integer) pack.invoke(null, c, mip);
			}
		}
		say("  Sodium's material bits: 0x" + Integer.toHexString(max) + " (" + cutoff.getEnumConstants().length + " alpha cutoffs)");
		check(max < (1 << 3), "Sodium uses only bits 0-2 of the material byte; Wilds' bits 3-7 are free");

		// the material reaches the vertex as a whole byte (CompactChunkVertex.packLightAndData(light, material, section))
		ClassNode ccv = node(SODIUM + "render/chunk/vertex/format/impl/CompactChunkVertex");
		MethodNode pld = method(ccv, "packLightAndData", "(III)I");
		boolean byteOfMaterial = false;
		for (AbstractInsnNode insn : pld.instructions) {
			if (insn instanceof VarInsnNode v && v.getOpcode() == Opcodes.ILOAD && v.var == 1) {
				AbstractInsnNode a = next(v), b = next(a), c = next(b), d = next(c);
				byteOfMaterial = a instanceof IntInsnNode m && m.operand == 255 && b.getOpcode() == Opcodes.IAND
						&& c instanceof IntInsnNode s && s.operand == 16 && d.getOpcode() == Opcodes.ISHL;
			}
		}
		check(byteOfMaterial, "CompactChunkVertex packs the whole material byte ((material & 255) << 16) into a_LightAndData");
		boolean attr = false;
		MethodNode clinit = method(ccv, "<clinit>", null);
		for (AbstractInsnNode insn : clinit.instructions) {
			if (insn instanceof LdcInsnNode l && "a_LightAndData".equals(l.cst) && next(insn) instanceof FieldInsnNode f) {
				attr = f.name.equals("RGBA8_UINT");
			}
		}
		check(attr, "a_LightAndData is RGBA8_UINT (the shader reads the material as a_LightAndData[2])");

		// the block state the mesher is drawing
		ClassNode ctx = node(SODIUM + "render/model/AbstractBlockRenderContext");
		FieldNode state = field(ctx, "state");
		check(state != null && state.desc.equals("Lnet/minecraft/world/level/block/state/BlockState;")
				&& (state.access & Opcodes.ACC_PROTECTED) != 0, "AbstractBlockRenderContext.state is a protected BlockState");
		ClassNode br = node(SODIUM + "render/chunk/compile/pipeline/BlockRenderer");
		check(br.superName.equals(ctx.name), "BlockRenderer extends AbstractBlockRenderContext");
		MethodNode render = method(br, "renderModel", null);
		boolean setsState = false;
		for (AbstractInsnNode insn : render.instructions) {
			if (insn instanceof FieldInsnNode f && f.getOpcode() == Opcodes.PUTFIELD && f.name.equals("state")) {
				setsState = true;
			}
		}
		check(setsState, "BlockRenderer.renderModel sets state before it emits the block's quads");

		// the terrain shader the pipeline is built from
		ClassNode pipelines = node(SODIUM + "render/chunk/shader/SodiumTerrainPipelines");
		List<String> strings = new ArrayList<>();
		for (MethodNode m : pipelines.methods) {
			for (AbstractInsnNode insn : m.instructions) {
				if (insn instanceof LdcInsnNode l && l.cst instanceof String s) {
					strings.add(s);
				}
			}
		}
		check(strings.contains(ShaderPatcher.TERRAIN_SHADER_PATH) && strings.contains(ShaderPatcher.SODIUM_NAMESPACE),
				"SodiumTerrainPipelines builds every terrain pipeline from sodium:" + ShaderPatcher.TERRAIN_SHADER_PATH);
		check(strings.contains("u_Globals"), "SodiumTerrainPipelines binds the u_Globals uniform buffer");
	}

	/** The previous real instruction (skipping labels, line numbers, frames). */
	static AbstractInsnNode prev(AbstractInsnNode n) {
		do {
			n = n.getPrevious();
		} while (n != null && n.getOpcode() < 0);
		return n;
	}

	static AbstractInsnNode next(AbstractInsnNode n) {
		do {
			n = n.getNext();
		} while (n != null && n.getOpcode() < 0);
		return n;
	}
}
