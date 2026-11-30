//! Stretch ceilings: the film a room takes and the parts that hold it.
//!
//! The film is welded from panels one roll wide, laid along the room; the
//! direction is chosen among the room's own walls so that it takes the
//! fewest panels, then the least film, then the shortest seams. A room no
//! wider than the roll is seamless. Round the walls runs the perimeter
//! profile, sold in bars and cut to each side, the short ends from the
//! offcuts of the long ones, with the masking insert along it, a fastener
//! every few centimetres and a piece at every inside and outside corner.
//! Every light on the ceiling needs a mounting platform fixed to the slab
//! before the film goes up — a ring for a spot, a square for a panel, a
//! hook plate for a pendant — and every pipe through it a bypass. The
//! ceiling hangs below the slab by at least what the profile needs, more
//! where recessed lights have to fit above the film.

use geo::{Area, BooleanOps, BoundingRect, Contains, LineString, Polygon};
use newera_core::{Furniture, FurnitureId, Home, Point2, Room, RoomId, room_ceiling};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::faces::inner_outline;
use crate::wallpaper::EstimateError;

/// Offcuts of profile shorter than this are thrown away, cm.
const KEEP: f64 = 10.0;
/// Room for a recessed spot's housing above the film, cm: the usual LED
/// downlight body with its spring clips.
const SPOT_DEPTH: f64 = 7.0;
/// Room for a recessed LED panel above the film, cm.
const PANEL_DEPTH: f64 = 6.0;
/// A light whose top is this close to the ceiling hangs from it, cm.
const AT_CEILING: f64 = 15.0;

/// The film and the profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct StretchCeiling {
    /// Widest film made in one piece, cm (3.2 m for most PVC film, up to
    /// 5 m and more for wide film and fabric).
    pub film_width: f64,
    /// Length of a bar of perimeter profile, cm.
    pub bar_length: f64,
    /// Least the film hangs below the slab, cm: what the profile needs.
    pub drop: f64,
    /// Fastener spacing along the profile, cm.
    pub fastener_spacing: f64,
}

impl Default for StretchCeiling {
    /// 3.2 m PVC film, 2.5 m bars, 5 cm below the slab, a fastener every
    /// 15 cm.
    fn default() -> Self {
        Self {
            film_width: 320.0,
            bar_length: 250.0,
            drop: 5.0,
            fastener_spacing: 15.0,
        }
    }
}

/// What is fixed to the slab before the film, for a light.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Platform {
    /// A ring for a recessed spot, of the spot's diameter, cm.
    Round { diameter: f64 },
    /// A square frame for a recessed panel, cm.
    Square { width: f64, depth: f64 },
    /// A plate with a hook or a bar for a pendant or a ceiling light.
    Hook,
}

/// A light on the ceiling and what it needs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fixture {
    pub id: FurnitureId,
    pub name: String,
    pub platform: Platform,
}

/// One panel of film, cm.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Panel {
    pub width: f64,
    pub length: f64,
}

/// The ceiling of one room.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoomCeiling {
    pub room: RoomId,
    /// Ceiling surface, m² (sloping ceilings measured on the slope).
    pub area: f64,
    /// Along the walls and round columns, m.
    pub perimeter: f64,
    /// Corners where two walls meet inside the room.
    pub inside_corners: usize,
    /// Corners standing into the room (a column, the end of an L).
    pub outside_corners: usize,
    /// Plan angle the panels run at, degrees (0 along the plan's x).
    pub angle: f64,
    pub panels: Vec<Panel>,
    /// Film the panels take, m².
    pub film: f64,
    /// Welded seams, m.
    pub seams: f64,
    pub fixtures: Vec<Fixture>,
    /// Pipes through the ceiling: each needs a bypass.
    pub pipes: Vec<FurnitureId>,
    /// How far below the slab the film hangs, cm.
    pub drop: f64,
    /// What sets the drop: `profile`, or the deepest recessed light.
    pub drop_for: &'static str,
    /// Lowest height of the finished ceiling above the floor, cm.
    pub height: f64,
    /// The slab above slopes.
    pub sloping: bool,
}

/// A piece of profile cut from a bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BarPiece {
    pub room: RoomId,
    /// Bar it comes from (0-based) and where on it it starts, cm.
    pub bar: usize,
    pub at: f64,
    pub length: f64,
}

