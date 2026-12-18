package horizons.wilds.motes;

import java.util.function.Function;

/**
 * The motes' sprite sheet, drawn here rather than shipped: twenty-eight 16 by 16 cells in a row, white and grey so each
 * mote tints its own. A port of sprites.rs, byte for byte (SpritesCheck holds it to the Rust's sheet).
 *
 * <p>The hard-edged cells are pixel art at the game's own grain (16 texels to a block); the soft ones (a firefly's
 * halo, mist, foam, steam, a swirl) are smooth and sampled smooth. The last eight are falling leaves (wind.rs): this
 * mod's own little leaves until the game's resources are read, then the game's own leaf sprites in their place
 * ({@link #leafArt}), so a resource pack's leaves fall too. After them, what the sea leaves on a beach (beach.rs):
 * shells, a starfish, a pebble, a mussel, driftwood, wrack, seen from above, pixel art too.
 *
 * <p>Nothing here touches the game. (Rust's {@code f32} sums are kept as {@code float} in the same order, and its
 * {@code u32} hashing as wrapping {@code int}s, so the bytes come out the same.)
 */
public final class Sprites {
	private Sprites() {
	}

	public static final int CELL = 16;
	public static final int CELLS = 28;
	/**
	 * The first of the soft cells past the glow (mist, foam, a streak, a plume, a swirl): the motes' shader samples
	 * these smooth.
	 */
	public static final int SOFT_FROM = 7;
	public static final int WIDTH = CELL * CELLS;

	/** The leaves' cells (wind.rs), sharp pixel art like the game's: the first of them, and each kind's first and how many. */
	public static final class Leaf {
		private Leaf() {
		}

		public static final int FROM = 12;
		public static final int COUNT = 8;
		public static final float TINTED = 12.0f;
		public static final int TINTED_N = 2;
		public static final float CHERRY = 14.0f;
		public static final int CHERRY_N = 2;
		public static final float PALE_OAK = 16.0f;
		public static final float RED_POPLAR = 17.0f;
		public static final float ORANGE_POPLAR = 18.0f;
		public static final float YELLOW_POPLAR = 19.0f;
		/**
		 * The game's own textures for each leaf cell in turn ({@code particle/leaf_0}, ...): one of each kind's dozen
		 * turns (the game draws a falling leaf as one of them, turning; here the quad turns).
		 */
		public static final String[] TEXTURES = {
				"particle/leaf_0",
				"particle/leaf_6",
				"particle/cherry_0",
				"particle/cherry_5",
				"particle/pale_oak_0",
				"particle/red_poplar_1",
				"particle/orange_poplar_1",
				"particle/yellow_poplar_1",
		};
	}

	public static final int HEIGHT = CELL;

	/** The beach's finds' cells (beach.rs), after the leaves. */
	public static final int BEACH_FROM = 20;

