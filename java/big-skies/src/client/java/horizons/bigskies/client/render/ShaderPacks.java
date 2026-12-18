package horizons.bigskies.client.render;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import net.fabricmc.loader.api.FabricLoader;

/**
 * Whether a shader pack is in use (Iris's public API, {@code IrisApi.getInstance().isShaderPackInUse()}), read without
 * depending on Iris: false when Iris is not installed. While a pack is in use the sky's pass stays off and vanilla's
 * clouds, fog and rain are the pack's to draw (Q9, telling the pack about the sky, is for later).
 */
public final class ShaderPacks {
	private static final MethodHandle IN_USE = find();
	private static volatile long checkedAt;
	private static volatile boolean inUse;

	private ShaderPacks() {}

	private static MethodHandle find() {
		if (!FabricLoader.getInstance().isModLoaded("iris")) {
			return null;
		}
		try {
			Class<?> api = Class.forName("net.irisshaders.iris.api.v0.IrisApi");
			Object instance = api.getMethod("getInstance").invoke(null);
			return MethodHandles.publicLookup().findVirtual(api, "isShaderPackInUse", MethodType.methodType(boolean.class)).bindTo(instance);
		} catch (ReflectiveOperationException | LinkageError e) {
			return null;
		}
	}

	/** Whether a pack is in use now (asked of Iris at most every quarter second). */
	public static boolean inUse() {
		if (IN_USE == null) {
			return false;
		}
		long now = System.nanoTime();
		if (now - checkedAt > 250_000_000L) {
			checkedAt = now;
			try {
				inUse = (boolean) IN_USE.invoke();
			} catch (Throwable t) {
				inUse = false;
			}
		}
		return inUse;
	}
}
