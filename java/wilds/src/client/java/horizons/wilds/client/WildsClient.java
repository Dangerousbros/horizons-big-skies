package horizons.wilds.client;

import com.mojang.brigadier.arguments.FloatArgumentType;
import com.mojang.brigadier.arguments.StringArgumentType;
import com.mojang.brigadier.builder.LiteralArgumentBuilder;
import com.mojang.brigadier.context.CommandContext;
import com.mojang.logging.LogUtils;
import horizons.wilds.Wilds;
import horizons.wilds.Wind;
import horizons.wilds.audio.Bank;
import horizons.wilds.client.audio.ClientAudio;
import horizons.wilds.client.render.Render;
import horizons.wilds.client.render.View;
import horizons.wilds.client.render.WorldDrawn;
import horizons.wilds.scan.Scan;
import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;
import java.util.Properties;
import java.util.function.Consumer;
import java.util.function.Function;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.command.v2.ClientCommandRegistrationCallback;
import net.fabricmc.fabric.api.client.command.v2.ClientCommands;
import net.fabricmc.fabric.api.client.command.v2.FabricClientCommandSource;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import org.slf4j.Logger;

/**
 * Horizon Wilds on the client: the hooks lib.rs had on Horizon, around {@link Wilds} (the place, the tick and the
 * frame). Each client tick {@link Wilds#tick}; each frame, before Wilds' passes, {@link Wilds#frame} and its picture
 * handed to the renderer ({@link Render#fill}); the soundscape's synth played by the game's sound engine
 * ({@link ClientAudio}); the player's settings kept in {@code config/wilds.properties}; and the {@code /wilds}
 * commands, as lib.rs's {@code command} had them, with Java's own {@code /wilds wind ...} and {@code /wilds sound ...}.
 */
public final class WildsClient implements ClientModInitializer {
	private static final Logger LOG = LogUtils.getLogger();
	private static final Wilds WILDS = new Wilds();
	private static WildsHost host;
	private static long lastFrame;

	/** The mod's state (for the gametests). */
	public static Wilds wilds() {
		return WILDS;
	}

	/** The chunks the land scan holds (for the gametests). */
	public static int chunksRead() {
		return host == null ? 0 : host.land.chunks().size();
	}