	/** What the sea leaves on a beach (beach.rs), lying flat, seen from above: tinted each its own colour. */
	static final String[] SCALLOP = {
			"................",
			"................",
			"....wWwWwWwW....",
			"...wWgWgWgWgW...",
			"..wWgWgWgWgWgW..",
			"..WgWgWgWgWgWg..",
			"..wWgWgWgWgWgw..",
			"...WgWgWgWgWg...",
			"...wWgWgWgWgw...",
			"....WgWgWgWg....",
			".....WgWgWg.....",
			"......WgWg......",
			".....gWWWWg.....",
			".....gwggwg.....",
			"................",
			"................",
	};
	static final String[] CONCH = {
			"................",
			"................",
			"..........gg....",
			".........gWwg...",
			"........gWWWw...",
			".......wWWgWw...",
			"......wWWgWWg...",
			".....wWWgWWw....",
			"....wWWgWWWg....",
			"...wWWWWWWw.....",
			"..wWWWgWWwg.....",
			"..wWWgWWwg......",
			"...gwWWwg.......",
			"....ggg.........",
			"................",
			"................",
	};
	static final String[] COCKLE = {
			"................",
			"................",
			"................",
			".....wWwWwW.....",
			"....wWgWgWgW....",
			"...wWgWgWgWgw...",
			"...WgWgWgWgWg...",
			"...wWgWgWgWgw...",
			"...WgWgWgWgWg...",
			"....WgWgWgWg....",
			".....gWgWgg.....",
			"......gWWg......",
			"................",
			"................",
			"................",
			"................",
	};
	static final String[] STARFISH = {
			"................",
			".......ww.......",
			".......Ww.......",
			"......wWWw......",
			"......WgWW......",
			"ww...wWWWWw...ww",
			".wWWWWWgWWWWWWw.",
			"..wWWgWWWWgWWw..",
			"....wWWWWWWw....",
			"....wWWgWWWw....",
			"...wWWw..wWWw...",
			"...WWw....wWW...",
			"..wWw......wWw..",
			"..Ww........wW..",
			".ww..........ww.",
			"................",
	};
	static final String[] PEBBLE = {
			"................",
			"................",
			"................",
			"................",
			"......wwww......",
			"....wWWWWWWw....",
			"...wWWWWWWWWw...",
			"...WWWWWWWWWg...",
			"...wWWWWWWWgg...",
			"....gWWWWWgg....",
			".....gggggg.....",
			"................",
			"................",
			"................",
			"................",
			"................",
	};
	static final String[] MUSSEL = {
			"................",
			"................",
			"...........gg...",
			"..........gWWg..",
			".........gWWWw..",
			"........gWWWWg..",
			".......gWWWWWg..",
			"......gWWWWWg...",
			".....gWWWWWWg...",
			"....gWWWWWWg....",
			"...gWWWWWwg.....",
			"...gWWWwgg......",
			"....gggg........",
			"................",
			"................",
			"................",
	};
	static final String[] DRIFTWOOD = {
			"................",
			"................",
			"................",
			"................",
			"................",
			"..gggwwwwggwww..",
			".gWWWWwWWWWWWWg.",
			"gWWgWWWWWwWWgWWg",
			"gWwWWWWgWWWWWWWg",
			".gWWWWWWWWgWWWg.",
			"..ggwwwggwwwggg.",
			"................",
			"................",
			"................",
			"................",
			"................",
	};
	static final String[] KELP = {
			"................",
			"...g............",
			"...wg......g....",
			"....wg....gw....",
			".....wg..gw.....",
			"..g...wggw...g..",
			"..wg..gWWg..gw..",
			"...wgwWWWWwgw...",
			"....gWWgWWWg....",
			"...gwWWWWgWwg...",
			"..gw.gWWWWg.wg..",
			".gw..wg..gw..wg.",
			".w..wg....gw..w.",
			"....g......g....",
			"................",
			"................",
	};

	static final String[][] BEACH_ART = {SCALLOP, CONCH, COCKLE, STARFISH, PEBBLE, MUSSEL, DRIFTWOOD, KELP};

	/** {@code .} clear, {@code W} white, {@code w} light grey, {@code g} grey, {@code k} near black (a body: it stays dark under any tint). */
	static final String[] FLUFF = {
			"................",
			"................",
			"......w...w.....",
			"...w...w.w...w..",
			"....w..w.w..w...",
			".....w.wWw.w....",
			"..www.wWWWw.www.",
			".....wWWWWWw....",
			"..www.wWWWw.www.",
			".....w.wgw.w....",
			"....w...g...w...",
			"........g.......",
			"........g.......",
			"........k.......",
			"........k.......",
			"................",
	};
	static final String[] WINGS_OPEN = {
			"................",
			"................",
			".WWW........WWW.",
			"WWWWW......WWWWW",
			"WWgWWW....WWWgWW",
			"WWWWWWW.k.WWWWWW",
			".WWWWWWWkWWWWWW.",
			"..WWWWWWkWWWWW..",
			"...wWWWWkWWWw...",
			"..wWWWWWkWWWWw..",
			".wWWgWWWkWWgWWw.",
			".wWWWWW.k.WWWWw.",
			"..wwWW......WWw.",
			"................",
			"................",
			"................",
	};
	static final String[] WINGS_HALF = {
			"................",
			"................",
			"...WW......WW...",
			"..WWWW....WWWW..",
			"..WgWWW..WWWgW..",
			"..WWWWW.k.WWWW..",
			"...WWWWWkWWWW...",
			"....WWWWkWWW....",
			"....wWWWkWWw....",
			"...wWWWWkWWWw...",
			"...wWgWWkWgWw...",
			"...wWWW.k.WWw...",
			"....wW......w...",
			"................",
			"................",
			"................",
	};
	static final String[] WINGS_SHUT = {
			"................",
			"................",
			".....WW..WW.....",
			".....WWW.WW.....",
			".....WgWWgW.....",
			"......WWkWW.....",
			"......WWkW......",
			".......WkW......",
			".......wkw......",
			"......wWkWw.....",
			"......wgkgw.....",
			"......wWkWw.....",
			".......w.w......",
			"................",
			"................",
			"................",
	};
	static final String[] SPARKLE = {
			"................",
			"................",
			"................",
			"........W.......",
			"........W.......",
			"........W.......",
			".......wWw......",
			"...WWWWWWWWWW...",
			".......wWw......",
			"........W.......",
			"........W.......",
			"........W.......",
			"................",
			"................",
			"................",
			"................",
	};

