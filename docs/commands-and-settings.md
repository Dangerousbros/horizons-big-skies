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
| `/rivers strength <0-3>` | 0 to 3, decimals allowed (1 is the river's own speed) | How hard the current pushes. | persistent preference | yes, now (it used to go back to 1 at every launch) |
| `/rivers stats` | none | Ticks the current carried you this session, and where its data came from. | debug | n/a |

### Ranges: `/ranges` (`ranges/native/glue.rs` `run`)

| Command | Arguments | What it does | Kind | Kept |
| --- | --- | --- | --- | --- |
| `/ranges`, `/ranges status` | none | Says whether this world is a Continents world, and what new Default worlds will be. | one-off query | n/a |
| `/ranges new …` | none | Gone. It chose whether new Default worlds were Continents or vanilla; now they are Continents while Ranges is on (section 4). Typing it says so. | removed | n/a |
| `/ranges river <x> <z>`, `/ranges river <x> <y> <z>` | whole numbers, or `~` and `~offset` for where you stand | Says which river or watershed the column belongs to. The height is read for its form and left out. | debug/test query | n/a |

No command of the three takes a player, an item or a block.

## 2. Settings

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

### What was decided, and what was built

James' decision: everything that is a persistent preference becomes a button, except the world generation type,
which belongs in the Create World screen's World Type list (section 4: it cannot go there, so it is on by default
while the mod is on). Every command stays. The command and its button change one value, the one the mod saves, so each
shows what the other set (`tools/commands/engine_settings.rs` runs the real engines to show it).

