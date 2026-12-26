//! What stands along Homewood's residential streets and no map has: the wooden utility
//! poles with their wires and street lights, and the cars in the driveways.

use super::{ring_of, Outlines, Points, Quarter};
use crate::block_definitions::{LANTERN, OAK_FENCE};
use crate::deterministic_rng::element_rng;
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
use crate::world_editor::WorldEditor;
use rand::RngExt;
use std::collections::BTreeMap;

/// Marks a pole of ours with the way its street lies, "x,z" in unit steps.
pub const POLE: &str = "arnis:street_pole";
/// Marks a pole with a street light.
const LIGHT: &str = "arnis:street_light";
/// Marks a car in a driveway with the way it faces, in Minecraft's degrees.
pub const CAR: &str = "arnis:driveway_car";

/// Metres between poles, and the longest span strung.
const SPAN_M: f64 = 38.0;
const LONGEST_SPAN_M: f64 = 65.0;
/// A pole's distance from the middle of its street, in blocks at scale 1: behind the curb.
const SETBACK_M: f64 = 4.6;
const POLE_M: f64 = 10.0;
/// Under this scale a street has no room for them.
const SMALLEST_SCALE: f64 = 0.75;

const SALT_POLE: u64 = 0x4057_00D0_0000_0030;
const SALT_CAR: u64 = 0x4057_00D0_0000_0040;

type P = (f64, f64);

/// The points of a line, `step` apart at most.
fn sample(line: &[P], step: f64) -> impl Iterator<Item = P> + '_ {
    line.windows(2).flat_map(move |w| {
        let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let n = (dx.hypot(dz) / step).ceil().max(1.0);
        (0..=n as i32).map(move |k| {
            let t = f64::from(k) / n;
            (w[0].0 + dx * t, w[0].1 + dz * t)
        })
    })
}

/// Joins lines that share an end into longer ones, as a street is mapped in pieces.
fn joined(mut lines: Vec<Vec<P>>) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    while let Some(mut line) = lines.pop() {
        loop {
            let (first, last) = (line[0], line[line.len() - 1]);
            let next = lines.iter().position(|l| {
                let ends = (l[0], l[l.len() - 1]);
                ends.0 == last || ends.1 == last || ends.0 == first || ends.1 == first
            });
            let Some(i) = next else {
                break;
            };
            let mut other = lines.swap_remove(i);
            if other[0] != last && other[other.len() - 1] != last {
                line.reverse();
            }
            if other[0] != line[line.len() - 1] {
                other.reverse();
            }
            line.extend_from_slice(&other[1..]);
        }
        out.push(line);
    }
    out
}

/// The place `along` a line, and the way it runs there.
fn place_at(line: &[P], along: f64) -> Option<(P, P)> {
    let mut left = along;
    for w in line.windows(2) {
        let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let len = dx.hypot(dz);
        if len > 0.0 && left <= len {
            let u = (dx / len, dz / len);
            return Some(((w[0].0 + u.0 * left, w[0].1 + u.1 * left), u));
        }
        left -= len;
    }
    None
}

