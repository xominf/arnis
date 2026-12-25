//! Vulcan, Birmingham's cast iron god of the forge, who stands on Red Mountain with his back
//! to Homewood. `homewood::fill_gaps` marks the mapped statue; the figure is built here of
//! blocks, from solids measured in metres, so it follows the scale of the map.

use crate::block_definitions::*;
use crate::osm_parser::ProcessedNode;
use crate::world_editor::WorldEditor;

/// Marks the statue's node.
pub const TAG: &str = "arnis:vulcan";

/// Height of the pedestal where none is mapped or built, in metres.
const PEDESTAL_M: f64 = 37.0;
/// From his feet to the point of his spear, in metres.
const HEIGHT_M: f64 = 17.0;
/// Radius of the balcony below his feet, in metres.
const BALCONY_M: f64 = 5.0;

type P = [f64; 3];

/// A solid in metres from between his feet: x to his right, y up, z behind him.
#[derive(Clone, Copy)]
enum Solid {
    /// From one point to another, its radius at each.
    Limb(P, P, f64, f64),
    /// Round a centre, its radii along the axes.
    Ball(P, P),
    /// Between two corners.
    Slab(P, P),
}
use Solid::{Ball, Limb, Slab};

/// His skin, the iron he holds, and his apron and beard; the first that holds a point wins.
#[rustfmt::skip]
const FIGURE: &[(Block, Solid)] = &[
    // Hammer, its head on the anvil.
    (GRAY_CONCRETE, Slab([-4.1, 3.6, -2.4], [-2.6, 4.9, 0.2])),
    (GRAY_CONCRETE, Limb([-3.3, 4.3, -1.1], [-3.3, 7.6, -1.0], 0.35, 0.35)),
    (GRAY_CONCRETE, Slab([-4.4, 2.3, -2.9], [-2.3, 3.6, 0.7])),
    (GRAY_CONCRETE, Slab([-3.9, 0.0, -2.0], [-2.8, 2.3, -0.2])),
    // The spear point he has just forged.
    (GRAY_CONCRETE, Limb([3.2, 14.6, -1.0], [3.2, 17.0, -1.0], 0.5, 0.3)),
    // Apron, to the front only.
    (LIGHT_GRAY_CONCRETE, Slab([-1.7, 4.6, -1.9], [1.7, 8.9, -1.0])),
    (LIGHT_GRAY_CONCRETE, Ball([0.0, 12.4, -0.9], [0.7, 0.9, 0.6])),
    (POLISHED_ANDESITE, Limb([1.0, 7.2, 0.0], [1.2, 3.8, -0.4], 1.05, 0.8)),
    (POLISHED_ANDESITE, Limb([1.2, 3.8, -0.4], [1.3, 0.3, 0.2], 0.8, 0.6)),
    (POLISHED_ANDESITE, Limb([-1.0, 7.2, 0.0], [-1.1, 3.8, 0.0], 1.05, 0.8)),
    (POLISHED_ANDESITE, Limb([-1.1, 3.8, 0.0], [-1.1, 0.3, 0.2], 0.8, 0.6)),
    (POLISHED_ANDESITE, Slab([0.7, 0.0, -1.5], [1.9, 0.9, 0.7])),
    (POLISHED_ANDESITE, Slab([-1.7, 0.0, -1.5], [-0.5, 0.9, 0.7])),
    (POLISHED_ANDESITE, Ball([0.75, 7.6, 0.6], [1.05, 1.1, 1.1])),
    (POLISHED_ANDESITE, Ball([-0.75, 7.6, 0.6], [1.05, 1.1, 1.1])),
    (POLISHED_ANDESITE, Limb([0.0, 7.6, 0.0], [0.0, 10.4, 0.0], 1.45, 1.6)),
    (POLISHED_ANDESITE, Ball([0.0, 10.6, 0.0], [2.5, 1.6, 1.5])),
    (POLISHED_ANDESITE, Limb([0.0, 11.5, 0.0], [0.0, 13.0, 0.0], 0.75, 0.75)),
    (POLISHED_ANDESITE, Ball([0.1, 13.2, -0.1], [1.05, 1.15, 1.1])),
    (POLISHED_ANDESITE, Limb([2.2, 11.2, 0.0], [3.2, 12.5, -0.4], 0.85, 0.7)),
    (POLISHED_ANDESITE, Limb([3.2, 12.5, -0.4], [3.2, 14.6, -1.0], 0.7, 0.6)),
    (POLISHED_ANDESITE, Limb([-2.2, 11.2, 0.0], [-3.2, 9.4, 0.0], 0.85, 0.7)),
    (POLISHED_ANDESITE, Limb([-3.2, 9.4, 0.0], [-3.3, 7.5, -1.0], 0.7, 0.6)),
];

