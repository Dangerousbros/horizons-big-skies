package horizons.bigskies.client.dh;

import com.seibel.distanthorizons.api.DhApi;
import com.seibel.distanthorizons.api.enums.config.EDhApiDepthDirection;
import com.seibel.distanthorizons.api.enums.config.EDhApiDepthRange;
import com.seibel.distanthorizons.api.interfaces.render.IDhApiBlazeTextureWrapper;
import com.seibel.distanthorizons.api.methods.events.abstractEvents.DhApiBeforeApplyShaderRenderEvent;
import com.seibel.distanthorizons.api.methods.events.sharedParameterObjects.DhApiCancelableEventParam;
import com.seibel.distanthorizons.api.methods.events.sharedParameterObjects.DhApiRenderParam;
import com.seibel.distanthorizons.api.objects.DhApiResult;
import horizons.bigskies.BigSkiesMod;
import horizons.bigskies.client.render.DistantDepth;

/**
 * Big Skies beside Distant Horizons (loaded only when DH is installed: Big Skies never needs it). DH draws its far land
 * into the picture's colour, leaving Minecraft's depth as sky there; so each frame DH draws, its depth target and
 * projection go to the sky's pass ({@link DistantDepth}), which hazes and fogs the far land by its real distance and fades
 * it into the sky where DH's land ends. While the sky draws its own haze, fog and clouds, DH's fog and far clouds are
 * off (API overrides, cleared when the sky stops, so the player's own DH settings come back).
 */
public final class DhCompat {
	private static final String NAME = "Big Skies";
	private static boolean fogOff;

	private DhCompat() {}

	/** At start, when DH is installed. */
	public static void init() {
		DhApi.events.bind(DhApiBeforeApplyShaderRenderEvent.class, new DhApiBeforeApplyShaderRenderEvent() {
			@Override
			public void beforeRender(DhApiCancelableEventParam<DhApiRenderParam> event) {
				try {
					frame(event.value);
				} catch (RuntimeException | LinkageError e) {
					BigSkiesMod.LOG.warn("[mod big_skies] Distant Horizons' frame unread: {}", e.toString());
				}
			}
		});
		BigSkiesMod.LOG.info("[mod big_skies] Distant Horizons found: its far land goes under the sky's haze");
	}

	private static void frame(DhApiRenderParam p) {
		var proxy = DhApi.Delayed.renderProxy;
		var configs = DhApi.Delayed.configs;
		if (proxy == null || configs == null) {
			return;
		}
		DhApiResult<IDhApiBlazeTextureWrapper> depth = proxy.getDhDepthTextureBlazeWrapper();
		if (depth == null || !depth.success || depth.payload == null) {
			return;
		}
		// DH's depth is read through the projection it drew with: its depth row (row-major: m[2][2], m[2][3]). The
		// event's near and far planes are not that projection's (its near reads 99 where the projection's is about 8).
		float[] m = p.dhProjectionMatrix.getValuesAsArray();
		DistantDepth.drawn(unwrap(depth.payload.getWrappedMcObject()), proxy.getDepthRange() == EDhApiDepthRange.ZERO_TO_POS_ONE,
				proxy.getDepthDirection() == EDhApiDepthDirection.REVERSE_Z, m[10], m[11], p.farClipPlane,
				configs.graphics().chunkRenderDistance().getValue() * 16f);
	}

	/**
	 * DH's depth target as renderpearl knows it: DH 3.4 hands over an array of its GpuTexture and GpuTextureView (the
	 * view preferred), earlier ones the texture itself.
	 */
	private static Object unwrap(Object o) {
		if (o instanceof Object[] a) {
			for (Object e : a) {
				if (e instanceof com.mojang.renderpearl.api.textures.GpuTextureView) {
					return e;
				}
			}
			for (Object e : a) {
				if (e instanceof com.mojang.renderpearl.api.textures.GpuTexture) {
					return e;
				}
			}
			return null;
		}
		return o;
	}

	/** The game thread, each tick: DH's own fog off while the sky draws its own, back to the player's when it stops. */
	public static void skyDraws(boolean draws) {
		if (draws == fogOff) {
			return;
		}
		var configs = DhApi.Delayed.configs;
		if (configs == null) {
			return;
		}
		// DH's fog, and its far clouds (vanilla's, drawn out to DH's distance): the sky draws its own of both
		var fog = configs.graphics().fog().enableDhFog();
		var clouds = configs.graphics().genericRendering().cloudRenderingEnabled();
		if (draws) {
			fog.setValue(false, NAME);
			clouds.setValue(false, NAME);
		} else {
			fog.clearValue();
			clouds.clearValue();
		}
		fogOff = draws;
		BigSkiesMod.LOG.info("[mod big_skies] Distant Horizons' fog and clouds {}", draws ? "off while the sky draws its own" : "back to their settings");
	}
}
