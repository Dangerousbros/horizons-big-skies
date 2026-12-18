package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.audio.Room;
import horizons.wilds.env.Habitat;
import horizons.wilds.scan.Scan.Class;

/** room.rs's test (Room): a tunnel, a hall, a great cavern and the open land measured as they are. */
final class RoomCheck {
	private RoomCheck() {
	}

	static void run() {
		aRoomIsAsBigAndOpenAsItIs();
	}

	/** A box of {@code size} blocks hollowed out of {@code stuff}, its floor at y 0, with the sky over it if {@code roofless}. */
	private static Room.Blocks hollow(int[] size, int stuff, boolean roofless) {
		return (x, y, z) -> {
			boolean inside = x >= 0 && x < size[0] && y >= 0 && y < size[1] && z >= 0 && z < size[2];
			if (inside || roofless && y >= size[1] && x >= 0 && x < size[0] && z >= 0 && z < size[2]) {
				return y > 300 ? Room.NOT_LOADED : Class.AIR;
			}
			if (roofless && y >= size[1]) {
				return y > 300 ? Room.NOT_LOADED : Class.AIR;
			}
			return stuff;
		};
	}

	private static Room at(int[] size, int stuff, boolean roofless) {
		double[] eye = {size[0] / 2.0, Math.min(size[1] / 2.0, 1.6), size[2] / 2.0};
		// (the land's top: over the box's roof, or the open ground's)
		float top = roofless ? 0.0f : size[1] + 20.0f;
		return Room.measure(hollow(size, stuff, roofless), (x, z) -> top, eye);
	}

	private static void aRoomIsAsBigAndOpenAsItIs() {
		Room tunnel = at(new int[]{30, 3, 3}, Class.SOLID, false);
		Room hall = at(new int[]{20, 12, 20}, Class.SOLID, false);
		Room cavern = at(new int[]{60, 40, 60}, Class.SOLID, false);
		Room outside = at(new int[]{200, 0, 200}, Class.GROUND, true);
		say("  tunnel " + tunnel + ", hall " + hall + ", cavern " + cavern + ", outside " + outside);
		check(tunnel.size < 6.0f && tunnel.open == 0.0f && tunnel.hard > 0.99f, "a tunnel is small, closed and hard: " + tunnel);
		check(hall.size > 2.0f * tunnel.size && hall.size < cavern.size && cavern.size > 25.0f, "a hall is bigger than a tunnel, a cavern bigger still");
		check(cavern.open == 0.0f, "a great cavern's far walls are walls, not the sky");
		check(outside.open > 0.4f, "out on the land the sky is open: " + outside);
		// (earth soaks it up)
		Room earth = at(new int[]{20, 12, 20}, Class.GROUND + Habitat.Ground.DIRT.ordinal(), false);
		check(earth.hard < 0.3f && Math.abs(earth.size - hall.size) < 0.5f, "a hall of earth is as big as one of rock and soft: " + earth);
	}
}
