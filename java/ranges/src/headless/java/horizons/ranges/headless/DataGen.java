package horizons.ranges.headless;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.JsonPrimitive;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Consumer;
import java.util.stream.Stream;

/**
 * Makes Ranges' worldgen data from vanilla 26.4's own (port of terrain.rs `bundle`, `definition`, `rule`,
 * `surface_rule`, `BiomeDef::make`, `clones_in_biome_lists`, the "biome_tags" bundle). On Horizon these were made as the
 * game read its data; on Java they are made here once, from the Minecraft jar on the classpath, and frozen in
 * {@code src/main/resources/data} (Q4). {@code gradlew :ranges:dataGen} writes them; the DataGenCheck in mapCheck
 * fails when the frozen files differ from what this makes (a Minecraft update, or a change here).
 *
 * <ul>
 *   <li>{@code ranges:continents/*} density functions: vanilla's {@code minecraft:overworld/*}, renamed, with the map's
 *       fields in place of the climate noises and the offset, and the terrain reshaped (top slide, cave cover, throat,
 *       noodle floor, arches);
 *   <li>{@code ranges:continents} noise settings: vanilla's overworld, renamed, with Ranges' material rule;
 *   <li>{@code ranges:continents} material rule: vanilla's overworld rule (copied as {@code ranges:overworld/*}) with
 *       Ranges' surface ({@code ranges:continents/surface}) run first where vanilla runs its surface, and Ranges' biome
 *       copies in every {@code biome_is} list naming their vanilla biome;
 *   <li>Ranges' biomes ({@code ranges/native/worldgen/biome} recipes) made from the vanilla biomes they copy, and each
 *       added to every biome tag its vanilla biome is in.
 * </ul>
 * Nothing vanilla names is changed: a vanilla world never reads any of it.
 */
public final class DataGen {
    static final String PREFIX = "ranges:continents/", VANILLA = "minecraft:overworld/", TYPE = "ranges:continents";
    /** Vanilla's jagged peaks, times this (terrain.rs JAGGED). */
    static final double JAGGED = 0.4;
    /** terrain.rs TOP_SLIDE. */
    static final int TOP_SLIDE0 = 264, TOP_SLIDE1 = 316;
    /** terrain.rs EXTRA: Ranges' functions with no vanilla function of the same name. */
    static final String[] EXTRA = {"jaggedness_base", "terrain", "water_level", "water_bottom", "current_x", "current_z"};
    /** terrain.rs STEPS: vanilla's decoration steps by the names the biome recipes use. */
    static final List<String> STEPS = List.of("raw_generation", "lakes", "local_modifications", "underground_structures",
            "surface_structures", "strongholds", "underground_ores", "underground_decoration", "fluid_springs",
            "vegetal_decoration", "top_layer_modification");

    static final Gson GSON = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();

    /** Vanilla's data, read from the Minecraft jar. */
    final Path vanilla;
    /** Ranges' biome recipes (ranges/native/worldgen/biome). */
    final Path recipes;
    /** Files made: path under {@code data/} → JSON text. */
    final Map<String, String> out = new TreeMap<>();

    DataGen(Path vanilla, Path recipes) {
        this.vanilla = vanilla;
        this.recipes = recipes;
    }

    // ---- the JSON helpers -----------------------------------------------------------------------------------------

    JsonElement read(String path) throws IOException {
        Path p = vanilla.resolve(path);
        if (!Files.exists(p)) return null;
        return JsonParser.parseString(Files.readString(p, StandardCharsets.UTF_8));
    }

    /** terrain.rs `rename`: vanilla's overworld functions' names as Ranges' own. */
    static JsonElement rename(JsonElement e, String from, String to) {
        String text = e.toString().replace("\"" + from, "\"" + to);
        return JsonParser.parseString(text);
    }

    static void walk(JsonElement v, Consumer<JsonObject> f) {
        if (v.isJsonObject()) {
            JsonObject o = v.getAsJsonObject();
            f.accept(o);
            for (Map.Entry<String, JsonElement> e : new ArrayList<>(o.entrySet())) walk(o.get(e.getKey()), f);
        } else if (v.isJsonArray()) {
            for (JsonElement c : v.getAsJsonArray()) walk(c, f);
        }
    }

