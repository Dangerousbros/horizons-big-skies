# Horizon Skies

Regional, dynamic weather for Horizon (the mod-API fork of the game). The weather is a real place on the map rather than
a switch for the whole world: storms, showers, fronts and overcast decks are born, grow, drift with the wind and die,
so you can stand in sunshine and watch a thunderstorm on the horizon, see its rain shaft and lightning, and hear it
grumble long before it arrives.

Everything is at real scale, one block to one metre: fair-weather cumulus a few hundred metres across with bases at
1 to 1.5 km, showers towering to 4 to 5 km, thunderstorms reaching 12 km with an anvil spread downwind, and fronts and
decks as broad layers. Cloud heights follow the weather (dry, clear days lift the bases; damp, rainy days lower them).

## What you get

- **A physical sky.** Rayleigh, Mie and ozone scattering over a curved planet, so blue noon, golden sunsets and violet
  twilight come from the air rather than a gradient. Distant terrain hazes into the sky, which suits Horizon's LOD.
  Moonlight follows the moon's phase; stars come out as the sky darkens.
- **Soft volumetric clouds.** These are ray-marched through a tiling Perlin–Worley noise volume, with self-shadowing and
  multiple scattering. The clouds have flat grey bases and bright billowing tops, and they cast shadows on the ground.
- **Weather that hangs together.** Each day has a character (clear, fair, showery, thundery, overcast or rainy), drawn
  from the day before. Night carries on the day's weather. Overcast and rainy days are grey from end to end. The wind
  backs and veers with the weather. A rainbow follows a shower if the sun is low behind you.
- **Thunder that depends on distance.** Thunder is only heard within about 12 km of a storm. From far away it is a soft,
  low rumble. Close in it is louder and sharper, and directly under the storm you get the crack. The sound arrives
  after the flash at the speed of sound.
- **Morning valley fog.** On calm, damp mornings, fog pools in the valleys and lifts as the sun warms them.
- **Rain and snow** near you. Snow falls where the ground is snowy.

## Install

In Horizons: Big Skies there is nothing to install by hand: `tools\build.cmd` builds the mod and `play.cmd` keeps
it installed in its game home (`%APPDATA%\horizon-skies`), with the settings below already made.

To add the mod to another Horizon game home, from the repo root, with the game closed:

```
python skies\tools\build.py --install "C:\path\to\home"
```

The `--install` route leaves your settings alone, so in that game's options:

- turn **Clouds** off, or vanilla clouds float through the mod's;
- turn **Fog** off, or the mod hazes the distance and the game greys it again;
- turn **Weather** off, or vanilla rain streaks draw in front of the sky. The mod draws its own rain and snow nearby,
  and vanilla's rain sounds still play.

Turn **LOD Distance** up to at least 512 so the terrain reaches the haze.

`--instance HOME` instead sets up HOME as a clean game home for the weather with all of these settings made, as
`play.cmd` does the first time.

Run `build.py` inside the Visual Studio build environment so that cargo can link (`tools\build.cmd` does this).

## Commands

`/skies` shows the forecast: today and tomorrow, what is overhead, the wind, and the systems nearby.

| Command | What it does |
| --- | --- |
| `/skies storm [km\|here]` | Brings a thunderstorm, by default 16 km upwind. `shower`, `front`, `overcast` and `fair` work the same way. |
| `/skies clear` | Clears the sky and holds it clear. |
| `/skies weather auto\|clear\|fair\|showery\|thundery\|overcast\|rainy` | Holds a kind of day, or `auto` lets the days run on. |
| `/skies wind auto\|<from> [m/s]` | Holds the wind, e.g. `/skies wind w 10`. `<from>` is n, e, s, w or degrees. |
| `/skies speed <x>` | Runs the weather faster (up to 60×), as a timelapse. |
| `/skies dawn` | Jumps to just before a foggy dawn, to watch the fog lift. |
| `/skies fog` | Makes the coming morning foggy. |
| `/skies rainbow` | Shows a rainbow, if the sun is out and low behind you. |
| `/skies bolt [m]` | Strikes lightning where you look (default 2,000 m), with its thunder. |
| `/skies sync on\|off` | Sets whether vanilla rain follows the sky overhead (default on). |
| `/skies quality low\|medium\|high` | Sets the number of cloud steps (default medium). |
| `/skies on\|off\|reset` | Pauses the mod, resumes it, or starts a fresh sky. |

## Performance

The whole sky costs about 2 ms of GPU time at 1440p on the development machine. It renders at half resolution in
a checkerboard and is joined with a depth-aware filter. The weather simulation stays inside the per-tick budget.

## Building

The project has three parts:

- `mod/src`: the weather simulation (Rust, built to WebAssembly);
- `mod/shaders/skies.wgsl`: the sky;
- `tools/build.py`: packages `dist/skies` and installs it.

## Credits

See [NOTICE](NOTICE). The techniques come from published work by Sébastien Hillaire, Christian Schüler, Andrew
Schneider and Nathan Vos, and Magnus Wrenninge, among others. The code is written afresh.
