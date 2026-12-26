//! Homewood, Alabama: what the maps leave out of it.
//!
//! OpenStreetMap has few of Homewood's buildings, and Overture's outlines of the rest carry
//! no type, material or roof. Untyped, they are drawn as anonymous blocks on paved ground.
//! This fills those gaps from the character of each neighbourhood: bungalows and cottages in
//! Edgewood, Spanish Revival and Tudor in Hollywood, frame cottages in Rosedale, brick
//! ranches in West Homewood, brick shops downtown. The mix is typical, not surveyed: no
//! single house is claimed to look as it does here. Nothing mapped is ever overwritten, and
//! nothing outside the city limits is touched.

use crate::args::Args;
use crate::coordinate_system::geographic::{LLBBox, LLPoint};
use crate::deterministic_rng::element_rng;
use crate::element_processing::{steeple, vulcan};
use crate::osm_parser::{
    point_in_ring, ProcessedElement, ProcessedMemberRole, ProcessedNode, ProcessedWay,
};
use crate::overture::MEASURED_LOW_TAG;
use crate::projection::ProjectionSpec;
use crate::trees::region::LocalTrees;
use colored::Colorize;
use fnv::FnvHashMap;
use rand::RngExt;
use std::collections::HashMap;

pub mod streetside;

/// The city limits (OSM relation 110170), simplified to about 60 m, as (lat, lon).
#[rustfmt::skip]
const CITY: [(f64, f64); 102] = [
    (33.4717, -86.8385), (33.4741, -86.8356), (33.4724, -86.8340), (33.4741, -86.8289),
    (33.4718, -86.8278), (33.4719, -86.8267), (33.4746, -86.8275), (33.4747, -86.8264),
    (33.4672, -86.8226), (33.4665, -86.8205), (33.4713, -86.8134), (33.4786, -86.8134),
    (33.4858, -86.7991), (33.4887, -86.7953), (33.4888, -86.7932), (33.4872, -86.7926),
    (33.4866, -86.7846), (33.4842, -86.7857), (33.4838, -86.7811), (33.4812, -86.7804),
    (33.4824, -86.7780), (33.4813, -86.7764), (33.4796, -86.7764), (33.4793, -86.7786),
    (33.4760, -86.7786), (33.4759, -86.7743), (33.4772, -86.7723), (33.4733, -86.7681),
    (33.4718, -86.7702), (33.4619, -86.7704), (33.4614, -86.7830), (33.4592, -86.7827),
    (33.4567, -86.7856), (33.4552, -86.7918), (33.4601, -86.7918), (33.4477, -86.8059),
    (33.4465, -86.8059), (33.4466, -86.8068), (33.4439, -86.8066), (33.4439, -86.8102),
    (33.4429, -86.8102), (33.4432, -86.8125), (33.4423, -86.8125), (33.4415, -86.8174),
    (33.4421, -86.8186), (33.4410, -86.8186), (33.4418, -86.8200), (33.4403, -86.8211),
    (33.4402, -86.8201), (33.4391, -86.8217), (33.4367, -86.8214), (33.4369, -86.8228),
    (33.4358, -86.8221), (33.4344, -86.8232), (33.4348, -86.8239), (33.4405, -86.8217),
    (33.4406, -86.8234), (33.4398, -86.8230), (33.4394, -86.8245), (33.4385, -86.8243),
    (33.4363, -86.8272), (33.4348, -86.8259), (33.4352, -86.8267), (33.4335, -86.8275),
    (33.4336, -86.8303), (33.4321, -86.8303), (33.4285, -86.8390), (33.4265, -86.8390),
    (33.4266, -86.8489), (33.4307, -86.8426), (33.4332, -86.8417), (33.4337, -86.8390),
    (33.4367, -86.8390), (33.4364, -86.8366), (33.4407, -86.8261), (33.4430, -86.8260),
    (33.4450, -86.8274), (33.4443, -86.8285), (33.4450, -86.8387), (33.4436, -86.8394),
    (33.4439, -86.8481), (33.4483, -86.8472), (33.4484, -86.8484), (33.4505, -86.8483),
    (33.4492, -86.8410), (33.4555, -86.8384), (33.4554, -86.8349), (33.4584, -86.8350),
    (33.4585, -86.8381), (33.4573, -86.8380), (33.4573, -86.8401), (33.4586, -86.8384),
    (33.4610, -86.8416), (33.4610, -86.8403), (33.4648, -86.8397), (33.4646, -86.8382),
    (33.4668, -86.8399), (33.4657, -86.8381), (33.4680, -86.8324), (33.4720, -86.8347),
    (33.4699, -86.8379), (33.4712, -86.8391),
];

/// (south, west, north, east) of `CITY`, for a quick no.
const CITY_BOX: (f64, f64, f64, f64) = (33.4265, -86.8489, 33.4888, -86.7681);

/// How far from a house its lawn reaches, in metres: the lots are narrow but deep.
const LAWN_M: f64 = 26.0;

/// Smallest and largest outline taken for a house, in m²; smaller ones are garages and sheds.
const HOUSE_M2: std::ops::RangeInclusive<f64> = 50.0..=600.0;
const GARAGE_M2: f64 = 18.0;
/// Farthest a house stands from its street, in metres.
const STREET_REACH_M: f64 = 60.0;
const M_PER_DEGREE: f64 = 111_195.0;
/// Longest and shortest driveway laid, in metres.
const DRIVEWAY_M: std::ops::RangeInclusive<f64> = 6.0..=45.0;

/// Smallest outline taken for a public building, in m².
const LANDMARK_M2: f64 = 120.0;
/// Smallest outline a point beside it can name, in m², and how far off its middle may be.
const BESIDE_M2: f64 = 250.0;
const BESIDE_M: f64 = 60.0;
/// A church's other buildings.
const HALL: Landmark = &[
    ("building", "civic"),
    ("building:material", "brick"),
    ("building:colour", "#976253"),
];
/// Width of a creek with none mapped, in metres.
const CREEK_M: &str = "2";

/// Metres between downtown's street trees, and the closest one stands to a street's middle.
const TREE_GAP_M: f64 = 10.0;
/// Closest a street tree stands to a crossing or the mouth of a drive, in metres.
const MOUTH_M: f64 = 5.0;
const STREET_TREE_M: f64 = 5.5;
/// Downtown's street trees as genus and height: small shade trees, and flowering ones that
/// stand for its crepe myrtles.
const STREET_TREES: &[((&str, &str), u32)] = &[
    (("Quercus", "7"), 35),
    (("Acer", "6"), 30),
    (("Cornus", "5"), 35),
];

/// Estimated height from which a house has two storeys, in metres, and the most believed.
/// The estimates are of a roof's middle rather than its ridge.
const TWO_STOREY_M: f64 = 5.8;
const TALLEST_HOUSE_M: f64 = 12.0;
/// Apartment houses up to this size, in m², are under a pitched roof.
const FLATS_ROOF_M2: f64 = 1200.0;
/// Shops from here up, in m², are supermarkets and the like: one tall storey.
const WIDE_SHOP_M2: f64 = 1500.0;

/// Footprints of the blocks of a garden apartment complex, and how many others stand how
/// near one, centre to centre.
const FLATS_M2: std::ops::RangeInclusive<f64> = 450.0..=2200.0;
const FLATS_NEAR: usize = 3;
const FLATS_NEAR_M: f64 = 85.0;
/// Marks a building whose grounds are lawn, though it is too large for a house's garden.
pub const LAWN_GROUNDS: &str = "arnis:lawn_grounds";

/// Marks a house with a walk from its front door to the street and shrubs along its front.
pub const FRONT_WALK: &str = "arnis:front_walk";

/// Marks a house with a porch before its front door.
pub const FRONT_PORCH: &str = "arnis:front_porch";

/// Wikidata's Vulcan.
const VULCAN: &str = "Q7943500";

/// Marks the area of the town centre, whose open ground stays paved.
pub const TOWN_CENTRE: &str = "arnis:town_centre";
/// 18th Street South and the streets either side, SoHo and City Hall: south, west, north, east.
const CENTRE: (f64, f64, f64, f64) = (33.4775, -86.7940, 33.4825, -86.7887);

/// The smallest church with a steeple, and how far apart two stand: the halls of one parish
/// are nearer.
const STEEPLE_M2: f64 = 250.0;
const STEEPLE_APART_M: f64 = 90.0;

const SALT_STEEPLE: u64 = 0x4057_00D0_0000_0020;
const SALT_CENTRE: u64 = 0x4057_00D0_0000_0010;
const SALT_STOREYS: u64 = 0x4057_00D0_0000_0005;
const SALT_LAWN: u64 = 0x4057_00D0_0000_0004;
const SALT_TREE: u64 = 0x4057_00D0_0000_0003;
const SALT_STYLE: u64 = 0x4057_00D0_0000_0001;
const SALT_DRIVE: u64 = 0x4057_00D0_0000_0002;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quarter {
    Downtown,
    Edgewood,
    Hollywood,
    Rosedale,
    WestHomewood,
    Elsewhere,
}

/// Quarters as (south, west, north, east), the first that holds a point wins.
const QUARTERS: [(Quarter, (f64, f64, f64, f64)); 5] = [
    // 18th Street South, 29th Avenue South and the streets between.
    (Quarter::Downtown, (33.4772, -86.7945, 33.4836, -86.7872)),
    // Bonita Drive, La Prado Place, Poinciana Drive, Hollywood Boulevard.
    (Quarter::Hollywood, (33.4765, -86.7866, 33.4850, -86.7764)),
    (Quarter::Rosedale, (33.4790, -86.7985, 33.4888, -86.7872)),
    (Quarter::Edgewood, (33.4600, -86.8125, 33.4772, -86.7945)),
    // Oak Grove Road, Edgemoor Estates, Edgemont Park.
    (
        Quarter::WestHomewood,
        (33.4265, -86.8489, 33.4750, -86.8125),
    ),
];