/// Poles down one side of each named residential street outside downtown, clear of houses,
/// drives, walks and the other streets, and the wires between them.
pub(super) fn poles(
    elements: &[ProcessedElement],
    drives: &[ProcessedElement],
    scale: f64,
    buildings: &Outlines,
    quarter: impl Fn(P) -> Option<Quarter>,
) -> Vec<ProcessedElement> {
    if scale < SMALLEST_SCALE {
        return Vec::new();
    }
    let grid = || Points::new(8.0 * scale);
    let (mut roads, mut wide, mut paths, mut taken) =
        (grid(), grid(), grid(), Points::new(SPAN_M * scale));
    let mut named: BTreeMap<&str, Vec<Vec<P>>> = BTreeMap::new();
    for e in elements.iter().chain(drives) {
        let w = match e {
            ProcessedElement::Way(w) if w.nodes.len() > 1 => w,
            ProcessedElement::Node(n) => {
                if n.tags.get("power").map(String::as_str) == Some("pole") {
                    taken.add((f64::from(n.x), f64::from(n.z)));
                }
                continue;
            }
            _ => continue,
        };
        let line = ring_of(&w.nodes);
        let to = match w.tags.get("highway").map(String::as_str) {
            None => continue,
            Some("footway" | "path" | "steps" | "cycleway") => &mut paths,
            Some("service") => &mut paths,
            Some("residential" | "living_street") => &mut roads,
            Some(_) => &mut wide,
        };
        sample(&line, 1.5 * scale).for_each(|p| to.add(p));
        let plain = !["bridge", "tunnel"].iter().any(|k| w.tags.contains_key(*k));
        if let (true, Some("residential"), Some(name)) = (
            plain,
            w.tags.get("highway").map(String::as_str),
            w.tags.get("name"),
        ) {
            named.entry(name).or_default().push(line);
        }
    }

    let clear = |p: P| {
        let near = [(0.0, 0.0), (-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)];
        !roads.any_within(p, (SETBACK_M - 0.4) * scale)
            && !wide.any_within(p, 7.5 * scale)
            && !paths.any_within(p, 2.6 * scale)
            && near.iter().all(|o| {
                let q = (p.0 + o.0 * scale, p.1 + o.1 * scale);
                buildings.at(q).next().is_none()
            })
    };
    let mut out = Vec::new();
    for (name, lines) in named {
        // One side for all of a street.
        let seed = name.bytes().fold(SALT_POLE, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let side = if element_rng(seed).random_bool(0.5) {
            1.0
        } else {
            -1.0
        };
        for (l, line) in joined(lines).into_iter().enumerate() {
            let mut run: Vec<ProcessedNode> = Vec::new();
            let (mut s, mut last, mut count) = (10.0 * scale, f64::MIN, 0u64);
            while let Some((on, u)) = place_at(&line, s) {
                let p = (
                    on.0 - u.1 * side * SETBACK_M * scale,
                    on.1 + u.0 * side * SETBACK_M * scale,
                );
                let fits = quarter(p).is_some_and(|q| q != Quarter::Downtown)
                    && !taken.any_within(p, 20.0 * scale)
                    && clear(p);
                if !fits {
                    s += scale;
                    continue;
                }
                if s - last > LONGEST_SPAN_M * scale {
                    out.extend(wires(std::mem::take(&mut run)));
                }
                taken.add(p);
                let id = seed ^ (l as u64) << 32 ^ count << 8;
                // Toward the street, squared to the grid.
                let to = (u.1 * side, -u.0 * side);
                let step = if to.0.abs() > to.1.abs() {
                    (to.0.signum() as i32, 0)
                } else {
                    (0, to.1.signum() as i32)
                };
                let mut tags = vec![
                    ("power", "pole".to_string()),
                    (
                        "height",
                        ((POLE_M * scale).round().clamp(8.0, 15.0)).to_string(),
                    ),
                    (POLE, format!("{},{}", step.0, step.1)),
                ];
                if count % 2 == 0 {
                    tags.push((LIGHT, "yes".to_string()));
                }
                run.push(ProcessedNode {
                    id,
                    tags: tags.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
                    x: p.0.round() as i32,
                    z: p.1.round() as i32,
                });
                count += 1;
                last = s;
                s += SPAN_M * scale;
            }
            out.extend(wires(run));
        }
    }
    out
}

/// A run of poles, and the wire along them where there are two or more.
fn wires(run: Vec<ProcessedNode>) -> Vec<ProcessedElement> {
    let line = (run.len() > 1).then(|| {
        ProcessedElement::Way(ProcessedWay {
            id: run[0].id ^ 1,
            nodes: run.clone(),
            tags: [("power", "minor_line"), ("voltage", "12000")]
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        })
    });
    run.into_iter()
        .map(ProcessedElement::Node)
        .chain(line)
        .collect()
}

/// The way a marked pole's street lies.
pub fn toward_street(node: &ProcessedNode) -> Option<(i32, i32)> {
    let (x, z) = node.tags.get(POLE)?.split_once(',')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}

/// The street light of a pole that has one: an arm out over the curb, a lantern under it.
pub fn hang_light(editor: &mut WorldEditor, node: &ProcessedNode, height: i32) {
    let Some((ux, uz)) = toward_street(node).filter(|_| node.tags.contains_key(LIGHT)) else {
        return;
    };
    let y = editor.get_ground_level(node.x, node.z) + (height - 3).max(4);
    for k in 1..=2 {
        crate::element_processing::connected_blocks::place_connected(
            editor,
            OAK_FENCE,
            node.x + ux * k,
            y,
            node.z + uz * k,
        );
    }
    let hanging =
        crate::element_processing::structure_kit::with_props(LANTERN, &[("hanging", "true")]);
    let (x, z) = (node.x + ux * 2, node.z + uz * 2);
    editor.set_block_with_properties_absolute(hanging, x, y - 1, z, None, None);
}

/// A car up the driveway `line` (street end first) beside a house, for a bit over half of
/// those with room for one.
pub(super) fn car(
    house: u64,
    line: [(i32, i32); 2],
    scale: f64,
    buildings: &Outlines,
) -> Option<ProcessedElement> {
    let id = house ^ SALT_CAR;
    if scale < SMALLEST_SCALE || !element_rng(id).random_bool(0.6) {
        return None;
    }
    let [a, b] = line.map(|(x, z)| (f64::from(x), f64::from(z)));
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dz);
    // Clear of the street at one end; the car is as long whatever the scale.
    if len < 6.0 * scale + 10.0 {
        return None;
    }
    let u = (dx / len, dz / len);
    let at = (b.0 - u.0 * 4.0, b.1 - u.1 * 4.0);
    let blocked = (-5..=5).any(|k| {
        (-2..=2).any(|o| {
            let (k, o) = (f64::from(k), f64::from(o));
            let p = (at.0 + u.0 * k - u.1 * o, at.1 + u.1 * k + u.0 * o);
            buildings.at(p).next().is_some()
        })
    });
    let yaw = (-u.0).atan2(u.1).to_degrees();
    (!blocked).then(|| {
        ProcessedElement::Node(ProcessedNode {
            id,
            tags: [(CAR.to_string(), format!("{yaw:.0}"))]
                .into_iter()
                .collect(),
            x: at.0.round() as i32,
            z: at.1.round() as i32,
        })
    })
}

