package horizons.ranges.headless.checks;

import horizons.ranges.headless.DataGen;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;

/** The committed worldgen data is what DataGen makes now (else: run gradlew :ranges:dataGen and commit). */
public final class DataGenCheck implements Check {
    @Override
    public String name() {
        return "dataGen";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        String rust = System.getProperty("ranges.rustWorldgen", "../../ranges/native/worldgen");
        Map<String, String> files = DataGen.generate(Path.of(rust));
        int bad = 0;
        for (Map.Entry<String, String> e : files.entrySet()) {
            String have;
            try (InputStream in = DataGenCheck.class.getClassLoader().getResourceAsStream("data/" + e.getKey())) {
                have = in == null ? null : new String(in.readAllBytes(), StandardCharsets.UTF_8).replace("\r\n", "\n");
            }
            if (!e.getValue().equals(have)) {
                if (bad++ < 5) out.add("  dataGen: " + (have == null ? "missing " : "differs ") + e.getKey());
            }
        }
        out.add("  dataGen: " + files.size() + " files, " + bad + " differ" + (bad > 0 ? " (run gradlew :ranges:dataGen)" : ""));
        return bad == 0;
    }
}