fn within((s, w, n, e): (f64, f64, f64, f64), lat: f64, lon: f64) -> bool {
    (s..=n).contains(&lat) && (w..=e).contains(&lon)
}

/// Whether a point lies inside the city limits.
fn in_city(lat: f64, lon: f64) -> bool {
    within(CITY_BOX, lat, lon) && point_in_ring(lat, lon, &CITY)
}

fn quarter_at(lat: f64, lon: f64) -> Option<Quarter> {
    in_city(lat, lon).then(|| {
        QUARTERS
            .iter()
            .find(|(_, b)| within(*b, lat, lon))
            .map_or(Quarter::Elsewhere, |q| q.0)
    })
}

/// How far a garden reaches from its house, in metres, where that differs from the usual.
pub fn lawn_reach_m(lat: f64, lon: f64) -> Option<f64> {
    in_city(lat, lon).then_some(LAWN_M)
}

/// Marks a driveway laid here, drawn as pale concrete rather than as the road's asphalt.
pub const PALE_DRIVEWAY: &str = "arnis:pale_driveway";

/// Homewood's trees, where the ecoregion map has it with the high Appalachians: loblolly
/// pine over oak, tulip poplar, sweetgum and southern magnolia, and a dogwood here and
/// there, with sycamore and elm along the creeks.
const TREES: LocalTrees = (
    "ena:ENA - Appalachian Hardwoods!Castanea_dentata!Cornus_florida!Acer_saccharum!Tilia_americana*8;\
     ena:ENA - Appalachian Hardwoods!Castanea_dentata!Acer_saccharum!Tilia_americana*3;\
     ena:ENA - Southern Pine Flatwoods!Pinus_palustris!Prunus_caroliniana*6;\
     fl:FL - Broadleaf Forest!Annona_glabra!Asimina_triloba!Bursera_simaruba!Chrysobalanus_icaco\
     !Coccoloba_uvifera!Cornus_florida!Ficus_aurea!Metopium_toxiferum!Phoenix_canariensis\
     !Quercus_laevis!Quercus_virginiana!Swietenia_mahagoni*6;\
     ~ena:ENA - River & Lowland Hardwoods*8",
    &[("VN+ Oaks", 5), ("VN+ Dark Oaks", 1), ("VN+ Pine", 2)],
);

/// The trees to plant round a place, if it is in the city.
pub fn local_trees(lat: f64, lon: f64) -> Option<LocalTrees> {
    in_city(lat, lon).then_some(TREES)
}

/// A wall as OSM would tag it: material, colour. No material for painted siding.
type Wall = (Option<&'static str>, &'static str);
const RED_BRICK: Wall = (Some("brick"), "#976253");
const BROWN_BRICK: Wall = (Some("brick"), "#89684f");
const PAINTED_BRICK: Wall = (Some("brick"), "#ebe5de");
const WHITE_SIDING: Wall = (None, "#cfd5d6");
const CREAM_SIDING: Wall = (None, "#cbc4b9");
const GREY_SIDING: Wall = (None, "#9a9a94");
const WHITE_STUCCO: Wall = (Some("stucco"), "#cfd5d6");
const CREAM_STUCCO: Wall = (Some("stucco"), "#e0d6aa");
const PEACH_STUCCO: Wall = (Some("stucco"), "#d2b2a1");

/// A pitched roof: its material or colour tag.
type Roof = (&'static str, &'static str);
/// Asphalt shingle, dark grey to black.
const SHINGLE: Roof = ("roof:material", "asphalt_shingle");
/// Shingle in the weathered-wood browns, drawn as dark planks.
const BROWN_SHINGLE: Roof = ("roof:material", "weathered_shingle");
const GREY_SHINGLE: Roof = ("roof:colour", "#808080");
const CLAY_TILE: Roof = ("roof:material", "roof_tiles");

struct Look {
    walls: &'static [(Wall, u32)],
    roofs: &'static [(Roof, u32)],
    /// Share of hipped roofs; the rest are gabled.
    hipped: f64,
    /// Share with a front porch.
    porch: f64,
}

const BUNGALOWS: Look = Look {
    walls: &[
        (RED_BRICK, 34),
        (PAINTED_BRICK, 18),
        (WHITE_SIDING, 20),
        (CREAM_SIDING, 10),
        (GREY_SIDING, 10),
        (BROWN_BRICK, 8),
    ],
    roofs: &[(SHINGLE, 60), (BROWN_SHINGLE, 22), (GREY_SHINGLE, 18)],
    hipped: 0.15,
    porch: 0.75,
};

const TUDOR: Look = Look {
    walls: &[(RED_BRICK, 60), (BROWN_BRICK, 20), (PAINTED_BRICK, 20)],
    roofs: &[(SHINGLE, 75), (BROWN_SHINGLE, 25)],
    hipped: 0.1,
    porch: 0.1,
};

const SPANISH: Look = Look {
    walls: &[(WHITE_STUCCO, 50), (CREAM_STUCCO, 30), (PEACH_STUCCO, 20)],
    roofs: &[(CLAY_TILE, 1)],
    hipped: 0.35,
    porch: 0.1,
};
/// Share of Hollywood's houses that are Spanish Revival.
const SPANISH_SHARE: f64 = 0.35;

const FRAME_COTTAGES: Look = Look {
    walls: &[
        (WHITE_SIDING, 40),
        (CREAM_SIDING, 18),
        (GREY_SIDING, 14),
        (RED_BRICK, 28),
    ],
    roofs: &[(SHINGLE, 55), (GREY_SHINGLE, 25), (BROWN_SHINGLE, 20)],
    hipped: 0.2,
    porch: 0.8,
};

const RANCHES: Look = Look {
    walls: &[
        (RED_BRICK, 50),
        (BROWN_BRICK, 16),
        (PAINTED_BRICK, 20),
        (WHITE_SIDING, 8),
        (GREY_SIDING, 6),
    ],
    roofs: &[(SHINGLE, 50), (GREY_SHINGLE, 25), (BROWN_SHINGLE, 25)],
    hipped: 0.4,
    porch: 0.2,
};

const SHOPS: &[(Wall, u32)] = &[
    (RED_BRICK, 55),
    (BROWN_BRICK, 15),
    (PAINTED_BRICK, 20),
    (CREAM_STUCCO, 10),
];

fn pick<T: Copy>(options: &[(T, u32)], rng: &mut impl RngExt) -> T {
    let total: u32 = options.iter().map(|o| o.1).sum();
    let mut roll = rng.random_range(0..total);
    for &(value, weight) in options {
        if roll < weight {
            return value;
        }
        roll -= weight;
    }
    options[0].0
}

/// What an untyped outline is taken for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    House,
    Outbuilding,
    Shop,
}

fn kind_of(quarter: Quarter, area_m2: f64, home_street: bool) -> Option<Kind> {
    if quarter == Quarter::Downtown && !home_street {
        return (area_m2 >= *HOUSE_M2.start()).then_some(Kind::Shop);
    }
    if HOUSE_M2.contains(&area_m2) {
        Some(Kind::House)
    } else {
        (area_m2 < *HOUSE_M2.start()).then_some(Kind::Outbuilding)
    }
}

/// Writes a kind's tags where the map has none.
fn dress(tags: &mut HashMap<String, String>, id: u64, kind: Kind, quarter: Quarter, area_m2: f64) {
    let mut rng = element_rng(id ^ SALT_STYLE);
    let building = match kind {
        Kind::House => "house",
        Kind::Shop => "retail",
        Kind::Outbuilding if area_m2 >= GARAGE_M2 => "garage",
        Kind::Outbuilding => "shed",
    };
    tags.insert("building".to_string(), building.to_string());
    let mut fill = |key: &str, value: &str| {
        tags.entry(key.to_string())
            .or_insert_with(|| value.to_string());
    };
    let look = match (kind, quarter) {
        (Kind::Outbuilding, _) => return,
        (Kind::Shop, _) => {
            let (material, colour) = pick(SHOPS, &mut rng);
            if let Some(material) = material {
                fill("building:material", material);
            }
            fill("building:colour", colour);
            fill("roof:shape", "flat");
            return;
        }
        (_, Quarter::Hollywood) if rng.random_bool(SPANISH_SHARE) => &SPANISH,
        (_, Quarter::Hollywood) => &TUDOR,
        (_, Quarter::Rosedale) => &FRAME_COTTAGES,
        (_, Quarter::WestHomewood) => &RANCHES,
        _ => &BUNGALOWS,
    };
    let (material, colour) = pick(look.walls, &mut rng);
    let (roof_key, roof) = pick(look.roofs, &mut rng);
    let hipped = rng.random_bool(look.hipped);
    if let Some(material) = material {
        fill("building:material", material);
    }
    fill("building:colour", colour);
    fill(roof_key, roof);
    fill("roof:shape", if hipped { "hipped" } else { "gabled" });
    fill(FRONT_WALK, "yes");
    if rng.random_bool(look.porch) {
        fill(FRONT_PORCH, "yes");
    }
}

/// A height nobody mapped: Overture's, estimated from the air.
fn estimated_height_m(tags: &HashMap<String, String>) -> Option<f64> {
    let metres = |key: &str| tags.get(key)?.parse::<f64>().ok();
    let estimated = ["source", "arnis:height_source"]
        .iter()
        .any(|k| tags.get(*k).map(String::as_str) == Some("overture_maps"));
    metres(MEASURED_LOW_TAG).or_else(|| estimated.then(|| metres("height")).flatten())
}

