package horizons.bigskies.headless;

import horizons.bigskies.SkiesSettings;
import java.util.List;
import java.util.Objects;

/**
 * The settings page's buttons (commands.rs {@code labels} and {@code click}): the labels and the commands, worked
 * out by hand from the Rust for a few states.
 */
final class SettingsCheck {
	private SettingsCheck() {}

	static boolean run() {
		boolean ok = true;
		SkiesSettings.State auto = SkiesSettings.State.parse("weather=auto wind=auto speed=1 sync=on quality=medium");
		ok &= same("labels, all automatic", SkiesSettings.labels(auto, new SkiesSettings.Held()),
				List.of("Weather: Automatic", "Wind: Automatic", "Wind from: Automatic", "Wind speed: Automatic", "Weather speed: 1x",
						"Vanilla weather sync: On", "Sky quality: Medium"));
		String[] clicks = {"weather clear", "wind 180 8", "wind 225 8", "wind 180 12", "speed 2", "sync off", "quality high"};
		for (int b = 0; b < clicks.length; b++) {
			ok &= same("click " + b + ", all automatic", SkiesSettings.click(auto, new SkiesSettings.Held(), b), clicks[b]);
		}
		ok &= same("no eighth button", SkiesSettings.click(auto, new SkiesSettings.Held(), 7), null);
		SkiesSettings.State held = SkiesSettings.State.parse("weather=thundery wind=100.0:3.4 speed=0 sync=off quality=high");
		SkiesSettings.Held h = new SkiesSettings.Held();
		ok &= same("labels, a held wind", SkiesSettings.labels(held, h),
				List.of("Weather: Thundery", "Wind: Held", "Wind from: South (100 degrees)", "Wind speed: 3 m/s", "Weather speed: Paused",
						"Vanilla weather sync: Off", "Sky quality: High"));
		ok &= same("click 0, thundery", SkiesSettings.click(held, h, 0), "weather overcast");
		ok &= same("click 1, a held wind", SkiesSettings.click(held, h, 1), "wind auto");
		ok &= same("click 2, a held wind", SkiesSettings.click(held, h, 2), "wind 135 3.4");
		ok &= same("click 3, a held wind", SkiesSettings.click(held, h, 3), "wind 100 4");
		ok &= same("click 4, paused", SkiesSettings.click(held, h, 4), "speed 0.5");
		ok &= same("click 6, high", SkiesSettings.click(held, h, 6), "quality low");
		// a wind that follows the weather again remembers the last one held
		ok &= same("click 1, remembered", SkiesSettings.click(auto, h, 1), "wind 100 3.4");
		ok &= same("labels, due north", SkiesSettings.labels(SkiesSettings.State.parse("weather=rainy wind=270.0:8.0 speed=2.5 sync=on quality=low"),
				new SkiesSettings.Held()).subList(2, 5), List.of("Wind from: North", "Wind speed: 8 m/s", "Weather speed: 2.5x"));
		ok &= same("a broken state", SkiesSettings.State.parse("weather=auto"), null);
		return ok;
	}

	private static boolean same(String what, Object got, Object want) {
		if (Objects.equals(got, want)) {
			return true;
		}
		HeadlessCheck.say("  FAILED " + what + ": " + got + " (want " + want + ")");
		return false;
	}
}
