package horizons.ranges.mc;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.builder.LiteralArgumentBuilder;
import com.mojang.brigadier.context.CommandContext;
import horizons.ranges.map.Locate;
import horizons.ranges.map.World;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.minecraft.ChatFormatting;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.arguments.coordinates.BlockPosArgument;
import net.minecraft.commands.arguments.coordinates.ColumnPosArgument;
import net.minecraft.core.BlockPos;
import net.minecraft.network.chat.ClickEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.ComponentUtils;
import net.minecraft.network.chat.HoverEvent;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.tags.FluidTags;
import net.minecraft.util.Mth;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunk;

import static net.minecraft.commands.Commands.argument;
import static net.minecraft.commands.Commands.literal;

/**
 * {@code /ranges} (commands.rs and glue.rs {@code run}): {@code /ranges [status]} says whether this is a Ranges world;
 * {@code /ranges river <pos>} or {@code <x> <z>} says where the water at that column runs (the map's watershed);
 * {@code /ranges locate <kind>} finds the nearest of Ranges' places that {@code /locate} can't (map/Locate).
 */
public final class Commands {
    private Commands() {}

    static void register() {
        CommandRegistrationCallback.EVENT.register((dispatcher, registries, selection) -> register(dispatcher));
    }

    static void register(CommandDispatcher<CommandSourceStack> d) {
        LiteralArgumentBuilder<CommandSourceStack> locate = literal("locate");
        // (a word each, so the game suggests them; 26.4 takes only its own argument types)
        for (Locate.Kind k : Locate.Kind.values()) locate.then(literal(k.word).executes(c -> locate(c, k)));
        d.register(literal("ranges")
                .executes(Commands::status)
                .then(literal("status").executes(Commands::status))
                .then(locate.requires(net.minecraft.commands.Commands.hasPermission(net.minecraft.commands.CommandPermissionLevels.LEVEL_GAMEMASTERS)))
                .then(literal("river")
                        // (26.4 takes only its own argument types: a column is x z, ~ allowed; a block position works too)
                        .executes(c -> {
                            BlockPos p = BlockPos.containing(c.getSource().getPosition());
                            return river(c, p.getX(), p.getZ());
                        })
                        .then(argument("pos", BlockPosArgument.blockPos())
                                .executes(c -> {
                                    BlockPos p = BlockPosArgument.getBlockPos(c, "pos");
                                    return river(c, p.getX(), p.getZ());
                                }))
                        .then(argument("column", ColumnPosArgument.columnPos())
                                .executes(c -> {
                                    var p = ColumnPosArgument.getColumnPos(c, "column");
                                    return river(c, p.x(), p.z());
                                }))));
    }

    private static World world(CommandSourceStack source) {
        ServerLevel overworld = source.getServer().overworld();
        return overworld != null && overworld.getChunkSource().getGenerator() instanceof RangesChunkGenerator g
                ? World.of(overworld.getSeed()) : null;
    }

    private static int status(CommandContext<CommandSourceStack> c) {
        String here = world(c.getSource()) != null ? "a Ranges world" : "not a Ranges world";
        String next = RangesConfig.rangesByDefault() ? "Ranges" : "vanilla Default";
        c.getSource().sendSuccess(() -> Component.literal("Ranges: this is " + here + "; Create World starts on " + next
                + " (config/ranges.properties)."), false);
        return 1;
    }

    private static int river(CommandContext<CommandSourceStack> c, int x, int z) {
        World w = world(c.getSource());
        if (w == null) {
            c.getSource().sendFailure(Component.literal("Ranges: this is not a Ranges world."));
            return 0;
        }
        String answer = "Ranges: at " + x + " " + z + ": " + w.watershed(x, z) + ".";
        RangesMod.LOG.info("[mod ranges] {}", answer);
        c.getSource().sendSuccess(() -> Component.literal(answer), false);
        return 1;
    }

    // ---- /ranges locate ---------------------------------------------------------------------------------------------------

