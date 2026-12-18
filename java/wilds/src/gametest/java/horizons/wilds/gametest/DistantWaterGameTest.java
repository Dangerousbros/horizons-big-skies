package horizons.wilds.gametest;

import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.loader.api.FabricLoader;

/**
 * The near water's fade into Distant Horizons' far water (RC3): {@code horizons.wilds.gametest.dh.DhWaterGameTest},
 * compiled and run only with DH on the test's classpath ({@code -PwildsWithDh}); without it, nothing.
 */
public final class DistantWaterGameTest implements FabricClientGameTest {
	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("dh") || !FabricLoader.getInstance().isModLoaded("distanthorizons") || !FabricLoader.getInstance().isModLoaded("ranges")) {
			return;
		}
		try {
			((FabricClientGameTest) Class.forName("horizons.wilds.gametest.dh.DhWaterGameTest").getDeclaredConstructor().newInstance()).runTest(context);
		} catch (ReflectiveOperationException e) {
			throw new AssertionError("DH's water test is not on the classpath: run it with -PwildsWithDh", e);
		}
	}
}
