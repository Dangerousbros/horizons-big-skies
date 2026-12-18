package horizons.wilds.client.mixin;

import com.mojang.blaze3d.pipeline.ShaderSource;
import horizons.wilds.client.Compat;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/**
 * Vanilla's shader includes are made into shaderc include results here, from the text the resource packs gave.
 * Sodium's {@code sodium:globals.glsl} gets Wilds' three uniforms added to its block, and
 * {@code sodium:chunk_vertex.glsl} is checked for the names wind.glsl reads.
 */
@Mixin(ShaderSource.CachedIncludeSource.class)
abstract class CachedIncludeSourceMixin {
	@ModifyVariable(method = "create", at = @At("HEAD"), argsOnly = true, ordinal = 0)
	private static String wilds$patchSodiumInclude(String source, Identifier id) {
		if (source == null || id == null) {
			return source;
		}
		return Compat.patchInclude(id.getNamespace(), id.getPath(), source);
	}
}