	/** A leaf's art (5 by 5) and its colour. */
	record LeafArt(String[] art, int[] color) {
	}

	/**
	 * The leaves until the game's are read: {@code #} a dark texel, {@code +} a mid one, {@code o} a light one; and
	 * each cell's colour (white for the grey leaf the game tints).
	 */
	static final LeafArt[] LEAF_ART = {
			new LeafArt(new String[]{"....+", ".oo+.", "oo+#.", "o+##.", "##..."}, new int[]{255, 255, 255}),
			new LeafArt(new String[]{"++...", "#o++.", "##o+.", ".##o.", "....o"}, new int[]{255, 255, 255}),
			new LeafArt(new String[]{".o+..", "oo+..", "o++..", ".....", "....."}, new int[]{247, 180, 214}),
			new LeafArt(new String[]{"+o...", "o++..", ".+o..", ".....", "....."}, new int[]{226, 120, 176}),
			new LeafArt(new String[]{"....+", ".oo+.", "oo+#.", "o+##.", "##..."}, new int[]{128, 133, 125}),
			new LeafArt(new String[]{"....+", ".oo+.", "oo+#.", "o+##.", "##..."}, new int[]{205, 58, 44}),
			new LeafArt(new String[]{"....+", ".oo+.", "oo+#.", "o+##.", "##..."}, new int[]{232, 128, 42}),
			new LeafArt(new String[]{"....+", ".oo+.", "oo+#.", "o+##.", "##..."}, new int[]{250, 196, 40}),
	};

	/** A texture as the game gives it: width, height and RGBA pixels, rows top first. */
	public record Texture(int width, int height, byte[] rgba) {
	}

	/**
	 * Writes a small texture ({@code w} by {@code h}, RGBA) into leaf cell {@code k} of {@code pixels} ({@code stride}
	 * pixels a row), scaled up by whole texels to fill the cell as near as it can, and centred.
	 */
	static void blitLeaf(byte[] pixels, int stride, int k, int w, int h, byte[] rgba) {
		int scale = Math.max(CELL / Math.max(Math.max(w, h), 1), 1);
		int ox = (CELL - Math.min(w * scale, CELL)) / 2, oy = (CELL - Math.min(h * scale, CELL)) / 2;
		int x0 = k * CELL;
		for (int y = 0; y < CELL; y++) {
			for (int x = 0; x < CELL; x++) {
				int i = (y * stride + x0 + x) * 4;
				pixels[i] = 0;
				pixels[i + 1] = 0;
				pixels[i + 2] = 0;
				pixels[i + 3] = 0;
			}
		}
		for (int ty = 0; ty < h; ty++) {
			for (int tx = 0; tx < w; tx++) {
				int t = (ty * w + tx) * 4;
				for (int sy = 0; sy < scale; sy++) {
					for (int sx = 0; sx < scale; sx++) {
						int x = ox + tx * scale + sx, y = oy + ty * scale + sy;
						if (x < CELL && y < CELL) {
							int i = (y * stride + x0 + x) * 4;
							System.arraycopy(rgba, t, pixels, i, 4);
						}
					}
				}
			}
		}
	}