The mechanism (one pair of injections per mod, `settings` and `settings_click`, with a helper file each in
`native/hooks/`, calling `settings` and `settings_click` in the mod's `glue.rs`):

- `settings` asks the mod for its state with a hidden command, `/skies state` or `/rivers state` (it is not in the
  chat's tree: the chat does not offer it), and builds the labels from it (`commands.rs` `labels`).
- `settings_click` reads the state again, works out which command the button stands for (`commands.rs` `click`),
  and runs it through the mod's own `command`, exactly as typing it does, so the mod saves as it always did. Horizon
  asks `settings` again after the click, so the label shows the new value.
- Nothing about the values is stored a second time. Skies' weather, wind, speed, sync and quality are in the mod's
  saved state (written after each command that changes them); Rivers' strength is now saved too (`strength` in the
  mod's data folder, read when the mod starts, so a damaged or out-of-range file is the river's own speed, 1).
- The one thing the buttons remember themselves is the wind while it follows the weather (the mod keeps nothing of a
  wind that isn't held): the last direction and speed, so "Wind: Held" starts from them (West at 8 m/s the first time).

### What is on each page (Options > Mods)

**Big Skies** (seven buttons, each click steps to the next value and wraps):

| Button | Values, in the order a click steps through them | The same by command |
| --- | --- | --- |
| `Weather: Automatic` | Automatic, Clear, Fair, Showery, Thundery, Overcast, Rainy | `/skies weather auto\|clear\|...` |
| `Wind: Automatic` | Automatic, Held (holds the direction and speed last used) | `/skies wind auto`, `/skies wind <from> [<m/s>]` |
| `Wind from: Automatic` | North, North-east, East, South-east, South, South-west, West, North-west (clockwise); a wind set by `/skies wind 100` off the points shows as `100 degrees`; clicking while the wind is automatic holds it | `/skies wind <from>` |
| `Wind speed: Automatic` | 0, 4, 8, 12, 20, 30, 40 m/s (`Wind speed: 12 m/s`) | `/skies wind <from> <m/s>` |
| `Weather speed: 1x` | 0 (shown `Paused`), 0.5x, 1x, 2x, 5x, 10x, 20x, 60x | `/skies speed <times>` |
| `Vanilla weather sync: On` | On, Off | `/skies sync on\|off` |
| `Sky quality: Medium` | Low, Medium, High | `/skies quality low\|medium\|high` |

While the wind follows the weather, the wind lines read `Automatic`; the direction and speed buttons then hold it
from the remembered values and step them. A value typed between two presets (`/skies speed 3`) goes on to the next one
up (5x). `/skies clear` shows as `Weather: Clear`.

**Rivers** (one button): `River strength: 1.0`, stepping 0.0, 0.5, 1.0, 1.5, 2.0, 3.0 and back to 0.0; between two
(`/rivers strength 1.3`) it goes on to the next one up. Same as `/rivers strength <0-3>`, and now kept across launches.

**Ranges**: no buttons. The mod's row has its on/off switch only.

Not made settings, as recommended: `/skies on|off` and `/rivers on|off` (Options > Mods' switch is the lasting one),
the summon and test commands, the reports, `/skies reset`.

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
  strength, stats), `/ranges` 2 (status, river). The aliases (`forecast`, `deck`, `squall`, `waterfalls`,
  `timelapse`, `mood`, `day`, `here`, and the regime synonyms) still run and are left out of the list, as vanilla keeps
  its aliases out of `/help`.
- **Enumerations** as words: `/skies storm` forms (cell, cluster, line, pulse), `weather` (auto and six regimes),
  `quality`, `sync`, the wind's four compass points (and n, e, s, w).
- **Numbers**, each with its usual values and its range in its name: `storm|shower|front|overcast|fair [form]`
  `here` and 4, 8, 16, 30, 45 km (`<km_0-45>`); `wind <from>` then 0, 4, 8, 12, 20, 30, 40 m/s (`<m/s_0-40>`), or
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

`python tools/commands/run_tests.py` (from the repository root, no cargo and no build cache: rustc writes into a scratch
folder that is removed) runs two test files:

- `tools/commands/command_trees.rs` reads the three `commands.rs` files and plays the engine's part: it parses every
  usage by the engine's rules (`usage_nodes`), merges them as `command_tree` does, and checks what completes at each
  word, what runs, that every offered number is inside its range, that every subcommand the mods' `command` functions
  match is offered, and that `~` and offsets resolve.
- `tools/commands/engine_settings.rs` compiles the real Big Skies and Rivers engines (the mods' own code on the native
  SDK, beside a stand-in for `log`) and drives them as the glue does: the labels after each command, every button's
  whole cycle, that each click is a command the chat completes, that the command and the button leave one value, and
  that every setting is the same after the mod starts again over its data folder (a damaged `strength` file is the
  default).

## 4. The world generation type (Ranges)

James asked for it in the Create World screen's World Type list, under the game's own types, or on by default while
Ranges is on if that is not possible. **It is not possible on fdc87ae**, so it is on by default.

Evidence in the pinned source (`horizon-native-work/src-fdc87ae`):

- The list is a closed enum. `crates/horizon-client/src/save.rs` `WorldPreset` has `Normal`, `Flat`, `LargeBiomes`,
  `Amplified`, `SingleBiomeSurface` (the five of `WorldPreset::ALL`, "the order of `WorldPresetTags.NORMAL`") and
  `Debug`; the button is `o.world_type.next()` / `.prev()` over `ALL` and its text is `world_type.label()`, a fixed
  `generator.minecraft.*` key (`title/create_world.rs`). There is no list a mod can add to.
- Data packs cannot add one either. A pack's `data/<ns>/worldgen/world_preset/*.json` is classified `NotRead`
  (`horizon-world/src/worldgen/overrides.rs`, test `add("data/minecraft/worldgen/world_preset/normal.json")`), and the
  data pack loader's own test expects the warning `worldgen/world_preset` (`horizon-client-render/src/datapack.rs`).
- No native hook touches the screen: native-hooks.json has no hook for Create World or the world types. The only way
  into a new world is what Ranges already uses, a mixin on `save::write_world_gen_settings_with`
  (`ranges/native/hooks/new_world.rs`), which sees the preset the player chose.

So, as asked: **while Ranges is on, a new world of the Default type is a Continents world.** Superflat, Large Biomes,
Amplified and Single Biome (and Debug) still give vanilla terrain, because the mixin acts only on `Normal`.
`/ranges new` is gone, and nothing in `ranges.txt` is read, so a stale `new_worlds=vanilla` cannot turn it off. Two
things turn it off, and both are exact at the moment a world is made:

- **Ranges' switch in Options > Mods.** The mod's code is built into the game and is never unloaded by the switch
  (`ModList` says a native mod "rests (`native_on`) until the launcher's next build leaves it out"), so the switch is
  only a saved flag. It is stored as `mod.ranges:false` in `horizon-mods.txt` beside `options.txt`
  (`horizon-client-render/src/mod_list.rs`), and it is written the moment it is clicked: the toggle yields
  `Event::Changed` (options_ui.rs, with a test asserting it), whose handler runs `settings.save`, which writes the file
  (`settings.rs`: `self.mods.save(shared_dir(dir))`) and then `sync_native_switches`. The same file is what the game
  reads when it starts (`settings.rs`: `ModList::load(shared_dir(dir))`). The new-world hook reads it fresh each time a
  world is made (`ModList::load(shared_dir(player_dir()))`, in `ranges/native/hooks/new_world.rs`), so it sees what
  the Mods page shows, in the same launch or after a restart, and a missing file means on (the page's default). The
  first version took the flag from the glue's hooks, which only run when the mod list is read, and so could lag.
- `RANGES_NEW_WORLDS=vanilla` in the environment, for a test run.

Worlds already made keep the generator they were
made with (it is in their saved `level.dat` stem; Ranges does not change it), and vanilla worlds are unchanged
(`features_probe` 24 of 24).