    static JsonObject obj(Object... kv) {
        JsonObject o = new JsonObject();
        for (int i = 0; i < kv.length; i += 2) {
            Object v = kv[i + 1];
            JsonElement e = v instanceof JsonElement j ? j : v instanceof Number n ? new JsonPrimitive(n)
                    : v instanceof Boolean b ? new JsonPrimitive(b) : new JsonPrimitive(v.toString());
            o.add((String) kv[i], e);
        }
        return o;
    }

    static JsonObject field(String f) {
        return obj("type", TYPE, "field", f);
    }

    static JsonObject cached(String f) {
        return obj("type", "minecraft:cache", "input", field(f));
    }

    void put(String path, JsonElement json) {
        out.put(path, GSON.toJson(json) + "\n");
    }

    // ---- density functions (terrain.rs `definition`) --------------------------------------------------------------

    List<String> vanillaFunctions() throws IOException {
        Path dir = vanilla.resolve("minecraft/worldgen/density_function/overworld");
        List<String> keys = new ArrayList<>();
        try (Stream<Path> s = Files.walk(dir)) {
            s.filter(p -> p.toString().endsWith(".json")).forEach(p -> {
                String rel = dir.relativize(p).toString().replace('\\', '/');
                keys.add(rel.substring(0, rel.length() - 5));
            });
        }
        Collections.sort(keys);
        return keys;
    }

    JsonElement vanillaFunction(String key) throws IOException {
        JsonElement e = read("minecraft/worldgen/density_function/overworld/" + key + ".json");
        if (e == null) throw new IOException("no vanilla density function overworld/" + key);
        return rename(e, VANILLA, PREFIX);
    }

    JsonElement definition(String key) throws IOException {
        return switch (key) {
            case "continents" -> cached("continentalness");
            case "erosion" -> cached("erosion");
            case "ridges" -> cached("weirdness");
            case "temperature" -> cached("temperature");
            case "vegetation" -> cached("humidity");
            case "offset" -> cached("offset");
            case "water_level", "water_bottom", "current_x", "current_z" -> field(key);
            case "jaggedness" -> obj("type", "minecraft:cache", "input",
                    obj("type", "minecraft:mul", "left", JAGGED, "right", PREFIX + "jaggedness_base"));
            // vanilla's factor, but at least the map's calm by the water and on the low coast
            case "factor" -> obj("type", "minecraft:max", "right", field("calm"), "left", vanillaFunction("factor"));
            case "jaggedness_base" -> vanillaFunction("jaggedness");
            // the arches: the holes under them cut, their rock built (the streams are cut in the fill)
            case "final_density" -> obj("type", "minecraft:max", "right", field("arch"), "left",
                    obj("type", "minecraft:min", "right", field("opening"), "left", PREFIX + "terrain"));
            case "terrain" -> terrain();
            default -> vanillaFunction(key);
        };
    }

    JsonElement terrain() throws IOException {
        JsonElement d = vanillaFunction("final_density");
        int[] moved = {0}, covered = {0}, floored = {0};
        walk(d, o -> {
            if (str(o, "type").equals("minecraft:gradient") && num(o, "from_coordinate") == 240 && num(o, "to_coordinate") == 256) {
                o.addProperty("from_coordinate", TOP_SLIDE0);
                o.addProperty("to_coordinate", TOP_SLIDE1);
                moved[0]++;
            }
        });
        if (moved[0] == 0) throw new IOException("vanilla's final density has no 240..256 top slide");
        // the big caves' switch read through the map's cover, and the entrances' throat added under the ground
        walk(d, o -> {
            if (str(o, "type").equals("minecraft:range_choice") && o.get("input").isJsonPrimitive()
                    && o.get("input").getAsString().endsWith("/sloped_cheese")) {
                JsonElement input = o.get("input").deepCopy();
                o.add("input", obj("type", "minecraft:min", "left", input, "right", field("cover")));
                JsonElement near = o.get("when_in_range");
                if (near != null) o.add("when_in_range", obj("type", "minecraft:add", "left", near.deepCopy(), "right", field("throat")));
                covered[0]++;
            }
        });
        if (covered[0] == 0) throw new IOException("vanilla's final density has no sloped_cheese switch");
        // vanilla's big (cheese) caves thinned inside the upper tier's special regions (the map's thin: Restyle), so the
        // regions' own caves are what a player finds there: the sum whose first term is the cave layer's
        int[] thinned = {0};
        walk(d, o -> {
            if (!str(o, "type").equals("minecraft:add") || !o.get("left").isJsonObject()) return;
            JsonObject l = o.getAsJsonObject("left");
            if (!str(l, "type").equals("minecraft:mul") || !l.get("left").isJsonObject()) return;
            JsonObject sq = l.getAsJsonObject("left");
            if (!str(sq, "type").equals("minecraft:square") || !sq.get("input").isJsonObject()
                    || !str(sq.getAsJsonObject("input"), "noise").equals("minecraft:cave_layer")) return;
            JsonElement right = o.get("right").deepCopy();
            o.add("right", obj("type", "minecraft:add", "left", right, "right", field("thin")));
            thinned[0]++;
        });
        if (thinned[0] != 1) throw new IOException("vanilla's final density has " + thinned[0] + " cheese caves' sums, not one");
        // vanilla's noodle caves floored by the map's solid (none in a volcano's cone)
        String noodle = PREFIX + "caves/noodle";
        JsonObject solid = field("solid");
        walk(d, o -> {
            if (solid.equals(o.get("right"))) return;
            for (Map.Entry<String, JsonElement> e : new ArrayList<>(o.entrySet())) {
                if (e.getValue().isJsonPrimitive() && e.getValue().getAsString().equals(noodle)) {
                    o.add(e.getKey(), obj("type", "minecraft:max", "left", noodle, "right", field("solid")));
                    floored[0]++;
                }
            }
        });
        if (floored[0] == 0) throw new IOException("vanilla's final density has no noodle caves to floor");
        return d;
    }