    /**
     * The searches' own thread: one at a time, at low priority, never the server thread. A search builds any map tile it
     * needs there (a second or two each, and only where no player has been), and the answer is handed back to the
     * server thread.
     */
    private static final ExecutorService SEARCH = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "Ranges locate");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY + 1);
        return t;
    });

    private static int locate(CommandContext<CommandSourceStack> c, Locate.Kind kind) {
        CommandSourceStack source = c.getSource();
        World w = world(source);
        if (w == null) {
            source.sendFailure(Component.literal("Ranges: this is not a Ranges world."));
            return 0;
        }
        if (source.getLevel() != source.getServer().overworld()) {
            source.sendFailure(Component.literal("Ranges: its places are in the overworld."));
            return 0;
        }
        BlockPos from = BlockPos.containing(source.getPosition());
        search(source.getServer(), w, kind, from, Locate.RADIUS, found -> answer(source, kind, from, found));
        return 1;
    }

    /** A search's answer: the place found (where to stand, settled on the real blocks if its chunk is loaded) or null. */
    record Answer(Locate.Found found, int x, int y, int z, long millis) {}

    /**
     * Looks for the nearest {@code kind} round {@code from} on the search thread and hands the answer to {@code then}
     * on the server thread.
     */
    static void search(MinecraftServer server, World w, Locate.Kind kind, BlockPos from, int radius, Consumer<Answer> then) {
        SEARCH.execute(() -> {
            long t0 = System.nanoTime();
            Locate.Found f = null;
            try {
                f = Locate.find(w, kind, from.getX(), from.getZ(), radius);
            } catch (RuntimeException e) {
                RangesMod.LOG.error("[mod ranges] locate {}: {}", kind.word, e.toString(), e);
            }
            long ms = (System.nanoTime() - t0) / 1_000_000L;
            Locate.Found found = f;
            server.execute(() -> {
                if (found == null) {
                    then.accept(new Answer(null, 0, 0, 0, ms));
                    return;
                }
                int y = settle(server.overworld(), found);
                then.accept(new Answer(found, found.x(), y, found.z(), ms));
            });
        });
    }

    private static void answer(CommandSourceStack source, Locate.Kind kind, BlockPos from, Answer a) {
        RangesMod.LOG.info("[mod ranges] Locating {} took {} ms", kind.word, a.millis());
        if (a.found() == null) {
            source.sendFailure(Component.literal("Could not find a " + kind.label + " within " + Locate.RADIUS + " blocks"));
            return;
        }
        int x = a.x(), y = a.y(), z = a.z();
        int distance = Mth.floor(Math.hypot(x - from.getX(), z - from.getZ()));
        // (vanilla's LocateCommand: green bracketed coordinates that suggest a teleport, with its tooltip)
        Component coordinates = ComponentUtils.wrapInSquareBrackets(Component.translatable("chat.coordinates", x, y, z))
                .withStyle(s -> s.withColor(ChatFormatting.GREEN)
                        .withClickEvent(new ClickEvent.SuggestCommand("/tp @s " + x + " " + y + " " + z))
                        .withHoverEvent(new HoverEvent.ShowText(Component.translatable("chat.coordinates.tooltip"))));
        String what = a.found().what().isEmpty() ? "" : ": " + a.found().what();
        source.sendSuccess(() -> Component.literal("The nearest " + kind.label + " is at ").append(coordinates)
                .append(" (" + distance + " blocks away)" + what), false);
    }

    /**
     * The height to stand at: the found one, or where its chunk is loaded the nearest within 24 blocks over or under it whose
     * block and the one over it are open (air, a plant, a fluid) over solid ground or a fluid. Reads only a loaded chunk.
     */
    static int settle(ServerLevel level, Locate.Found f) {
        LevelChunk chunk = level.getChunkSource().getChunkNow(f.x() >> 4, f.z() >> 4);
        if (chunk == null) return f.y();
        BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
        // (24 blocks each way: a geothermal site's ground, or a slope's under the detail, may lie off the map's)
        for (int d = 0; d <= 24; d++)
            for (int y : d == 0 ? new int[] {f.y()} : new int[] {f.y() + d, f.y() - d}) {
                if (y <= level.getMinY() || y + 1 > level.getMaxY()) continue;
                BlockState feet = chunk.getBlockState(p.set(f.x(), y, f.z()));
                BlockState head = chunk.getBlockState(p.set(f.x(), y + 1, f.z()));
                BlockState under = chunk.getBlockState(p.set(f.x(), y - 1, f.z()));
                if (open(feet) && open(head) && (under.isSolid() || under.getFluidState().is(FluidTags.WATER))) return y;
            }
        return f.y();
    }

    private static boolean open(BlockState s) {
        return !s.isSolid() && !s.getFluidState().is(FluidTags.LAVA);
    }
}
