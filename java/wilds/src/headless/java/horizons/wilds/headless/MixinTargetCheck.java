package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.fail;
import static horizons.wilds.headless.HeadlessCheck.say;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.Type;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;

/**
 * Resolves every injector in the mod's mixin config against the classes on the classpath, the way Mixin would at
 * startup, without starting the game: target class, target method, the hooked instruction, the handler's types.
 */
final class MixinTargetCheck {
	private static final String INJECTION = "Lorg/spongepowered/asm/mixin/injection/";
	private static final String[] INJECTORS = {
			INJECTION + "Inject;", INJECTION + "ModifyVariable;",
			"Lcom/llamalad7/mixinextras/injector/ModifyReturnValue;",
			"Lcom/llamalad7/mixinextras/injector/ModifyExpressionValue;"};

	private MixinTargetCheck() {
	}

	static void run() throws Exception {
		String configName = System.getProperty("wilds.mixinConfigs", "wilds.client.mixins.json");
		JsonObject config = JsonParser.parseString(HeadlessCheck.resource(configName)).getAsJsonObject();
		String pkg = config.get("package").getAsString();
		List<String> mixins = new ArrayList<>();
		for (String key : new String[]{"mixins", "client", "server"}) {
			if (config.has(key)) {
				for (JsonElement e : config.getAsJsonArray(key)) {
					mixins.add(pkg + "." + e.getAsString());
				}
			}
		}
		say("  " + configName + ": " + mixins.size() + " mixins");
		check(config.has("plugin"), "the config has a plugin (Sodium mixins applied only with a checked Sodium)");
		for (String mixin : mixins) {
			checkMixin(mixin);
		}
	}

	static ClassNode node(String internalName) throws IOException {
		ClassNode n = new ClassNode();
		new ClassReader(HeadlessCheck.resourceBytes(internalName + ".class")).accept(n, 0);
		return n;
	}

	private static void checkMixin(String mixinClass) throws IOException {
		ClassNode mixin = node(mixinClass.replace('.', '/'));
		AnnotationNode at = annotation(mixin.invisibleAnnotations, "Lorg/spongepowered/asm/mixin/Mixin;");
		if (at == null) {
			fail(mixinClass + " has no @Mixin");
			return;
		}
		List<String> targets = new ArrayList<>();
		Object value = get(at, "value");
		if (value instanceof List<?> l) {
			for (Object t : l) {
				targets.add(((Type) t).getInternalName());
			}
		}
		Object names = get(at, "targets");
		if (names instanceof List<?> l) {
			for (Object t : l) {
				targets.add(((String) t).replace('.', '/'));
			}
		}
		String shortName = mixinClass.substring(mixinClass.lastIndexOf('.') + 1);
		for (String targetName : targets) {
			ClassNode target;
			try {
				target = node(targetName);
			} catch (IOException e) {
				fail(shortName + ": target class " + targetName + " is not on the classpath");
				continue;
			}
			check(true, shortName + " -> " + targetName.replace('/', '.'));
			if (mixin.superName != null && !mixin.superName.equals("java/lang/Object")) {
				check(mixin.superName.equals(target.superName),
						shortName + " extends " + mixin.superName + " as its target does (" + target.superName + ")");
			}
			for (MethodNode handler : mixin.methods) {
				for (String injector : INJECTORS) {
					AnnotationNode inj = annotation(handler.invisibleAnnotations, injector);
					if (inj == null) {
						inj = annotation(handler.visibleAnnotations, injector);
					}
					if (inj != null) {
						checkInjector(shortName, handler, inj, injector, target);
					}
				}
			}
		}
	}