	/**
	 * The leaf cells, {@code Leaf.COUNT * CELL} by {@code CELL} RGBA, made from the game's own textures where
	 * {@code texture} gives them (name to width, height and RGBA pixels; null for none), this mod's own art where it
	 * doesn't. Written over the sheet from {@code Leaf.FROM}.
	 */
	public static byte[] leafArt(Function<String, Texture> texture) {
		int stride = Leaf.COUNT * CELL;
		byte[] pixels = new byte[stride * CELL * 4];
		for (int k = 0; k < Leaf.COUNT; k++) {
			Texture t = texture.apply(Leaf.TEXTURES[k]);
			if (t != null && t.width() > 0 && t.height() > 0 && t.width() <= 16 && t.height() <= 64
					&& t.rgba().length >= t.width() * t.width() * 4) {
				// (an animated texture is its frames one under another: the first will do)
				blitLeaf(pixels, stride, k, t.width(), t.width(), t.rgba());
			} else {
				LeafArt art = LEAF_ART[k];
				byte[] rgba = new byte[5 * 5 * 4];
				for (int y = 0; y < 5; y++) {
					String row = art.art()[y];
					for (int x = 0; x < row.length(); x++) {
						float shade;
						switch (row.charAt(x)) {
							case '#' -> shade = 0.55f;
							case '+' -> shade = 0.75f;
							case 'o' -> shade = 0.95f;
							default -> {
								continue;
							}
						}
						int i = (y * 5 + x) * 4;
						rgba[i] = (byte) u8(art.color()[0] * shade);
						rgba[i + 1] = (byte) u8(art.color()[1] * shade);
						rgba[i + 2] = (byte) u8(art.color()[2] * shade);
						rgba[i + 3] = (byte) 255;
					}
				}
				blitLeaf(pixels, stride, k, 5, 5, rgba);
			}
		}
		return pixels;
	}

	static void stamp(byte[] pixels, int cell, String[] art) {
		for (int y = 0; y < art.length; y++) {
			String row = art[y];
			for (int x = 0; x < row.length(); x++) {
				int value;
				switch (row.charAt(x)) {
					case 'W' -> value = 255;
					case 'w' -> value = 205;
					case 'g' -> value = 140;
					case 'k' -> value = 28;
					default -> {
						continue;
					}
				}
				int i = (y * WIDTH + cell * CELL + x) * 4;
				pixels[i] = (byte) value;
				pixels[i + 1] = (byte) value;
				pixels[i + 2] = (byte) value;
				pixels[i + 3] = (byte) 255;
			}
		}
	}

	static float hash(int x, int y) {
		int h = x * 0x85EB_CA6B ^ y * 0xC2B2_AE35 ^ 0x5bd1_e995;
		h ^= h >>> 15;
		h *= 0x2C1B_3C6D;
		h ^= h >>> 12;
		return (float) (h & 0xFFFF) / 65_535.0f;
	}

	/** Rust's {@code as u8} from a float: truncated toward zero, saturating at 0 and 255 (NaN as 0). */
	static int u8(float v) {
		if (!(v > 0.0f)) {
			return 0;
		}
		return v >= 255.0f ? 255 : (int) v;
	}

	private static float clamp01(float v) {
		return Math.clamp(v, 0.0f, 1.0f);
	}

	private static void put(byte[] pixels, int i, int r, int g, int b, int a) {
		pixels[i] = (byte) r;
		pixels[i + 1] = (byte) g;
		pixels[i + 2] = (byte) b;
		pixels[i + 3] = (byte) a;
	}

	private static float noise(int x, int y, int scale, int salt) {
		return 0.55f * hash(x / scale + salt, y / scale)
				+ 0.3f * hash(x / Math.max(scale / 2, 1) + salt * 3, y / Math.max(scale / 2, 1) + 7)
				+ 0.15f * hash(x + salt, y - salt);
	}

	private static float edge(float r) {
		return clamp01((1.0f - r) / 0.35f);
	}

	private static final float TAU = (float) (Math.PI * 2.0);

