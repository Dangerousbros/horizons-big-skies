package horizons.bigskies.client;

import horizons.bigskies.Skies;
import horizons.bigskies.SkiesSettings;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.ChatFormatting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.server.permissions.Permissions;

/**
 * The sky's settings page (glue.rs {@code settings} and {@code settings_click}; on Horizon a page of Options > Mods).
 * Fabric has no mods page of its own, so a "Big Skies..." button on vanilla's Options screen opens it. Seven buttons,
 * labelled with what the mod holds now; a click runs the command it stands for, as a player would type it.
 */
public final class SkiesScreen extends Screen {
    /** The wind the buttons remember while it follows the weather. */
    private static final SkiesSettings.Held HELD = new SkiesSettings.Held();
    private final Screen parent;
    private final List<Button> buttons = new ArrayList<>();

    public SkiesScreen(Screen parent) {
        super(Component.literal("Big Skies"));
        this.parent = parent;
    }

    /** The button on vanilla's Options screen. */
    public static void register() {
        ScreenEvents.AFTER_INIT.register((mc, screen, w, h) -> {
            if (screen instanceof OptionsScreen) {
                Screens.getWidgets(screen).add(Button.builder(Component.literal("Big Skies..."),
                        b -> mc.gui.setScreen(new SkiesScreen(screen))).bounds(5, 5, 90, 20).build());
            }
        });
    }

    /** What the mod says its settings are ({@code /skies state}), or null while it isn't running. */
    static SkiesSettings.State state() {
        SkiesGlue g = SkiesGlue.get();
        if (g == null) {
            return null;
        }
        return g.skies.command("state").map(SkiesSettings.State::parse).orElse(null);
    }

    @Override
    protected void init() {
        buttons.clear();
        SkiesSettings.State s = state();
        List<String> labels = s == null ? List.of() : SkiesSettings.labels(s, HELD);
        int x = width / 2 - 155, y = 40;
        for (int i = 0; i < labels.size(); i++) {
            int k = i;
            Button b = Button.builder(Component.literal(labels.get(i)), btn -> click(k))
                    .bounds(x + (i % 2) * 160, y + (i / 2) * 24, 150, 20).build();
            buttons.add(addRenderableWidget(b));
        }
        addRenderableWidget(Button.builder(CommonComponents.GUI_DONE, b -> onClose()).bounds(width / 2 - 100, height - 28, 200, 20).build());
    }

    private void click(int button) {
        SkiesSettings.State s = state();
        if (s == null) {
            return;
        }
        String line = SkiesSettings.click(s, HELD, button);
        if (line == null) {
            return;
        }
        var p = Minecraft.getInstance().player;
        if (SkiesCommand.forOps(line) && p != null && !p.permissions().hasPermission(Permissions.COMMANDS_GAMEMASTER)) {
            SkiesGlue.chat(Component.literal(
                    "Only an operator can change the weather or the clock (in a single player world, turn cheats on)").withStyle(ChatFormatting.RED));
            return;
        }
        try {
            SkiesGlue.get().skies.command(line);
        } catch (Skies.CommandError e) {
            SkiesGlue.get().warn("settings button " + button + " (" + line + "): " + e.getMessage());
        }
        // the labels read back from the mod
        List<String> labels = SkiesSettings.labels(state(), HELD);
        for (int i = 0; i < buttons.size() && i < labels.size(); i++) {
            buttons.get(i).setMessage(Component.literal(labels.get(i)));
        }
    }

    @Override
    public void onClose() {
        minecraft.gui.setScreen(parent);
    }
}