/// Gives a building its storeys where none are mapped, from Overture's estimate of its
/// height. Most of Homewood is a storey under a roof, which the usual guess, two storeys
/// whatever the estimate, loses. An estimate a tree over the roof has pushed past what a
/// house or shed can be is dropped.
fn set_storeys(
    tags: &mut HashMap<String, String>,
    id: u64,
    kind: Kind,
    quarter: Quarter,
    area_m2: f64,
) {
    let estimate = estimated_height_m(tags);
    let mapped =
        tags.contains_key("building:levels") || (tags.contains_key("height") && estimate.is_none());
    if mapped {
        return;
    }
    let mut rng = element_rng(id ^ SALT_STOREYS);
    let levels = match (kind, estimate) {
        (Kind::Outbuilding, _) => 1,
        (Kind::House, Some(h)) if h < TWO_STOREY_M => 1,
        (Kind::House, Some(h)) if h < TALLEST_HOUSE_M || area_m2 < 250.0 => 2,
        (Kind::House, None) if quarter == Quarter::WestHomewood => 1,
        (Kind::House, None) => pick(&[(1, 60), (2, 40)], &mut rng),
        (Kind::Shop, Some(h)) if h < 5.5 => 1,
        (Kind::Shop, Some(h)) if h < 9.0 => 2,
        (Kind::Shop, None) if area_m2 < WIDE_SHOP_M2 => pick(&[(1, 65), (2, 35)], &mut rng),
        (Kind::Shop, None) => 1,
        // Tall enough for its estimate to be worth more than a count.
        _ => return,
    };
    tags.remove("height");
    tags.insert("building:levels".to_string(), levels.to_string());
}

/// Whether nothing on the map says what a building looks like, or more than that it is a home.
fn is_untyped(tags: &HashMap<String, String>) -> bool {
    matches!(
        tags.get("building").map(String::as_str),
        Some("yes" | "house" | "detached" | "residential")
    ) && ![
        "name",
        "shop",
        "amenity",
        "office",
        "craft",
        "tourism",
        "leisure",
        "healthcare",
        "religion",
        "historic",
        "man_made",
        "telecom",
        "industrial",
        "railway",
        "power",
        "building:part",
        "building:use",
        "building:material",
        "building:colour",
    ]
    .iter()
    .any(|k| tags.contains_key(*k))
}

/// A hall of Samford University: red brick Georgian.
const CAMPUS: Landmark = &[
    ("building", "university"),
    ("building:material", "brick"),
    ("building:colour", "#976253"),
];
/// The slate a hall of up to `HALL_ROOF_M2` is under; larger ones are flat.
const HALL_ROOF: Landmark = &[("roof:shape", "hipped"), ("roof:colour", "#54565c")];
const HALL_ROOF_M2: std::ops::RangeInclusive<f64> = 100.0..=3500.0;

const CHURCH: Landmark = &[
    (steeple::TAG, "yes"),
    ("building", "church"),
    ("building:material", "brick"),
    ("building:colour", "#976253"),
    ("roof:shape", "gabled"),
    ("roof:colour", "#54565c"),
];

/// A church of a tradition that builds no steeple, or not here.
const PLAIN_CHURCH: Landmark = CHURCH.split_at(1).1;

fn church(tags: &HashMap<String, String>) -> Landmark {
    let plain = matches!(
        tags.get("denomination").map(String::as_str),
        Some("roman_catholic" | "coptic_orthodox" | "greek_orthodox" | "church_of_christ")
    ) || tags
        .get("religion")
        .is_some_and(|r| r.as_str() != "christian")
        || tags
            .get("name")
            .is_some_and(|n| n.to_lowercase().contains("church of christ"));
    if plain {
        PLAIN_CHURCH
    } else {
        CHURCH
    }
}

/// What a public building is by the point or grounds mapped where it stands, as tags.
type Landmark = &'static [(&'static str, &'static str)];

fn landmark(tags: &HashMap<String, String>) -> Option<Landmark> {
    Some(match tags.get("amenity")?.as_str() {
        "university" | "college" => CAMPUS,
        "place_of_worship" => church(tags),
        "school" => &[
            ("building", "school"),
            ("building:material", "brick"),
            ("building:colour", "#976253"),
        ],
        "townhall" | "library" | "police" | "community_centre" => &[
            ("building", "civic"),
            ("building:material", "brick"),
            ("building:colour", "#976253"),
        ],
        "fire_station" => &[
            ("building", "fire_station"),
            ("building:material", "brick"),
            ("building:colour", "#976253"),
        ],
        _ => return None,
    })
}

/// Land whose buildings are not homes.
fn is_other_ground(tags: &HashMap<String, String>) -> bool {
    matches!(
        tags.get("landuse").map(String::as_str),
        Some(
            "commercial"
                | "retail"
                | "industrial"
                | "religious"
                | "education"
                | "institutional"
                | "construction"
                | "cemetery"
                | "railway"
        )
    ) || (!tags.contains_key("building")
        && matches!(
            tags.get("amenity").map(String::as_str),
            Some("school" | "college" | "university" | "hospital" | "place_of_worship" | "parking")
        ))
}

/// Something that makes the building it stands in a business.
fn is_business(tags: &HashMap<String, String>) -> bool {
    ["shop", "office", "craft", "healthcare"]
        .iter()
        .any(|k| tags.contains_key(*k))
        || matches!(
            tags.get("amenity").map(String::as_str),
            Some(
                "restaurant"
                    | "cafe"
                    | "fast_food"
                    | "bar"
                    | "pub"
                    | "ice_cream"
                    | "bank"
                    | "fuel"
                    | "pharmacy"
                    | "doctors"
                    | "dentist"
                    | "clinic"
                    | "veterinary"
                    | "place_of_worship"
                    | "school"
                    | "library"
                    | "townhall"
                    | "fire_station"
                    | "police"
                    | "post_office"
            )
        )
}

type Ring = Vec<(f64, f64)>;

fn ring_of(nodes: &[ProcessedNode]) -> Ring {
    nodes
        .iter()
        .map(|n| (f64::from(n.x), f64::from(n.z)))
        .collect()
}

fn area_and_centre(ring: &Ring) -> (f64, (f64, f64)) {
    let n = ring.len().max(1) as f64;
    let mean = ring
        .iter()
        .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    let twice: f64 = (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    (twice.abs() / 2.0, mean)
}

/// A point on a street, and whether homes line it.
type StreetPoint = (f64, f64, bool);

/// Points along the streets on a grid, for the street a building stands on.
struct Streets {
    cell: f64,
    grid: FnvHashMap<(i32, i32), Vec<StreetPoint>>,
}

impl Streets {
    fn build(elements: &[ProcessedElement], scale: f64) -> Self {
        let mut streets = Self {
            cell: STREET_REACH_M * scale,
            grid: FnvHashMap::default(),
        };
        for e in elements {
            let ProcessedElement::Way(w) = e else {
                continue;
            };
            let home = match w.tags.get("highway").map(String::as_str) {
                Some("residential" | "living_street") => true,
                Some("primary" | "secondary" | "tertiary" | "unclassified") => false,
                _ => continue,
            };
            for pair in w.nodes.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                let (dx, dz) = (f64::from(b.x - a.x), f64::from(b.z - a.z));
                let steps = (dx.hypot(dz) / 2.0).ceil().max(1.0);
                for k in 0..=steps as i32 {
                    let t = f64::from(k) / steps;
                    let p = (f64::from(a.x) + dx * t, f64::from(a.z) + dz * t);
                    streets
                        .grid
                        .entry(streets.key(p))
                        .or_default()
                        .push((p.0, p.1, home));
                }
            }
        }
        streets
    }

    fn key(&self, (x, z): (f64, f64)) -> (i32, i32) {
        (
            (x / self.cell).floor() as i32,
            (z / self.cell).floor() as i32,
        )
    }

    /// The nearest street point within reach, whether homes line it, and its distance.
    /// How far the nearest street is, a residential one counted as beyond every main road
    /// in reach.
    fn main_first(&self, p: (f64, f64)) -> Option<f64> {
        let (cx, cz) = self.key(p);
        (cx - 1..=cx + 1)
            .flat_map(|x| (cz - 1..=cz + 1).map(move |z| (x, z)))
            .filter_map(|c| self.grid.get(&c))
            .flatten()
            .map(|&(x, z, home)| ((x - p.0).hypot(z - p.1), home))
            .filter(|s| s.0 <= self.cell)
            .map(|(far, home)| if home { far + self.cell } else { far })
            .min_by(f64::total_cmp)
    }

    fn nearest(&self, p: (f64, f64)) -> Option<((f64, f64), bool, f64)> {
        let (cx, cz) = self.key(p);
        (cx - 1..=cx + 1)
            .flat_map(|x| (cz - 1..=cz + 1).map(move |z| (x, z)))
            .filter_map(|c| self.grid.get(&c))
            .flatten()
            .map(|&(x, z, home)| ((x, z), home, (x - p.0).hypot(z - p.1)))
            .filter(|s| s.2 <= self.cell)
            .min_by(|a, b| a.2.total_cmp(&b.2))
    }
}

/// Points on a grid, to ask whether one is near.
struct Points {
    cell: f64,
    grid: FnvHashMap<(i32, i32), Vec<(f64, f64)>>,
}

impl Points {
    /// For distances up to `cell`.
    fn new(cell: f64) -> Self {
        Self {
            cell,
            grid: FnvHashMap::default(),
        }
    }

    fn key(&self, p: (f64, f64)) -> (i32, i32) {
        (
            (p.0 / self.cell).floor() as i32,
            (p.1 / self.cell).floor() as i32,
        )
    }

    fn add(&mut self, p: (f64, f64)) {
        self.grid.entry(self.key(p)).or_default().push(p);
    }

    fn any_within(&self, p: (f64, f64), far: f64) -> bool {
        self.within(p, far).next().is_some()
    }

    fn within(&self, p: (f64, f64), far: f64) -> impl Iterator<Item = &(f64, f64)> + '_ {
        let (cx, cz) = self.key(p);
        (cx - 1..=cx + 1)
            .flat_map(move |x| (cz - 1..=cz + 1).map(move |z| (x, z)))
            .filter_map(|c| self.grid.get(&c))
            .flatten()
            .filter(move |q| (q.0 - p.0).hypot(q.1 - p.1) < far)
    }
}

