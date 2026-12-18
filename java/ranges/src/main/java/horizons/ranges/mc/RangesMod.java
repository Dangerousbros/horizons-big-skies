package horizons.ranges.mc;

import net.fabricmc.api.ModInitializer;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Ranges on Fabric: registers the Continents generator and biome source as `ranges:ranges` (the world preset
 * `ranges:ranges` uses both). Nothing here touches a vanilla world: only a world made with the Ranges preset (or a
 * server with `level-type=ranges:ranges`) runs the map.
 */
public final class RangesMod implements ModInitializer {
    public static final String ID = "ranges";
    public static final Logger LOG = LoggerFactory.getLogger(ID);

    @Override
    public void onInitialize() {
        Registry.register(BuiltInRegistries.CHUNK_GENERATOR, Identifier.fromNamespaceAndPath(ID, "ranges"), RangesChunkGenerator.CODEC);
        Registry.register(BuiltInRegistries.BIOME_SOURCE, Identifier.fromNamespaceAndPath(ID, "ranges"), RangesBiomeSource.CODEC);
        // the map's fields to vanilla's density functions (ranges:continents/*), and the surface fields to the rule
        Registry.register(BuiltInRegistries.DENSITY_FUNCTION_TYPE, Identifier.fromNamespaceAndPath(ID, "continents"), MapDensity.CODEC);
        Registry.register(BuiltInRegistries.MATERIAL_CONDITION_TYPE, Identifier.fromNamespaceAndPath(ID, "field"), FieldCondition.CODEC);
        // the seed and generator to each joining client (Q3)
        Hello.register();
        Commands.register();
        // map tiles built ahead of the players (and round spawn as the server starts), on a pool of their own
        TileAhead.register();
        // the hand-over's renders (only with -Dranges.render=DIR: gradlew :ranges:runRender)
        Render.register();
        // the supports check (only with -Dranges.supportCheck=FILE: gradlew :ranges:supportCheck)
        SupportCheck.register();
        // Distant Horizons' far terrain from the map (Q8): only with DH installed; its API is compile-only
        if (net.fabricmc.loader.api.FabricLoader.getInstance().isModLoaded("distanthorizons")) horizons.ranges.mc.dh.DistantHorizons.register();
        LOG.info("[mod ranges] on: the Continents generator (world preset ranges:ranges) and the senses for Big Skies and Horizon Wilds");
    }
}