    static String str(JsonObject o, String k) {
        JsonElement e = o.get(k);
        return e != null && e.isJsonPrimitive() ? e.getAsString() : "";
    }

    static double num(JsonObject o, String k) {
        JsonElement e = o.get(k);
        return e != null && e.isJsonPrimitive() && e.getAsJsonPrimitive().isNumber() ? e.getAsDouble() : Double.NaN;
    }

    void densities() throws IOException {
        List<String> keys = new ArrayList<>(vanillaFunctions());
        Collections.addAll(keys, EXTRA);
        for (String key : keys)
            put("ranges/worldgen/density_function/continents/" + key + ".json", definition(key));
    }

    // ---- noise settings and the material rule ---------------------------------------------------------------------

    void settings() throws IOException {
        JsonObject ours = rename(read("minecraft/worldgen/noise_settings/overworld.json"), VANILLA, PREFIX).getAsJsonObject();
        // the ground's material by Ranges' rule, which runs vanilla's after its own
        ours.addProperty("material_rule", "ranges:continents");
        put("ranges/worldgen/noise_settings/continents.json", ours);
    }

    /** Vanilla's overworld material rules (minecraft:overworld and minecraft:overworld/*), as ranges:overworld/*. */
    void rules() throws IOException {
        Path dir = vanilla.resolve("minecraft/worldgen/material_rule");
        List<Path> files = new ArrayList<>();
        try (Stream<Path> s = Files.walk(dir.resolve("overworld"))) {
            s.filter(p -> p.toString().endsWith(".json")).forEach(files::add);
        }
        Collections.sort(files);
        String ourRule = "ranges:overworld/";
        // (only the rules' own names: the ore veins' density functions, minecraft:overworld/ore_vein/*, stay vanilla's)
        List<String> names = new ArrayList<>();
        for (Path p : files) {
            String rel = dir.relativize(p).toString().replace('\\', '/');
            names.add(rel.substring("overworld/".length(), rel.length() - 5));
        }
        java.util.function.UnaryOperator<JsonElement> renameRules = e -> {
            String text = e.toString();
            for (String n : names) text = text.replace("\"minecraft:overworld/" + n + "\"", "\"" + ourRule + n + "\"");
            return JsonParser.parseString(text);
        };
        for (int i = 0; i < files.size(); i++) {
            JsonElement e = renameRules.apply(JsonParser.parseString(Files.readString(files.get(i))));
            clonesInBiomeLists(e);
            put("ranges/worldgen/material_rule/overworld/" + names.get(i) + ".json", e);
        }
        JsonElement root = renameRules.apply(read("minecraft/worldgen/material_rule/overworld.json"));
        clonesInBiomeLists(root);
        // the root: vanilla's, with Ranges' surface run first where vanilla runs its surface (terrain.rs `rule`)
        int[] found = {0};
        walk(root, o -> {
            if (str(o, "then_run").equals(ourRule + "surface")) {
                JsonArray seq = new JsonArray();
                seq.add(PREFIX + "surface");
                seq.add(ourRule + "surface");
                o.add("then_run", obj("type", "minecraft:sequence", "sequence", seq));
                found[0]++;
            }
        });
        if (found[0] == 0) throw new IOException("vanilla's overworld rule has no surface step");
        put("ranges/worldgen/material_rule/continents.json", root);
        put("ranges/worldgen/material_rule/continents/surface.json", surfaceRule());
    }

