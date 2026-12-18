package horizons.bigskies.server;

import net.minecraft.commands.arguments.StringArgument;
import horizons.bigskies.BigSkiesMod;
import java.util.Set;
import java.util.concurrent.ConcurrentLinkedQueue;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.minecraft.ChatFormatting;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.network.chat.Component;
import net.minecraft.server.permissions.Permissions;

/**
 * {@code /skies} reaching the server through its command tree: the console, a command block, a function (glue.rs
 * {@code command} and {@code perform_command} on the server's side). As on Horizon the sky is the host's own game's:
 * the line is queued here and the host's window runs it on its next tick (glue.rs {@code SERVER_COMMANDS}); the words
 * that change the weather, the sky or the clock are an operator's (the console is one). A player's own {@code /skies}
 * never gets here: their game runs it first, as a client command, on their own sky.
 */
public final class SkiesConsole {
    /** The words of {@code /skies} that change the world's weather, its sky or its clock: an operator's only. */
    public static final Set<String> FOR_OPS = Set.of("storm", "shower", "front", "overcast", "fair", "deck", "clear", "weather",
            "mood", "day", "wind", "speed", "timelapse", "dawn", "fog", "aurora", "rainbow", "bolt", "sync", "reset");
    /** The lines heard, the words after {@code /}, for the host's window to run (glue.rs SERVER_COMMANDS). */
    public static final ConcurrentLinkedQueue<String> HEARD = new ConcurrentLinkedQueue<>();

    private SkiesConsole() {}

    /** Whether {@code /skies <args>} is an operator's. */
    public static boolean forOps(String args) {
        String[] w = args.trim().split("\\s+");
        return w.length > 0 && FOR_OPS.contains(w[0]);
    }

    public static void register() {
        CommandRegistrationCallback.EVENT.register((dispatcher, registry, selection) -> dispatcher.register(Commands.literal("skies")
                .executes(c -> heard(c.getSource(), ""))
                .then(Commands.argument("args", StringArgument.greedyString())
                        .executes(c -> heard(c.getSource(), StringArgument.getString(c, "args"))))));
    }

    private static int heard(CommandSourceStack source, String args) {
        String line = args.isBlank() ? "skies" : "skies " + args.trim();
        if (forOps(args) && !source.permissions().hasPermission(Permissions.COMMANDS_GAMEMASTER)) {
            BigSkiesMod.LOG.info("[mod big_skies] /{} refused: not an operator", line);
            source.sendFailure(Component.literal("Only an operator can change the weather or the clock (in a single player world, turn cheats on)"));
            return 0;
        }
        if (source.getServer().isDedicatedServer()) {
            // no window here: the sky is each player's own game's (Horizon's server queues it and nothing runs it)
            source.sendFailure(Component.literal("The sky is drawn by each player's own game: type /skies there").withStyle(ChatFormatting.GRAY));
            return 0;
        }
        HEARD.add(line);
        return 1;
    }
}
