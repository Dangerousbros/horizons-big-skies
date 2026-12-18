package horizons.wilds;

/**
 * The wind the plants show: a direction and a strength that anything may set (a server packet, Big Skies' weather,
 * a command), and otherwise the game's own weather. Also the clocks the shader needs: seconds, and how far the
 * gusts have travelled downwind.
 *
 * <p>This is the API another mod or a server sync would call: {@link #set}, {@link #clear}, {@link #setEnabled}.
 * Pure Java; the client feeds it the weather and advances it once a frame.
 */
public final class Wind {
	/** The clock wraps here (seconds) so float precision in the shader holds; the plants re-phase once an hour. */
	public static final float SECONDS_WRAP = 3600.0f;

	private static volatile boolean enabled = true;
	private static volatile boolean overridden;
	private static volatile float setDirX = 1.0f, setDirZ = 0.0f, setStrength;
	private static volatile float weatherStrength = 0.06f;
	/** The place's wind (Wilds' env, {@link #follow}): when set, the weather's wind is this, not the wandering one. */
	private static volatile boolean following;
	private static volatile float followDirX = 1.0f, followDirZ = 0.0f, followGust = 0.5f;

	// the frame's values (render thread)
	private static float dirX = 0.8f, dirZ = 0.6f, strength = 0.06f, gust, travel, seconds;
	/**
	 * The sway's and the flutter's phases, run up frame by frame at the rate the wind's strength gives (RC2, James: the
	 * plants wobbled hard after landing from a flight). The clock times the rate, as flora.wgsl has it, spins them
	 * whenever the strength changes (the place's wind is stronger up high and eases back after landing): its phase
	 * then moves at the clock times the rate's change, hundreds of radians a second an hour in.
	 */
	private static double swayPhase, flutterPhase;
	private static long lastNanos = -1;

	private Wind() {
	}

	/** Sets the wind: the way it blows (degrees, 0 toward +z, 90 toward -x, as Minecraft's yaw) and strength 0..1. */
	public static void set(float degrees, float strength) {
		double r = Math.toRadians(degrees);
		setDirX = (float) -Math.sin(r);
		setDirZ = (float) Math.cos(r);
		setStrength = WindMath.clamp(strength, 0.0f, 1.0f);
		overridden = true;
	}

	/** Back to the game's weather. */
	public static void clear() {
		overridden = false;
	}

	/** Off: every plant stands as the game draws it (no chunk rebuild needed). */
	public static void setEnabled(boolean on) {
		enabled = on;
	}

	public static boolean enabled() {
		return enabled;
	}

	public static boolean overridden() {
		return overridden;
	}

	/** The wind set by hand ({@link #set}), as an air (no travel, no clock). */
	public static WindMath.Air setAir() {
		return new WindMath.Air(setDirX, setDirZ, setStrength, gust, 0.0f, 0.0f);
	}

	/**
	 * The place's air, each frame (Wilds' {@code frame}: the env's, Big Skies' when it is there): the plants sway the
	 * way it blows and as hard, so the plants, the motes and the leaves move in one wind. A wind set by hand still
	 * wins ({@link #set}).
	 */
	public static void follow(WindMath.Air air) {
		followDirX = air.dirX();
		followDirZ = air.dirZ();
		followGust = WindMath.clamp(air.gust(), 0.0f, 1.0f);
		weatherStrength = WindMath.clamp(air.strength(), 0.0f, 1.0f);
		following = true;
	}

	/** Back to the wind's own weather (no place read: the world left). */
	public static void unfollow() {
		following = false;
	}

	/**
	 * The game's weather, as Wilds reads it without Big Skies: still air when it's clear (light airs), a breeze in
	 * rain, a gale in a thunderstorm.
	 */
	public static void fromWeather(float rain, float thunder, float gustNow) {
		weatherStrength = WindMath.clamp(0.04f + 0.06f * gustNow + 0.32f * rain + 0.5f * thunder, 0.0f, 1.0f);
	}

	/** Advances the clocks to now; call once a frame before the uniforms are written. */
	public static void frame(long nanos) {
		float dt = lastNanos < 0 ? 0.0f : (float) Math.min(0.25, (nanos - lastNanos) / 1.0e9);
		lastNanos = nanos;
		float before = seconds;
		seconds = (seconds + dt) % SECONDS_WRAP;
		if (overridden) {
			dirX = setDirX;
			dirZ = setDirZ;
			strength = setStrength;
		} else if (following) {
			dirX = followDirX;
			dirZ = followDirZ;
			strength += (weatherStrength - strength) * Math.min(1.0f, dt * 0.5f);
		} else {
			// the weather's wind wanders slowly about the south-west
			double a = Math.toRadians(225.0 + 30.0 * Math.sin(seconds / 97.0) + 10.0 * Math.sin(seconds / 23.0));
			dirX = (float) -Math.sin(a);
			dirZ = (float) Math.cos(a);
			strength += (weatherStrength - strength) * Math.min(1.0f, dt * 0.5f);
		}
		// the gust of the moment over the whole place: the place's (env.rs wind's, as Horizon's shader had it) when it
		// is read, else slow swells of its own
		gust = following && !overridden ? followGust : WindMath.clamp(0.5f + 0.3f * (float) Math.sin(seconds * 0.21) + 0.2f * (float) Math.sin(seconds * 0.53 + 1.7), 0.0f, 1.0f);
		travel = (travel + WindMath.gustSpeed(strength) * dt) % WindMath.TRAVEL_WRAP;
		// (as the clock wraps, once an hour, they start again from it, as the clock-times-rate did)
		if (seconds < before) {
			swayPhase = seconds * WindMath.swayRate(strength);
			flutterPhase = seconds * WindMath.flutterRate(strength);
		} else {
			swayPhase += WindMath.swayRate(strength) * dt;
			flutterPhase += WindMath.flutterRate(strength) * dt;
		}
	}

	/**
	 * The uniforms for this frame: wind (dir x, dir z, strength, gust) and clock (seconds, travel, enabled, the sway's
	 * phase); with a fifth entry in {@code clock4}, the flutter's phase (it goes in u_WildsCamera.w).
	 */
	public static void uniforms(float[] wind4, float[] clock4) {
		wind4[0] = dirX;
		wind4[1] = dirZ;
		wind4[2] = strength;
		wind4[3] = gust;
		clock4[0] = seconds;
		clock4[1] = travel;
		clock4[2] = enabled ? 1.0f : 0.0f;
		clock4[3] = (float) swayPhase;
		if (clock4.length > 4) {
			clock4[4] = (float) flutterPhase;
		}
	}

	/**
	 * The wind's strength for what is seen, 0 to 1 (wind.rs {@code strength}): Big Skies' ({@code sky}), or else the
	 * game's weather alone: still air when it is clear (no more than light airs), a breeze in rain, a gale in a
	 * thunderstorm. Under ground, none.
	 */
	public static float strength(horizons.wilds.env.Env env, boolean sky) {
		if (!env.habitat.overworld()) {
			return 0.0f;
		}
		if (sky) {
			return WindMath.clamp(env.windSpeed, 0.0f, 1.0f);
		}
		float airs = 0.04f + 0.06f * env.gust;
		return WindMath.clamp(airs + 0.32f * env.rain + 0.5f * env.thunder + 0.2f * env.altitude * Math.min(env.rain + env.thunder, 1.0f), 0.0f, 1.0f);
	}

	public static WindMath.Air air() {
		return new WindMath.Air(dirX, dirZ, strength, gust, travel, seconds, (float) swayPhase, (float) flutterPhase);
	}
}
