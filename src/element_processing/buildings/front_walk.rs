//! The front of a Homewood house: a concrete walk from its door straight out to the street
//! or the drive, and azaleas along the wall either side.

use super::EntrancePlan;
use crate::block_definitions::*;
use crate::deterministic_rng::element_rng;
use crate::world_editor::WorldEditor;
use rand::RngExt;

/// The farthest a street may lie from the door, in metres.
const REACH_M: f64 = 32.0;
/// How far along the front the shrubs go to either side, in blocks.
const SHRUBS: i32 = 6;
const SALT: u64 = 0x4657_00D0_0000_0001;

/// The cells of a walk from a door out along `normal`, from past the porch up to the first
/// `paved` cell; `None` where none lies within `reach`, or a `foreign` building does first.
fn route(
    door: (i32, i32),
    normal: (i32, i32),
    reach: i32,
    own: &dyn Fn(i32, i32) -> bool,
    paved: &dyn Fn(i32, i32) -> bool,
    foreign: &dyn Fn(i32, i32) -> bool,
) -> Option<Vec<(i32, i32)>> {
    let mut cells = Vec::new();
    for d in 1..=reach {
        let (x, z) = (door.0 + normal.0 * d, door.1 + normal.1 * d);
        if foreign(x, z) {
            return None;
        }
        if own(x, z) {
            // A wing across the way: the door gives on a court.
            if !cells.is_empty() {
                return None;
            }
            continue;
        }
        if paved(x, z) {
            return Some(cells);
        }
        cells.push((x, z));
    }
    None
}

/// Lays the walk and plants the front. `own` holds the house's own cells, porch and eaves
/// among them; `paved` the roads and paths; `foreign` the other buildings.
pub(super) fn generate(
    editor: &mut WorldEditor,
    plan: &EntrancePlan,
    (scale, id): (f64, u64),
    own: &dyn Fn(i32, i32) -> bool,
    paved: &dyn Fn(i32, i32) -> bool,
    foreign: &dyn Fn(i32, i32) -> bool,
) {
    let door = (plan.x, plan.z);
    let reach = (REACH_M * scale).round() as i32;
    let walk = route(door, plan.normal, reach, own, paved, foreign);
    for &(x, z) in walk.iter().flatten() {
        if editor.on_sunk_street(x, z) {
            continue;
        }
        editor.keep_door_way(x, z);
        let stone = if (x * 7 + z * 13).rem_euclid(5) == 0 {
            LIGHT_GRAY_CONCRETE_POWDER
        } else {
            SMOOTH_STONE
        };
        editor.set_block(stone, x, 0, z, None, None);
    }

    let mut rng = element_rng(id ^ SALT);
    let ((nx, nz), (tx, tz)) = (plan.normal, plan.tangent);
    let leaves = i32::from(plan.double);
    for t in (-SHRUBS..=-2).chain(2 + leaves..=SHRUBS + leaves) {
        // Evergreen for the most part, some in flower, with gaps.
        let shrub = match rng.random_range(0..10u32) {
            0..=3 => AZALEA,
            4..=6 => FLOWERING_AZALEA,
            _ => continue,
        };
        // The first open cell before the wall or the porch in line with it.
        let Some((x, z)) = (0..=5)
            .map(|d| (door.0 + tx * t + nx * d, door.1 + tz * t + nz * d))
            .find(|&(x, z)| !own(x, z))
        else {
            continue;
        };
        // Past the corner of the house nothing stands behind it.
        if !own(x - nx, z - nz)
            || paved(x, z)
            || foreign(x, z)
            || editor.on_sunk_street(x, z)
            || editor.check_for_block(x, 0, z, None)
            || editor.check_for_block(x, 1, z, None)
        {
            continue;
        }
        editor.set_block(GRASS_BLOCK, x, 0, z, None, None);
        editor.set_block(shrub, x, 1, z, None, None);
        editor.keep_door_way(x, z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_runs_from_the_porch_to_the_street() {
        let porch = |_: i32, z: i32| z <= 2;
        let street = |_: i32, z: i32| z >= 8;
        let none = |_: i32, _: i32| false;
        let walk = route((5, 0), (0, 1), 24, &porch, &street, &none).unwrap();
        assert_eq!(walk, (3..8).map(|z| (5, z)).collect::<Vec<_>>());
    }

    #[test]
    fn no_walk_goes_through_a_neighbour_or_nowhere() {
        let none = |_: i32, _: i32| false;
        let street = |_: i32, z: i32| z >= 8;
        let house = |_: i32, z: i32| z == 5;
        assert!(route((5, 0), (0, 1), 24, &none, &street, &house).is_none());
        assert!(route((5, 0), (0, 1), 24, &none, &none, &none).is_none());
    }
}
