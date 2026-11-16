fn ranges_far_trees(
    vegetation: &Vegetation,
    column: &mut Column,
    x: i32,
    z: i32,
    width: i32,
    light: u16,
) -> core::ops::ControlFlow<()> {
    use core::ops::ControlFlow;
    use horizon_world::worldgen::ranges_terrain as ranges;
    // A Continents world's far trees are the near terrain's: in each 4-block cell, the biome's stock trees as many as
    // the rule keeps there (only in the groves), and the library's forms (lone trees, giants, wind-cut, krummholz,
    // shrubs...) at the density the rule gives them there. The drawing is vanilla's own (`apply`), cell by cell.
    if ranges::far_cell(vegetation.seed as i64, x.div_euclid(4), z.div_euclid(4)).is_none() {
        return ControlFlow::Continue(());
    }
    let Some(surface) = column.surface else {
        return ControlFlow::Break(());
    };
    if surface.water.is_some_and(|(y, _)| y >= surface.height) {
        return ControlFlow::Break(());
    }
    let ground = vegetation.registry.state(surface.state).map_or("", |s| s.name.as_str());
    if !matches!(
        ground,
        "minecraft:grass_block"
            | "minecraft:dirt"
            | "minecraft:coarse_dirt"
            | "minecraft:podzol"
            | "minecraft:mycelium"
            | "minecraft:rooted_dirt"
            | "minecraft:moss_block"
            | "minecraft:snow_block"
            | "minecraft:sand"
            | "minecraft:gravel"
            | "minecraft:mud"
    ) {
        return ControlFlow::Break(());
    }
    let stock = vegetation.trees.get(&surface.biome);
    let registry = vegetation.registry;
    // the trees a cell may hold, each with its expected count a chunk there
    let list = |cx: i32, cz: i32| -> Vec<Tree> {
        let Some(cell) = ranges::far_cell(vegetation.seed as i64, cx, cz) else { return Vec::new() };
        let mut out: Vec<Tree> = Vec::new();
        if cell.stock > 0.0 {
            if let Some(stock) = stock {
                out.extend(stock.iter().map(|t| Tree { count: t.count * f64::from(cell.stock), ..*t }));
            }
        }
        for &(i, n) in &cell.forms {
            let (log, leaves, height, variation, radius) = horizon_core::ranges_continents::trees::FAR[i as usize];
            let (Some(log), Some(leaves)) = (registry.default_state(log), registry.default_state(leaves)) else {
                continue;
            };
            out.push(Tree {
                leaves,
                log,
                height: i32::from(height).max(1),
                variation: i32::from(variation),
                radius: i32::from(radius).clamp(1, 6),
                count: f64::from(n),
            });
        }
        out
    };
    let choose = |trees: &[Tree], total: f64, n: u64| -> Tree {
        let mut value = (n as u32 as f64 / u32::MAX as f64) * total;
        for tree in trees {
            value -= tree.count;
            if value <= 0. {
                return *tree;
            }
        }
        trees[trees.len() - 1]
    };
    let mut best: Option<(i32, i32, Tree, bool)> = None;
    if width >= 16 {
        let trees = list(x.div_euclid(4), z.div_euclid(4));
        let total: f64 = trees.iter().map(|t| t.count).sum();
        if total > 0. {
            let n = hash(vegetation.seed, x.div_euclid(4), z.div_euclid(4));
            let tree = choose(&trees, total, n);
            let coverage =
                1. - (-total * f64::from(tree.radius * tree.radius) * std::f64::consts::PI / 256.).exp();
            if coverage >= 0.25 {
                let height = tree.height + ((n >> 32) & 1) as i32;
                best = Some((
                    surface.height + height.max(4),
                    surface.height + height.max(4) - tree.radius * 2,
                    tree,
                    true,
                ));
            }
        }
    } else {
        let reach = 6;
        for cz in (z - reach).div_euclid(4)..=(z + reach).div_euclid(4) {
            for cx in (x - reach).div_euclid(4)..=(x + reach).div_euclid(4) {
                let trees = list(cx, cz);
                let total: f64 = trees.iter().map(|t| t.count).sum();
                if total <= 0. {
                    continue;
                }
                let n = hash(vegetation.seed, cx, cz);
                if (n as u32 as f64 / u32::MAX as f64) >= (total / 16.).min(1.) {
                    continue;
                }
                let tree = choose(&trees, total, n.rotate_left(21));
                let tx = cx * 4 + ((n >> 32) & 3) as i32;
                let tz = cz * 4 + ((n >> 34) & 3) as i32;
                let d2 = (x - tx).pow(2) + (z - tz).pow(2);
                if d2 > tree.radius.pow(2) {
                    continue;
                }
                let height = tree.height + ((n >> 40) % (tree.variation.max(0) + 1) as u64) as i32;
                let cap = ((tree.radius.pow(2) - d2) as f32).sqrt().ceil() as i32;
                let top = surface.height + height + cap.min(2);
                let bottom = surface.height + height - tree.radius;
                let (x0, z0) = (x - width / 2, z - width / 2);
                let inside = (x0..x0 + width).contains(&tx) && (z0..z0 + width).contains(&tz);
                if best.as_ref().is_none_or(|&(y, _, _, _)| top > y) {
                    best = Some((top, bottom, tree, inside));
                }
            }
        }
    }
    if let Some((top, bottom, tree, trunk)) = best {
        let bottom = if trunk || width == 1 { bottom.max(surface.height + 1) } else { surface.height };
        if trunk {
            column.push(Span { min: surface.height as i16, max: bottom as i16, state: tree.log, biome: surface.biome, light });
        }
        column.push(Span {
            min: bottom as i16,
            max: top.max(bottom + 1) as i16,
            state: tree.leaves,
            biome: surface.biome,
            light,
        });
        column.surface = Some(Surface { height: top.max(bottom + 1), state: tree.leaves, ..surface });
    }
    ControlFlow::Break(())
}