    /**
     * terrain.rs `surface_rule`: banded rock where the ground is steep, snow above the snow line, and the map's ground
     * cover. Rust read the map's surface fields as noises with a marked amplitude; here they are a condition of their
     * own, {@code ranges:field} (horizons.ranges.mc.FieldCondition), with the same thresholds.
     */
    static JsonElement surfaceRule() {
        // surface.rs ROCKS (20 strata) and STEEP: kept in step with horizons.ranges.map.Surface by DataGenCheck
        String[] rocks = horizons.ranges.mc.FieldCondition.ROCKS;
        double steep = horizons.ranges.mc.FieldCondition.STEEP;
        JsonArray beds = new JsonArray();
        for (int k = 0; k < rocks.length; k++) beds.add(when(field("strata", k - 0.5, k + 0.5), block(rocks[k])));
        beds.add(block("minecraft:stone"));
        JsonObject strata = obj("type", "minecraft:sequence", "sequence", beds.deepCopy());
        JsonObject outer = depth(24);
        JsonObject rock = when(outer, when(field("slope", steep, Double.MAX_VALUE), obj("type", "minecraft:sequence", "sequence", beds)));
        JsonArray cover = new JsonArray();
        Object[][] codes = {
                {1, "top", "minecraft:moss_block"}, {2, "top", "minecraft:grass_block"}, {3, "bed", "minecraft:gravel"},
                {4, "bed", "minecraft:sand"}, {5, "bed", "minecraft:clay"}, {6, "bed", "minecraft:mud"},
                {7, "strata1", null}, {8, "bed", "minecraft:dirt"}, {9, "bed", "minecraft:coarse_dirt"},
                {10, "top", "minecraft:podzol"}, {11, "top", "minecraft:rooted_dirt"}, {12, "bed", "minecraft:cobblestone"},
                {13, "bed", "minecraft:mossy_cobblestone"}, {14, "top", "minecraft:packed_ice"}, {15, "bed", "minecraft:red_sand"},
                {16, "bed", "minecraft:sandstone"}, {17, "bed", "minecraft:terracotta"}, {18, "bed", "minecraft:stone"},
                {19, "bed", "minecraft:magma_block"}, {20, "bed", "minecraft:basalt"}, {21, "top", "minecraft:blue_ice"},
                {22, "strata16", null}, {23, "deep", "minecraft:basalt"}, {24, "deep", "minecraft:tuff"},
                {25, "deep", "minecraft:blackstone"}, {26, "deep", "minecraft:andesite"}};
        for (Object[] c : codes) {
            int k = (int) c[0];
            String how = (String) c[1];
            JsonObject then = switch (how) {
                case "top" -> when(depth(0), when(new JsonPrimitive("minecraft:not_underwater"), block((String) c[2])));
                case "bed" -> when(depth(1), block((String) c[2]));
                case "strata1" -> when(depth(1), strata.deepCopy());
                case "strata16" -> when(depth(16), strata.deepCopy());
                default -> when(depth(16), block((String) c[2]));
            };
            cover.add(when(field("cover", k - 0.5, k + 0.5), then));
        }
        JsonObject snow = when(new JsonPrimitive("minecraft:under_floor"), when(field("snow", 0.0, Double.MAX_VALUE),
                when(new JsonPrimitive("minecraft:not_underwater"), block("minecraft:snow_block"))));
        JsonArray all = new JsonArray();
        all.add(obj("type", "minecraft:sequence", "sequence", cover));
        all.add(rock);
        all.add(snow);
        return obj("type", "minecraft:sequence", "sequence", all);
    }

    static JsonObject field(String name, double min, double max) {
        return obj("type", "ranges:field", "field", name, "min", min, "max", max);
    }

    static JsonObject block(String name) {
        return obj("type", "minecraft:block", "result_state", name);
    }