	@SuppressWarnings("unchecked")
	private static void checkInjector(String mixin, MethodNode handler, AnnotationNode inj, String kind, ClassNode target) throws IOException {
		String kindName = kind.substring(kind.lastIndexOf('/') + 1, kind.length() - 1);
		List<String> selectors = (List<String>) get(inj, "method");
		AnnotationNode atNode = (AnnotationNode) (get(inj, "at") instanceof List<?> l ? l.get(0) : get(inj, "at"));
		String atValue = (String) get(atNode, "value");
		String atTarget = (String) get(atNode, "target");
		for (String sel : selectors) {
			String name = sel.contains("(") ? sel.substring(0, sel.indexOf('(')) : sel;
			String desc = sel.contains("(") ? sel.substring(sel.indexOf('(')) : null;
			List<MethodNode> found = new ArrayList<>();
			for (MethodNode m : target.methods) {
				if (m.name.equals(name) && (desc == null || m.desc.equals(desc))) {
					found.add(m);
				}
			}
			String where = mixin + "." + handler.name + " @" + kindName + "(" + sel + ", " + atValue + ")";
			if (found.size() != 1) {
				fail(where + ": target method " + target.name + "." + sel + " found " + found.size() + " times (want 1)");
				continue;
			}
			MethodNode m = found.get(0);
			Type[] targetArgs = Type.getArgumentTypes(m.desc);
			Type[] handlerArgs = Type.getArgumentTypes(handler.desc);
			boolean isStatic = (m.access & org.objectweb.asm.Opcodes.ACC_STATIC) != 0;
			check(isStatic == ((handler.access & org.objectweb.asm.Opcodes.ACC_STATIC) != 0),
					where + ": handler is static exactly when the target is");

			String detail = target.name.substring(target.name.lastIndexOf('/') + 1) + "." + m.name + m.desc;
			switch (atValue) {
				case "HEAD", "RETURN" -> check(true, where + " -> " + detail);
				case "INVOKE" -> {
					Type invoked = Type.getMethodType(atTarget.substring(atTarget.indexOf('(')));
					String owner = atTarget.substring(1, atTarget.indexOf(';'));
					String iname = atTarget.substring(atTarget.indexOf(';') + 1, atTarget.indexOf('('));
					String idesc = atTarget.substring(atTarget.indexOf('('));
					int hits = 0;
					for (AbstractInsnNode insn : m.instructions) {
						if (insn instanceof MethodInsnNode mi && mi.owner.equals(owner) && mi.name.equals(iname) && mi.desc.equals(idesc)) {
							hits++;
						}
					}
					check(hits == 1, where + " -> " + detail + " calls " + owner.substring(owner.lastIndexOf('/') + 1) + "." + iname + idesc
							+ " (" + hits + " call" + (hits == 1 ? "" : "s") + ", want 1)");
					if (kind.contains("ModifyExpressionValue")) {
						check(handlerArgs.length >= 1 && handlerArgs[0].equals(invoked.getReturnType())
										&& Type.getReturnType(handler.desc).equals(invoked.getReturnType()),
								where + ": handler takes and returns " + invoked.getReturnType());
					}
				}
				default -> fail(where + ": the check does not know @At(\"" + atValue + "\")");
			}

			// the handler's parameters: what the injector passes first, then a prefix of the target's arguments
			int lead = switch (kindName) {
				case "Inject" -> 0;
				case "ModifyReturnValue" -> 1;
				case "ModifyVariable" -> 1;
				case "ModifyExpressionValue" -> 1;
				default -> 0;
			};
			if (kindName.equals("ModifyReturnValue")) {
				check(handlerArgs[0].equals(Type.getReturnType(m.desc)), where + ": handler takes the return type " + Type.getReturnType(m.desc));
			}
			if (kindName.equals("ModifyVariable")) {
				check(Arrays.asList(targetArgs).contains(handlerArgs[0]), where + ": target has a " + handlerArgs[0].getClassName() + " argument");
			}
			int callbackAt = -1;
			for (int i = 0; i < handlerArgs.length; i++) {
				String d = handlerArgs[i].getDescriptor();
				if (d.startsWith("Lorg/spongepowered/asm/mixin/injection/callback/")) {
					callbackAt = i;
				}
			}
			int argsEnd = callbackAt >= 0 ? callbackAt : (kindName.equals("ModifyExpressionValue") ? lead : handlerArgs.length);
			boolean prefixOk = argsEnd - lead <= targetArgs.length;
			for (int i = lead; prefixOk && i < argsEnd; i++) {
				prefixOk = handlerArgs[i].equals(targetArgs[i - lead]);
			}
			check(prefixOk, where + ": handler's captured arguments match " + m.name + m.desc);
			if (kindName.equals("Inject")) {
				String want = Type.getReturnType(m.desc).equals(Type.VOID_TYPE)
						? "Lorg/spongepowered/asm/mixin/injection/callback/CallbackInfo;"
						: "Lorg/spongepowered/asm/mixin/injection/callback/CallbackInfoReturnable;";
				check(callbackAt >= 0 && handlerArgs[callbackAt].getDescriptor().equals(want), where + ": callback type " + want);
			}
		}
	}

	static FieldNode field(ClassNode c, String name) {
		for (FieldNode f : c.fields) {
			if (f.name.equals(name)) {
				return f;
			}
		}
		return null;
	}

	static MethodNode method(ClassNode c, String name, String desc) {
		for (MethodNode m : c.methods) {
			if (m.name.equals(name) && (desc == null || m.desc.equals(desc))) {
				return m;
			}
		}
		return null;
	}

	private static AnnotationNode annotation(List<AnnotationNode> list, String desc) {
		if (list == null) {
			return null;
		}
		for (AnnotationNode a : list) {
			if (a.desc.equals(desc)) {
				return a;
			}
		}
		return null;
	}

	private static Object get(AnnotationNode a, String key) {
		if (a.values == null) {
			return null;
		}
		for (int i = 0; i < a.values.size(); i += 2) {
			if (a.values.get(i).equals(key)) {
				return a.values.get(i + 1);
			}
		}
		return null;
	}
}
