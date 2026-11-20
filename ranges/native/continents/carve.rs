//! Undercuts (stage 6, docs/landforms.md): what a heightfield can't hold, air under rock.
//!
//! `column()` is a heightfield, so an undercut is carried as a *hollow* in the column: air from a floor up to a roof
//! under the column's own ground. terrain.rs cuts it in the 3D density (the `opening` field, with the arches' holes),
//! and the column keeps its ground as the roof's top, so trees, plants and the far terrain still read the
//! heightfield as before. A column with too little rock over the hollow for a roof has its ground cut back to the
//! floor instead, so the face steps back there. Everything is decided from the column's own map point, so every
//! chunk (and the far terrain) agrees.
//!
//! - Alcoves and shallow caves at the foot of the strata's walls: the soft beds under a hard cap worn back, a floor
//!   level with the bench below the wall and a roof a few blocks up, in stretches along each wall (they follow its
//!   bands because they are cut from its foot).
//! - Sea caves: the same at the waterline of a cliffed headland, the floor under the sea so the sea runs in.
use super::{landform, ops, smooth};

/// What `column()` knows of a column when it carves.
pub struct At {
    pub px: f64,
    pub pz: f64,
    /// The ground so far (absolute y), how far the nearest stream and stream mouth are.
    pub ground: f64,
    pub to_stream: f64,
    pub to_mouth: f64,
    /// The map's slope, how cliffed the coast is here, and the land's height over the sea before any cliff.
    pub map_slope: f64,
    pub cliffy: f64,
    pub shore_height: f64,
}

/// An alcove's least and most depth into its wall (blocks), and its height.
const ALCOVE_DEPTH: (f64, f64) = (3.0, 9.0);
const ALCOVE_HEIGHT: (f64, f64) = (4.0, 8.0);
/// The share of a wall's length worn into alcoves (the noise over which they open).
const ALCOVE_GATE: f64 = 0.05;
/// A sea cave's depth and height; its floor (under the sea).
const SEA_DEPTH: (f64, f64) = (6.0, 16.0);
const SEA_HEIGHT: (f64, f64) = (5.0, 9.0);
const SEA_FLOOR: f64 = 61.0;

/// The hollow under a column, if it has one.
pub enum Hollow {
    /// Air from the first height to the second, under rock.
    Roofed([f64; 2]),
    /// The ground cut down to this height (the mouth of an alcove).
    Open(f64),
}

pub fn hollow(seed: u64, at: &At, wall: Option<super::tile::Wall>) -> Option<Hollow> {
    if !landform::on("all") {
        return None;
    }
    if let Some(w) = wall
        && landform::on("rock")
        && at.to_stream > 10.0
    {
        let n = ops::fbm(seed ^ 0xA1C0, at.px, at.pz, 56.0, 2);
        if n > ALCOVE_GATE && w.height > 10.0 {
            // how far in from the wall's foot (the riser's run in the land as it was)
            let run = w.rise / at.map_slope.max(0.04);
            let d_in = w.u * run;
            let k = smooth(ALCOVE_GATE, 0.45, n);
            let depth = (ALCOVE_DEPTH.0 + (ALCOVE_DEPTH.1 - ALCOVE_DEPTH.0) * k)
                * (1.0 + 0.3 * ops::perlin(seed ^ 0xA1C1, at.px / 7.0, at.pz / 7.0));
            let floor = 63.0 + w.foot + 0.5;
            // (only where the ground is the wall's own face: not a knoll on the bench below it, nor a gully in it)
            let face = 63.0 + w.foot + w.height * w.u * w.u * (3.0 - 2.0 * w.u);
            if d_in < depth && floor > 66.0 && (at.ground - face).abs() < 4.0 {
                let height = (ALCOVE_HEIGHT.0 + (ALCOVE_HEIGHT.1 - ALCOVE_HEIGHT.0) * k).min(0.45 * w.height)
                    * (0.8 + 0.2 * ops::fbm(seed ^ 0xA1C2, at.px, at.pz, 9.0, 1))
                    // (the roof sloping down toward the back)
                    * (1.0 - 0.35 * (d_in / depth).powi(2));
                let (floor, roof) = (floor.floor(), floor.floor() + height.round());
                if height < 3.0 {
                    return None;
                }
                // under the wall itself, standing well over the roof: the alcove; in front of it (and any knoll on
                // the wall's foot), the face cut back to the floor, so the alcove opens
                return Some(if face >= roof + 3.0 && at.ground >= roof + 3.0 {
                    Hollow::Roofed([floor, roof])
                } else {
                    Hollow::Open(floor)
                });
            }
        }
    }
    if at.cliffy > 0.5 && at.to_mouth > 40.0 && landform::on("coast") {
        let n = ops::fbm(seed ^ 0x5CA0, at.px, at.pz, 80.0, 2);
        if n > -0.05 {
            let k = smooth(-0.05, 0.4, n);
            let depth = (SEA_DEPTH.0 + (SEA_DEPTH.1 - SEA_DEPTH.0) * k)
                * (1.0 + 0.35 * ops::perlin(seed ^ 0x5CA1, at.px / 6.0, at.pz / 6.0));
            // how far in from the waterline: the land's own height over the sea there, over its slope
            let d_in = at.shore_height / at.map_slope.max(0.04);
            let height = SEA_HEIGHT.0 + (SEA_HEIGHT.1 - SEA_HEIGHT.0) * k;
            if at.shore_height > 0.0 && d_in < depth && at.ground > SEA_FLOOR + height + 3.0 {
                let height = height * (1.0 - 0.4 * (d_in / depth).powi(2));
                return Some(Hollow::Roofed([SEA_FLOOR, (SEA_FLOOR + height).round()]));
            }
        }
    }
    None
}