    static JsonObject when(JsonElement cond, JsonElement then) {
        return obj("type", "minecraft:condition", "if_true", cond, "then_run", then);
    }

    static JsonObject depth(int offset) {
        return obj("type", "minecraft:stone_depth", "offset", offset, "add_surface_depth", false,
                "secondary_depth_range", 0, "surface_type", "floor");
    }

    // ---- Ranges' biomes (terrain.rs BiomeDef) ---------------------------------------------------------------------

    record Recipe(String name, JsonObject json) {
        String copyOf() {
            return json.get("copy_of").getAsString();
        }
    }

    List<Recipe> recipes() throws IOException {
        List<Recipe> list = new ArrayList<>();
        try (Stream<Path> s = Files.list(recipes)) {
            for (Path p : s.sorted().toList()) {
                String n = p.getFileName().toString();
                if (!n.endsWith(".json")) continue;
                list.add(new Recipe("ranges:" + n.substring(0, n.length() - 5), JsonParser.parseString(Files.readString(p)).getAsJsonObject()));
            }
        }
        return list;
    }

    /** terrain.rs `clones_in_biome_lists`: wherever a rule names a vanilla biome Ranges copies, it names the copy too. */
    void clonesInBiomeLists(JsonElement v) throws IOException {
        List<Recipe> defs = recipes();
        walk(v, o -> {
            JsonElement list = o.get("biome_is");
            if (list == null) return;
            if (list.isJsonPrimitive()) {
                String one = list.getAsString();
                JsonArray all = new JsonArray();
                all.add(one);
                for (Recipe d : defs) if (d.copyOf().equals(one)) all.add(d.name());
                if (all.size() > 1) o.add("biome_is", all);
            } else if (list.isJsonArray()) {
                JsonArray names = list.getAsJsonArray();
                List<String> add = new ArrayList<>();
                for (JsonElement n : names)
                    for (Recipe d : defs)
                        if (d.copyOf().equals(n.getAsString()) && !contains(names, d.name()) && !add.contains(d.name())) add.add(d.name());
                add.forEach(names::add);
            }
        });
    }

    static boolean contains(JsonArray a, String s) {
        for (JsonElement e : a) if (e.isJsonPrimitive() && e.getAsString().equals(s)) return true;
        return false;
    }

    static void merge(JsonObject into, JsonObject from) {
        for (Map.Entry<String, JsonElement> e : from.entrySet()) {
            JsonElement have = into.get(e.getKey());
            if (have != null && have.isJsonObject() && e.getValue().isJsonObject()) merge(have.getAsJsonObject(), e.getValue().getAsJsonObject());
            else into.add(e.getKey(), e.getValue().deepCopy());
        }
    }

