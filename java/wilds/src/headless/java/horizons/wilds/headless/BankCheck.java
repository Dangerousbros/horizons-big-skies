package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.fail;
import static horizons.wilds.headless.HeadlessCheck.say;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import horizons.wilds.audio.Bank;
import horizons.wilds.audio.BankFiles;
import java.io.ByteArrayInputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.sound.sampled.AudioFormat;
import net.minecraft.client.sounds.JOrbisAudioStream;

/**
 * The recordings (Bank, BankFiles): every one has its OGG in the jar, an entry in sounds.json (a static sound, not a
 * stream: EngineVoices says why) and a CC0 credit in NOTICE-sounds.md (at the jar's root: under assets/ its capitals made the game warn of an invalid resource path), and decodes with the game's own decoder (JOrbis, as the
 * engine decodes them) to the rate and length in the table. And bank.rs's test: what the bank holds decoded.
 */
final class BankCheck {
	private BankCheck() {
	}

	static void run() throws Exception {
		Bank bank = Bank.get();
		check(bank.clips.length == BankFiles.FILES.length && bank.clips.length == 138, "the bank holds the Rust's 138 recordings");

		JsonObject sounds = JsonParser.parseString(HeadlessCheck.resource("assets/wilds/sounds.json")).getAsJsonObject();
		String notice = HeadlessCheck.resource("NOTICE-sounds.md");
		String sources = notice.substring(notice.indexOf("# Horizon Wilds: sound sources and licences"));

		// the sources' rows with their licence
		Set<String> cc0 = new HashSet<>();
		for (String line : sources.split("\n")) {
			if (line.startsWith("|") && line.contains("CC0")) {
				for (String cell : line.split("\\|")) {
					String c = cell.trim();
					if (c.startsWith("`") && c.endsWith("`")) {
						cc0.add(c.substring(1, c.length() - 1));
					}
				}
			}
		}

		List<String> problems = new ArrayList<>();
		long decodedBytes = 0;
		double seconds = 0;
		long started = System.nanoTime();
		Set<String> names = new HashSet<>();
		for (Bank.Clip clip : bank.clips) {
			names.add(clip.name);
			byte[] ogg;
			try {
				ogg = HeadlessCheck.resourceBytes("assets/wilds/sounds/" + clip.name + ".ogg");
			} catch (java.io.IOException e) {
				problems.add(clip.name + ": no OGG");
				continue;
			}
			// sounds.json: the event, its one sound, static
			JsonElement e = sounds.get(clip.name);
			if (e == null) {
				problems.add(clip.name + ": not in sounds.json");
			} else {
				var list = e.getAsJsonObject().getAsJsonArray("sounds");
				JsonObject s = list.size() == 1 ? list.get(0).getAsJsonObject() : null;
				if (s == null || !s.get("name").getAsString().equals(clip.sound) || s.get("stream").getAsBoolean()) {
					problems.add(clip.name + ": sounds.json entry is not the one static sound " + clip.sound);
				}
			}
			// NOTICE.md: its row, kind and length, and its source's CC0 row
			Matcher row = Pattern.compile("^\\| `" + Pattern.quote(clip.name) + "\\.ogg` \\| (bed|shot) \\| ([0-9.]+) \\| `[^`/]+/([^`]+)` \\|", Pattern.MULTILINE).matcher(notice);
			if (!row.find()) {
				problems.add(clip.name + ": no row in NOTICE.md");
			} else {
				if (row.group(1).equals("shot") != clip.shot) {
					problems.add(clip.name + ": NOTICE.md says " + row.group(1));
				}
				if (Math.abs(Double.parseDouble(row.group(2)) - clip.seconds) > 0.06) {
					problems.add(clip.name + ": NOTICE.md gives " + row.group(2) + " s, the file is " + clip.seconds);
				}
				if (!cc0.contains(row.group(3))) {
					problems.add(clip.name + ": its source " + row.group(3) + " has no CC0 credit");
				}
			}
			// decoded by the game's own decoder
			try (JOrbisAudioStream in = new JOrbisAudioStream(new ByteArrayInputStream(ogg))) {
				AudioFormat f = in.getFormat();
				ByteBuffer pcm = in.readAll();
				int frames = pcm.remaining() / (f.getChannels() * f.getSampleSizeInBits() / 8);
				decodedBytes += pcm.remaining();
				seconds += (double) frames / f.getSampleRate();
				if (f.getChannels() != 1 || (int) f.getSampleRate() != (int) clip.rate || Math.abs(frames - clip.frames) > 1) {
					problems.add(String.format(Locale.ROOT, "%s: decodes as %d ch %.0f Hz %d frames; the table says mono %.0f Hz %d",
							clip.name, f.getChannels(), f.getSampleRate(), frames, clip.rate, clip.frames));
				}
			} catch (Exception ex) {
				problems.add(clip.name + ": does not decode (" + ex + ")");
			}
		}
		for (String extra : sounds.keySet()) {
			if (!names.contains(extra)) {
				problems.add("sounds.json has " + extra + ", not in the bank");
			}
		}
		for (String p : problems) {
			fail(p);
		}
		check(problems.isEmpty(), "every recording has its OGG, a static sounds.json entry, a CC0 credit, and decodes to the table's rate and length");
		say(String.format(Locale.ROOT, "  decoded all %d with JOrbis in %.1f s: %.0f s of sound, %.0f MB as the engine holds it (16-bit mono)",
				bank.clips.length, (System.nanoTime() - started) / 1e9, seconds, decodedBytes / 1e6));
		// the_bank_fits_in_memory
		check(decodedBytes > 100_000_000L && decodedBytes < 300_000_000L, "the bank decoded is between 100 and 300 MB, as in Rust (" + decodedBytes + " bytes)");

		// the bank's own lookups
		Integer brook = bank.find("brook");
		check(brook != null && bank.clips[brook].name.equals("brook") && !bank.clips[brook].shot, "find: brook is a bed");
		check(bank.find("nothing") == null, "find: no such clip is null");
		// (as the Rust's: a name's takes are it and every name going on from it after an underscore)
		check(bank.takes("gull").length == 13 && bank.takes("crow").length == 4 && bank.takes("drip_a").length == 8,
				"takes: a sound's takes as the Rust's (gull 13 with the big and harbour gulls, crow 4 with its calls, drip_a 8)");
		check(bank.takes("crow_call").length == 3, "takes: crow_call's 3");
	}
}
