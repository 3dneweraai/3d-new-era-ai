//! What the checks ask the project, through its own analyses: `layout`,
//! `lighting`, `ergonomics`, `cut_list`, and the home model itself.

use newera_agent::tools::read;
use newera_core::{Furniture, Home, Point2, SharedDocument};
use serde_json::{Value, json};

/// The version of the grading: raised whenever a check grades differently,
/// so a run graded before is known for what it is (`recheck` grades it
/// again). 1: the first checks; 2: `faces_away` and `blocks_passage` are
/// errors.
pub(crate) const CHECKS: u32 = 2;

/// The `layout` finding kinds that are real errors: something collides,
/// blocks, or sits in the wrong place. The others (`loose`, `turned`,
/// `unclear_front`…) are warnings and fail nothing.
const LAYOUT_ERRORS: [&str; 9] = [
    "blocked",
    "faces_away",
    "blocks_passage",
    "blocks_door",
    "blocks_window",
    "in_wall",
    "opens_into",
    "backwards",
    "outside_rooms",
];

/// The layout errors on every storey, as `kind: elements`. Overlaps count
/// only when `layout` classifies them as a collision. Every storey: showing a
/// clean one does not hide a clash on another.
pub(crate) fn layout_errors(doc: &SharedDocument) -> Vec<String> {
    let report = match read(doc, "layout", json!({"level": "all"})) {
        Ok(r) => r,
        Err(why) => return vec![format!("layout failed: {why}")],
    };
    let mut errors = Vec::new();
    let Some(kinds) = report.as_object() else {
        return errors;
    };
    for (kind, rows) in kinds {
        let Some(rows) = rows.as_array() else {
            continue;
        };
        for row in rows {
            let serious = match kind.as_str() {
                "overlap" => row.get("kind").and_then(Value::as_str) == Some("collision"),
                k => LAYOUT_ERRORS.contains(&k),
            };
            if serious {
                errors.push(format!("{kind}: {}", short(row)));
            }
        }
    }
    errors
}

/// One room's row of the lighting review.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lux {
    pub(crate) name: String,
    pub(crate) average: f64,
    pub(crate) reference: f64,
    pub(crate) verdict: String,
}

impl Lux {
    /// Below the standard's reference. The verdict is the lighting tool's own
    /// text, which is Portuguese: "abaixo" means below.
    pub(crate) fn below(&self) -> bool {
        self.verdict.starts_with("abaixo")
    }
}

/// The lighting of each room, by the `lighting` analysis.
pub(crate) fn lighting(doc: &SharedDocument) -> Result<Vec<Lux>, String> {
    let report = read(doc, "lighting", json!({}))?;
    let rows = report
        .get("rooms")
        .and_then(Value::as_array)
        .ok_or("lighting answered without rooms")?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            Some(Lux {
                name: r.get(1)?.as_str()?.to_owned(),
                average: r.get(3)?.as_f64()?,
                reference: r.get(6)?.as_f64()?,
                verdict: r.get(9)?.as_str()?.to_owned(),
            })
        })
        .collect())
}

/// What the ergonomics review says: the score and the findings that matter.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ergonomics {
    pub(crate) score: f64,
    /// Findings in scope, not accepted, of error or warning severity.
    pub(crate) serious: Vec<String>,
}

