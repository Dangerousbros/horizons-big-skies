package horizons.ranges.mc.mixin.client;

import horizons.ranges.mc.RangesConfig;
import java.util.List;
import java.util.Optional;
import java.util.OptionalLong;
import java.nio.file.Path;
import net.minecraft.client.gui.screens.worldselection.WorldCreationContext;
import net.minecraft.client.gui.screens.worldselection.WorldCreationUiState;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.levelgen.presets.WorldPreset;
import net.minecraft.world.level.levelgen.presets.WorldPresets;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Create World starts on Ranges (Q12): where the screen opens on vanilla's Default, Ranges' preset is selected instead,
 * its dimensions and all, unless {@code config/ranges.properties} says {@code default-world-type=vanilla}. A world
 * whose type the player picks, or one being re-created, is left as it is.
 */
@Mixin(WorldCreationUiState.class)
abstract class CreateWorldDefaultMixin {
    @Shadow
    public abstract WorldCreationUiState.WorldTypeEntry getWorldType();

    @Shadow
    public abstract List<WorldCreationUiState.WorldTypeEntry> getNormalPresetList();

    @Shadow
    public abstract void setWorldType(WorldCreationUiState.WorldTypeEntry entry);

    @Inject(method = "<init>", at = @At("TAIL"))
    private void ranges$defaultToRanges(Path savesFolder, WorldCreationContext settings,
            Optional<ResourceKey<WorldPreset>> preset, OptionalLong seed, CallbackInfo ci) {
        if (!RangesConfig.rangesByDefault() || !preset.equals(Optional.of(WorldPresets.NORMAL))) return;
        ResourceKey<WorldPreset> ranges = ResourceKey.create(WorldPresets.NORMAL.registryKey(), Identifier.fromNamespaceAndPath("ranges", "ranges"));
        for (WorldCreationUiState.WorldTypeEntry e : getNormalPresetList()) {
            if (e.preset() != null && e.preset().is(ranges)) {
                setWorldType(e);
                return;
            }
        }
    }
}