/// The count for every room asked.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CeilingEstimate {
    pub spec: StretchCeiling,
    pub rooms: Vec<RoomCeiling>,
    /// Ceiling surface, m².
    pub area: f64,
    /// Film, m².
    pub film: f64,
    pub seams: f64,
    /// Profile and masking insert, m.
    pub perimeter: f64,
    /// Bars of profile to buy.
    pub bars: usize,
    /// Bars if no centimetre were lost.
    pub bars_at_least: usize,
    pub pieces: Vec<BarPiece>,
    pub fasteners: usize,
    pub inside_corners: usize,
    pub outside_corners: usize,
}

/// Whether a room usually gets a stretch ceiling: any room under a roof.
pub fn usually_ceiled(room: &Room) -> bool {
    use newera_core::vocabulary::{Mention, mentions};
    let said = if room.usage.is_auto() {
        mentions(&room.name)
    } else {
        room.usage.mentions()
    };
    !said.any(&[Mention::Outdoor, Mention::Uncovered])
}

/// Counts the stretch ceilings of `rooms`, the profile cut from one stock
/// of bars so that the offcuts of one room serve another.
pub fn ceilings(
    home: &Home,
    rooms: &[RoomId],
    spec: &StretchCeiling,
) -> Result<CeilingEstimate, EstimateError> {
    if !(50.0..=1000.0).contains(&spec.film_width) {
        return Err(EstimateError::Spec("film_width must be 50 to 1000 cm"));
    }
    if !(50.0..=600.0).contains(&spec.bar_length) {
        return Err(EstimateError::Spec("bar_length must be 50 to 600 cm"));
    }
    if !(0.0..=100.0).contains(&spec.drop) || !(5.0..=100.0).contains(&spec.fastener_spacing) {
        return Err(EstimateError::Spec(
            "drop must be 0 to 100 cm and fastener_spacing 5 to 100 cm",
        ));
    }
    let mut out = Vec::new();
    let mut sides: Vec<(RoomId, f64)> = Vec::new();
    let mut fasteners = 0;
    for id in rooms {
        let room = home
            .rooms
            .iter()
            .find(|r| r.id == *id)
            .ok_or(EstimateError::NoRoom(*id))?;
        let shapes = inner_outline(home, room);
        let rings: Vec<(Vec<Point2>, bool)> = shapes
            .iter()
            .flat_map(|p| {
                std::iter::once((ring(p.exterior()), false))
                    .chain(p.interiors().iter().map(|r| (ring(r), true)))
            })
            .collect();
        let (mut inside_corners, mut outside_corners) = (0, 0);
        let mut perimeter = 0.0;
        for (pts, hole) in &rings {
            let (i, o) = corners(pts, *hole);
            inside_corners += i;
            outside_corners += o;
            for k in 0..pts.len() {
                let len = pts[k].distance(pts[(k + 1) % pts.len()]);
                if len >= 1.0 {
                    perimeter += len;
                    sides.push((room.id, len));
                    fasteners += (len / spec.fastener_spacing).ceil() as usize + 1;
                }
            }
        }
        let plan: f64 = shapes.iter().map(Area::unsigned_area).sum();
        let (angle, panels, seams) = layout(&shapes, spec.film_width);
        let flat_film: f64 = panels.iter().map(|p| p.width * p.length).sum();
        let (slope, low, sloping) = slab(home, room);
        let (fixtures, pipes, deepest) = on_ceiling(home, room, &shapes, low);
        let (drop, drop_for) = if deepest > spec.drop {
            (deepest, "recessed light")
        } else {
            (spec.drop, "profile")
        };
        out.push(RoomCeiling {
            room: room.id,
            area: round2(plan * slope / 10_000.0),
            perimeter: round2(perimeter / 100.0),
            inside_corners,
            outside_corners,
            angle: (angle * 10.0).round() / 10.0,
            panels,
            film: round2(flat_film * slope / 10_000.0),
            seams: round2(seams / 100.0),
            fixtures,
            pipes,
            drop,
            drop_for,
            height: (low - drop).max(0.0),
            sloping,
        });
    }
    let (pieces, bars) = cut_bars(&sides, spec.bar_length);
    let total: f64 = sides.iter().map(|s| s.1).sum();
    Ok(CeilingEstimate {
        spec: spec.clone(),
        area: round2(out.iter().map(|r| r.area).sum()),
        film: round2(out.iter().map(|r| r.film).sum()),
        seams: round2(out.iter().map(|r| r.seams).sum()),
        perimeter: round2(total / 100.0),
        inside_corners: out.iter().map(|r| r.inside_corners).sum(),
        outside_corners: out.iter().map(|r| r.outside_corners).sum(),
        rooms: out,
        bars,
        bars_at_least: (total / spec.bar_length - 1e-9).ceil().max(0.0) as usize,
        pieces,
        fasteners,
    })
}

