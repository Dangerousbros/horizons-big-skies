package horizons.bigskies.world;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * The wire between Big Skies' client and server halves (skies/native/glue.rs {@code Writer}, {@code Reader}):
 * little-endian numbers, strings as a length and UTF-8 bytes. Requests: 0 commands, 3 a column read, 5 a climate
 * read, 7 which world; sent in batches (9). Answers: 11 columns, 12 climate, 13 the world's key.
 */
public final class Wire {
    /** A message's bytes at most (glue.rs MESSAGE: the channel's 30 000, less room for its header). */
    public static final int MESSAGE = 28_000;
    /** Columns a read asks in one message (8 bytes each). */
    public static final int READ_COLUMNS = 3000;

    private Wire() {}

    public static final class Writer {
        private byte[] b = new byte[64];
        private int n;

        public Writer(int kind) {
            u8(kind);
        }

        private void room(int more) {
            if (n + more > b.length) {
                b = Arrays.copyOf(b, Math.max(b.length * 2, n + more));
            }
        }

        public Writer u8(int v) {
            room(1);
            b[n++] = (byte) v;
            return this;
        }

        public Writer u16(int v) {
            room(2);
            b[n++] = (byte) v;
            b[n++] = (byte) (v >>> 8);
            return this;
        }

        public Writer u32(int v) {
            room(4);
            for (int i = 0; i < 4; i++) {
                b[n++] = (byte) (v >>> (8 * i));
            }
            return this;
        }

        public Writer i32(int v) {
            return u32(v);
        }

        public Writer f32(float v) {
            return u32(Float.floatToRawIntBits(v));
        }

        public Writer bytes(byte[] v) {
            room(v.length);
            System.arraycopy(v, 0, b, n, v.length);
            n += v.length;
            return this;
        }

        public Writer str(String s) {
            byte[] v = s.getBytes(StandardCharsets.UTF_8);
            u32(v.length);
            return bytes(v);
        }

        public Writer strs(List<String> v) {
            u32(v.size());
            for (String s : v) {
                str(s);
            }
            return this;
        }

        public int length() {
            return n;
        }

        public byte[] done() {
            return Arrays.copyOf(b, n);
        }
    }

    /** Reads a message; each read throws {@link Short} past the end (glue.rs returns None). */
    public static final class Reader {
        private final ByteBuffer b;

        public Reader(byte[] data) {
            b = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        }

        public boolean more() {
            return b.hasRemaining();
        }

        public int remaining() {
            return b.remaining();
        }

        private void need(int k) {
            if (b.remaining() < k) {
                throw new Short();
            }
        }

        public byte[] take(int k) {
            need(k);
            byte[] v = new byte[k];
            b.get(v);
            return v;
        }

        public int u8() {
            need(1);
            return b.get() & 0xff;
        }

        public int u16() {
            need(2);
            return b.getShort() & 0xffff;
        }

        public int u32() {
            need(4);
            return b.getInt();
        }

        public int i32() {
            return u32();
        }

        public float f32() {
            need(4);
            return b.getFloat();
        }

        public String str() {
            int k = u32();
            if (k < 0) {
                throw new Short();
            }
            return new String(take(k), StandardCharsets.UTF_8);
        }

        public List<String> strs() {
            int k = u32();
            if (k < 0 || k > b.remaining() / 4) {
                throw new Short();
            }
            List<String> v = new ArrayList<>(k);
            for (int i = 0; i < k; i++) {
                v.add(str());
            }
            return v;
        }

        /** Columns: a count, then x z pairs. */
        public int[] columns() {
            int k = u32();
            if (k < 0 || k > b.remaining() / 8) {
                throw new Short();
            }
            int[] v = new int[k * 2];
            for (int i = 0; i < k * 2; i++) {
                v[i] = i32();
            }
            return v;
        }
    }

    /** A message ended early (a bad request or answer). */
    public static final class Short extends RuntimeException {
        public Short() {
            super("a message ended early", null, false, false);
        }
    }

    /** glue.rs {@code world_key}: a world's seed and folder, hashed (FNV-1a, 64 bits), in hex. */
    public static String worldKey(long seed, String dir) {
        long h = 0xcbf29ce484222325L;
        byte[] s = new byte[8];
        for (int i = 0; i < 8; i++) {
            s[i] = (byte) (seed >>> (8 * i));
        }
        for (byte x : s) {
            h = (h ^ (x & 0xff)) * 0x100000001b3L;
        }
        for (byte x : dir.getBytes(StandardCharsets.UTF_8)) {
            h = (h ^ (x & 0xff)) * 0x100000001b3L;
        }
        return String.format("%016x", h);
    }

    /** glue.rs {@code weather_command}: whether {@code line} is one of the commands Skies runs (vanilla's weather). */
    public static boolean weatherCommand(String line) {
        String[] w = line.replaceFirst("^/+", "").trim().split("\\s+");
        if (w.length < 2 || w.length > 3 || !w[0].equals("weather") || !(w[1].equals("clear") || w[1].equals("rain") || w[1].equals("thunder"))) {
            return false;
        }
        if (w.length == 3) {
            try {
                return Long.parseLong(w[2]) >= 0 && Long.parseLong(w[2]) <= 0xffffffffL;
            } catch (NumberFormatException e) {
                return false;
            }
        }
        return true;
    }
}