/// Outlines on a grid, for the ones round a point.
struct Outlines {
    rings: Vec<(u64, Ring)>,
    grid: FnvHashMap<(i32, i32), Vec<usize>>,
}

impl Outlines {
    const CELL: f64 = 32.0;

    fn build(rings: Vec<(u64, Ring)>) -> Self {
        let mut grid: FnvHashMap<(i32, i32), Vec<usize>> = FnvHashMap::default();
        for (i, (_, ring)) in rings.iter().enumerate() {
            let fold = |f: fn(f64, f64) -> f64, start: f64| {
                ring.iter()
                    .fold((start, start), |a, p| (f(a.0, p.0), f(a.1, p.1)))
            };
            let (lo, hi) = (fold(f64::min, f64::MAX), fold(f64::max, f64::MIN));
            let c = |v: f64| (v / Self::CELL).floor() as i32;
            for x in c(lo.0)..=c(hi.0) {
                for z in c(lo.1)..=c(hi.1) {
                    grid.entry((x, z)).or_default().push(i);
                }
            }
        }
        Self { rings, grid }
    }

    /// The outlines a point lies in.
    fn at(&self, (x, z): (f64, f64)) -> impl Iterator<Item = u64> + '_ {
        let c = |v: f64| (v / Self::CELL).floor() as i32;
        self.grid
            .get(&(c(x), c(z)))
            .into_iter()
            .flatten()
            .filter(move |&&i| point_in_ring(x, z, &self.rings[i].1))
            .map(|&i| self.rings[i].0)
    }
}

/// A driveway from the street up beside a house, on whichever side is clear, or none.
fn driveway(
    house: &Ring,
    centre: (f64, f64),
    street: (f64, f64),
    buildings: &Outlines,
    scale: f64,
    left: bool,
) -> Option<[(i32, i32); 2]> {
    let (dx, dz) = (street.0 - centre.0, street.1 - centre.1);
    let len = dx.hypot(dz);
    if !DRIVEWAY_M.contains(&(len / scale)) {
        return None;
    }
    let (ux, uz) = (dx / len, dz / len);
    // Room for a car beside the wall, or on a tight lot just the drive.
    let (l, r) = if left { (1.0, -1.0) } else { (-1.0, 1.0) };
    let tries = [(l, 3.0), (r, 3.0), (l, 2.0), (r, 2.0)];
    tries.into_iter().find_map(|(side, clear)| {
        let (px, pz) = (-uz * side, ux * side);
        // How far the house reaches out on this side.
        let reach = house
            .iter()
            .map(|p| (p.0 - centre.0) * px + (p.1 - centre.1) * pz)
            .fold(0.0, f64::max)
            + clear * scale.max(0.5);
        let from = (centre.0 + px * reach, centre.1 + pz * reach);
        let blocked = (0..=len as i32).any(|k| {
            let k = f64::from(k);
            [-1.5, 0.0, 1.5].iter().any(|off| {
                let p = (from.0 + ux * k + px * off, from.1 + uz * k + pz * off);
                buildings.at(p).next().is_some()
            })
        });
        let cell = |p: (f64, f64)| (p.0.round() as i32, p.1.round() as i32);
        (!blocked).then(|| [cell((from.0 + ux * len, from.1 + uz * len)), cell(from)])
    })
}

fn driveway_way(house: u64, line: [(i32, i32); 2]) -> ProcessedElement {
    let id = house ^ SALT_DRIVE;
    let nodes = line
        .iter()
        .zip(0u64..)
        .map(|(&(x, z), k)| ProcessedNode {
            id: id.wrapping_add(k),
            tags: Default::default(),
            x,
            z,
        })
        .collect();
    let tags = [
        ("highway", "service"),
        ("service", "driveway"),
        ("surface", "concrete"),
        ("width", "3"),
        (PALE_DRIVEWAY, "yes"),
    ];
    ProcessedElement::Way(ProcessedWay {
        id,
        nodes,
        tags: tags
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    })
}

/// Types and dresses Homewood's untyped buildings and lays their driveways. Runs once every
/// source of buildings is merged, before the map is turned; does nothing outside Homewood.
pub fn fill_gaps(args: &Args, llbbox: &LLBBox, elements: &mut Vec<ProcessedElement>) {
    let (s, w, n, e) = CITY_BOX;
    let (min, max) = (llbbox.min(), llbbox.max());
    let apart = max.lat() < s || min.lat() > n || max.lng() < w || min.lng() > e;
    if !args.homewood || args.skip_objects() {
        return;
    }
    mark_vulcan(elements, args.scale);
    if apart {
        return;
    }
    let Ok((transformer, _)) = ProjectionSpec::from_args(args).transformer(llbbox) else {
        return;
    };
    let geo = |(x, z): (f64, f64)| transformer.untransform_point_f64(x, z);
    let (s, w, n, e) = CENTRE;
    let corners = [(n, w), (n, e), (s, e), (s, w), (n, w)].map(|(lat, lon)| {
        LLPoint::new(lat, lon)
            .ok()
            .map(|p| transformer.transform_point(p))
    });
    if let [Some(a), Some(b), Some(c), Some(d), Some(_)] = corners {
        elements.push(centre_way([a, b, c, d].map(|p| (p.x, p.z))));
    }
    let quarter = |p| {
        let (lat, lon) = geo(p);
        quarter_at(lat, lon)
    };
    // Streets wholly past the area's edge are not among the elements.
    let at_edge = |p| {
        let (lat, lon) = geo(p);
        let north = (lat - min.lat()).min(max.lat() - lat) * M_PER_DEGREE;
        let east = (lon - min.lng()).min(max.lng() - lon) * M_PER_DEGREE * lat.to_radians().cos();
        north.min(east) < STREET_REACH_M
    };
    let (counts, drives) = fill(elements, args.scale, quarter, at_edge);
    if counts.iter().any(|&c| c > 0) {
        println!(
            "  Homewood: styled {} houses, {} garages and sheds and {} shops, laid {} driveways",
            counts[0].to_string().bright_white().bold(),
            counts[1],
            counts[2],
            drives
        );
    }
}

/// The town centre as an area, for the ground to read.
fn centre_way(corners: [(i32, i32); 4]) -> ProcessedElement {
    let node = |i: usize| ProcessedNode {
        id: SALT_CENTRE ^ (i % 4) as u64,
        tags: Default::default(),
        x: corners[i % 4].0,
        z: corners[i % 4].1,
    };
    ProcessedElement::Way(ProcessedWay {
        id: SALT_CENTRE,
        nodes: (0..5).map(node).collect(),
        tags: [(TOWN_CENTRE.to_string(), "yes".to_string())]
            .into_iter()
            .collect(),
    })
}

/// Marks the statue of Vulcan, just north of the city limits on Red Mountain and seen from
/// all over Homewood, for `element_processing::vulcan` to build, and clads its tower in the
/// sandstone it has.
fn mark_vulcan(elements: &mut [ProcessedElement], scale: f64) {
    let Some(at) = elements.iter_mut().find_map(|e| match e {
        ProcessedElement::Node(n)
            if n.tags.get("subject:wikidata").map(String::as_str) == Some(VULCAN)
                && n.tags.get("artwork_type").map(String::as_str) == Some("statue") =>
        {
            n.tags.insert(vulcan::TAG.to_string(), "yes".to_string());
            Some((f64::from(n.x), f64::from(n.z)))
        }
        _ => None,
    }) else {
        return;
    };
    for e in elements {
        let ProcessedElement::Way(w) = e else {
            continue;
        };
        let part = w.tags.contains_key("building:part");
        if !(part || w.tags.contains_key("building")) {
            continue;
        }
        let (_, centre) = area_and_centre(&ring_of(&w.nodes));
        if (centre.0 - at.0).hypot(centre.1 - at.1) < 12.0 * scale {
            let lift = w.tags.get("highway").map(String::as_str) == Some("elevator");
            let cladding = if lift {
                [
                    ("building:material", "concrete"),
                    ("building:colour", "#9a9a94"),
                ]
            } else {
                [
                    ("building:material", "sandstone"),
                    ("building:colour", "#c8b48c"),
                ]
            };
            for (k, v) in cladding {
                w.tags.entry(k.to_string()).or_insert_with(|| v.to_string());
            }
            // The low hall round the shaft's foot carries the statue's name and no height; the
            // lift stands free beside the shaft and goes up to the balcony.
            let height = if lift { "37" } else { "5" };
            let sized = w.tags.contains_key("building:levels")
                || (w.tags.contains_key("height") && estimated_height_m(&w.tags).is_none());
            if !part && !sized {
                w.tags.insert("height".to_string(), height.to_string());
                // The shaft is the tower; drawn as one, the hall would rise with it.
                w.tags.remove("man_made");
                w.tags.remove("tower:type");
                w.tags.insert("building".to_string(), "civic".to_string());
                w.tags
                    .entry("roof:shape".to_string())
                    .or_insert_with(|| "flat".to_string());
            }
        }
    }
}

