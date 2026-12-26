//! The white steeple over the street end of a Homewood church: a square base out of the
//! roof, an open belfry and a slender spire. `homewood::fill_gaps` marks where one stands.

use crate::block_definitions::*;
use crate::osm_parser::ProcessedNode;
use crate::world_editor::WorldEditor;

/// Marks a church that takes a steeple, and the node one stands at.
pub const TAG: &str = "arnis:steeple";

/// The tallest church looked over for its roof, in metres.
const ROOF_M: f64 = 40.0;

/// What a steeple has at a height over its base, by the square it is part of: `half` is the
/// square's reach from the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Solid {
        half: i32,
        block: Block,
    },
    /// Posts at the corners only.
    Open {
        half: i32,
    },
}

/// A steeple's stages from its base up, a block each. `size` is about 1 for a church of
/// 900 m² at scale 1.
fn stages(size: f64) -> Vec<Stage> {
    let blocks = |n: f64| ((n * size).round() as usize).max(1);
    let base = ((2.0 * size).round() as i32).max(1);
    let top = (base - 1).max(0);
    let mut out = Vec::new();
    let mut add = |n: usize, stage: Stage| out.extend(std::iter::repeat_n(stage, n));
    let white = |half: i32| Stage::Solid {
        half,
        block: SMOOTH_QUARTZ,
    };
    add(blocks(2.0), white(base));
    add(1, white(base));
    add(blocks(3.0), Stage::Open { half: base });
    add(1, white(base));
    add(blocks(1.0), white(top));
    // The spire draws in a block at a time and ends in a slim point.
    for half in (1..=top).rev() {
        add(blocks(3.0), white(half));
    }
    add(blocks(4.0), white(0));
    add(
        1,
        Stage::Solid {
            half: 0,
            block: IRON_BARS,
        },
    );
    out
}

/// Builds a steeple on whatever roof the church has at the node.
pub fn place(editor: &mut WorldEditor, node: &ProcessedNode) {
    let size = node
        .tags
        .get(TAG)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(1.0);
    let ground = editor.get_ground_level(node.x, node.z);
    let reach = (ROOF_M * editor.scale()).ceil() as i32;
    let roof = |editor: &WorldEditor, x: i32, z: i32| {
        (ground + 2..=ground + reach)
            .rev()
            .find(|&y| editor.block_exists_absolute(x, y, z))
    };
    // No church under it, none on top.
    let Some(top) = roof(editor, node.x, node.z) else {
        return;
    };
    let stages = stages(size);
    let base = match stages[0] {
        Stage::Solid { half, .. } | Stage::Open { half } => half,
    };
    for dx in -base..=base {
        for dz in -base..=base {
            let (x, z) = (node.x + dx, node.z + dz);
            // Down to the slope of the roof on every side.
            if let Some(low) = roof(editor, x, z) {
                for y in low + 1..=top {
                    editor.set_block_absolute(SMOOTH_QUARTZ, x, y, z, None, Some(&[]));
                }
            }
        }
    }
    for (y, stage) in (top + 1..).zip(stages) {
        let (half, block, posts) = match stage {
            Stage::Solid { half, block } => (half, block, false),
            Stage::Open { half } => (half, SMOOTH_QUARTZ, true),
        };
        for dx in -half..=half {
            for dz in -half..=half {
                if !posts || (dx.abs() == half && dz.abs() == half) {
                    let (x, z) = (node.x + dx, node.z + dz);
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
    fn a_steeple_narrows_to_a_point_over_an_open_belfry() {
        for size in [0.5, 0.8, 1.0, 1.4, 3.0] {
            let half = |s: &Stage| match *s {
                Stage::Solid { half, .. } | Stage::Open { half } => half,
            };
            let all = stages(size);
            assert!(all.windows(2).all(|w| half(&w[0]) >= half(&w[1])));
            assert!(all.iter().any(|s| matches!(s, Stage::Open { .. })));
            assert_eq!(half(all.last().unwrap()), 0);
        }
        assert!((14..=20).contains(&stages(1.0).len()));
    }
}