    void biomes() throws IOException {
        for (Recipe r : recipes()) {
            String vanillaName = r.copyOf().replace("minecraft:", "");
            JsonObject v = read("minecraft/worldgen/biome/" + vanillaName + ".json").getAsJsonObject();
            JsonObject def = r.json();
            if (def.has("merge")) merge(v, def.getAsJsonObject("merge"));
            JsonArray steps = v.getAsJsonArray("features");
            List<String> remove = new ArrayList<>();
            if (def.has("remove")) for (JsonElement e : def.getAsJsonArray("remove")) remove.add(e.getAsString());
            JsonObject swaps = def.has("swap") ? def.getAsJsonObject("swap") : new JsonObject();
            for (int i = 0; i < steps.size(); i++) {
                JsonElement step = steps.get(i);
                if (step.isJsonArray()) {
                    JsonArray a = step.getAsJsonArray(), b = new JsonArray();
                    for (JsonElement n : a) {
                        String s = n.getAsString();
                        if (swaps.has(s)) s = swaps.get(s).getAsString();
                        if (!remove.contains(s)) b.add(s);
                    }
                    steps.set(i, b);
                } else if (step.isJsonPrimitive()) {
                    String s = step.getAsString();
                    if (swaps.has(s)) s = swaps.get(s).getAsString();
                    steps.set(i, remove.contains(s) ? new JsonArray() : new JsonPrimitive(s));
                }
            }
            for (String key : new String[] {"prepend", "append"}) {
                if (!def.has(key)) continue;
                for (Map.Entry<String, JsonElement> e : def.getAsJsonObject(key).entrySet()) {
                    int i = STEPS.indexOf(e.getKey());
                    if (i < 0) throw new IOException("unknown step " + e.getKey() + " in " + r.name());
                    while (steps.size() <= i) steps.add(new JsonArray());
                    if (!steps.get(i).isJsonArray()) {
                        JsonArray one = new JsonArray();
                        one.add(steps.get(i));
                        steps.set(i, one);
                    }
                    JsonArray step = steps.get(i).getAsJsonArray(), made = new JsonArray();
                    if (key.equals("prepend")) {
                        for (JsonElement n : e.getValue().getAsJsonArray()) made.add(n);
                        made.addAll(step);
                    } else {
                        made.addAll(step);
                        for (JsonElement n : e.getValue().getAsJsonArray()) made.add(n);
                    }
                    steps.set(i, made);
                }
            }
            put("ranges/worldgen/biome/" + r.name().substring("ranges:".length()) + ".json", v);
        }
        // a copy is a member of every tag its vanilla biome is (the "biome_tags" bundle)
        Path tags = vanilla.resolve("minecraft/tags/worldgen/biome");
        List<Path> files = new ArrayList<>();
        try (Stream<Path> s = Files.walk(tags)) {
            s.filter(p -> p.toString().endsWith(".json")).forEach(files::add);
        }
        Collections.sort(files);
        List<Recipe> defs = recipes();
        for (Path p : files) {
            JsonObject t = JsonParser.parseString(Files.readString(p)).getAsJsonObject();
            JsonArray values = t.getAsJsonArray("values");
            JsonArray added = new JsonArray();
            for (Recipe d : defs)
                if (contains(values, d.copyOf()) && !contains(values, d.name())) added.add(d.name());
            if (added.isEmpty()) continue;
            String rel = tags.relativize(p).toString().replace('\\', '/');
            put("minecraft/tags/worldgen/biome/" + rel, obj("replace", false, "values", added));
        }
    }

    /** Vanilla's tree features copied as ranges:stock/NAME (terrain.rs bundle "placed_features"): the groves' rule. */
    void stock() throws IOException {
        for (String v : horizons.ranges.map.Trees.STOCK) {
            String n = v.startsWith("minecraft:") ? v.substring(10) : v;
            Path p = vanilla.resolve("minecraft/worldgen/placed_feature/" + n + ".json");
            if (!Files.exists(p)) throw new IOException("no vanilla placed feature " + v);
            put("ranges/worldgen/placed_feature/stock/" + n + ".json", JsonParser.parseString(Files.readString(p)));
        }
    }

    // ---- running -----------------------------------------------------------------------------------------------------

    Map<String, String> make() throws IOException {
        densities();
        settings();
        rules();
        biomes();
        stock();
        return out;
    }

    /** Vanilla's data folder inside the Minecraft jar on the classpath. */
    static FileSystem minecraftJar() throws IOException {
        var url = DataGen.class.getClassLoader().getResource("data/minecraft/worldgen/noise_settings/overworld.json");
        if (url == null) throw new IOException("no vanilla data on the classpath");
        String s = url.toString();
        URI jar = URI.create(s.substring(0, s.indexOf("!/")));
        try {
            return FileSystems.newFileSystem(jar, Map.of());
        } catch (java.nio.file.FileSystemAlreadyExistsException e) {
            return FileSystems.getFileSystem(jar);
        }
    }

    /** The files as made now (path under data/ → text), from the jar and the Rust tree's recipes. */
    public static Map<String, String> generate(Path rustWorldgen) throws IOException {
        FileSystem fs = minecraftJar();
        return new DataGen(fs.getPath("/data"), rustWorldgen.resolve("biome")).make();
    }

    /** Writes the files under {@code resources/data} (args: the Rust worldgen folder, the resources folder). */
    public static void main(String[] args) throws IOException {
        Map<String, String> files = generate(Path.of(args[0]));
        Path data = Path.of(args[1]).resolve("data");
        for (Map.Entry<String, String> e : files.entrySet()) {
            Path p = data.resolve(e.getKey());
            Files.createDirectories(p.getParent());
            Files.writeString(p, e.getValue(), StandardCharsets.UTF_8);
        }
        System.out.println("dataGen: wrote " + files.size() + " files under " + data);
    }

    static String readStream(InputStream in) throws IOException {
        return new String(in.readAllBytes(), StandardCharsets.UTF_8);
    }
}
