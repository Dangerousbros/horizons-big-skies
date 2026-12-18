package horizons.ranges.mc;

import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import net.minecraft.world.level.levelgen.material.MaterialRuleContext;
import net.minecraft.world.level.levelgen.material.condition.ConditionEvaluator;
import net.minecraft.world.level.levelgen.material.condition.MaterialCondition;
import horizons.ranges.map.Surface;

/**
 * The material condition {@code ranges:field}: one of the map's surface fields (surface.rs `FIELDS`: slope, strata,
 * snow, cover) at the block, between {@code min} and {@code max} as vanilla's {@code noise_threshold} tests a noise.
 * On Horizon the fields were noises the rule read, known by a marked amplitude (hooks/noise.rs); 26.4's material rules
 * take a condition type of a mod's own, so they are read directly. The fields read the world Surface was last told
 * of ({@link Surface#setCurrent}), as on Horizon.
 */
public record FieldCondition(String field, double min, double max) implements MaterialCondition {
    public static final MapCodec<FieldCondition> CODEC = RecordCodecBuilder.mapCodec(i -> i.group(
            Codec.STRING.fieldOf("field").forGetter(FieldCondition::field),
            Codec.DOUBLE.fieldOf("min").forGetter(FieldCondition::min),
            Codec.DOUBLE.fieldOf("max").forGetter(FieldCondition::max))
            .apply(i, FieldCondition::new));

    /** surface.rs ROCKS (the strata's rocks by index) and STEEP; DataGenCheck holds them to Surface's. */
    public static final String[] ROCKS = {"minecraft:stone", "minecraft:andesite", "minecraft:tuff", "minecraft:calcite",
            "minecraft:diorite", "minecraft:granite", "minecraft:deepslate", "minecraft:sandstone", "minecraft:smooth_sandstone",
            "minecraft:terracotta", "minecraft:orange_terracotta", "minecraft:white_terracotta", "minecraft:brown_terracotta",
            "minecraft:yellow_terracotta", "minecraft:red_terracotta", "minecraft:light_gray_terracotta", "minecraft:basalt",
            "minecraft:coal_ore", "minecraft:iron_ore", "minecraft:copper_ore"};
    public static final double STEEP = 1.0;

    /** The field's id (surface.rs FIELDS order) and whether it reads y (the rule's `is_3d`). */
    static int id(String field) {
        return switch (field) {
            case "slope" -> 0;
            case "strata" -> 1;
            case "snow" -> 2;
            case "cover" -> 3;
            default -> throw new IllegalArgumentException("unknown ranges:field " + field);
        };
    }

    @Override
    public ConditionEvaluator compile(MaterialRuleContext ctx) {
        int id = id(field);
        boolean is3d = id == 1 || id == 2;
        return () -> {
            double v = Surface.field(id, ctx.blockX(), is3d ? ctx.blockY() : 0, ctx.blockZ());
            return v >= min && v <= max;
        };
    }

    @Override
    public MapCodec<? extends MaterialCondition> codec() {
        return CODEC;
    }
}