pub(crate) fn ergonomics(doc: &SharedDocument) -> Result<Ergonomics, String> {
    let report = read(doc, "ergonomics", json!({}))?;
    let score = report
        .get("score")
        .and_then(Value::as_f64)
        .ok_or("ergonomics answered without a score")?;
    let serious = report
        .get("findings")
        .and_then(Value::as_array)
        .map(|findings| {
            findings
                .iter()
                .filter(|f| f.get("in_scope").and_then(Value::as_bool) != Some(false))
                // `accepted` carries the reason it was accepted; absent, it is open.
                .filter(|f| f.get("accepted").is_none_or(Value::is_null))
                // The severities are the review's own words: error, warning.
                .filter(|f| {
                    matches!(
                        f.get("sev").and_then(Value::as_str),
                        Some("erro" | "alerta")
                    )
                })
                .map(|f| {
                    f.get("key")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Ergonomics { score, serious })
}

/// How many rows the cut list has; an error when there is no joinery.
pub(crate) fn cut_list_rows(doc: &SharedDocument) -> Result<usize, String> {
    let report = read(doc, "cut_list", json!({}))?;
    Ok(report
        .get("rows")
        .and_then(Value::as_array)
        .map_or(0, Vec::len))
}

/// Every piece in the project, those inside groups included.
pub(crate) fn pieces(home: &Home) -> Vec<&Furniture> {
    fn walk<'a>(f: &'a Furniture, out: &mut Vec<&'a Furniture>) {
        out.push(f);
        for child in &f.children {
            walk(child, out);
        }
    }
    let mut out = Vec::new();
    for f in &home.furniture {
        walk(f, &mut out);
    }
    out
}

/// Whether the piece is of the kind looked for: its catalog id or its name
/// contains one of the words, ignoring case. The words include Portuguese
/// ones, since piece names often are.
pub(crate) fn is(piece: &Furniture, needles: &[&str]) -> bool {
    let catalog = piece.catalog.to_lowercase();
    let name = piece.name.to_lowercase();
    needles
        .iter()
        .any(|n| catalog.contains(n) || name.contains(n))
}

/// How many pieces of the kind the project has.
pub(crate) fn count(home: &Home, needles: &[&str]) -> usize {
    pieces(home).into_iter().filter(|p| is(p, needles)).count()
}

/// Room areas, in m².
pub(crate) fn room_areas(home: &Home) -> Vec<(String, f64)> {
    home.rooms
        .iter()
        .map(|r| (r.name.clone(), r.area() / 10_000.0))
        .collect()
}

/// The largest matching between the areas asked for and the rooms
/// (augmenting paths): greedily taking the nearest room can take the only room
/// that fit another area and fail a correct plan.
fn place(
    w: usize,
    wanted: &[f64],
    rooms: &[f64],
    fits: &dyn Fn(f64, f64) -> bool,
    seen: &mut [bool],
    owner: &mut [Option<usize>],
) -> bool {
    for r in 0..rooms.len() {
        if seen[r] || !fits(wanted[w], rooms[r]) {
            continue;
        }
        seen[r] = true;
        let free = match owner[r] {
            None => true,
            Some(other) => place(other, wanted, rooms, fits, seen, owner),
        };
        if free {
            owner[r] = Some(w);
            return true;
        }
    }
    false
}

/// Pairs each expected area with a different room, within the relative
/// tolerance. Returns the areas left unpaired.
#[cfg(test)]
pub(crate) fn missing_areas(home: &Home, wanted: &[f64], tolerance: f64) -> Vec<f64> {
    let rooms: Vec<f64> = room_areas(home).into_iter().map(|(_, a)| a).collect();
    let fits = |want: f64, have: f64| (have - want).abs() <= want * tolerance;
    let mut owner: Vec<Option<usize>> = vec![None; rooms.len()];
    let mut missing = Vec::new();
    for w in 0..wanted.len() {
        let mut seen = vec![false; rooms.len()];
        if !place(w, wanted, &rooms, &fits, &mut seen, &mut owner) {
            missing.push(wanted[w]);
        }
    }
    missing
}

/// Pairs each room asked for, `(w, d)` in meters, with a different room of
/// that size: its area within `[(w - 0.3)(d - 0.3), w·d·1.05]` (drawn to the
/// walls' middle or to their faces) and each side of its bounds within
/// `[side - 0.3, side·1.05]`, either way round. Returns the indexes of the
/// sizes left without one. The area alone would take a 3.2 × 1.2 m room for a
/// 2.4 × 1.6 m one.
pub(crate) fn missing_sizes(home: &Home, sizes: &[(f64, f64)]) -> Vec<usize> {
    let rooms: Vec<(f64, f64, f64)> = home
        .rooms
        .iter()
        .map(|r| {
            let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
            for p in &r.points {
                lo = (lo.0.min(p.x), lo.1.min(p.y));
                hi = (hi.0.max(p.x), hi.1.max(p.y));
            }
            let (a, b) = ((hi.0 - lo.0) / 100.0, (hi.1 - lo.1) / 100.0);
            (r.area() / 10_000.0, a.min(b), a.max(b))
        })
        .collect();
    let side = |want: f64, have: f64| (want - 0.3..=want * 1.05).contains(&have);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fits = |want: f64, have: f64| {
        let (w, d) = sizes[want as usize];
        let (area, short, long) = rooms[have as usize];
        ((w - 0.3) * (d - 0.3)..=w * d * 1.05).contains(&area)
            && side(w.min(d), short)
            && side(w.max(d), long)
    };
    // `place` pairs values; here they are the indexes of sizes and rooms.
    #[allow(clippy::cast_precision_loss)]
    let wanted: Vec<f64> = (0..sizes.len()).map(|i| i as f64).collect();
    #[allow(clippy::cast_precision_loss)]
    let have: Vec<f64> = (0..rooms.len()).map(|i| i as f64).collect();
    let mut owner: Vec<Option<usize>> = vec![None; rooms.len()];
    let mut missing = Vec::new();
    for w in 0..wanted.len() {
        let mut seen = vec![false; rooms.len()];
        if !place(w, &wanted, &have, &fits, &mut seen, &mut owner) {
            missing.push(w);
        }
    }
    missing
}

/// The room whose name contains `name`, ignoring case.
pub(crate) fn room<'a>(home: &'a Home, name: &str) -> Option<&'a newera_core::Room> {
    let name = name.to_lowercase();
    home.rooms
        .iter()
        .find(|r| r.name.to_lowercase().contains(&name))
}

