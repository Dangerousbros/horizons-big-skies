package horizons.bigskies;

import java.util.List;

/**
 * The sky's settings page (skies/native/commands.rs, its Options > Mods part): seven buttons over the values the
 * commands set. The mod keeps them (its saved state); a click runs the same command a player would type, and the
 * labels are read back from the mod ({@code /skies state}), so the page and the chat always show one value.
 */
public final class SkiesSettings {
    private SkiesSettings() {}

    static final String[] WEATHER = {"auto", "clear", "fair", "showery", "thundery", "overcast", "rainy"};
    static final String[] QUALITY = {"low", "medium", "high"};

    /** What the mod says its settings are ({@code weather=auto wind=270.0:8.0 speed=1 sync=on quality=medium}). */
    public record State(String weather, float[] wind, float speed, boolean sync, String quality) {
        /** commands.rs {@code State::parse}; null when a value is missing. */
        public static State parse(String line) {
            String weather = get(line, "weather"), wind = get(line, "wind"), speed = get(line, "speed"),
                    sync = get(line, "sync"), quality = get(line, "quality");
            if (weather == null || wind == null || speed == null || sync == null || quality == null) {
                return null;
            }
            try {
                float[] held = null;
                if (!wind.equals("auto")) {
                    int c = wind.indexOf(':');
                    if (c < 0) {
                        return null;
                    }
                    held = new float[] {Float.parseFloat(wind.substring(0, c)), Float.parseFloat(wind.substring(c + 1))};
                }
                return new State(weather, held, Float.parseFloat(speed), sync.equals("on"), quality);
            } catch (NumberFormatException e) {
                return null;
            }
        }

        private static String get(String line, String key) {
            for (String w : line.trim().split("\\s+")) {
                if (w.startsWith(key + "=")) {
                    return w.substring(key.length() + 1);
                }
            }
            return null;
        }
    }

    /** The wind the buttons remember while it follows the weather, so holding it again starts from the last choice. */
    public static final class Held {
        public float from = 180.0f, speed = 8.0f;
    }

    /** The compass points a direction button steps through, clockwise from the north, as degrees the wind blows from. */
    static final float[] POINT_DEGREES = {270, 315, 0, 45, 90, 135, 180, 225};
    static final String[] POINT_NAMES = {"North", "North-east", "East", "South-east", "South", "South-west", "West", "North-west"};
    static final float[] WIND_SPEEDS = {0, 4, 8, 12, 20, 30, 40};
    static final float[] SPEEDS = {0, 0.5f, 1, 2, 5, 10, 20, 60};

    static float gap(float a, float b) {
        float d = Skies.remEuclid(a - b, 360.0f);
        return Math.min(d, 360.0f - d);
    }

    /** The compass point nearest {@code from} (its index); the first of equals, as Rust's min_by. */
    static int nearestPoint(float from) {
        int best = 0;
        for (int i = 1; i < POINT_DEGREES.length; i++) {
            if (gap(POINT_DEGREES[i], from) < gap(POINT_DEGREES[best], from)) {
                best = i;
            }
        }
        return best;
    }

    static float stepUp(float[] steps, float now) {
        for (float s : steps) {
            if (s > now + 0.01f) {
                return s;
            }
        }
        return steps[0];
    }

    static String capital(String w) {
        return w.isEmpty() ? w : w.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + w.substring(1);
    }

    static void remember(State state, Held held) {
        if (state.wind() != null) {
            held.from = state.wind()[0];
            held.speed = state.wind()[1];
        }
    }

    /** The button labels, in order: weather, wind mode, wind direction, wind speed, weather speed, sync, quality. */
    public static List<String> labels(State state, Held held) {
        remember(state, held);
        String direction, speed;
        if (state.wind() != null) {
            float from = state.wind()[0];
            int i = nearestPoint(from);
            direction = gap(POINT_DEGREES[i], from) < 1.0f ? POINT_NAMES[i] : POINT_NAMES[i] + " (" + Skies.fixed(from, 0) + " degrees)";
            speed = Skies.display(roundAway(state.wind()[1])) + " m/s";
        } else {
            direction = "Automatic";
            speed = "Automatic";
        }
        return List.of(
                "Weather: " + (state.weather().equals("auto") ? "Automatic" : capital(state.weather())),
                "Wind: " + (state.wind() != null ? "Held" : "Automatic"),
                "Wind from: " + direction,
                "Wind speed: " + speed,
                "Weather speed: " + (state.speed() <= 0.0f ? "Paused" : Skies.display(state.speed()) + "x"),
                "Vanilla weather sync: " + (state.sync() ? "On" : "Off"),
                "Sky quality: " + capital(state.quality()));
    }

    private static float roundAway(float v) {
        return v < 0 ? -(float) Math.floor(-v + 0.5) : (float) Math.floor(v + 0.5);
    }

    /** What a click on button {@code button} does: the words after {@code /skies} of the command it runs (null: none). */
    public static String click(State state, Held held, int button) {
        remember(state, held);
        return switch (button) {
            case 0 -> {
                int at = List.of(WEATHER).indexOf(state.weather());
                yield "weather " + WEATHER[(Math.max(at, 0) + 1) % WEATHER.length];
            }
            case 1 -> state.wind() != null ? "wind auto" : wind(held.from, held.speed);
            case 2 -> wind(POINT_DEGREES[(nearestPoint(held.from) + 1) % POINT_DEGREES.length], held.speed);
            case 3 -> wind(held.from, stepUp(WIND_SPEEDS, held.speed));
            case 4 -> "speed " + Skies.display(stepUp(SPEEDS, state.speed()));
            case 5 -> "sync " + (state.sync() ? "off" : "on");
            case 6 -> {
                int at = List.of(QUALITY).indexOf(state.quality());
                yield "quality " + QUALITY[((at < 0 ? 1 : at) + 1) % QUALITY.length];
            }
            default -> null;
        };
    }

    private static String wind(float from, float speed) {
        return "wind " + Skies.fixed(from, 0) + " " + Skies.display(speed);
    }
}