impl Solid {
    fn holds(self, p: P) -> bool {
        match self {
            Limb(a, b, ra, rb) => {
                let ab: P = std::array::from_fn(|i| b[i] - a[i]);
                let ap: P = std::array::from_fn(|i| p[i] - a[i]);
                let dot = |u: P, v: P| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
                let t = (dot(ap, ab) / dot(ab, ab)).clamp(0.0, 1.0);
                let off: P = std::array::from_fn(|i| ap[i] - ab[i] * t);
                dot(off, off).sqrt() <= ra + (rb - ra) * t
            }
            Ball(c, r) => (0..3).map(|i| ((p[i] - c[i]) / r[i]).powi(2)).sum::<f64>() <= 1.0,
            Slab(a, b) => (0..3).all(|i| (a[i]..=b[i]).contains(&p[i])),
        }
    }
}

/// What stands at a point, in metres from between his feet.
fn block_at(p: P) -> Option<Block> {
    FIGURE.iter().find(|(_, s)| s.holds(p)).map(|&(b, _)| b)
}

/// Builds him on his pedestal, with the balcony visitors look out from round his feet. He
/// faces north, over Birmingham.
pub fn place(editor: &mut WorldEditor, node: &ProcessedNode) {
    let scale = editor.scale();
    let ground = editor.get_ground_level(node.x, node.z);
    let metres = |key: &str| node.tags.get(key).and_then(|v| v.parse::<f64>().ok());
    let mapped = (metres("min_height").unwrap_or(PEDESTAL_M) * scale).round() as i32;
    // On the pedestal's own top where it is built already, whatever ground that stands on.
    let slack = (12.0 * scale).ceil() as i32;
    let top = (ground + mapped - slack..=ground + mapped + slack)
        .rev()
        .find(|&y| editor.block_exists_absolute(node.x, y, node.z))
        .unwrap_or(ground + mapped);
    let floor = top + 1;

    let r = (BALCONY_M * scale).round() as i32;
    let inside = |dx: i32, dz: i32| f64::from(dx * dx + dz * dz) <= (f64::from(r) + 0.4).powi(2);
    for dx in -r..=r {
        for dz in -r..=r {
            if !inside(dx, dz) {
                continue;
            }
            let (x, z) = (node.x + dx, node.z + dz);
            editor.set_block_absolute(SMOOTH_SANDSTONE, x, floor, z, None, Some(&[]));
            let rim = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(a, b)| !inside(dx + a, dz + b));
            if rim && r > 2 {
                editor.set_block_absolute(IRON_BARS, x, floor + 1, z, None, Some(&[]));
            }
        }
    }

    let reach = (5.0 * scale).ceil() as i32;
    for dy in 0..(HEIGHT_M * scale).ceil() as i32 {
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                let at = |d: i32| f64::from(d) / scale;
                // The middle of the block, his own middle being that of the node's.
                let p = [at(dx), (f64::from(dy) + 0.5) / scale, at(dz)];
                if let Some(block) = block_at(p) {
                    let (x, y, z) = (node.x + dx, floor + 1 + dy, node.z + dz);
                    editor.set_block_absolute(block, x, y, z, None, Some(&[]));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_raises_his_right_arm_and_bares_his_back_to_homewood() {
        // The spear point, over his right hand and nowhere else.
        assert_eq!(block_at([3.2, 16.5, -1.0]), Some(GRAY_CONCRETE));
        assert_eq!(block_at([-3.2, 14.0, -1.0]), None);
        // An apron in front, none behind.
        assert_eq!(block_at([0.0, 7.0, -1.6]), Some(LIGHT_GRAY_CONCRETE));
        assert_eq!(block_at([0.8, 7.6, 1.5]), Some(POLISHED_ANDESITE));
    }

    #[test]
    fn he_is_one_piece() {
        // Every block of him hangs together with his feet.
        let mut left: std::collections::HashSet<(i32, i32, i32)> = (0..17)
            .flat_map(|y| (-5..=5).flat_map(move |x| (-5..=5).map(move |z| (x, y, z))))
            .filter(|&(x, y, z)| {
                block_at([f64::from(x), f64::from(y) + 0.5, f64::from(z)]).is_some()
            })
            .collect();
        let mut stack: Vec<_> = left.iter().copied().filter(|p| p.1 == 0).collect();
        assert!(stack.len() > 4);
        while let Some((x, y, z)) = stack.pop() {
            left.remove(&(x, y, z));
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let n = (x + dx, y + dy, z + dz);
                        if left.contains(&n) {
                            stack.push(n);
                        }
                    }
                }
            }
        }
        assert!(left.is_empty(), "loose: {left:?}");
    }
}
