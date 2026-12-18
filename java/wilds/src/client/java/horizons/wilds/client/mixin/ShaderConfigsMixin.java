package horizons.wilds.client.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.mojang.renderpearl.api.pipeline.ShaderType;
import horizons.wilds.ShaderPatcher;
import horizons.wilds.client.Compat;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/**
 * Vanilla's shader source table (ShaderManager.Configs, filled from the resource packs). When Sodium's terrain
 * pipeline asks for its vertex shader, it gets Wilds' patched text. A vanilla class: Sodium loads its shaders
 * through the game's own shader manager, so this hook does not depend on Sodium's internals.
 */
@Mixin(targets = "net.minecraft.client.renderer.ShaderManager$Configs")
abstract class ShaderConfigsMixin {
	@ModifyReturnValue(method = "getShader", at = @At("RETURN"))
	private String wilds$patchSodiumTerrain(String source, Identifier id, ShaderType type) {
		if (source == null || type != ShaderType.VERTEX || !ShaderPatcher.SODIUM_NAMESPACE.equals(id.getNamespace())
				|| !ShaderPatcher.TERRAIN_SHADER_PATH.equals(id.getPath())) {
			return source;
		}
		return Compat.patchVertexShader(source);
	}
}