/// `fill_gaps` with the quarter of a block given: houses, outbuildings, shops; driveways.
fn fill(
    elements: &mut Vec<ProcessedElement>,
    scale: f64,
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
    at_edge: impl Fn((f64, f64)) -> bool,
) -> ([usize; 3], usize) {
    let streets = Streets::build(elements, scale);
    let (mut footprints, mut grounds) = (Vec::new(), Vec::new());
    let near = 25.0 * scale;
    let (mut businesses, mut drives) = (Vec::new(), Points::new(near));
    let (mut points, mut sites) = (Vec::new(), Vec::new());
    for e in elements.iter() {
        match e {
            ProcessedElement::Node(n) if is_business(&n.tags) => {
                let at = (f64::from(n.x), f64::from(n.z));
                businesses.push(at);
                points.extend(landmark(&n.tags).map(|l| (at, l)));
            }
            ProcessedElement::Way(w) => {
                if w.tags.contains_key("building") {
                    footprints.push((w.id, ring_of(&w.nodes)));
                } else if is_other_ground(&w.tags) {
                    grounds.push((w.id, ring_of(&w.nodes)));
                    sites.extend(landmark(&w.tags).map(|l| (w.id, l)));
                } else if w.tags.get("service").map(String::as_str) == Some("driveway") {
                    ring_of(&w.nodes).into_iter().for_each(|p| drives.add(p));
                }
            }
            ProcessedElement::Relation(r) => {
                let to = if r.tags.contains_key("building") {
                    &mut footprints
                } else if is_other_ground(&r.tags) {
                    &mut grounds
                } else {
                    continue;
                };
                to.extend(
                    r.members
                        .iter()
                        .filter(|m| m.role == ProcessedMemberRole::Outer)
                        .map(|m| (r.id, ring_of(&m.way.nodes))),
                );
            }
            _ => {}
        }
    }
    let buildings = Outlines::build(footprints);
    let grounds = Outlines::build(grounds);
    let hosts: std::collections::HashSet<u64> =
        businesses.iter().flat_map(|&p| buildings.at(p)).collect();

    find_flats(elements, scale, &quarter, &grounds, &hosts);
    dress_campus(elements, scale, &quarter);
    name_landmarks(
        elements, scale, &quarter, &buildings, &grounds, &points, &sites,
    );
    narrow_creeks(elements, &quarter);
    grass_fields(elements, &quarter);
    dress_shops(elements, scale, &quarter);
    let steeples = steeples(elements, scale, &streets, &quarter);
    let trees = street_trees(elements, scale, &streets, &buildings, &quarter);

    let mut counts = [0usize; 3];
    let (mut laid, mut cars) = (Vec::new(), Vec::new());
    for e in elements.iter_mut() {
        let ProcessedElement::Way(way) = e else {
            continue;
        };
        if !is_untyped(&way.tags) || way.nodes.len() < 4 {
            continue;
        }
        let ring = ring_of(&way.nodes);
        let (area, centre) = area_and_centre(&ring);
        let area_m2 = area / (scale * scale);
        let Some(quarter) = quarter(centre) else {
            continue;
        };
        let street = streets.nearest(centre);
        if street.is_none() && !at_edge(centre) {
            continue;
        }
        let home_street = street.is_none_or(|s| s.1);
        let kind = if way.tags["building"] == "yes" {
            kind_of(quarter, area_m2, home_street)
        } else {
            HOUSE_M2.contains(&area_m2).then_some(Kind::House)
        };
        let Some(kind) = kind else {
            continue;
        };
        // A shop may stand on retail land; a home does not, nor one a business is in.
        if kind != Kind::Shop && (hosts.contains(&way.id) || grounds.at(centre).next().is_some()) {
            continue;
        }
        dress(&mut way.tags, way.id, kind, quarter, area_m2);
        set_storeys(&mut way.tags, way.id, kind, quarter, area_m2);
        counts[match kind {
            Kind::House => 0,
            Kind::Outbuilding => 1,
            Kind::Shop => 2,
        }] += 1;
        if kind == Kind::House && !drives.any_within(centre, near) {
            let left = element_rng(way.id ^ SALT_DRIVE).random_bool(0.5);
            let line =
                street.and_then(|(at, ..)| driveway(&ring, centre, at, &buildings, scale, left));
            if let Some(line) = line {
                laid.push(driveway_way(way.id, line));
                cars.extend(streetside::car(way.id, line, scale, &buildings));
            }
        }
    }
    let drives = laid.len();
    let poles = streetside::poles(elements, &laid, scale, &buildings, &quarter);
    laid.extend(cars);
    laid.extend(poles);
    laid.extend(steeples);
    laid.extend(trees);
    elements.extend(laid);
    (counts, drives)
}

/// Types the blocks of the garden apartment complexes, along Valley Avenue and Lakeshore
/// above all, that come from the building data as nothing but outlines: large, no
/// business in them, on no business's land, and several alike together.
fn find_flats(
    elements: &mut [ProcessedElement],
    scale: f64,
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
    grounds: &Outlines,
    hosts: &std::collections::HashSet<u64>,
) {
    let mut blocks = Vec::new();
    let mut all = Points::new(FLATS_NEAR_M * scale);
    for (i, e) in elements.iter().enumerate() {
        let ProcessedElement::Way(w) = e else {
            continue;
        };
        let yes = w.tags.get("building").map(String::as_str) == Some("yes");
        if !yes || !is_untyped(&w.tags) || w.nodes.len() < 4 || hosts.contains(&w.id) {
            continue;
        }
        let (area, centre) = area_and_centre(&ring_of(&w.nodes));
        if FLATS_M2.contains(&(area / (scale * scale)))
            && quarter(centre).is_some_and(|q| q != Quarter::Downtown)
            && grounds.at(centre).next().is_none()
        {
            blocks.push((i, centre));
            all.add(centre);
        }
    }
    for (i, centre) in blocks {
        // The block itself is among them.
        if all.within(centre, FLATS_NEAR_M * scale).count() > FLATS_NEAR {
            if let ProcessedElement::Way(w) = &mut elements[i] {
                w.tags
                    .insert("building".to_string(), "apartments".to_string());
            }
        }
    }
}

/// Dresses the halls on Samford's grounds, most of them mapped by name alone, and sows the
/// lawns between them, which the land cover map has as built-up; the schools' lawns too.
fn dress_campus(
    elements: &mut Vec<ProcessedElement>,
    scale: f64,
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
) {
    let (mut rings, mut lawns) = (Vec::new(), Vec::new());
    for e in elements.iter() {
        let ProcessedElement::Way(w) = e else {
            continue;
        };
        let amenity = w.tags.get("amenity").map(String::as_str);
        if w.tags.contains_key("building")
            || !matches!(amenity, Some("university" | "school"))
            || w.nodes.first().map(|n| (n.x, n.z)) != w.nodes.last().map(|n| (n.x, n.z))
            || w.nodes.len() < 4
        {
            continue;
        }
        let ring = ring_of(&w.nodes);
        if quarter(area_and_centre(&ring).1).is_none() {
            continue;
        }
        if amenity == Some("university") {
            rings.push((w.id, ring));
        }
        lawns.push(ProcessedElement::Way(ProcessedWay {
            id: w.id ^ SALT_LAWN,
            nodes: w.nodes.clone(),
            tags: [("landuse".to_string(), "grass".to_string())]
                .into_iter()
                .collect(),
        }));
    }
    let grounds = Outlines::build(rings);
    for e in elements.iter_mut() {
        let ProcessedElement::Way(w) = e else {
            continue;
        };
        let hall = matches!(
            w.tags.get("building").map(String::as_str),
            Some("yes" | "university" | "dormitory")
        ) && !["amenity", "shop", "building:material", "building:colour"]
            .iter()
            .any(|k| w.tags.contains_key(*k));
        if !hall {
            continue;
        }
        let (area, centre) = area_and_centre(&ring_of(&w.nodes));
        if grounds.at(centre).next().is_none() {
            continue;
        }
        let roofed = HALL_ROOF_M2.contains(&(area / (scale * scale)));
        let plain = w.tags["building"] == "yes";
        for (k, v) in CAMPUS.iter().chain(HALL_ROOF.iter().filter(|_| roofed)) {
            if *k == "building" && plain {
                w.tags.insert(k.to_string(), v.to_string());
            } else {
                w.tags.entry(k.to_string()).or_insert_with(|| v.to_string());
            }
        }
    }
    elements.extend(lawns);
}

/// Types the untyped buildings a church, school or public office is mapped in, or whose
/// grounds they stand on. Churches only build their largest as one: the rest are halls.
fn name_landmarks(
    elements: &mut [ProcessedElement],
    scale: f64,
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
    buildings: &Outlines,
    grounds: &Outlines,
    points: &[((f64, f64), Landmark)],
    sites: &[(u64, Landmark)],
) {
    let inside: HashMap<u64, Landmark> = points
        .iter()
        .flat_map(|&(p, l)| buildings.at(p).map(move |id| (id, l)))
        .collect();
    // Points in no building, which stand for the nearest large one.
    let beside: Vec<bool> = points
        .iter()
        .map(|p| buildings.at(p.0).next().is_none() && quarter(p.0).is_some())
        .collect();
    let mut nearest: HashMap<usize, (f64, usize)> = HashMap::new();
    let sites: HashMap<u64, Landmark> = sites.iter().copied().collect();
    let mut on_site: HashMap<u64, Vec<(f64, usize)>> = HashMap::new();
    let set = |e: &mut ProcessedElement, tags: Landmark| {
        if let ProcessedElement::Way(w) = e {
            for (k, v) in tags {
                if *k == "building" {
                    w.tags.insert(k.to_string(), v.to_string());
                } else {
                    w.tags.entry(k.to_string()).or_insert_with(|| v.to_string());
                }
            }
        }
    };
    for (i, e) in elements.iter_mut().enumerate() {
        let ProcessedElement::Way(way) = &*e else {
            continue;
        };
        let yes = way.tags.get("building").map(String::as_str) == Some("yes");
        if !yes || !is_untyped(&way.tags) || way.nodes.len() < 4 {
            continue;
        }
        let (area, centre) = area_and_centre(&ring_of(&way.nodes));
        if area < LANDMARK_M2 * scale * scale || quarter(centre).is_none() {
            continue;
        }
        for (k, &(p, _)) in points.iter().enumerate().filter(|&(k, _)| beside[k]) {
            let far = (p.0 - centre.0).hypot(p.1 - centre.1);
            if area >= BESIDE_M2 * scale * scale
                && far <= BESIDE_M * scale
                && nearest.get(&k).is_none_or(|n: &(f64, usize)| far < n.0)
            {
                nearest.insert(k, (far, i));
            }
        }
        if let Some(l) = inside.get(&way.id) {
            set(e, l);
        } else if let Some(site) = grounds.at(centre).find(|id| sites.contains_key(id)) {
            on_site.entry(site).or_default().push((area, i));
        }
    }
    for (k, (_, i)) in nearest {
        if elements[i].tags().get("building").map(String::as_str) == Some("yes") {
            set(&mut elements[i], points[k].1);
        }
    }
    for (site, mut found) in on_site {
        found.retain(|&(_, i)| {
            elements[i].tags().get("building").map(String::as_str) == Some("yes")
        });
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let tags = sites[&site];
        let church = tags.contains(&("building", "church"));
        for (rank, &(_, i)) in found.iter().enumerate() {
            if church && rank > 0 {
                set(&mut elements[i], HALL);
            } else {
                set(&mut elements[i], tags);
            }
        }
    }
}