/// Pieces of the kind whose center lies inside the room.
pub(crate) fn count_in(home: &Home, room: &newera_core::Room, needles: &[&str]) -> usize {
    pieces(home)
        .into_iter()
        .filter(|p| is(p, needles) && inside(p.position, &room.points))
        .count()
}

/// Point in polygon, by crossing parity.
pub(crate) fn inside(p: Point2, poly: &[Point2]) -> bool {
    let mut odd = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                odd = !odd;
            }
        }
    }
    odd
}

/// Findings accepted that were not accepted at the start: accepting instead of fixing.
pub(crate) fn new_acceptances(start: &Home, end: &Home) -> Vec<String> {
    end.accepted
        .keys()
        .filter(|k| !start.accepted.contains_key(*k))
        .cloned()
        .collect()
}

fn short(v: &Value) -> String {
    let text = v.to_string();
    match text.char_indices().nth(160) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_a_square() {
        let sq = [
            Point2::new(0.0, 0.0),
            Point2::new(10.0, 0.0),
            Point2::new(10.0, 10.0),
            Point2::new(0.0, 10.0),
        ];
        assert!(inside(Point2::new(5.0, 5.0), &sq));
        assert!(!inside(Point2::new(15.0, 5.0), &sq));
    }

    #[test]
    fn areas_pair_one_to_one() {
        let mut home = Home::new("t");
        for (name, w, d) in [("a", 400.0, 500.0), ("b", 300.0, 300.0)] {
            let id = home.new_room_id();
            home.rooms.push(newera_core::Room::new(
                id,
                name,
                vec![
                    Point2::new(0.0, 0.0),
                    Point2::new(w, 0.0),
                    Point2::new(w, d),
                    Point2::new(0.0, d),
                ],
            ));
        }
        assert!(missing_areas(&home, &[20.0, 9.0], 0.1).is_empty());
        // Two 9 m² bedrooms asked for, only one drawn.
        assert_eq!(missing_areas(&home, &[9.0, 9.0], 0.1), vec![9.0]);
    }

    /// The room nearest one area can be the only one that fits another: the
    /// matching finds the pairing that serves both.
    #[test]
    fn areas_pair_even_when_the_nearest_is_needed_elsewhere() {
        let mut home = Home::new("t");
        for (name, w, d) in [("a", 300.0, 316.7), ("b", 300.0, 400.0)] {
            let id = home.new_room_id();
            home.rooms.push(newera_core::Room::new(
                id,
                name,
                vec![
                    Point2::new(0.0, 0.0),
                    Point2::new(w, 0.0),
                    Point2::new(w, d),
                    Point2::new(0.0, d),
                ],
            ));
        }
        // Rooms of 9.5 and 12 m²; 10.5 and 9 asked for, within 15%: 9.5 is the
        // nearest to 10.5, but it alone fits 9, and 12 fits 10.5.
        assert!(missing_areas(&home, &[10.5, 9.0], 0.15).is_empty());
    }

    /// A 2.4 × 1.6 m bathroom drawn to the middle of 15 cm walls (3.26 m²
    /// inside) is the bathroom asked for; one of 4 m² is not.
    #[test]
    fn a_room_measured_to_the_walls_middle_is_the_size_asked() {
        let mut home = Home::new("t");
        let id = home.new_room_id();
        home.rooms.push(newera_core::Room::new(
            id,
            "Banheiro",
            vec![
                Point2::new(0.0, 0.0),
                Point2::new(225.0, 0.0),
                Point2::new(225.0, 145.0),
                Point2::new(0.0, 145.0),
            ],
        ));
        assert!(missing_sizes(&home, &[(2.4, 1.6)]).is_empty());
        assert!(
            missing_sizes(&home, &[(1.6, 2.4)]).is_empty(),
            "either way round"
        );
        assert_eq!(missing_sizes(&home, &[(2.0, 1.4)]), vec![0]);
    }

    /// The same area in another shape is not the room asked for: 3.2 × 1.2 m
    /// has the 3.84 m² of 2.4 × 1.6 m.
    #[test]
    fn a_room_of_the_same_area_and_another_shape_is_not_the_size_asked() {
        let mut home = Home::new("t");
        let id = home.new_room_id();
        home.rooms.push(newera_core::Room::new(
            id,
            "Banheiro",
            vec![
                Point2::new(0.0, 0.0),
                Point2::new(320.0, 0.0),
                Point2::new(320.0, 120.0),
                Point2::new(0.0, 120.0),
            ],
        ));
        assert_eq!(missing_sizes(&home, &[(2.4, 1.6)]), vec![0]);
    }
}
