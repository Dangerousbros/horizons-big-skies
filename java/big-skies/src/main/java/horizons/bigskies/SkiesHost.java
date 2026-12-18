package horizons.bigskies;

import horizons.bigskies.api.Weather;
import horizons.bigskies.world.BiomeClimate;
import horizons.bigskies.world.ColumnBlocks;
import horizons.bigskies.world.Heightmap;
import java.nio.file.Path;
import java.util.List;

/**
 * What {@link Skies} asks of the game: the Java side of Horizon's mod SDK as Big Skies used it
 * (skies/native/engine/horizon_sdk.rs: {@code game}, {@code world}, {@code chat}, {@code render}, {@code storage}).
 * The client glue implements it on Minecraft; a headless test can implement it on nothing.
 */
public interface SkiesHost {
    /** The player (game::get_player): where, which way, and in which dimension. */
    record Player(double x, double y, double z, float yaw, float pitch, String dimension) {}

    /** The clock (game::get_clock): the world's game time and day time in ticks. */
    record Clock(long gameTime, long dayTime) {}

    /** The world whose weather this is (game::get_world): its key and its folder for the sky, or null out of one. */
    record World(String key, Path dir) {}

    Player player();

    Clock clock();

    World world();

    /** A line in chat (chat::show). */
    void say(String text);

    /** Commands for the world's server (world::run_commands): vanilla's weather and clock, the world host's only. */
    void runCommands(List<String> commands);

    /** A sound played here (world::play_sound), at x y z. */
    void playSound(String event, double x, double y, double z, float volume, float pitch);

    /** Particles near the player (falls.rs: spray, mist and bubbles at a pool). */
    void particles(List<Falls.Particle> particles);

    /** world::read_columns: answered by {@link #pollColumns} a tick or two later. */
    void readColumns(int tag, int[] columns, Heightmap heightmap, int below, int above);

    List<ColumnBlocks> pollColumns();

    /** world::read_climate: answered by {@link #pollClimate} a tick or more later (the server reads a slice a tick). */
    void readClimate(int tag, int[] columns);

    List<BiomeClimate> pollClimate();

    /** The mod's own small store (storage::get / set): the player's settings. Null when there is none. */
    byte[] load(String name);

    void store(String name, byte[] bytes);

    /** The sky's pass: its data (render::set_data), parameters (render::set_params), on (set_post) or off (clear_post). */
    void setData(int[] words);

    void setParams(float[] params);

    void setPass(boolean on);

    /** What the game's own lighting is told of the sky (render::set_lighting; null: nothing). */
    default void setLighting(float[] lit) {}

    /** The weather here for Horizon Wilds (world::publish_weather; null: none). */
    void publishWeather(Weather weather);

    void warn(String text);
}