/// Gives mapped shops with no material or colour the brick and stucco of downtown, and
/// public buildings mapped only by what they house the brick of theirs.
fn dress_shops(
    elements: &mut [ProcessedElement],
    scale: f64,
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
) {
    for e in elements {
        let ProcessedElement::Way(w) = e else {
            continue;
        };
        let shop = matches!(
            w.tags.get("building").map(String::as_str),
            Some("commercial" | "retail" | "supermarket")
        ) || (w.tags.get("building").map(String::as_str) == Some("yes")
            && w.tags.contains_key("shop"));
        let looks = w
            .tags
            .keys()
            .any(|k| k.starts_with("building:col") || k.starts_with("building:mat"));
        let public = match w.tags.get("building").map(String::as_str) {
            Some("yes") => landmark(&w.tags),
            Some("church" | "chapel") => Some(church(&w.tags)),
            Some("school" | "university" | "college" | "civic") => Some(HALL),
            _ => None,
        };
        let typed = w.tags.get("building").map(String::as_str) != Some("yes");
        let flats = matches!(
            w.tags.get("building").map(String::as_str),
            Some("apartments" | "terrace")
        );
        if !(shop || flats || public.is_some()) {
            continue;
        }
        let (area, centre) = area_and_centre(&ring_of(&w.nodes));
        let area_m2 = area / (scale * scale);
        let Some(place) = quarter(centre) else {
            continue;
        };
        if shop {
            set_storeys(&mut w.tags, w.id, Kind::Shop, place, area_m2);
        }
        // Homewood's garden apartments; the tall blocks are downtown.
        if flats && place != Quarter::Downtown {
            w.tags.insert(LAWN_GROUNDS.to_string(), "yes".to_string());
            let mut rng = element_rng(w.id ^ SALT_STYLE);
            if !w.tags.contains_key("height") && !w.tags.contains_key("building:levels") {
                let levels = pick(&[("2", 65), ("3", 35)], &mut rng);
                w.tags
                    .insert("building:levels".to_string(), levels.to_string());
            }
            if !looks {
                let (_, colour) = pick(&[(RED_BRICK, 60), (BROWN_BRICK, 40)], &mut rng);
                for (k, v) in [
                    ("building:material", "brick"),
                    ("building:colour", colour),
                    ("roof:material", "asphalt_shingle"),
                ] {
                    w.tags.entry(k.to_string()).or_insert_with(|| v.to_string());
                }
                if area_m2 < FLATS_ROOF_M2 {
                    w.tags
                        .entry("roof:shape".to_string())
                        .or_insert_with(|| "hipped".to_string());
                }
            }
            continue;
        }
        if looks || flats {
            continue;
        }
        if let Some(public) = public {
            for (k, v) in public {
                if *k == "building" && !typed {
                    w.tags.insert(k.to_string(), v.to_string());
                } else {
                    w.tags.entry(k.to_string()).or_insert_with(|| v.to_string());
                }
            }
            continue;
        }
        let (material, colour) = pick(SHOPS, &mut element_rng(w.id ^ SALT_STYLE));
        if let Some(material) = material {
            w.tags
                .insert("building:material".to_string(), material.to_string());
        }
        w.tags
            .insert("building:colour".to_string(), colour.to_string());
    }
}

/// A steeple for each church that takes one, on its long axis near the end that faces the
/// street; one to a church, whose halls go without.
fn steeples(
    elements: &[ProcessedElement],
    scale: f64,
    streets: &Streets,
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
) -> Vec<ProcessedElement> {
    let mut churches: Vec<(f64, (f64, f64), &ProcessedWay)> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(w)
                if w.tags.contains_key(steeple::TAG)
                    && matches!(
                        w.tags.get("building").map(String::as_str),
                        Some("church" | "chapel")
                    ) =>
            {
                let (area, centre) = area_and_centre(&ring_of(&w.nodes));
                (area >= STEEPLE_M2 * scale * scale && quarter(centre).is_some())
                    .then_some((area, centre, w))
            }
            _ => None,
        })
        .collect();
    churches.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.id.cmp(&b.2.id)));
    let far = STEEPLE_APART_M * scale;
    let mut taken = Points::new(far);
    let mut out = Vec::new();
    for (area, centre, w) in churches {
        if taken.any_within(centre, far) {
            continue;
        }
        let ring = ring_of(&w.nodes);
        let Some(at) = steeple_spot(&ring, |p| streets.main_first(p), scale) else {
            continue;
        };
        taken.add(centre);
        // A steeple's size goes with its church's, by the side of a square as large.
        let size = (area.sqrt() / (30.0 * scale)).clamp(0.7, 1.5) * scale;
        out.push(ProcessedElement::Node(ProcessedNode {
            id: w.id ^ SALT_STEEPLE,
            tags: [(steeple::TAG.to_string(), format!("{size:.2}"))]
                .into_iter()
                .collect(),
            x: at.0.round() as i32,
            z: at.1.round() as i32,
        }));
    }
    out
}

/// Where a church's steeple stands: a few metres in from the middle of the gable end nearest
/// a street. A gable end is a wall the building runs back from further than it is wide, so
/// one with wings has several.
fn steeple_spot(
    ring: &Ring,
    street_m: impl Fn((f64, f64)) -> Option<f64>,
    scale: f64,
) -> Option<(f64, f64)> {
    let inset = 5.0 * scale;
    let inside = |p: (f64, f64)| point_in_ring(p.0, p.1, ring);
    let mut best: Option<(f64, (f64, f64))> = None;
    for w in ring.windows(2) {
        let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let len = dx.hypot(dz);
        if len < 7.0 * scale || len > 40.0 * scale {
            continue;
        }
        let mid = ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0);
        for (nx, nz) in [(-dz / len, dx / len), (dz / len, -dx / len)] {
            let at = |t: f64| (mid.0 + nx * t, mid.1 + nz * t);
            let deep = (1..=len.max(inset * 2.0).ceil() as i32).all(|t| inside(at(t.into())));
            if !deep {
                continue;
            }
            let far = street_m(mid).unwrap_or(f64::MAX);
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, at(inset)));
            }
        }
    }
    best.map(|b| b.1)
}

/// Street trees along downtown's mapped sidewalks, on the curb side of each, clear of
/// crossings, drives and buildings.
fn street_trees(
    elements: &[ProcessedElement],
    scale: f64,
    streets: &Streets,
    buildings: &Outlines,
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
) -> Vec<ProcessedElement> {
    let mut mouths = Points::new(MOUTH_M * scale);
    let mut planted = Points::new(TREE_GAP_M * scale);
    let mut walks: Vec<&ProcessedWay> = Vec::new();
    for e in elements {
        match e {
            ProcessedElement::Node(n) => {
                if n.tags.get("highway").map(String::as_str) == Some("crossing") {
                    mouths.add((f64::from(n.x), f64::from(n.z)));
                } else if n.tags.get("natural").map(String::as_str) == Some("tree") {
                    planted.add((f64::from(n.x), f64::from(n.z)));
                }
            }
            ProcessedElement::Way(w) => match w.tags.get("highway").map(String::as_str) {
                Some("footway")
                    if w.tags.get("footway").map(String::as_str) == Some("sidewalk") =>
                {
                    walks.push(w);
                }
                Some("service" | "footway" | "steps") => {
                    let ring = ring_of(&w.nodes);
                    for pair in ring.windows(2) {
                        let (dx, dz) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
                        let steps = (dx.hypot(dz) / 3.0).ceil().max(1.0);
                        for k in 0..=steps as i32 {
                            let t = f64::from(k) / steps;
                            mouths.add((pair[0].0 + dx * t, pair[0].1 + dz * t));
                        }
                    }
                }
                _ => {}
            },
            ProcessedElement::Relation(_) => {}
        }
    }
    let mut trees = Vec::new();
    for walk in walks {
        for pair in ring_of(&walk.nodes).windows(2) {
            let (dx, dz) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
            let len = dx.hypot(dz);
            for k in 0..(len / scale) as i32 {
                let t = (f64::from(k) + 0.5) * scale / len;
                let on = (pair[0].0 + dx * t, pair[0].1 + dz * t);
                if quarter(on) != Some(Quarter::Downtown)
                    || planted.any_within(on, TREE_GAP_M * scale)
                {
                    continue;
                }
                let Some((street, _, far)) = streets.nearest(on) else {
                    continue;
                };
                if far > 14.0 * scale || far < STREET_TREE_M * scale {
                    continue;
                }
                // A step from the sidewalk's middle toward the curb.
                let step = (1.5 * scale).min(far - STREET_TREE_M * scale) / far;
                let at = (
                    on.0 + (street.0 - on.0) * step,
                    on.1 + (street.1 - on.1) * step,
                );
                let walled = [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)]
                    .iter()
                    .any(|o| {
                        let p = (at.0 + o.0 * scale, at.1 + o.1 * scale);
                        buildings.at(p).next().is_some()
                    });
                if walled || mouths.any_within(at, MOUTH_M * scale) {
                    continue;
                }
                planted.add(on);
                let id = walk.id ^ SALT_TREE ^ (trees.len() as u64) << 8;
                let mut rng = element_rng(id);
                let (genus, height) = pick(STREET_TREES, &mut rng);
                let tags = [
                    ("natural", "tree"),
                    ("genus", genus),
                    ("height", height),
                    ("leaf_type", "broadleaved"),
                ];
                trees.push(ProcessedElement::Node(ProcessedNode {
                    id,
                    tags: tags
                        .iter()
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .collect(),
                    x: at.0.round() as i32,
                    z: at.1.round() as i32,
                }));
            }
        }
    }
    trees
}