	@Override
	public void onInitializeClient() {
		Compat.decide();
		host = new WildsHost(Minecraft.getInstance());
		WILDS.settings = load();
		Wind.setEnabled(WILDS.settings.wind);
		ClientAudio.init();
		horizons.wilds.client.render.DistantWater.init();
		ClientAudio.set(WILDS.synth);
		// (the tick's scene before ClientAudio's own tick at the end of it plays it)
		ClientTickEvents.START_CLIENT_TICK.register(WildsClient::tick);
		ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> leave());
		ClientLifecycleEvents.CLIENT_STOPPING.register(client -> {
			WILDS.rest();
			host.land.stop();
		});
		ClientCommandRegistrationCallback.EVENT.register((dispatcher, context) -> dispatcher.register(command()));
	}

	/** The world left: everything stopped and forgotten (lib.rs {@code client_level_unload}). */
	private static void leave() {
		WILDS.rest();
		WILDS.forget();
		Wind.unfollow();
	}

	private static void tick(Minecraft mc) {
		if (!host.sameLevel()) {
			leave();
		}
		if (mc.level == null) {
			WILDS.rest();
			return;
		}
		WILDS.tick(host);
	}

	/** Each frame, before Wilds' passes (from {@link WorldDrawn}): lib.rs {@code frame}, and the picture to the renderer. */
	public static void frame(View view) {
		long now = System.nanoTime();
		float elapsed = lastFrame == 0 ? 0.0f : (float) Math.min((now - lastFrame) / 1e9, 1.0);
		lastFrame = now;
		WILDS.frame(host, elapsed, new double[] {view.x(), view.y(), view.z()}, view.yaw(), view.pitch());
		Render.fill(WILDS.out);
	}

	/** A block in chunk x z was written to ({@code ClientLevelMixin}): read again by the land scan and the water's maps. */
	public static void blockChanged(int chunkX, int chunkZ) {
		if (host != null) {
			host.land.changed(chunkX, chunkZ);
		}
		WaterMaps.written(chunkX, chunkZ);
		horizons.wilds.client.slag.SlagMaps.written(chunkX, chunkZ);
	}

	// ---- the settings, in config/wilds.properties (Horizon kept them in its own settings) ----------------------------

	private static Path file() {
		return FabricLoader.getInstance().getConfigDir().resolve("wilds.properties");
	}

	private static Wilds.Settings load() {
		Properties p = new Properties();
		Path f = file();
		if (Files.exists(f)) {
			try (Reader r = Files.newBufferedReader(f)) {
				p.load(r);
			} catch (IOException e) {
				LOG.warn("[wilds] the settings could not be read from {}: {}", f, e.toString());
			}
		}
		return Wilds.Settings.load(p::getProperty);
	}

	private static void save(Wilds.Settings s) {
		Properties p = new Properties();
		s.save(p::setProperty);
		Path f = file();
		try {
			Files.createDirectories(f.getParent());
			try (Writer w = Files.newBufferedWriter(f)) {
				p.store(w, "Horizon Wilds: the player's settings (/wilds)");
			}
		} catch (IOException e) {
			LOG.warn("[wilds] the settings could not be saved to {}: {}", f, e.toString());
		}
	}

	/** Changes the settings by {@code change}, saves them if they changed, and says {@code answer} of them. */
	private static int set(CommandContext<FabricClientCommandSource> c, Consumer<Wilds.Settings> change, Function<Wilds.Settings, String> answer) {
		Wilds.Settings s = WILDS.settings.copy();
		change.accept(s);
		if (!s.equals(WILDS.settings)) {
			save(s);
			WILDS.settings = s;
			Wind.setEnabled(s.wind);
		}
		c.getSource().sendFeedback(Component.literal(answer.apply(s)));
		return 1;
	}

	/** Changes the settings from the commands and the tests (saved). */
	public static void settings(Consumer<Wilds.Settings> change) {
		Wilds.Settings s = WILDS.settings.copy();
		change.accept(s);
		if (!s.equals(WILDS.settings)) {
			WILDS.settings = s;
			Wind.setEnabled(s.wind);
		}
	}

	private static String onOff(boolean on) {
		return on ? "on" : "off";
	}

	/** A setting switched on or off: {@code /wilds <name> on|off}. */
	private static LiteralArgumentBuilder<FabricClientCommandSource> toggle(String name, String words, java.util.function.BiConsumer<Wilds.Settings, Boolean> put) {
		LiteralArgumentBuilder<FabricClientCommandSource> b = ClientCommands.literal(name);
		for (boolean on : new boolean[] {true, false}) {
			b.then(ClientCommands.literal(onOff(on)).executes(c -> set(c, s -> put.accept(s, on), s -> "Wilds " + words + " " + onOff(on))));
		}
		return b;
	}

	/**
	 * {@code /wilds}, {@code /wilds on|off|status}, {@code /wilds sound <0-100>}, {@code /wilds motes|undergrowth
	 * <0-200>}, {@code /wilds reach <16-96>}, {@code /wilds waves on|off|status}, {@code /wilds look on|off},
	 * {@code /wilds wind on|off}, {@code /wilds beach on|off} (lib.rs {@code command}); and Java's own
	 * {@code /wilds wind <degrees> <strength>|weather|status}, {@code /wilds sound play <name>|stop|status}.
	 */
	private static LiteralArgumentBuilder<FabricClientCommandSource> command() {
		LiteralArgumentBuilder<FabricClientCommandSource> root = ClientCommands.literal(Wilds.COMMAND);
		root.executes(c -> say(c, WILDS.status()));
		root.then(ClientCommands.literal("status").executes(c -> say(c, WILDS.status())));
		root.then(ClientCommands.literal("on").executes(c -> set(c, s -> s.on = true, s -> "Wilds on")));
		root.then(ClientCommands.literal("off").executes(c -> set(c, s -> s.on = false, s -> "Wilds off")));
		root.then(ClientCommands.literal("motes").then(ClientCommands.argument("percent", FloatArgumentType.floatArg()).executes(c -> {
			float p = FloatArgumentType.getFloat(c, "percent");
			return set(c, s -> s.motes = Math.clamp(p / 100.0f, 0.0f, 2.0f), s -> String.format(Locale.ROOT, "Wilds motes %.0f%%", s.motes * 100.0f));
		})));
		for (String word : new String[] {"undergrowth", "flora"}) {
			root.then(ClientCommands.literal(word).then(ClientCommands.argument("percent", FloatArgumentType.floatArg()).executes(c -> {
				float p = FloatArgumentType.getFloat(c, "percent");
				return set(c, s -> s.flora = Math.clamp(p / 100.0f, 0.0f, Scan.MAX_DENSITY),
						s -> String.format(Locale.ROOT, "Wilds undergrowth %.0f%%", s.flora * 100.0f));
			})));
		}
		root.then(ClientCommands.literal("reach").then(ClientCommands.argument("blocks", FloatArgumentType.floatArg()).executes(c -> {
			float p = FloatArgumentType.getFloat(c, "blocks");
			return set(c, s -> s.reach = Math.clamp(p, 16.0f, 96.0f),
					s -> String.format(Locale.ROOT, "Wilds undergrowth reach %.0f blocks", s.reach));
		})));
		root.then(toggle("waves", "waves", (s, on) -> s.waves = on).executes(c -> say(c, wavesStatus()))
				.then(ClientCommands.literal("status").executes(c -> say(c, wavesStatus()))));
		root.then(toggle("look", "water look", (s, on) -> s.look = on));
		root.then(toggle("beach", "beach finds", (s, on) -> s.beach = on));
		// the wind: lib.rs's on|off (the wind in plants), and Java's own: set by hand, back to the weather, its state
		root.then(toggle("wind", "wind in plants", (s, on) -> s.wind = on)
				.then(ClientCommands.argument("degrees", FloatArgumentType.floatArg())
						.then(ClientCommands.argument("strength", FloatArgumentType.floatArg(0.0f, 1.0f)).executes(c -> {
							float deg = FloatArgumentType.getFloat(c, "degrees");
							float s = FloatArgumentType.getFloat(c, "strength");
							Wind.set(deg, s);
							return say(c, "Wind set: toward " + deg + " degrees, strength " + s);
						})))
				.then(ClientCommands.literal("weather").executes(c -> {
					Wind.clear();
					return say(c, "Wind follows the weather");
				}))
				.then(ClientCommands.literal("status").executes(c -> say(c, "Wilds wind: " + Compat.describe() + "; " + Wind.air()))));
		// the sound: lib.rs's loudness, and Java's own trial of one recording
		LiteralArgumentBuilder<FabricClientCommandSource> sound = ClientCommands.literal("sound");
		sound.then(ClientCommands.argument("percent", FloatArgumentType.floatArg()).executes(c -> {
			float p = FloatArgumentType.getFloat(c, "percent");
			return set(c, s -> s.volume = Math.clamp(p / 100.0f, 0.0f, 1.0f), s -> String.format(Locale.ROOT, "Wilds sound %.0f%%", s.volume * 100.0f));
		}));
		sound.then(ClientCommands.literal("louder").executes(c -> set(c, s -> s.volume = Wilds.stepSound(s.volume, 1.0f),
				s -> String.format(Locale.ROOT, "Wilds sound %.0f%%", s.volume * 100.0f))));
		sound.then(ClientCommands.literal("quieter").executes(c -> set(c, s -> s.volume = Wilds.stepSound(s.volume, -1.0f),
				s -> String.format(Locale.ROOT, "Wilds sound %.0f%%", s.volume * 100.0f))));
		sound.then(ClientCommands.literal("play").then(ClientCommands.argument("name", StringArgumentType.word())
				.suggests((c, b) -> {
					for (Bank.Clip clip : Bank.ready().clips) {
						b.suggest(clip.name);
					}
					return b.buildFuture();
				})
				.executes(c -> {
					String name = StringArgumentType.getString(c, "name");
					Integer id = Bank.ready().find(name);
					if (id == null) {
						c.getSource().sendError(Component.literal("No Wilds sound called " + name));
						return 0;
					}
					ClientAudio.set(new ClientAudio.Trial(Bank.ready().clips[id]));
					return say(c, "Wilds plays " + name + " on its own");
				})));
		sound.then(ClientCommands.literal("stop").executes(c -> {
			ClientAudio.set(WILDS.synth);
			return say(c, "Wilds' trial sound stopped: the soundscape plays");
		}));
		sound.then(ClientCommands.literal("status").executes(c -> say(c, String.format(Locale.ROOT, "Wilds sound %.0f%%: %d voices",
				WILDS.settings.volume * 100.0f, ClientAudio.voices().count()))));
		root.then(sound);
		return root;
	}

	private static int say(CommandContext<FabricClientCommandSource> c, String answer) {
		c.getSource().sendFeedback(Component.literal(answer));
		return 1;
	}

	/** {@code /wilds waves status}: each step from the land to the picture (lib.rs {@code waves_status}), also logged. */
	private static String wavesStatus() {
		Render.Frame f = Render.FRAME;
		String why = Render.wavesNotDrawn(f);
		String drawing = String.format(Locale.ROOT, "passes %s; %s; %d frames drawn", WorldDrawn.broken() ? "FAILED (off for this session)" : "running",
				why == null ? "drawn last frame" : "not drawn last frame: " + why, WorldDrawn.frames());
		String full = WILDS.wavesStatus(host, WaterMaps.status(WILDS.out.player, chunksRead()), drawing);
		LOG.info("[wilds] {}", full);
		return full;
	}
}
