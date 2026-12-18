/**
 * The face Ranges shows the other mods of the pack (docs/modpack-synergy.md): what the Continents map says round a
 * place, for Big Skies' weather and Horizon Wilds' ambience. The Java side of `ranges/native/api/src/lib.rs` and the
 * types of `ranges/native/continents/senses.rs` it re-exports.
 *
 * <p><b>How another mod uses it.</b> Depend on Ranges at compile time only (Gradle {@code compileOnly
 * project(':ranges')}) and list {@code "ranges"} under {@code "suggests"} in {@code fabric.mod.json}, so the mod still
 * loads without Ranges. Touch these classes only from a class of your own that is loaded after
 * {@code FabricLoader.getInstance().isModLoaded("ranges")} said yes (see {@code horizons.bigskies.land.Land} and
 * {@code horizons.wilds.land.Land} for the pattern). Without Ranges a mod degrades: Big Skies keeps the biomes' climate,
 * Wilds reads the blocks round the player.
 *
 * <p><b>Nothing here blocks</b> (as in Rust): the map is read on a thread of its own, and each call hands back the
 * newest answer there is, asking for a newer one when the place has moved. That thread never competes with the game's
 * world generation: it runs at low priority, builds no tile of the map and waits for none (a tile takes seconds and
 * half the cores to build), but reads only the tiles the game has built already for its own terrain. What lies on a
 * tile not built yet is left unread (a grid's cell empty, the senses not yet) and asked again a few seconds on.
 * Everything is the client's: the Continents world it plays (its server sends the seed).
 *
 * <p>Status: {@link horizons.ranges.api.StubRanges} answers until Ranges knows it plays a Ranges world; then
 * {@link horizons.ranges.api.MapRanges#start(long)} puts the real reader in its place (the port of lib.rs's reader,
 * over {@code horizons.ranges.map.Senses}, the port of senses.rs).
 */
package horizons.ranges.api;
