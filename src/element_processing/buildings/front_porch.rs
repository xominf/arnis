//! The front porch of a Homewood bungalow or cottage: a deck before the door under a low
//! roof of its own, on brick piers with posts, a rail between them. Built out into the yard,
//! so it suits a narrow gable front, which `porches` steps no wall in for.

use super::*;

/// How deep a porch is, in blocks, where the yard has room; and the least.
const DEEP: i32 = 3;
const SHALLOW: i32 = 2;
/// How far a porch goes to either side of the door at most, and the narrowest one.
const REACH: std::ops::RangeInclusive<i32> = 3..=6;
const NARROWEST: i32 = 5;
/// Its roof's height over the deck.
const ROOF: i32 = 4;
/// The farthest the ground may fall away under the deck.
const DROP: i32 = 3;
const SALT: u64 = 0x4657_00D0_0000_0002;

/// Where a porch stands: from `t.0` to `t.1` along the wall, the door at 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrontPorch {
    t: (i32, i32),
    depth: i32,
    door: (i32, i32),
    /// The last cell of the doorway: 1 for a double door.
    leaves: i32,
    normal: (i32, i32),
    tangent: (i32, i32),
}

impl FrontPorch {
    fn cell(&self, t: i32, d: i32) -> (i32, i32) {
        (
            self.door.0 + self.tangent.0 * t + self.normal.0 * d,
            self.door.1 + self.tangent.1 * t + self.normal.1 * d,
        )
    }

    pub(super) fn cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        (self.t.0..=self.t.1).flat_map(move |t| (1..=self.depth).map(move |d| self.cell(t, d)))
    }

    /// Whether a place along the front lies before the doorway or right beside it.
    fn is_gap(&self, t: i32) -> bool {
        (-1..=self.leaves + 1).contains(&t)
    }

    /// The places along the front with a pier: the ends, and between them every few blocks.
    fn piers(&self) -> Vec<i32> {
        let (lo, hi) = self.t;
        let spans = (f64::from(hi - lo) / 3.5).round().max(1.0) as i32;
        (0..=spans)
            .map(|k| lo + (k * (hi - lo) + spans / 2) / spans)
            .filter(|&t| t == lo || t == hi || !self.is_gap(t))
            .collect()
    }
}

/// The widest porch round a door, up to `reach` to either side: `fits(t, d)` tells whether
/// column `t` has a wall behind it and room out to `d`.
fn fit(plan: &EntrancePlan, reach: i32, fits: &dyn Fn(i32, i32) -> bool) -> Option<FrontPorch> {
    let leaves = i32::from(plan.double);
    [DEEP, SHALLOW].into_iter().find_map(|depth| {
        let run = |side: i32| (1..=reach).take_while(|&k| fits(side * k, depth)).count() as i32;
        let t = (-run(-1), run(1));
        let room = fits(0, depth) && t.0 <= -1 && t.1 > leaves && t.1 - t.0 + 1 >= NARROWEST;
        room.then_some(FrontPorch {
            t,
            depth,
            door: (plan.x, plan.z),
            leaves,
            normal: plan.normal,
            tangent: plan.tangent,
        })
    })
}

/// Finds room for a porch before the door, once the walls stand, and keeps trees off it.
pub(super) fn plan(
    editor: &mut WorldEditor,
    entrance: &EntrancePlan,
    config: &BuildingConfig,
    id: u64,
    own: &dyn Fn(i32, i32) -> bool,
    paved: &dyn Fn(i32, i32) -> bool,
    foreign: &dyn Fn(i32, i32) -> bool,
) -> Option<FrontPorch> {
    if config.building_height < ROOF {
        return None;
    }
    let ((nx, nz), (tx, tz)) = (entrance.normal, entrance.tangent);
    let floor = config.start_y_offset + config.abs_terrain_offset;
    let porch = {
        let editor = &*editor;
        let fits = |t: i32, depth: i32| {
            let (wx, wz) = (entrance.x + tx * t, entrance.z + tz * t);
            let walled = own(wx, wz)
                && editor
                    .get_block_absolute(wx, floor + 1, wz)
                    .is_some_and(|b| b != AIR);
            walled
                && (1..=depth + 1).all(|d| {
                    let (x, z) = (wx + nx * d, wz + nz * d);
                    let ground = editor.terrain_level(x, z).unwrap_or(config.start_y_offset);
                    // Another wing of the house stands in the way.
                    let wing = own(x, z)
                        && editor
                            .get_block_absolute(x, floor + 2, z)
                            .is_some_and(|b| b != AIR);
                    !wing
                        && !foreign(x, z)
                        && !paved(x, z)
                        && !editor.on_sunk_street(x, z)
                        && (config.start_y_offset - DROP..=config.start_y_offset).contains(&ground)
                })
        };
        let reach = element_rng(id ^ SALT).random_range(REACH);
        fit(entrance, reach, &fits)
    }?;
    for (x, z) in porch.cells() {
        editor.keep_door_way(x, z);
    }
    Some(porch)
}

