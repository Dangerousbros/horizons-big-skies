package horizons.ranges.headless.checks;

import java.util.List;

/**
 * caves/deep against Rust: chunks filled over the probe's made-up vanilla caves (CavesDeepParity.base), settled and unsettled: the blocks set, the pours, the decoration, and the settle faults (settle.rs faults) before and after (goldens/caves-deep-chunks.txt, from java/ranges/rust-probe/caves-deep built with
 * {@code --features full}). The run is shared with the other CavesDeep*Check classes ({@link CavesDeepParity}).
 */
public final class CavesDeepChunksCheck implements Check {
    @Override
    public String name() {
        return "caves deep chunks";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        CavesDeepParity p = CavesDeepParity.get();
        boolean ok = CavesDeepParity.same("caves-deep-chunks.txt", p.chunks, out);
        out.add(String.format("  Java: %d chunks, fill (settled) %.2f ms a chunk, decorate %.2f ms a chunk (cold); warm %.2f and %.2f", p.nChunks, p.fillMs, p.decorateMs, p.fillWarmMs, p.decorateWarmMs));
        return ok;
    }
}
