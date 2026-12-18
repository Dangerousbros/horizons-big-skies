package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.motes.Sprites;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

/**
 * The motes' sprite sheet (Sprites, a port of sprites.rs): byte for byte the Rust's, and sprites.rs's own tests.
 *
 * <p>The golden hashes are the Rust's: sprites.rs compiled on its own (rustc, sprites.rs included by path, unedited)
 * printing the 64-bit FNV-1a of {@code sheet()}, of each cell's 16 rows, and of {@code leaf_art} with the test's two
 * game textures (2026-12-16).
 */
final class SpritesCheck {
	private SpritesCheck() {
	}

	private static final long SHEET = 0x95bc74a4329be1d6L;
	private static final long LEAF_ART = 0xbaa234333d67a95cL;
	private static final long[] CELLS = {
			0x89bfa3a928539725L, 0x33a6dd13f9b01af5L, 0xccedf9a642fd2c0dL, 0xf802dbc84f404fd2L,
			0xc255e60131a397e4L, 0x0996fc15cda4831cL, 0xe654cf434a29084dL, 0x515861477536a64dL,
			0x0d5a34d7a7a015a5L, 0x45c0fdbe755a27b6L, 0x92cd3b0088bf8ccaL, 0x6a0fd4fd5922651bL,
			0x53b777f3ad223003L, 0x07f8ae98ccef1ca8L, 0x3e0c2ea5f369caddL, 0x73914d49c4c69b33L,
			0xf5819d996cdfb4d1L, 0x3d8d8a3c7cdffb06L, 0xaf4c1b87d245510bL, 0x2cfa49373cbeef32L,
			0xc694b09a28017ae5L, 0xe4bf4894eee53411L, 0xed72ac1ffbcd6318L, 0x8704606503cb75d6L,
			0xdd505865bca346efL, 0x4d6a0b1100596a67L, 0xd5730db7805a0f21L, 0xbd5ed3fc00da089eL,
	};

	static long fnv(byte[] bytes) {
		long h = 0xcbf29ce484222325L;
		for (byte b : bytes) {
			h ^= b & 0xFF;
			h *= 0x100000001b3L;
		}
		return h;
	}

	private static int alpha(byte[] pixels, int x, int y, int cell) {
		return pixels[(y * Sprites.WIDTH + cell * Sprites.CELL + x) * 4 + 3] & 0xFF;
	}

	static void run() {
		byte[] pixels = Sprites.sheet();
		int W = Sprites.WIDTH, C = Sprites.CELL;

		// byte for byte the Rust's
		check(fnv(pixels) == SHEET, String.format(Locale.ROOT, "the sheet is the Rust's byte for byte (%016x)", fnv(pixels)));
		List<Integer> differ = new ArrayList<>();
		for (int cell = 0; cell < Sprites.CELLS; cell++) {
			byte[] rows = new byte[C * C * 4];
			for (int y = 0; y < C; y++) {
				System.arraycopy(pixels, (y * W + cell * C) * 4, rows, y * C * 4, C * 4);
			}
			if (fnv(rows) != CELLS[cell]) {
				differ.add(cell);
			}
		}
		check(differ.isEmpty(), "each of the 28 cells is the Rust's" + (differ.isEmpty() ? "" : " (differ: " + differ + ")"));

		// every_cell_has_something_and_soft_cells_fade_at_their_edges
		check(pixels.length == W * Sprites.HEIGHT * 4, "the sheet is " + W + " by " + Sprites.HEIGHT + " RGBA");
		boolean lit = true;
		for (int cell = 0; cell < Sprites.CELLS; cell++) {
			int n = 0;
			for (int i = 0; i < C * C; i++) {
				if (alpha(pixels, i % C, i / C, cell) > 0) {
					n++;
				}
			}
			lit &= n > 8;
		}
		check(lit, "every cell has something in it");
		boolean soft = true;
		for (int cell : new int[]{1, 7, 8, 9, 10, 11}) {
			for (int k = 0; k < C; k++) {
				int[][] at = {{k, 0}, {k, C - 1}, {0, k}, {C - 1, k}};
				for (int[] p : at) {
					soft &= alpha(pixels, p[0], p[1], cell) < 24;
				}
			}
		}
		check(soft, "the soft cells fade out at their edges");

		// the_games_leaves_take_the_leaf_cells
		byte[] art = Sprites.leafArt(name -> switch (name) {
			case "particle/leaf_0" -> new Sprites.Texture(5, 5, repeat(new int[]{120, 120, 120, 255}, 25));
			case "particle/cherry_0" -> new Sprites.Texture(3, 3, repeat(new int[]{247, 185, 220, 255}, 9));
			default -> null;
		});
		check(fnv(art) == LEAF_ART, String.format(Locale.ROOT, "the leaf cells from the game's textures are the Rust's (%016x)", fnv(art)));
		int stride = Sprites.Leaf.COUNT * C;
		check(Arrays.equals(px(art, stride, 0, 0, 0), new int[]{120, 120, 120, 255}), "a 5 by 5 leaf, scaled by 3, from the cell's corner");
		check(Arrays.equals(px(art, stride, 0, 15, 15), new int[]{0, 0, 0, 0}), "... and the half texel left over clear");
		check(Arrays.equals(px(art, stride, 2, 7, 7), new int[]{247, 185, 220, 255}), "a 3 by 3 petal, scaled by 5");
		check(px(art, stride, 1, 8, 8)[3] == 255 || px(art, stride, 1, 4, 4)[3] == 255, "the rest are this mod's own");
		check((int) Sprites.Leaf.TINTED == Sprites.Leaf.FROM, "the tinted leaves are the first leaf cells");
		check((int) Sprites.Leaf.YELLOW_POPLAR == Sprites.Leaf.FROM + Sprites.Leaf.COUNT - 1, "the yellow poplar's is the last");
		check(Sprites.Leaf.FROM + Sprites.Leaf.COUNT == Sprites.BEACH_FROM, "the beach's finds follow the leaves");
		check(Sprites.BEACH_FROM + 8 == Sprites.CELLS, "and fill the sheet");

		// the_art_is_sixteen_square
		boolean square = true;
		try {
			for (String field : new String[]{"FLUFF", "WINGS_OPEN", "WINGS_HALF", "WINGS_SHUT", "SPARKLE", "SCALLOP", "CONCH",
					"COCKLE", "STARFISH", "PEBBLE", "MUSSEL", "DRIFTWOOD", "KELP"}) {
				var f = Sprites.class.getDeclaredField(field);
				f.setAccessible(true);
				String[] rows = (String[]) f.get(null);
				square &= rows.length == C;
				for (String row : rows) {
					square &= row.length() == C;
				}
			}
		} catch (ReflectiveOperationException e) {
			square = false;
		}
		check(square, "the art is sixteen square");
		say("  sprite sheet " + W + " x " + Sprites.HEIGHT + ", " + Sprites.CELLS + " cells");
	}

	private static byte[] repeat(int[] rgba, int n) {
		byte[] out = new byte[rgba.length * n];
		for (int i = 0; i < out.length; i++) {
			out[i] = (byte) rgba[i % rgba.length];
		}
		return out;
	}

	private static int[] px(byte[] art, int stride, int k, int x, int y) {
		int i = (y * stride + k * Sprites.CELL + x) * 4;
		return new int[]{art[i] & 0xFF, art[i + 1] & 0xFF, art[i + 2] & 0xFF, art[i + 3] & 0xFF};
	}
}
