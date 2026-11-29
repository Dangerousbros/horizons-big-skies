# Commands and settings: Ranges, Big Skies, Rivers

What each mod's chat commands are, which of them should be in-game settings (a recommendation: nothing here is
implemented, you choose), how Horizon's mod API offers settings, and how the commands now complete in the chat box.
Horizon Wilds is out of scope except as the model for settings. Official Horizon Nightly fdc87ae only; the pinned
source is read, never edited.

## 1. Inventory

Every command is one tree in the server's command list (`register_commands`): `/skies`, `/rivers`, `/ranges`.
The window's `command` hook (Skies, Rivers) or the server's `perform_command` hook (Ranges) runs them. "Kept"
says whether the value survives a restart.

### Big Skies: `/skies` (`skies/mod/src/lib.rs` `command`)

| Command | Arguments | What it does | Kind | Kept |
| --- | --- | --- | --- | --- |
| `/skies`, `/skies status` (alias `forecast`) | none | Says the weather round you, the regimes of today and tomorrow, the systems near. | one-off query | n/a |
| `/skies storm [cell\|cluster\|line\|pulse] [here\|<km>]` | form, 0 to 45 km (default 16, `here` is 0) | Summons a thunderstorm of that form that far from you. | debug/test action | systems are saved with the sky |
| `/skies shower\|front\|overcast\|fair [here\|<km>]` (alias `deck` for overcast) | 0 to 45 km (default 8; 30 for front and overcast) | Summons that system. | debug/test action | as above |
| `/skies clear` | none | Removes every system but fair-weather cumulus and holds the weather at clear. | one-off action that also sets the weather below | yes (the held weather) |
| `/skies weather auto\|clear\|fair\|showery\|thundery\|overcast\|rainy` (aliases `mood`, `day`; `calm`, `mixed`, `stormy` and others too) | the day's character | Holds every day at that weather, or `auto` lets the days run on. Systems come and go to match. | persistent preference | yes |
| `/skies wind auto` or `/skies wind <from> [<m/s>]` | `from`: n, e, s, w, north, east, south, west or degrees (0 east, 90 south, 180 west, 270 north); speed 0 to 40 m/s (default 8) | Holds the wind from that direction at that speed; `auto` follows the weather. | persistent preference | yes |
| `/skies speed <times>` (alias `timelapse`) | 0 to 60 (default 1) | How fast the weather runs against the clock. 0 freezes it. | persistent preference | yes |
| `/skies sync on\|off` | on, off | Whether vanilla's `/weather` state follows the sky over you. | persistent preference | yes |
| `/skies quality low\|medium\|high` | three levels (default medium) | The sky pass's cost. | persistent preference | yes |
| `/skies on`, `/skies off` | none | Pauses or resumes the mod's sky and weather (vanilla's is left as it is). | session switch (Options > Mods' own switch does the lasting version) | no |
| `/skies dawn` | none | Sets the clock to just before dawn on a foggy morning. Changes the world's time. | debug/test action | no |
| `/skies fog` | none | The coming morning is foggy. | debug/test action | no |
| `/skies aurora` | none | The northern lights tonight, or the coming night's. | debug/test action | no |
| `/skies rainbow` | none | A rainbow now, if the sun is low enough behind you. | debug/test action | no |
| `/skies bolt [<m>]` | 20 to 30000 m (default 2000) | A lightning strike where you look, with its thunder. | debug/test action | no |
| `/skies falls` (alias `waterfalls`) | none | Lists the waterfalls within about 140 blocks. | one-off query | n/a |
| `/skies reset` | none | A fresh sky: the systems are made again. | one-off action | the new systems are |

### Rivers: `/rivers` (`rivers/mod/src/lib.rs` `command`)

| Command | Arguments | What it does | Kind | Kept |
| --- | --- | --- | --- | --- |
| `/rivers`, `/rivers status` (alias `here`) | none | Says which way the river runs where you stand, how fast (strength included) and how far the sea is, or that the water is still or absent. | one-off query | n/a |
| `/rivers on`, `/rivers off` | none | Turns the current on or off. | session switch (the mod's Options > Mods switch is the lasting one) | no |
| `/rivers strength <0-3>` | 0 to 3, decimals allowed (1 is the river's own speed) | How hard the current pushes. | persistent preference | **no**: it is back to 1 at the next launch |
| `/rivers stats` | none | Ticks the current carried you this session, and where its data came from. | debug | n/a |

### Ranges: `/ranges` (`ranges/native/glue.rs` `run`)

| Command | Arguments | What it does | Kind | Kept |
| --- | --- | --- | --- | --- |
| `/ranges`, `/ranges status` | none | Says whether this world is a Continents world, and what new Default worlds will be. | one-off query | n/a |
| `/ranges new continents\|vanilla` | two kinds | Makes new worlds of the Default type Continents (or vanilla) worlds. Worlds made before keep their own. | persistent preference | yes (`ranges.txt` in the game home) |
| `/ranges river <x> <z>`, `/ranges river <x> <y> <z>` | whole numbers, or `~` and `~offset` for where you stand | Says which river or watershed the column belongs to. The height is read for its form and left out. | debug/test query | n/a |

No command of the three takes a player, an item or a block.

## 2. Which could be settings

### How Horizon offers settings to native mods (Nightly fdc87ae)

Wilds' screen is Options > Mods > Horizon Wilds. It is not a screen Wilds draws: Horizon draws a page of **buttons**
for each native mod and asks the mod for their labels. Three hooks carry it (native-hooks.json, and
`game/native_hooks.rs` `list_native_mods`, `native_settings_event`, `native_settings_refresh` in the pinned source):

- `mods` (`native_mods`): the mod's row on Options > Mods (id, title, description, optional keys). All three mods
  already have it.
- `settings` (`native_settings(mod_id, &mut buttons)`): push one label (a `String`) per button when `mod_id` is
  yours. Asked each time the page opens and again after every click.
- `settings_click` (`native_settings_click(mod_id, button)`): button number `button` was clicked. Change the value,
  save it. The page asks `settings` again, so the label shows the new value.
- A mod keeps what it chooses with `native_setting(mod_id, key)` and `native_set_setting(mod_id, key, value)` (one
  text file per key in `horizon-mods/.horizon-mod-data/<id>/`), or in a `config/<id>-<kind>.toml` of its own
  (API 397, `native_register_configs`: loaded on start, reloaded when the file changes).

Wilds is a *trait* mod, so it implements the same two hooks as methods (`settings(&self, host, event)` and
`settings_click`, `horizon-wilds/mod/api/src/lib.rs`), reads its values with `host.setting(ID, key)` and writes them
with `host.set_setting`. Its buttons are **cycle buttons**: the label carries the value (`Sound: 70%`), a click steps
to the next preset and wraps (volume goes up a tenth at a time, then back to 0; motes and undergrowth step through
none, as made and twice that; reach through 32, 48, 64, 80; the shimmer toggles). It kept `/wilds` commands beside
them, for exact values.

**What the page can and cannot be:** a list of labelled buttons, in order. No slider, no toggle widget, no dropdown, no
text box, no tooltip, no range checking by the page. A "slider" is a cycle button over presets; a "dropdown" is a
cycle button over its options; a "toggle" is a two-state cycle. The labels are plain strings (translate them
yourself if you want).

### How the three mods would do the same

The three are native *mixin* mods, so each adds two injections to its `native/horizon-mixin.toml`, in the same style
as `register_commands`, with a helper file each in `native/hooks/` (the build picks the folder up) and a function in
`glue.rs`:

```toml
[[injection]]
id = "settings"
hook = "settings"
hook_version = 1
kind = "HEAD"
helper = "settings.rs"
bindings = [
  { name = "game", ty = "&mut crate::game::Game<'_>", value = "&mut *self" },
  { name = "mod_id", ty = "&str", value = "mod_id" },
  { name = "buttons", ty = "&mut Vec<String>", value = "&mut *buttons" },
]

[[injection]]
id = "settings_click"
hook = "settings_click"
hook_version = 1
kind = "HEAD"
helper = "settings_click.rs"
bindings = [
  { name = "game", ty = "&mut crate::game::Game<'_>", value = "&mut *self" },
  { name = "mod_id", ty = "&str", value = "mod_id" },
  { name = "button", ty = "usize", value = "button" },
]
```

and in `glue.rs` two functions that return at once unless `mod_id == ID`: `settings` pushes the labels, `settings_click`
steps button `button`'s value and saves it. The window is the side that asks (Options is the window's), and the
mods' state is already the window's: Skies' and Rivers' engines run in the window's `Game`, so a click can run the
command it replaces (`run_command(game, "skies speed 5")`, which also saves, as the chat does) and a label can read
the mod's state. Two small additions in the mods' own code would be needed, not in the engine: a getter for the value
a label shows (Skies' `weather`, `wind`, `speed`, `sync`, `quality`; Rivers' `strength`), and for Rivers a saved
strength (it is not kept today). Ranges' value is `ranges.txt`, which the glue already reads and writes
(`new_worlds()`, `config()`), so its button needs nothing more. Each injection is independent of the others, so this
can be done mod by mod.

### Recommendation

| Command | Setting? | Type and values | Why |
| --- | --- | --- | --- |
| `/skies weather …` | **Yes** | Cycle: Automatic, Clear, Fair, Showery, Thundery, Overcast, Rainy. Default Automatic. | It is a standing choice (kept across restarts), and a list of seven fits a cycle button. |
| `/skies wind …` | **Yes, as two buttons** | Wind: Automatic or Held. Direction: North, North-east, East, … North-west (8 steps; the command keeps any degrees). Speed: 0, 5, 10, 20, 30, 40 m/s (default 8). | A persistent choice; the direction and speed are separate values. |
| `/skies speed` | **Yes** | Cycle: 0 (frozen), 0.5x, 1x (default), 2x, 5x, 10x, 20x, 60x. | A standing preference (it is kept); a wide range suits presets better than a slider the page can't draw. |
| `/skies sync` | **Yes** | Toggle: On (default) / Off. "Vanilla weather follows the sky". | A plain on-off, kept. |
| `/skies quality` | **Yes** | Cycle: Low, Medium (default), High. | A graphics preference; the natural place is the page. |
| `/skies on`, `/skies off` | No | none | Options > Mods already has the lasting on/off switch for the mod. Keep the command for a quick pause. |
| `/skies clear` | No (covered) | none | Its lasting half is "Weather: Clear" above; its one-off half (clear the sky now) stays a command. |
| `/skies storm`, `shower`, `front`, `overcast`, `fair`, `bolt`, `dawn`, `fog`, `aurora`, `rainbow` | No | none | Summon and test actions with a place or a moment, and `dawn` moves the clock. They stay commands. |
| `/skies status`, `falls` | No | none | Reports. Commands. |
| `/skies reset` | No (optionally a button) | An action button "Make a fresh sky" is possible: any label can be a click. | A one-off. A command is safer than a button one click from a mis-press. |
| `/rivers strength` | **Yes** | Cycle: 0 (still), 0.5, 1 (default, the river's own speed), 1.5, 2, 3. | The one preference Rivers has, and it is not kept today: a setting would save it, and give it a place to be seen. Typing `/rivers strength 1.3` stays for in-between values. |
| `/rivers on`, `/rivers off` | No | none | Options > Mods' switch is the lasting one. |
| `/rivers status`, `stats` | No | none | Reports and debug. |
| `/ranges new …` | **Yes** | Cycle: "New Default worlds: Continents" / "Vanilla". Default as `ranges.txt` has it. | The one preference Ranges has; it is a file in the game home and a file is what a setting is. It acts only when a world is made, which the label can say. |
| `/ranges river …`, `status` | No | none | Query tools (the first takes coordinates). |

That is nine buttons in all: Skies seven (weather, wind mode, wind direction, wind speed, speed, sync, quality), Rivers
one (strength) and Ranges one (new worlds). Every command stays: a setting is a second way to the same
value, as Wilds does it, and the chat remains the way to an exact number or a script.

## 3. Autocomplete

### How the engine completes a mod's command

A mod's command is a usage per way of typing it (`NativeCommand::new("skies storm <km:number>")`); the server merges
the usages into one tree (`command_tree` in `game/native_server.rs`) and sends it with the vanilla ones, so the chat
box colours it, shows the usage under the line and completes it with the same code as vanilla's commands (words of a
literal that start with what is typed; an argument shows as `<name>`). The words are literal nodes; an argument is
`<name:kind>` with a kind of `word`, `text`, `integer`, `number`, `boolean`, `player`, `item` or `block_pos` (and the
kinds that ask the server, `word?`, `text?` and `player_name`, for completions the server makes).

Two limits of the pinned engine shape what could be done:

1. **A number carries no range and offers nothing.** `integer` and `number` become brigadier's `integer` and `double`
   with no minimum or maximum (`parser()` in `native_server.rs` gives them no properties), and an argument of those
   kinds suggests no values. So a number completes the way vanilla's own looser commands do (`/time set` offers
   `day`, `noon`): its usual values are **literal words beside the argument**, and the **range is in the argument's
   name** (`<times_0-60>` shows as `<times_0-60>` under the line). Any number in the range is still taken; the mod
   clamps it as it always did.
2. **The completions the server makes (`word?`) go through a hook this build's mixins don't expose.** The engine
   asks the server for a `word?` argument through `native_tab_complete_v2`, which isn't in native-hooks.json at
   fdc87ae (only the older `tab_complete` is). Nothing here needed it: a `word?` argument would also lose the
   client's parse of numbers. It stays unused.

### What now completes

All in `*/native/commands.rs` (plain std, tested on its own; the glue's `register_commands` only calls
`usages()`):

- **Subcommands**, every one the mods run: `/skies` 21 (status, storm, shower, front, overcast, fair, clear, weather,
  wind, speed, bolt, dawn, fog, aurora, rainbow, falls, sync, quality, on, off, reset), `/rivers` 5 (status, on, off,
  strength, stats), `/ranges` 3 (status, river, new). The aliases (`forecast`, `deck`, `squall`, `waterfalls`,
  `timelapse`, `mood`, `day`, `here`, and the regime synonyms) still run and are left out of the list, as vanilla keeps
  its aliases out of `/help`.
- **Enumerations** as words: `/skies storm` forms (cell, cluster, line, pulse), `weather` (auto and six regimes),
  `quality`, `sync`, the wind's four compass points (and n, e, s, w), `/ranges new` (continents, vanilla).
- **Numbers**, each with its usual values and its range in its name: `storm|shower|front|overcast|fair [form]`
  `here` and 4, 8, 16, 30, 45 km (`<km_0-45>`); `wind <from>` then 0, 5, 10, 20, 30, 40 m/s (`<m/s_0-40>`), or
  `wind <degrees_0-360>`; `speed` 0, 1, 2, 5, 10, 20, 60 (`<times_0-60>`); `bolt` 100 to 30000 m (`<metres_20-30000>`);
  `/rivers strength` 0, 1, 2, 3 (`<strength_0-3>`).
- **Coordinates**: `/ranges river <pos:block_pos>` completes as `/setblock` does, `~`, `~ ~ ~` and the block you look
  at; the answer is for that position's column. `~` and `~offset` are read relative to the player who typed the
  command (from the console, a number is needed). The old `river <x> <z>` still works.
- **Players**: none of the three commands takes one, so there is nothing to complete.

Known edges: `/ranges river ~ ~` (two relative words) runs, but the chat colours it as an error because the client reads
`~` only as a block position of three; use `~ ~ ~`. A value outside a range (`/skies speed 90`) is not an error in the
chat: the mod clamps it, as before. A word the mod takes but the tree leaves out (an alias such as `/skies deck`) runs, and shows as incomplete in the chat.

### Checking it

`tools/commands/command_trees.rs` reads the three `commands.rs` files and plays the engine's part: it parses every
usage by the engine's rules (`usage_nodes`), merges them as `command_tree` does, and checks what completes at each
word, what runs, that every offered number is inside its range, that every subcommand the mods' `command` functions
match is offered, and that `~` and offsets resolve. Run it from the repository root:

```powershell
rustc --edition 2021 --test tools/commands/command_trees.rs -o $env:TEMP\command_trees.exe
& $env:TEMP\command_trees.exe
```

(From a plain shell the MSVC linker needs the Visual Studio environment, as `horizon-wilds/tools/cargo.cmd` sets up.)
