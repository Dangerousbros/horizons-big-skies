package horizons.wilds.client.dh;

import com.seibel.distanthorizons.api.DhApi;
import com.seibel.distanthorizons.api.enums.config.EDhApiDepthDirection;
import com.seibel.distanthorizons.api.enums.config.EDhApiDepthRange;
import com.seibel.distanthorizons.api.enums.rendering.EDhApiRenderPass;
import com.seibel.distanthorizons.api.interfaces.render.IDhApiBlazeTextureWrapper;
import com.seibel.distanthorizons.api.methods.events.abstractEvents.DhApiBeforeApplyShaderRenderEvent;
import com.seibel.distanthorizons.api.methods.events.abstractEvents.DhApiBeforeRenderPassEvent;
import com.seibel.distanthorizons.api.methods.events.sharedParameterObjects.DhApiCancelableEventParam;
import com.seibel.distanthorizons.api.methods.events.sharedParameterObjects.DhApiEventParam;
import com.seibel.distanthorizons.api.methods.events.sharedParameterObjects.DhApiRenderParam;
import com.seibel.distanthorizons.api.objects.DhApiResult;
import horizons.wilds.client.render.DistantWater;

/**
 * Distant Horizons' side of Wilds' far water (loaded only when DH is installed: Wilds never needs it). Whether DH is
 * drawing its far land this frame; and its frame as Wilds' far water look reads it ({@link DistantWater}): before each
 * of DH's passes its depth is copied, so the frame's last copy is its land's just before its water's pass; and before
 * DH lays its picture over the game's, how its depth runs (its projection's depth row) and its depth target, which
 * then holds its water too. Where the two depths differ is DH's water.
 */
public final class DhWater {
	private DhWater() {
	}

	/** DH draws its far land past the game's own chunks: its rendering on, and not drawing its land alone. */
	public static boolean draws() {
		var configs = DhApi.Delayed.configs;
		if (configs == null) {
			return false;
		}
		var graphics = configs.graphics();
		return Boolean.TRUE.equals(graphics.renderingEnabled().getValue()) && !Boolean.TRUE.equals(graphics.lodOnlyMode().getValue());
	}

	/** At start, when DH is installed: DH's render events bound. */
	public static void init() {
		DhApi.events.bind(DhApiBeforeRenderPassEvent.class, new DhApiBeforeRenderPassEvent() {
			@Override
			public void beforeRender(DhApiEventParam<DhApiRenderParam> event) {
				try {
					// (DH 3.4.1 on Blaze3D fires this before each of its passes, its opaque land's first and its water's
					// last, every one marked OPAQUE_AND_TRANSPARENT: so its depth is copied before each, and the last
					// copy of the frame is its land's before its water. A pass marked OPAQUE alone is never its water's)
					if (event.value == null || event.value.renderPass != EDhApiRenderPass.OPAQUE) {
						Object depth = depthTarget();
						if (depth != null) {
							DistantWater.beforeWater(depth);
						}
					}
				} catch (RuntimeException | LinkageError e) {
					DistantWater.broken("Distant Horizons' land unread before its water: " + e);
				}
			}
		});
		DhApi.events.bind(DhApiBeforeApplyShaderRenderEvent.class, new DhApiBeforeApplyShaderRenderEvent() {
			@Override
			public void beforeRender(DhApiCancelableEventParam<DhApiRenderParam> event) {
				try {
					frame(event.value);
				} catch (RuntimeException | LinkageError e) {
					DistantWater.broken("Distant Horizons' frame unread: " + e);
				}
			}
		});
	}

	private static void frame(DhApiRenderParam p) {
		var proxy = DhApi.Delayed.renderProxy;
		var configs = DhApi.Delayed.configs;
		Object depth = depthTarget();
		if (proxy == null || configs == null || depth == null || p == null) {
			return;
		}
		// (DH's depth is read through the projection it drew with: its depth row, row-major m[2][2] and m[2][3], as
		// Big Skies reads it)
		float[] m = p.dhProjectionMatrix.getValuesAsArray();
		DistantWater.drawn(depth, proxy.getDepthRange() == EDhApiDepthRange.ZERO_TO_POS_ONE,
				proxy.getDepthDirection() == EDhApiDepthDirection.REVERSE_Z, m[10], m[11],
				configs.graphics().chunkRenderDistance().getValue() * 16.0f);
	}

	/** DH's depth target: a renderpearl GpuTextureView (preferred) or GpuTexture, or null. */
	private static Object depthTarget() {
		var proxy = DhApi.Delayed.renderProxy;
		if (proxy == null) {
			return null;
		}
		DhApiResult<IDhApiBlazeTextureWrapper> depth = proxy.getDhDepthTextureBlazeWrapper();
		if (depth == null || !depth.success || depth.payload == null) {
			return null;
		}
		Object o = depth.payload.getWrappedMcObject();
		// (DH 3.4 hands over an array of its GpuTexture and GpuTextureView, earlier ones the texture itself)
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
}