/// Rounded to the hundredth.
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// A ring's points, the closing one dropped and straight runs joined.
fn ring(line: &LineString<f64>) -> Vec<Point2> {
    let mut pts: Vec<Point2> = line.0.iter().map(|c| Point2::new(c.x, c.y)).collect();
    if pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) < 1e-6 {
        pts.pop();
    }
    crate::faces::join_collinear(pts)
}

/// Inside and outside corners of a ring, as the room sees them: on its
/// outline a corner turning with the outline is inside, one turning against
/// it stands into the room; round a column every corner stands into it.
fn corners(pts: &[Point2], hole: bool) -> (usize, usize) {
    let n = pts.len();
    if n < 3 {
        return (0, 0);
    }
    let signed: f64 = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let (mut inside, mut outside) = (0, 0);
    for i in 0..n {
        let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let turn = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        let with_outline = turn * signed > 0.0;
        if with_outline == hole {
            outside += 1;
        } else {
            inside += 1;
        }
    }
    (inside, outside)
}

/// The panels: along each of the room's wall directions in turn, the one
/// with the fewest panels, then the least film, then the shortest seams.
/// Gives the angle, the panels and the seams' length, cm.
fn layout(shapes: &[Polygon<f64>], film_width: f64) -> (f64, Vec<Panel>, f64) {
    let mut directions: Vec<f64> = Vec::new();
    for poly in shapes {
        for w in poly.exterior().0.windows(2) {
            let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
            if dx.hypot(dy) < 20.0 {
                continue;
            }
            let a = dy.atan2(dx).to_degrees().rem_euclid(180.0);
            if !directions.iter().any(|d| {
                let diff = (d - a).abs();
                diff.min(180.0 - diff) < 0.5
            }) {
                directions.push(a);
            }
        }
    }
    if directions.is_empty() {
        directions.push(0.0);
    }
    directions
        .into_iter()
        .map(|angle| {
            let (panels, seams) = panels_along(shapes, angle, film_width);
            (angle, panels, seams)
        })
        .min_by(|a, b| {
            let film = |p: &[Panel]| p.iter().map(|x| x.width * x.length).sum::<f64>();
            a.1.len()
                .cmp(&b.1.len())
                .then(film(&a.1).total_cmp(&film(&b.1)))
                .then(a.2.total_cmp(&b.2))
        })
        .unwrap_or((0.0, Vec::new(), 0.0))
}

