/**
 * The face Big Skies shows the other mods of the pack (skies/native/api/src/lib.rs, docs/modpack-synergy.md): the
 * weather where the player is, as the sky has it (the wind, what falls, the storm, the fog, the thunder lately heard),
 * for Horizon Wilds' soundscape and wind.
 *
 * <p>A mod that wants it depends on Big Skies at compile time only ({@code compileOnly project(':big-skies')}), lists
 * {@code "big_skies"} under {@code "suggests"} in {@code fabric.mod.json}, and touches these classes only from a class
 * of its own loaded after {@code FabricLoader.getInstance().isModLoaded("big_skies")} (see
 * {@code horizons.wilds.land.Sky}). Without Big Skies, Wilds runs its own wind and reads vanilla's weather.
 *
 * <p>Status: interfaces, data types and a stub only.
 */
package horizons.bigskies.api;
