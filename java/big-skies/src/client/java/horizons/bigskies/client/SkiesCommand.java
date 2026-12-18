package horizons.bigskies.client;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.arguments.StringArgumentType;
import com.mojang.brigadier.suggestion.Suggestions;
import com.mojang.brigadier.suggestion.SuggestionsBuilder;
import horizons.bigskies.Skies;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import net.fabricmc.fabric.api.client.command.v2.ClientCommands;
import net.fabricmc.fabric.api.client.command.v2.FabricClientCommandSource;
import net.minecraft.ChatFormatting;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.network.chat.Component;
import net.minecraft.server.permissions.Permissions;

/**
 * {@code /skies}: the sky's commands (skies/native/commands.rs and glue.rs {@code command}). Each player runs their own
 * sky (Q7), so it is a client command, run by the window as Horizon's was; the words that change the world's weather,
 * its sky or its clock are an operator's (OPS_LEVEL 2, as vanilla's {@code /weather} and {@code /time}; in a single
 * player world, with cheats on).
 */
public final class SkiesCommand {
    private SkiesCommand() {}

    static final String[] KM = {"4", "8", "16", "30", "45"};
    static final String[] WIND_FROM = {"north", "east", "south", "west", "n", "e", "s", "w"};
    static final String[] METRES_PER_SECOND = {"0", "4", "8", "12", "20", "30", "40"};
    static final String[] SPEED = {"0", "1", "2", "5", "10", "20", "60"};
    static final String[] BOLT_METRES = {"100", "500", "1000", "2000", "5000", "10000", "30000"};
    static final String[] STORM_FORMS = {"cell", "cluster", "line", "pulse"};
    static final String[] WEATHER = {"auto", "clear", "fair", "showery", "thundery", "overcast", "rainy"};
    static final String[] QUALITY = {"low", "medium", "high"};
    static final String[] PLACED = {"shower", "front", "overcast", "fair"};
    static final String[] PLAIN = {"status", "clear", "dawn", "fog", "aurora", "rainbow", "falls", "on", "off", "reset"};
    /** Whether {@code /skies <args>} is an operator's (the words in SkiesConsole.FOR_OPS). */
    static boolean forOps(String args) {
        return horizons.bigskies.server.SkiesConsole.forOps(args);
    }

    /** commands.rs {@code usages}: every usage, the words after {@code skies}, for completion. */
    static List<String> usages() {
        List<String> out = new ArrayList<>();
        out.addAll(List.of(PLAIN));
        distance(out, "storm");
        for (String form : STORM_FORMS) {
            distance(out, "storm " + form);
        }
        for (String kind : PLACED) {
            distance(out, kind);
        }
        for (String w : WEATHER) {
            out.add("weather " + w);
        }
        out.add("wind auto");
        for (String from : WIND_FROM) {
            out.add("wind " + from);
            numbers(out, "wind " + from, METRES_PER_SECOND);
        }
        numbers(out, "speed", SPEED);
        out.add("bolt");
        numbers(out, "bolt", BOLT_METRES);
        out.add("sync on");
        out.add("sync off");
        for (String q : QUALITY) {
            out.add("quality " + q);
        }
        return out;
    }

    private static void numbers(List<String> out, String base, String[] values) {
        for (String v : values) {
            out.add(base + " " + v);
        }
    }

    private static void distance(List<String> out, String base) {
        out.add(base);
        out.add(base + " here");
        numbers(out, base, KM);
    }

    static final List<String> USAGES = usages();

    public static void register(CommandDispatcher<FabricClientCommandSource> d) {
        d.register(ClientCommands.literal("skies")
                .executes(c -> run(c.getSource(), ""))
                .then(ClientCommands.argument("args", StringArgumentType.greedyString())
                        .suggests((c, b) -> suggest(b))
                        .executes(c -> run(c.getSource(), StringArgumentType.getString(c, "args")))));
    }

    /** The next word of each usage that starts with what is typed. */
    static CompletableFuture<Suggestions> suggest(SuggestionsBuilder b) {
        String typed = b.getRemaining();
        int cut = typed.lastIndexOf(' ') + 1;
        String done = typed.substring(0, cut), part = typed.substring(cut);
        Set<String> next = new LinkedHashSet<>();
        for (String u : USAGES) {
            if (!u.startsWith(done)) {
                continue;
            }
            String rest = u.substring(done.length());
            String word = rest.split(" ", 2)[0];
            if (!word.isEmpty() && word.startsWith(part)) {
                next.add(word);
            }
        }
        SuggestionsBuilder at = b.createOffset(b.getStart() + cut);
        next.forEach(at::suggest);
        return at.buildFuture();
    }

    static int run(FabricClientCommandSource source, String args) {
        SkiesGlue glue = SkiesGlue.get();
        if (glue == null) {
            return 0;
        }
        LocalPlayer p = source.getPlayer();
        if (forOps(args) && (p == null || !p.permissions().hasPermission(Permissions.COMMANDS_GAMEMASTER))) {
            source.sendError(Component.literal(
                    "Only an operator can change the weather or the clock (in a single player world, turn cheats on)"));
            return 0;
        }
        try {
            Optional<String> said = glue.skies.command(args);
            said.ifPresent(t -> SkiesGlue.chat(Component.literal(t)));
            return 1;
        } catch (Skies.CommandError e) {
            SkiesGlue.chat(Component.literal(e.getMessage()).withStyle(ChatFormatting.RED));
            return 0;
        }
    }
}