	/** The sheet: {@code WIDTH} by {@code HEIGHT} RGBA pixels, rows top first, straight (not premultiplied) alpha. */
	public static byte[] sheet() {
		byte[] pixels = new byte[WIDTH * HEIGHT * 4];
		// 0: a plain square, the pixel mote
		for (int y = 0; y < CELL; y++) {
			for (int x = 0; x < CELL; x++) {
				put(pixels, (y * WIDTH + x) * 4, 255, 255, 255, 255);
			}
		}
		// 1: a soft round glow; 7: a ragged puff of mist
		for (int y = 0; y < CELL; y++) {
			for (int x = 0; x < CELL; x++) {
				float dx = ((float) x + 0.5f) / (float) CELL * 2.0f - 1.0f, dy = ((float) y + 0.5f) / (float) CELL * 2.0f - 1.0f;
				float r = (float) Math.sqrt(dx * dx + dy * dy);
				float glow = (float) Math.pow(clamp01(1.0f - r), 2.2f);
				put(pixels, (y * WIDTH + CELL + x) * 4, 255, 255, 255, u8(glow * 255.0f));
				// (lumps a few pixels across, fading to nothing well inside the cell's edge)
				float lump = 0.5f * hash(x / 4, y / 4) + 0.3f * hash(x / 2 + 9, y / 2) + 0.2f * hash(x, y + 5);
				float puff = (float) Math.pow(clamp01(1.0f - r * 1.08f), 1.3f) * (0.45f + 0.75f * lump);
				put(pixels, (y * WIDTH + 7 * CELL + x) * 4, 255, 255, 255, u8(clamp01(puff) * 255.0f));
			}
		}
		// 8: a patch of foam, lacy (holes through it), soft at its edge; 9: a streak of foam, long along x, lumpy;
		// 10: a plume of steam, soft all through, faintly lumpy (not banded: wisps in bands, spun and drawn large and
		// bright, read as hard crescents hanging in the air); 11: a swirl, an arc winding in toward its middle
		for (int y = 0; y < CELL; y++) {
			for (int x = 0; x < CELL; x++) {
				float dx = ((float) x + 0.5f) / (float) CELL * 2.0f - 1.0f, dy = ((float) y + 0.5f) / (float) CELL * 2.0f - 1.0f;
				float r = (float) Math.sqrt(dx * dx + dy * dy);
				float lace = clamp01((noise(x, y, 3, 11) - 0.3f) * 2.6f);
				float foam = edge(r * 1.06f) * (0.35f + 0.65f * lace);
				float q = dy / 0.42f;
				float lng = (float) Math.sqrt(dx * dx + q * q);
				float streak = edge(lng * 1.04f) * (0.45f + 0.55f * clamp01((noise(x, y, 2, 23) - 0.25f) * 2.2f));
				float lumps = 0.5f * noise(x, y, 6, 31) + 0.3f * noise(x, y, 10, 37) + 0.2f * noise(x, y, 3, 43);
				float plume = (float) Math.exp(-3.4f * r * r) * edge(r * 1.02f) * (0.62f + 0.38f * lumps);
				float angle = (float) Math.atan2(dy, dx);
				angle = angle % TAU;
				if (angle < 0.0f) {
					angle += TAU;
				}
				float swirl = 0.0f;
				for (int turn = 0; turn < 2; turn++) {
					float a = angle + (float) turn * TAU;
					// (the arc's radius falls from the rim in toward the middle over a turn and a half)
					float along = a / (1.5f * TAU);
					if (along <= 1.0f) {
						float arc = 0.82f - 0.62f * along;
						float d = (r - arc) / 0.11f;
						float band = (float) Math.exp(-(d * d));
						swirl = Math.max(swirl, band * (1.0f - along * 0.7f));
					}
				}
				swirl *= edge(r * 1.05f) * (0.6f + 0.4f * noise(x, y, 2, 41));
				int[] cells = {8, 9, 10, 11};
				float[] alphas = {foam, streak, plume, swirl};
				for (int c = 0; c < 4; c++) {
					put(pixels, (y * WIDTH + cells[c] * CELL + x) * 4, 255, 255, 255, u8(clamp01(alphas[c]) * 255.0f));
				}
			}
		}
		stamp(pixels, 2, FLUFF);
		stamp(pixels, 3, WINGS_OPEN);
		stamp(pixels, 4, WINGS_HALF);
		stamp(pixels, 5, WINGS_SHUT);
		stamp(pixels, 6, SPARKLE);
		// 12 to 19: the leaves
		byte[] leaves = leafArt(name -> null);
		int stride = Leaf.COUNT * CELL;
		for (int y = 0; y < CELL; y++) {
			int from = (y * WIDTH + Leaf.FROM * CELL) * 4;
			System.arraycopy(leaves, y * stride * 4, pixels, from, stride * 4);
		}
		// 20 to 27: the beach's finds
		for (int k = 0; k < BEACH_ART.length; k++) {
			stamp(pixels, BEACH_FROM + k, BEACH_ART[k]);
		}
		return pixels;
	}
}