/// Panels running at `angle`, each a band one roll wide across the room,
/// as long as the room is within the band; and the seams between them.
fn panels_along(shapes: &[Polygon<f64>], angle: f64, film_width: f64) -> (Vec<Panel>, f64) {
    let (s, c) = angle.to_radians().sin_cos();
    // Frame: a along the panels, b across.
    let to_frame = |x: f64, y: f64| (x * c + y * s, -x * s + y * c);
    let from_frame = |a: f64, b: f64| (a * c - b * s, a * s + b * c);
    let mut panels = Vec::new();
    let mut seams = 0.0;
    for poly in shapes {
        let pts: Vec<(f64, f64)> = poly
            .exterior()
            .0
            .iter()
            .map(|p| to_frame(p.x, p.y))
            .collect();
        let (a0, a1) = pts
            .iter()
            .fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p.0), r.1.max(p.0)));
        let (b0, b1) = pts
            .iter()
            .fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p.1), r.1.max(p.1)));
        let band = |lo: f64, hi: f64| {
            let corners = [
                (a0 - 10.0, lo),
                (a1 + 10.0, lo),
                (a1 + 10.0, hi),
                (a0 - 10.0, hi),
            ];
            Polygon::new(
                LineString::from(
                    corners
                        .iter()
                        .chain(std::iter::once(&corners[0]))
                        .map(|&(a, b)| from_frame(a, b))
                        .collect::<Vec<_>>(),
                ),
                vec![],
            )
        };
        // Length along the panels of what of the room lies in a band.
        let length_in = |lo: f64, hi: f64| -> f64 {
            poly.intersection(&band(lo, hi))
                .iter()
                .filter_map(|piece| {
                    let ext: Vec<f64> = piece
                        .exterior()
                        .0
                        .iter()
                        .map(|p| to_frame(p.x, p.y).0)
                        .collect();
                    piece.bounding_rect()?;
                    let lo = ext.iter().copied().fold(f64::MAX, f64::min);
                    let hi = ext.iter().copied().fold(f64::MIN, f64::max);
                    Some(hi - lo)
                })
                .sum()
        };
        let mut b = b0;
        while b < b1 - 0.5 {
            let top = (b + film_width).min(b1);
            let length = length_in(b, top);
            if length > 0.5 {
                panels.push(Panel {
                    width: (top - b).round(),
                    length: length.round(),
                });
            }
            if top < b1 - 0.5 {
                seams += length_in(top - 0.5, top + 0.5);
            }
            b = top;
        }
    }
    (panels, seams)
}