/// Parks the car a node stands for, on ground level enough for it.
pub fn park(editor: &mut WorldEditor, node: &ProcessedNode) {
    let Some(yaw) = node.tags.get(CAR).and_then(|v| v.parse::<f64>().ok()) else {
        return;
    };
    let (sin, cos) = yaw.to_radians().sin_cos();
    let y = editor.get_ground_level(node.x, node.z);
    let level = [-4.0, 4.0].iter().all(|k| {
        let (x, z) = (-sin * k, cos * k);
        let there = editor.get_ground_level(node.x + x.round() as i32, node.z + z.round() as i32);
        (there - y).abs() <= 1
    });
    if level {
        crate::structures::car::park_private_car(editor, node.x, node.z, yaw);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Ring;
    use super::*;

    fn street(id: u64, line: &[(i32, i32)]) -> ProcessedElement {
        let tags = [("highway", "residential"), ("name", "Oxmoor Road")];
        super::super::tests::way(id, line, &tags)
    }

    fn run(elements: &[ProcessedElement], houses: Vec<(u64, Ring)>) -> Vec<ProcessedElement> {
        let houses = Outlines::build(houses);
        poles(elements, &[], 1.0, &houses, |_| Some(Quarter::Edgewood))
    }

    #[test]
    fn a_street_in_pieces_gets_one_line_of_poles_on_one_side() {
        let els = [
            street(1, &[(0, 0), (100, 0)]),
            street(2, &[(220, 0), (100, 0)]),
        ];
        let out = run(&els, Vec::new());
        let poles: Vec<_> = out
            .iter()
            .filter_map(|e| match e {
                ProcessedElement::Node(n) => Some(n),
                _ => None,
            })
            .collect();
        assert!(poles.len() >= 5, "{}", poles.len());
        assert!(poles.iter().all(|n| n.z == poles[0].z && n.z.abs() == 5));
        // Their lights reach over the street.
        let (ux, uz) = toward_street(poles[0]).unwrap();
        assert_eq!((ux, uz), (0, -poles[0].z.signum()));
        let wires = out
            .iter()
            .filter(|e| matches!(e, ProcessedElement::Way(_)))
            .count();
        assert_eq!(wires, 1);
    }

    #[test]
    fn no_pole_stands_in_a_house_or_a_crossing() {
        let els = [
            street(1, &[(0, 0), (200, 0)]),
            super::super::tests::way(2, &[(48, -60), (48, 60)], &[("highway", "secondary")]),
        ];
        let house = vec![
            (80.0, -20.0),
            (95.0, -20.0),
            (95.0, 20.0),
            (80.0, 20.0),
            (80.0, -20.0),
        ];
        for e in run(&els, vec![(3, house)]) {
            if let ProcessedElement::Node(n) = e {
                assert!((n.x - 48).abs() > 6 && !(79..=96).contains(&n.x), "{}", n.x);
            }
        }
    }

    #[test]
    fn a_car_stands_up_the_drive_and_never_in_a_wall() {
        let none = Outlines::build(Vec::new());
        let cars: Vec<_> = (0..40)
            .filter_map(|id| car(id, [(0, 0), (0, 22)], 1.0, &none))
            .collect();
        assert!((12..=34).contains(&cars.len()));
        assert!(matches!(&cars[0], ProcessedElement::Node(n) if (n.x, n.z) == (0, 18)));
        assert!((0..40).all(|id| car(id, [(0, 0), (0, 12)], 1.0, &none).is_none()));
        let wall = vec![(1.0, 0.0), (9.0, 0.0), (9.0, 30.0), (1.0, 30.0), (1.0, 0.0)];
        let wall = Outlines::build(vec![(1, wall)]);
        assert!((0..40).all(|id| car(id, [(0, 0), (0, 22)], 1.0, &wall).is_none()));
    }
}