/// Grass on the ball fields mapped with the ground for a surface, which would be bare dirt.
fn grass_fields(
    elements: &mut [ProcessedElement],
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
) {
    for e in elements {
        let ProcessedElement::Way(w) = e else {
            continue;
        };
        let is = |key: &str, values: &[&str]| {
            w.tags
                .get(key)
                .is_some_and(|v| values.contains(&v.as_str()))
        };
        if is("leisure", &["pitch"])
            && is("sport", &["soccer", "american_football"])
            && is("surface", &["ground"])
            && quarter(area_and_centre(&ring_of(&w.nodes)).1).is_some()
        {
            w.tags.insert("surface".to_string(), "grass".to_string());
        }
    }
}

/// Homewood's creeks run between back yards, a stride or two across.
fn narrow_creeks(
    elements: &mut [ProcessedElement],
    quarter: impl Fn((f64, f64)) -> Option<Quarter>,
) {
    for e in elements {
        let ProcessedElement::Way(w) = e else {
            continue;
        };
        if w.tags.get("waterway").map(String::as_str) != Some("stream")
            || w.tags.contains_key("width")
        {
            continue;
        }
        let Some(mid) = w.nodes.get(w.nodes.len() / 2) else {
            continue;
        };
        if quarter((f64::from(mid.x), f64::from(mid.z))).is_some() {
            w.tags.insert("width".to_string(), CREEK_M.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steeple_stands_over_the_gable_end_by_the_street() {
        // A nave 14 wide and 40 long, and the same with a wing that makes an L of it.
        let nave = vec![
            (0.0, 0.0),
            (14.0, 0.0),
            (14.0, 40.0),
            (0.0, 40.0),
            (0.0, 0.0),
        ];
        let south = |p: (f64, f64)| Some(60.0 - p.1);
        assert_eq!(steeple_spot(&nave, south, 1.0), Some((7.0, 35.0)));
        let ell = vec![
            (0.0, 0.0),
            (60.0, 0.0),
            (60.0, 14.0),
            (14.0, 14.0),
            (14.0, 40.0),
            (0.0, 40.0),
            (0.0, 0.0),
        ];
        assert_eq!(steeple_spot(&ell, south, 1.0), Some((7.0, 35.0)));
        let east = |p: (f64, f64)| Some(80.0 - p.0);
        assert_eq!(steeple_spot(&ell, east, 1.0), Some((55.0, 7.0)));
    }

    #[test]
    fn churches_without_the_tradition_go_without_a_steeple() {
        let of = |denomination: &str| {
            let tags = [("denomination".to_string(), denomination.to_string())]
                .into_iter()
                .collect();
            church(&tags).iter().any(|t| t.0 == steeple::TAG)
        };
        assert!(of("baptist") && of("united_methodist"));
        assert!(!of("roman_catholic") && !of("church_of_christ"));
    }

    pub(super) fn way(id: u64, pts: &[(i32, i32)], tags: &[(&str, &str)]) -> ProcessedElement {
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes: pts
                .iter()
                .zip(0u64..)
                .map(|(&(x, z), k)| ProcessedNode {
                    id: id * 100 + k,
                    tags: Default::default(),
                    x,
                    z,
                })
                .collect(),
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        })
    }

    fn block(id: u64, x: i32, z: i32, w: i32, d: i32, tags: &[(&str, &str)]) -> ProcessedElement {
        way(
            id,
            &[(x, z), (x + w, z), (x + w, z + d), (x, z + d), (x, z)],
            tags,
        )
    }

    fn street(kind: &str) -> ProcessedElement {
        way(1, &[(0, 0), (200, 0)], &[("highway", kind)])
    }

    const YES: &[(&str, &str)] = &[("building", "yes")];

    fn run(elements: &mut Vec<ProcessedElement>, q: Quarter) -> ([usize; 3], usize) {
        fill(elements, 1.0, |_| Some(q), |_| false)
    }

    #[test]
    fn city_limits_hold_homewood_and_not_its_neighbours() {
        for (lat, lon, q) in [
            (33.4705, -86.8040, Quarter::Edgewood),
            (33.4800, -86.7917, Quarter::Downtown),
            (33.4794, -86.7833, Quarter::Hollywood),
            (33.4847, -86.7937, Quarter::Rosedale),
            (33.4578, -86.8261, Quarter::WestHomewood),
        ] {
            assert_eq!(quarter_at(lat, lon), Some(q), "{lat}, {lon}");
        }
        // Mountain Brook Village, downtown Birmingham, Homewood in Illinois.
        for (lat, lon) in [
            (33.4847, -86.7734),
            (33.5186, -86.8104),
            (41.5573, -87.6656),
        ] {
            assert_eq!(quarter_at(lat, lon), None, "{lat}, {lon}");
            assert_eq!(lawn_reach_m(lat, lon), None);
        }
    }

    #[test]
    fn a_soccer_field_on_the_ground_is_grass() {
        let field = |id, sport| {
            let tags = [
                ("leisure", "pitch"),
                ("sport", sport),
                ("surface", "ground"),
            ];
            block(id, 0, 0, 60, 100, &tags)
        };
        let mut els = vec![field(2, "soccer"), field(3, "baseball")];
        run(&mut els, Quarter::Edgewood);
        assert_eq!(els[0].tags()["surface"], "grass");
        assert_eq!(els[1].tags()["surface"], "ground");
    }

    #[test]
    fn a_house_by_the_areas_edge_needs_no_street() {
        let mut els = vec![block(2, 5, 15, 12, 10, YES), block(3, 300, 15, 12, 10, YES)];
        let edge = |p: (f64, f64)| p.0 < STREET_REACH_M;
        let (counts, drives) = fill(&mut els, 1.0, |_| Some(Quarter::Edgewood), edge);
        assert_eq!((counts, drives), ([1, 0, 0], 0));
        assert_eq!(els[0].tags()["building"], "house");
        assert_eq!(els[1].tags()["building"], "yes");
    }

    #[test]
    fn an_untyped_outline_on_a_home_street_becomes_a_house_with_a_driveway() {
        let mut els = vec![
            street("residential"),
            block(2, 50, 15, 12, 10, YES),
            block(3, 55, 40, 6, 6, YES),
        ];
        assert_eq!(run(&mut els, Quarter::Edgewood), ([1, 1, 0], 1));
        let house = els[1].tags();
        assert_eq!(house["building"], "house");
        assert!(matches!(house["roof:shape"].as_str(), "gabled" | "hipped"));
        assert_eq!(els[2].tags()["building"], "garage");
        // The driveway runs from the street and through no building.
        let ProcessedElement::Way(drive) = &els[3] else {
            panic!("no driveway");
        };
        assert_eq!(drive.nodes[0].z, 0);
        assert!(!(50..=62).contains(&drive.nodes[1].x));
    }

    #[test]
    fn what_the_map_says_is_kept() {
        let tagged: Vec<Vec<(&str, &str)>> = vec![
            vec![("building", "warehouse")],
            vec![("building", "yes"), ("name", "Dawson Hall")],
            vec![("building", "house"), ("building:colour", "white")],
            vec![("building", "yes"), ("building:material", "stone")],
            vec![("building", "yes"), ("amenity", "kindergarten")],
        ];
        for tags in tagged {
            let mut els = vec![street("residential"), block(2, 50, 15, 12, 10, &tags)];
            let before = els[1].tags().clone();
            assert_eq!(run(&mut els, Quarter::Edgewood), ([0, 0, 0], 0), "{tags:?}");
            assert_eq!(*els[1].tags(), before);
        }
        // A home mapped as no more than that is dressed.
        let mut els = vec![
            street("residential"),
            block(2, 50, 15, 12, 10, &[("building", "house")]),
        ];
        assert_eq!(run(&mut els, Quarter::Edgewood), ([1, 0, 0], 1));
        // A mapped church takes brick but keeps the roof it is mapped with.
        let church = [("building", "church"), ("roof:shape", "dome")];
        let mut els = vec![street("residential"), block(2, 50, 15, 12, 10, &church)];
        run(&mut els, Quarter::Edgewood);
        assert_eq!(els[1].tags()["building:material"], "brick");
        assert_eq!(els[1].tags()["roof:shape"], "dome");
        // A mapped roof shape and height stay on a house.
        let tags = [("building", "yes"), ("roof:shape", "flat"), ("height", "4")];
        let mut els = vec![street("residential"), block(2, 50, 15, 12, 10, &tags)];
        run(&mut els, Quarter::Edgewood);
        assert_eq!(els[1].tags()["roof:shape"], "flat");
        assert_eq!(els[1].tags()["height"], "4");
    }

    #[test]
    fn businesses_and_other_grounds_are_no_homes() {
        let cafe = ProcessedElement::Node(ProcessedNode {
            id: 9,
            tags: [("amenity".to_string(), "cafe".to_string())].into(),
            x: 55,
            z: 20,
        });
        let mut els = vec![street("residential"), block(2, 50, 15, 12, 10, YES), cafe];
        assert_eq!(run(&mut els, Quarter::Edgewood).0, [0, 0, 0]);
        let school = block(8, 30, 5, 90, 60, &[("amenity", "school")]);
        let mut els = vec![street("residential"), block(2, 50, 15, 12, 10, YES), school];
        assert_eq!(run(&mut els, Quarter::Edgewood).0, [0, 0, 0]);
    }

    #[test]
    fn downtown_lines_its_main_streets_with_shops_and_its_side_streets_with_homes() {
        let mut els = vec![street("secondary"), block(2, 50, 8, 20, 30, YES)];
        assert_eq!(run(&mut els, Quarter::Downtown), ([0, 0, 1], 0));
        assert_eq!(els[1].tags()["building"], "retail");
        let mut els = vec![street("residential"), block(2, 50, 15, 12, 10, YES)];
        assert_eq!(run(&mut els, Quarter::Downtown).0, [1, 0, 0]);
    }

    #[test]
    fn a_church_point_makes_its_outline_a_church() {
        let mut church = std::collections::HashMap::new();
        church.insert("amenity".to_string(), "place_of_worship".to_string());
        let mut els = vec![
            way(1, &[(-50, 0), (100, 0)], &[("highway", "residential")]),
            block(2, 0, 20, 20, 20, &[("building", "yes")]),
            ProcessedElement::Node(ProcessedNode {
                id: 3,
                tags: church.into_iter().collect(),
                x: 10,
                z: 30,
            }),
        ];
        // Beside its building instead of in it, too.
        let mut beside = els.clone();
        if let ProcessedElement::Node(n) = &mut beside[2] {
            n.z = 45;
        }
        run(&mut beside, Quarter::Edgewood);
        assert_eq!(beside[1].tags()["building"], "church");
        run(&mut els, Quarter::Edgewood);
        assert_eq!(els[1].tags()["building"], "church");
        assert_eq!(els.len(), 4, "a steeple, and no driveway");
        assert!(els[3].tags().contains_key(steeple::TAG));
    }

    #[test]
    fn mapped_shops_take_brick_or_stucco_and_keep_their_own_looks() {
        let plain = [("building", "commercial")];
        let own = [("building", "retail"), ("building:colour", "#123456")];
        let mut els = vec![
            way(1, &[(-50, 0), (100, 0)], &[("highway", "tertiary")]),
            block(2, 0, 20, 20, 20, &plain),
            block(3, 40, 20, 20, 20, &own),
        ];
        run(&mut els, Quarter::Downtown);
        assert!(els[1].tags().contains_key("building:material"));
        assert_eq!(els[1].tags()["building"], "commercial");
        assert_eq!(els[2].tags()["building:colour"], "#123456");
        assert!(!els[2].tags().contains_key("building:material"));
    }

    #[test]
    fn street_trees_line_downtown_sidewalks_clear_of_crossings_and_walls() {
        let sidewalk = [("highway", "footway"), ("footway", "sidewalk")];
        let mut els = vec![
            way(1, &[(0, 0), (100, 0)], &[("highway", "tertiary")]),
            way(2, &[(0, 8), (100, 8)], &sidewalk),
            way(3, &[(50, -10), (50, 20)], &[("highway", "service")]),
            block(4, 0, 12, 30, 20, &[("building", "commercial")]),
        ];
        let mut elsewhere = els.clone();
        run(&mut els, Quarter::Downtown);
        let trees: Vec<(i32, i32)> = els
            .iter()
            .filter_map(|e| match e {
                ProcessedElement::Node(n) if n.tags["natural"] == "tree" => Some((n.x, n.z)),
                _ => None,
            })
            .collect();
        assert!((5..=10).contains(&trees.len()), "{trees:?}");
        assert!(trees.iter().all(|t| (5..8).contains(&t.1)), "{trees:?}");
        assert!(trees.iter().all(|t| (t.0 - 50).abs() >= 5), "{trees:?}");
        run(&mut elsewhere, Quarter::Edgewood);
        assert_eq!(elsewhere.len(), 4);
    }

    #[test]
    fn campus_halls_are_brick_under_slate_among_lawns() {
        let mut grounds = block(1, 0, 0, 200, 200, &[]);
        if let ProcessedElement::Way(w) = &mut grounds {
            w.tags
                .insert("amenity".to_string(), "university".to_string());
        }
        let hall = [("building", "yes"), ("name", "Brooks Hall")];
        let deck = [("building", "yes"), ("amenity", "parking")];
        let mut els = vec![
            grounds,
            block(2, 20, 20, 30, 20, &hall),
            block(3, 20, 60, 80, 80, &hall),
            block(4, 120, 20, 30, 20, &deck),
        ];
        run(&mut els, Quarter::Elsewhere);
        assert_eq!(els[1].tags()["roof:shape"], "hipped");
        assert_eq!(els[2].tags()["building:material"], "brick");
        assert!(!els[2].tags().contains_key("roof:shape"), "too wide a hall");
        assert_eq!(els[3].tags().len(), 2, "a parking deck is no hall");
        assert_eq!(els[4].tags()["landuse"], "grass");
    }

    #[test]
    fn storeys_follow_the_estimate_and_never_a_mapped_height() {
        let storeys = |tags: &[(&str, &str)], w: i32| {
            let mut all = vec![("building", "yes")];
            all.extend(tags);
            let mut els = vec![street("residential"), block(2, 50, 15, w, 10, &all)];
            run(&mut els, Quarter::Edgewood);
            let tags = els[1].tags();
            let levels = tags.get("building:levels").cloned();
            (levels, tags.get("height").cloned())
        };
        let (one, two) = (Some("1".to_string()), Some("2".to_string()));
        assert_eq!(
            storeys(&[(MEASURED_LOW_TAG, "4.6")], 12),
            (one.clone(), None)
        );
        assert_eq!(
            storeys(&[(MEASURED_LOW_TAG, "7.1")], 12),
            (two.clone(), None)
        );
        let tree = [("source", "overture_maps"), ("height", "14.7")];
        assert_eq!(storeys(&tree, 12), (two, None), "a tree over the roof");
        assert_eq!(storeys(&tree, 3), (one, None), "a tree over a shed");
        assert_eq!(
            storeys(&[("height", "9")], 12),
            (None, Some("9".to_string()))
        );
    }

    #[test]
    fn large_blocks_together_are_apartments_on_lawn() {
        let mut els: Vec<_> = (0..4)
            .map(|i| block(i, i as i32 * 25, 0, 15, 50, &[("building", "yes")]))
            .chain([block(9, 400, 0, 15, 50, &[("building", "yes")])])
            .collect();
        fill(&mut els, 1.0, |_| Some(Quarter::Edgewood), |_| false);
        assert_eq!(els[0].tags()["building"], "apartments");
        assert!(els[0].tags().contains_key(LAWN_GROUNDS));
        assert_eq!(els[4].tags()["building"], "yes");
    }

    #[test]
    fn vulcan_is_marked_and_his_tower_is_sandstone() {
        let mut els = vec![
            block(1, 0, 0, 8, 8, &[("building:part", "yes"), ("height", "37")]),
            block(2, 40, 0, 8, 8, &[("building", "yes")]),
            ProcessedElement::Node(ProcessedNode {
                id: 3,
                tags: [("subject:wikidata", VULCAN), ("artwork_type", "statue")]
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                x: 4,
                z: 4,
            }),
            block(
                4,
                -3,
                -3,
                14,
                14,
                &[("building", "yes"), ("man_made", "tower")],
            ),
        ];
        mark_vulcan(&mut els, 1.0);
        assert!(els[2].tags().contains_key(vulcan::TAG));
        assert_eq!(els[0].tags()["building:material"], "sandstone");
        assert!(!els[1].tags().contains_key("building:material"));
        // The shaft keeps its height; the hall round its foot is low.
        assert_eq!(els[0].tags()["height"], "37");
        assert_eq!(els[3].tags()["height"], "5");
    }

    #[test]
    fn creeks_are_narrow_unless_measured() {
        let mut els = vec![
            way(1, &[(0, 0), (10, 0), (20, 0)], &[("waterway", "stream")]),
            way(
                2,
                &[(0, 9), (20, 9)],
                &[("waterway", "stream"), ("width", "6")],
            ),
        ];
        run(&mut els, Quarter::Edgewood);
        assert_eq!(els[0].tags()["width"], CREEK_M);
        assert_eq!(els[1].tags()["width"], "6");
    }

    #[test]
    fn the_town_mix_resolves_in_the_tree_packs() {
        assert!(local_trees(33.4720, -86.8040).is_some());
        assert!(local_trees(33.5186, -86.8104).is_none());
        for part in TREES.0.split(';') {
            let community = part.trim_start_matches('~').split_once(':').unwrap().1;
            let name = community.split(['!', '*']).next().unwrap();
            let pack = part.trim_start_matches('~').split(':').next().unwrap();
            let manifest = crate::trees::tree_pack::TreePackSource::embedded(pack)
                .realm_manifest()
                .unwrap();
            assert!(
                String::from_utf8_lossy(&manifest).contains(&format!("\"{name}\"")),
                "{part}"
            );
        }
    }

    #[test]
    fn only_hollywood_has_clay_tile() {
        let tiles = |q: Quarter| {
            (0..400u64)
                .filter(|&id| {
                    let mut tags = HashMap::new();
                    dress(&mut tags, id, Kind::House, q, 150.0);
                    tags.get("roof:material").map(String::as_str) == Some("roof_tiles")
                })
                .count()
        };
        assert!((90..190).contains(&tiles(Quarter::Hollywood)));
        assert_eq!(tiles(Quarter::Edgewood), 0);
        assert_eq!(tiles(Quarter::WestHomewood), 0);
    }

    #[test]
    fn driveways_keep_off_neighbours() {
        // Walls close on both sides leave no room.
        let mut els = vec![
            street("residential"),
            block(2, 50, 15, 12, 10, YES),
            block(3, 36, 10, 12, 20, &[("building", "church")]),
            block(4, 64, 10, 12, 20, &[("building", "church")]),
        ];
        assert_eq!(run(&mut els, Quarter::Edgewood), ([1, 0, 0], 0));
    }
}