/// How much the slab slopes (surface over plan), its lowest height over the
/// room and whether it slopes at all.
fn slab(home: &Home, room: &Room) -> (f64, f64, bool) {
    let fallback = home
        .resolve_level(room.level)
        .and_then(|id| home.level(id))
        .map_or(home.wall_height, |l| l.height);
    let tris = room_ceiling(home, room);
    if tris.is_empty() {
        return (1.0, fallback, false);
    }
    let (mut plan, mut surface) = (0.0, 0.0);
    let mut low = f64::MAX;
    let mut high = f64::MIN;
    for t in &tris {
        let p: Vec<[f64; 3]> = (0..3)
            .map(|i| [t.points[i].x, t.points[i].y, t.heights[i]])
            .collect();
        let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        surface += (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt() / 2.0;
        plan += cross[2].abs() / 2.0;
        for h in t.heights {
            low = low.min(h);
            high = high.max(h);
        }
    }
    let slope = if plan > 0.0 { surface / plan } else { 1.0 };
    (slope, low, high - low > 1.0)
}

/// The lights and pipes on the ceiling of the room, and the room the
/// deepest recessed light needs above the film, cm.
fn on_ceiling(
    home: &Home,
    room: &Room,
    shapes: &[Polygon<f64>],
    ceiling: f64,
) -> (Vec<Fixture>, Vec<FurnitureId>, f64) {
    let view = home.level_view(room.level);
    let inside = |p: Point2| {
        shapes
            .iter()
            .any(|s| s.contains(&geo::Point::new(p.x, p.y)))
    };
    let mut fixtures = Vec::new();
    let mut pipes = Vec::new();
    let mut deepest: f64 = 0.0;
    for top in &view.furniture {
        for piece in top.visible_leaves() {
            if !inside(piece.position) {
                continue;
            }
            if piece.catalog == "vent-pipe" {
                pipes.push(piece.id);
                continue;
            }
            let Some((platform, depth)) = platform(piece, ceiling) else {
                continue;
            };
            deepest = deepest.max(depth);
            fixtures.push(Fixture {
                id: piece.id,
                name: piece.name.clone(),
                platform,
            });
        }
    }
    (fixtures, pipes, deepest)
}

/// What a light on the ceiling needs fixed to the slab, and how deep it is
/// above the film; `None` for what is not a light on the ceiling.
fn platform(piece: &Furniture, ceiling: f64) -> Option<(Platform, f64)> {
    match piece.catalog.as_str() {
        "downlight" => Some((
            Platform::Round {
                diameter: piece.width.round(),
            },
            SPOT_DEPTH,
        )),
        "led-panel" => Some((
            Platform::Square {
                width: piece.width.round(),
                depth: piece.depth.round(),
            },
            PANEL_DEPTH,
        )),
        "pendant" | "light-ceiling" => Some((Platform::Hook, 0.0)),
        "led-strip" => None,
        _ if piece.light.is_some() && piece.height_range().1 >= ceiling - AT_CEILING => {
            Some((Platform::Hook, 0.0))
        }
        _ => None,
    }
}

/// Cuts every side from bars: whole bars for what a bar cannot span, then
/// the rest longest first from the offcut that fits best, a new bar only
/// when none does. Gives the pieces and the bars used.
fn cut_bars(sides: &[(RoomId, f64)], bar: f64) -> (Vec<BarPiece>, usize) {
    let mut pieces = Vec::new();
    let mut bars = 0;
    let mut rest: Vec<(RoomId, f64)> = Vec::new();
    for &(room, len) in sides {
        let whole = (len / bar - 1e-9).floor() as usize;
        for _ in 0..whole {
            pieces.push(BarPiece {
                room,
                bar: bars,
                at: 0.0,
                length: bar,
            });
            bars += 1;
        }
        let left = len - whole as f64 * bar;
        if left > 0.5 {
            rest.push((room, left));
        }
    }
    rest.sort_by(|a, b| b.1.total_cmp(&a.1));
    // (bar, start of what is left on it)
    let mut free: Vec<(usize, f64)> = Vec::new();
    for (room, len) in rest {
        let fit = free
            .iter()
            .enumerate()
            .filter(|(_, f)| bar - f.1 >= len - 1e-6)
            .min_by(|a, b| (bar - a.1.1).total_cmp(&(bar - b.1.1)))
            .map(|(k, _)| k);
        let k = if let Some(k) = fit {
            k
        } else {
            free.push((bars, 0.0));
            bars += 1;
            free.len() - 1
        };
        let (index, at) = free[k];
        pieces.push(BarPiece {
            room,
            bar: index,
            at: (at * 10.0).round() / 10.0,
            length: (len * 10.0).round() / 10.0,
        });
        if bar - (at + len) >= KEEP {
            free[k].1 = at + len;
        } else {
            free.remove(k);
        }
    }
    (pieces, bars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use newera_core::{Wall, WallId};

    /// A room inside four 15 cm walls, `w` × `d` cm inside, 270 cm high.
    fn room(w: f64, d: f64) -> Home {
        let mut home = Home::default();
        home.wall_height = 270.0;
        let (x1, y1) = (w + 15.0, d + 15.0);
        let corners = [(0.0, 0.0), (x1, 0.0), (x1, y1), (0.0, y1)];
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            let mut wall = Wall::new(
                WallId(k as u64 + 1),
                Point2::new(a.0, a.1),
                Point2::new(b.0, b.1),
            );
            wall.thickness = 15.0;
            wall.height = 270.0;
            home.walls.push(wall);
        }
        home.rooms.push(Room::new(
            RoomId(10),
            "Sala",
            corners.iter().map(|&(x, y)| Point2::new(x, y)).collect(),
        ));
        home
    }

    /// The count for the test room with the default film and profile.
    fn count(home: &Home) -> CeilingEstimate {
        ceilings(home, &[RoomId(10)], &StretchCeiling::default()).unwrap()
    }

    /// A room narrower than the film takes one seamless panel.
    #[test]
    fn a_room_narrower_than_the_film_is_one_seamless_panel() {
        let est = count(&room(400.0, 300.0));
        let r = &est.rooms[0];
        assert_eq!(r.area, 12.0);
        assert_eq!(r.perimeter, 14.0);
        assert_eq!(
            r.panels,
            [Panel {
                width: 300.0,
                length: 400.0
            }]
        );
        assert_eq!(r.seams, 0.0);
        assert_eq!((r.inside_corners, r.outside_corners), (4, 0));
        assert_eq!(r.drop, 5.0);
        assert_eq!(r.height, 265.0);
    }

    /// The profile is cut from bars, the short ends from offcuts.
    #[test]
    fn the_profile_is_cut_from_bars_and_the_ends_from_offcuts() {
        // 400 → 250 + 150, 300 → 250 + 50: four whole bars, and the ends
        // 150, 150, 50, 50 fit in two more.
        let est = count(&room(400.0, 300.0));
        assert_eq!(est.bars, 6);
        assert_eq!(est.bars_at_least, 6);
        let total: f64 = est.pieces.iter().map(|p| p.length).sum();
        assert!((total - 1400.0).abs() < 0.5);
        // 400 / 15 → 27 + 1, 300 / 15 → 20 + 1, twice.
        assert_eq!(est.fasteners, 2 * (28 + 21));
    }

    /// A room wider than the film is welded along the shorter seam.
    #[test]
    fn a_wide_room_is_welded_with_the_shortest_seam() {
        // 600 × 450: two panels either way; across the 600 the seam is 450
        // long, across the 450 it is 600.
        let est = count(&room(600.0, 450.0));
        let r = &est.rooms[0];
        assert_eq!(r.panels.len(), 2);
        assert_eq!(r.seams, 4.5);
        assert!((r.angle - 90.0).abs() < 0.1, "panels along y: {}", r.angle);
        assert_eq!(r.film, 27.0);
    }

    /// Lights get platforms, pipes bypasses, and spots lower the ceiling.
    #[test]
    fn lights_need_platforms_and_spots_a_deeper_drop() {
        let mut home = room(400.0, 300.0);
        let light = |id: u64, catalog: &str, x: f64, size: [f64; 3], z: f64| Furniture {
            id: FurnitureId(id),
            catalog: catalog.into(),
            name: catalog.into(),
            position: Point2::new(x, 150.0),
            width: size[0],
            depth: size[1],
            height: size[2],
            elevation: z,
            ..Furniture::default()
        };
        home.furniture
            .push(light(20, "downlight", 100.0, [10.0, 10.0, 3.0], 267.0));
        home.furniture
            .push(light(21, "downlight", 300.0, [10.0, 10.0, 3.0], 267.0));
        home.furniture
            .push(light(22, "pendant", 200.0, [35.0, 35.0, 90.0], 180.0));
        home.furniture
            .push(light(23, "vent-pipe", 380.0, [10.0, 10.0, 10.0], 0.0));
        home.furniture
            .push(light(24, "sofa-3", 200.0, [200.0, 90.0, 80.0], 0.0));
        let r = count(&home).rooms.remove(0);
        let rings = r
            .fixtures
            .iter()
            .filter(|f| f.platform == Platform::Round { diameter: 10.0 })
            .count();
        assert_eq!(rings, 2);
        assert!(r.fixtures.iter().any(|f| f.platform == Platform::Hook));
        assert_eq!(r.fixtures.len(), 3, "the sofa is not on the ceiling");
        assert_eq!(r.pipes, [FurnitureId(23)]);
        assert_eq!((r.drop, r.drop_for), (SPOT_DEPTH, "recessed light"));
        assert_eq!(r.height, 263.0);
    }

    /// An L-shaped room has five inside corners and one outside.
    #[test]
    fn an_l_shaped_room_has_an_outside_corner() {
        let mut home = Home::default();
        home.wall_height = 270.0;
        let p = Point2::new;
        let outline = [
            p(0.0, 0.0),
            p(600.0, 0.0),
            p(600.0, 300.0),
            p(300.0, 300.0),
            p(300.0, 500.0),
            p(0.0, 500.0),
        ];
        for k in 0..outline.len() {
            let mut wall = Wall::new(
                WallId(k as u64 + 1),
                outline[k],
                outline[(k + 1) % outline.len()],
            );
            wall.thickness = 10.0;
            home.walls.push(wall);
        }
        home.rooms
            .push(Room::new(RoomId(10), "Sala", outline.to_vec()));
        let r = count(&home).rooms.remove(0);
        assert_eq!((r.inside_corners, r.outside_corners), (5, 1));
        // 590 × 490 less the 300 × 200 notch, inside the walls.
        assert!(
            (r.area - (5.9 * 4.9 - 3.0 * 2.0)).abs() < 0.05,
            "{}",
            r.area
        );
    }

    /// Outdoor rooms get no ceiling by default; a film too narrow is refused.
    #[test]
    fn outdoor_rooms_get_none_and_nonsense_is_refused() {
        assert!(!usually_ceiled(&Room::new(RoomId(1), "Quintal", vec![])));
        assert!(usually_ceiled(&Room::new(RoomId(1), "Banheiro", vec![])));
        let spec = StretchCeiling {
            film_width: 10.0,
            ..StretchCeiling::default()
        };
        assert!(ceilings(&room(400.0, 300.0), &[RoomId(10)], &spec).is_err());
    }
}
