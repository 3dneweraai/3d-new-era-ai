//! The projects the tasks start from.
//!
//! The small ones are built here, in code, like the editor's `--demo`: the
//! compiler checks every field and nothing depends on a binary file. The
//! "finished project" is the apartment the browser editor opens
//! (`web/demo.newera`), copied into `projects/` so the benchmark does not
//! change when the demo does.

use std::path::PathBuf;

use newera_core::{Document, Furniture, Home, Point2, Room, SharedDocument, Wall, align_to_wall};

/// Where a task starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    /// An empty project.
    Empty,
    /// The finished apartment in `projects/apartment.newera`.
    Apartment,
    /// An empty 3.5 × 3 m bedroom, with a door and a window.
    EmptyBedroom,
    /// An empty 5 × 4 m living room, with a door and a window.
    EmptyLivingRoom,
    /// A furnished living room and bedroom, with no light fixture at all.
    HouseWithoutLights,
    /// A bedroom with the bed in front of the door.
    BlockedBedroom,
}

impl Start {
    /// The document the task starts in.
    ///
    /// # Panics
    ///
    /// If the finished project does not open: the benchmark is broken, not the
    /// agent.
    pub(crate) fn document(self) -> SharedDocument {
        let home = match self {
            Self::Empty => Home::default(),
            Self::Apartment => {
                let mut doc = Document::new(Home::default());
                newera_sh3d::open_file(&mut doc, &projects_dir().join("apartment.newera"))
                    .expect("projects/apartment.newera opens");
                return SharedDocument::new(doc);
            }
            Self::EmptyBedroom => room_with_openings("Quarto", 350.0, 300.0),
            Self::EmptyLivingRoom => room_with_openings("Sala", 500.0, 400.0),
            Self::HouseWithoutLights => house_without_lights(),
            Self::BlockedBedroom => blocked_bedroom(),
        };
        SharedDocument::new(Document::new(home))
    }
}

pub(crate) fn projects_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects")
}

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// Walls round a rectangle, in this order: top, right, bottom and left
/// (indices 0 to 3).
fn outline(home: &mut Home, x0: f64, y0: f64, x1: f64, y1: f64) {
    let corners = [p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)];
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let id = home.new_wall_id();
        home.walls.push(Wall {
            thickness: 15.0,
            ..Wall::new(id, *a, *b)
        });
    }
}

fn room(home: &mut Home, name: &str, x0: f64, y0: f64, x1: f64, y1: f64) {
    let id = home.new_room_id();
    home.rooms.push(Room::new(
        id,
        name,
        vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)],
    ));
}

/// Puts a catalog piece; with `wall`, set into the wall `(index, along)`.
fn put(home: &mut Home, catalog: &str, at: (f64, f64), angle: f64, wall: Option<(usize, f64)>) {
    let item =
        newera_catalog::find(catalog).unwrap_or_else(|| panic!("{catalog} is not in the catalog"));
    let mut piece: Furniture = item.instantiate(home.new_furniture_id(), p(at.0, at.1));
    piece.angle = angle;
    if let Some((index, along)) = wall {
        align_to_wall(&mut piece, &home.walls[index], along);
    }
    home.furniture.push(piece);
}

fn room_with_openings(name: &str, w: f64, d: f64) -> Home {
    let mut home = Home::new(name);
    outline(&mut home, 0.0, 0.0, w, d);
    room(&mut home, name, 0.0, 0.0, w, d);
    // The door in the bottom wall, near the corner; the window in the middle
    // of the top one.
    put(&mut home, "door", (0.0, 0.0), 0.0, Some((2, 60.0)));
    put(&mut home, "window", (0.0, 0.0), 0.0, Some((0, w / 2.0)));
    home
}

/// The `--demo` house: a furnished living room and bedroom, doors and
/// windows, and no light.
fn house_without_lights() -> Home {
    let mut home = Home::new("Casa sem luz");
    outline(&mut home, 0.0, 0.0, 800.0, 600.0);
    let id = home.new_wall_id();
    home.walls.push(Wall {
        thickness: 12.0,
        ..Wall::new(id, p(450.0, 0.0), p(450.0, 600.0))
    });
    room(&mut home, "Sala", 0.0, 0.0, 450.0, 600.0);
    room(&mut home, "Quarto", 450.0, 0.0, 800.0, 600.0);
    put(&mut home, "door", (0.0, 0.0), 0.0, Some((2, 700.0)));
    put(&mut home, "door", (0.0, 0.0), 0.0, Some((4, 450.0)));
    put(&mut home, "window", (0.0, 0.0), 0.0, Some((0, 220.0)));
    put(&mut home, "window", (0.0, 0.0), 0.0, Some((0, 630.0)));
    put(&mut home, "sofa-3", (252.0, 470.0), 180.0, None);
    put(&mut home, "coffee-table", (252.0, 360.0), 0.0, None);
    put(&mut home, "tv-stand", (252.0, 35.0), 0.0, None);
    put(&mut home, "armchair", (60.0, 330.0), 90.0, None);
    put(&mut home, "bed-double", (625.0, 124.0), 0.0, None);
    put(&mut home, "nightstand", (515.0, 30.0), 0.0, None);
    put(&mut home, "nightstand", (735.0, 30.0), 0.0, None);
    put(&mut home, "wardrobe", (625.0, 555.0), 180.0, None);
    home
}

/// A 3.5 × 3 m bedroom with the double bed in front of the door.
fn blocked_bedroom() -> Home {
    let mut home = room_with_openings("Quarto", 350.0, 300.0);
    // The door sits at x ≈ 290 on the bottom wall; the bed, right against it.
    put(&mut home, "bed-double", (260.0, 190.0), 0.0, None);
    put(&mut home, "wardrobe", (100.0, 270.0), 180.0, None);
    home
}