/// Builds the porch once the house and its roof stand.
pub(super) fn build(
    editor: &mut WorldEditor,
    porch: &FrontPorch,
    config: &BuildingConfig,
    id: u64,
) {
    let force = Some(&[][..]);
    let abs = config.abs_terrain_offset;
    let floor = config.start_y_offset + abs;
    let mut rng = element_rng(id ^ SALT ^ 1);
    let deck = [SMOOTH_STONE, SPRUCE_PLANKS, POLISHED_ANDESITE][rng.random_range(0..3)];
    let pier = match config.wall_block {
        b if b.name().contains("brick") => b,
        _ => BRICK,
    };
    let (nx, nz) = porch.normal;
    let (lo, hi) = porch.t;
    let ground_at = |editor: &WorldEditor, x: i32, z: i32| {
        editor.terrain_level(x, z).unwrap_or(config.start_y_offset) + abs
    };
    for (x, z) in porch.cells().collect::<Vec<_>>() {
        for y in ground_at(editor, x, z)..floor {
            editor.set_block_absolute(pier, x, y, z, None, force);
        }
        editor.set_block_absolute(deck, x, floor, z, None, force);
        for y in floor + 1..=floor + 2 {
            if editor.block_exists_absolute(x, y, z) {
                editor.set_block_absolute(AIR, x, y, z, None, force);
            }
        }
    }

    let piers = porch.piers();
    let edge: FnvHashSet<(i32, i32)> = (lo..=hi)
        .filter(|&t| !porch.is_gap(t) || piers.contains(&t))
        .map(|t| porch.cell(t, porch.depth))
        .chain((1..porch.depth).flat_map(|d| [porch.cell(lo, d), porch.cell(hi, d)]))
        .collect();
    let posts: Vec<(i32, i32)> = piers.iter().map(|&t| porch.cell(t, porch.depth)).collect();
    let fence = |joins: [bool; 4]| {
        let [n, s, e, w] = joins;
        crate::element_processing::connected_blocks::connected_fence(BIRCH_FENCE, n, s, e, w)
    };
    for &(x, z) in &edge {
        if posts.contains(&(x, z)) {
            editor.set_block_absolute(pier, x, floor + 1, z, None, force);
            for y in floor + 2..floor + ROOF {
                let post = fence([false; 4]);
                editor.set_block_with_properties_absolute(post, x, y, z, None, force);
            }
        } else {
            let has = |dx: i32, dz: i32| edge.contains(&(x + dx, z + dz));
            let rail = fence([has(0, -1), has(0, 1), has(1, 0), has(-1, 0)]);
            editor.set_block_with_properties_absolute(rail, x, floor + 1, z, None, force);
        }
    }

    // The roof in the house's own shingles, a step lower over the front.
    let row: Vec<(i32, i32)> = (lo..=hi).map(|t| porch.cell(t, 1)).collect();
    let top = config.start_y_offset + config.building_height;
    let (slab, stair) = porches::roof_material(editor, &row, porch.normal, top, abs);
    let facing = match facing_for_normal(-nx, -nz) {
        "north" => StairFacing::North,
        "south" => StairFacing::South,
        "east" => StairFacing::East,
        _ => StairFacing::West,
    };
    let eave = match stair {
        Some(st) => create_stair_with_properties(st, facing, StairShape::Straight),
        None => BlockWithProperties::simple(slab),
    };
    let y = floor + ROOF;
    for t in lo..=hi {
        for d in 1..=porch.depth {
            let (x, z) = porch.cell(t, d);
            let block = if d == porch.depth {
                eave.clone()
            } else {
                make_top_slab(slab)
            };
            editor.set_block_with_properties_absolute(block, x, y, z, Some(&[AIR]), None);
        }
    }

    // Steps down to the walk.
    for t in 0..=porch.leaves {
        for k in 1..=DROP {
            let (x, z) = porch.cell(t, porch.depth + k);
            let y = floor + 1 - k;
            if ground_at(editor, x, z) >= y || editor.on_sunk_street(x, z) {
                break;
            }
            for below in ground_at(editor, x, z)..y {
                editor.set_block_absolute(pier, x, below, z, None, force);
            }
            let step =
                create_stair_with_properties(STONE_BRICK_STAIRS, facing, StairShape::Straight);
            editor.set_block_with_properties_absolute(step, x, y, z, None, force);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door(double: bool) -> EntrancePlan {
        EntrancePlan {
            x: 10,
            z: 20,
            normal: (0, 1),
            tangent: (1, 0),
            double,
            style: DoorStyle::Oak,
            canopy: false,
            lantern: false,
            stoop: true,
        }
    }

    #[test]
    fn a_porch_takes_the_room_there_is_round_the_door() {
        // The wall ends two to the left and goes on to the right.
        let fits = |t: i32, _: i32| t >= -2;
        let p = fit(&door(false), 4, &fits).unwrap();
        assert_eq!((p.t, p.depth), ((-2, 4), DEEP));
        assert!(p
            .cells()
            .all(|(x, z)| (8..=14).contains(&x) && (21..=23).contains(&z)));
        let piers = p.piers();
        assert!(piers.contains(&-2) && piers.contains(&4));
        assert!(!piers.contains(&0));
    }

    #[test]
    fn a_short_yard_gets_a_shallow_porch_and_a_narrow_wall_none() {
        let shallow = |_: i32, d: i32| d <= SHALLOW;
        assert_eq!(fit(&door(false), 4, &shallow).unwrap().depth, SHALLOW);
        let narrow = |t: i32, _: i32| (-1..=2).contains(&t);
        assert!(fit(&door(false), 4, &narrow).is_none());
        let corner = |t: i32, _: i32| t >= 0;
        assert!(fit(&door(true), 6, &corner).is_none());
    }
}
