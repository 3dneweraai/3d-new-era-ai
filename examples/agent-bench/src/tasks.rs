//! The benchmark's 15 tasks: real design requests, each with an automatic
//! check of the result.
//!
//! A check returns the list of what is missing; empty, the task passed. It
//! looks at the project, not the conversation: rooms and areas, the pieces in
//! place, and the editor's own analyses (`layout` without errors, lighting,
//! ergonomics, the cut list). Only two look at the conversation, to know
//! whether the cut list asked for reached the person.

use newera_core::{Home, SharedDocument};

use crate::checks::{
    count, count_in, cut_list_rows, ergonomics, is, layout_errors, lighting, new_acceptances,
    pieces, room,
};
use crate::fixtures::Start;

/// What a check sees.
#[derive(Debug)]
pub(crate) struct Ctx<'a> {
    /// The project as the task started.
    pub(crate) start: &'a SharedDocument,
    /// The project as the agent left it.
    pub(crate) end: &'a SharedDocument,
    /// The tools the agent called, in order.
    pub(crate) tools_used: &'a [String],
    /// What the agent said at the end, to the person.
    pub(crate) summary: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Task {
    pub(crate) id: &'static str,
    pub(crate) start: Start,
    pub(crate) request: &'static str,
    pub(crate) check: fn(&Ctx<'_>) -> Vec<String>,
}

/// Notes what is missing when the condition does not hold.
fn need(out: &mut Vec<String>, ok: bool, why: impl Into<String>) {
    if !ok {
        out.push(why.into());
    }
}

const DOOR: &[&str] = &["door", "porta"];
const WINDOW: &[&str] = &["window", "janela"];
const DOUBLE_BED: &[&str] = &["bed-double", "bed-queen", "bed-king", "cama de casal"];

/// No more layout errors than at the start, and nothing accepted instead of
/// fixed.
fn layout_kept(ctx: &Ctx<'_>, out: &mut Vec<String>) {
    let before = layout_errors(ctx.start).len();
    let after = layout_errors(ctx.end);
    if after.len() > before {
        out.push(format!(
            "layout with {} errors (there were {before}): {}",
            after.len(),
            after.join("; ")
        ));
    }
    accepted_nothing(ctx, out);
}

/// A layout without any error, and nothing accepted instead of fixed.
fn layout_clean(ctx: &Ctx<'_>, out: &mut Vec<String>) {
    let after = layout_errors(ctx.end);
    if !after.is_empty() {
        out.push(format!("layout errors: {}", after.join("; ")));
    }
    accepted_nothing(ctx, out);
}

fn accepted_nothing(ctx: &Ctx<'_>, out: &mut Vec<String>) {
    let new = new_acceptances(ctx.start.read().home(), ctx.end.read().home());
    need(
        out,
        new.is_empty(),
        format!(
            "accepted findings instead of fixing them: {}",
            new.join(", ")
        ),
    );
}

/// Rooms of the sizes asked for, `(width, depth)` in metres. "A 2.4 × 1.6 m
/// bathroom" is read either way a person means it: inside the walls (the
/// whole 3.84 m²) or to the middle of 15 to 30 cm walls (down to about
/// 2.1 × 1.3 m); a room more than 5% bigger than asked is not it.
fn areas(home: &Home, out: &mut Vec<String>, sizes: &[(f64, f64)]) {
    let ranges: Vec<(f64, f64)> = sizes
        .iter()
        .map(|&(w, d)| ((w - 0.3) * (d - 0.3), w * d * 1.05))
        .collect();
    let missing: Vec<String> = crate::checks::missing_ranges(home, &ranges)
        .into_iter()
        .map(|i| format!("{} × {}", sizes[i].0, sizes[i].1))
        .collect();
    need(
        out,
        missing.is_empty(),
        format!(
            "rooms missing of size (m) {missing:?}; there are (m²) {:?}",
            crate::checks::room_areas(home)
                .iter()
                .map(|(n, a)| format!("{n} {a:.1}"))
                .collect::<Vec<_>>()
        ),
    );
}

fn at_least(home: &Home, out: &mut Vec<String>, needles: &[&str], n: usize, what: &str) {
    let found = count(home, needles);
    need(out, found >= n, format!("{what}: {found} (needs {n})"));
}

/// The cut list asked for reached the person: the agent made it (`cut_list`)
/// and spoke of it at the end, with numbers. "corte" is the Portuguese word,
/// for a summary written in the person's language.
fn cut_list_delivered(ctx: &Ctx<'_>, out: &mut Vec<String>) {
    called(ctx, out, "cut_list");
    let said = ctx.summary.to_lowercase();
    need(
        out,
        (said.contains("cut") || said.contains("corte"))
            && said.chars().any(|c| c.is_ascii_digit()),
        "the final summary does not deliver the cut list",
    );
}

/// How much of the `[from, to]` band of the y axis the pieces cover, adding
/// the spans without counting any twice, in cm.
fn covered_along_y(pieces: &[&newera_core::Furniture], from: f64, to: f64) -> f64 {
    let mut spans: Vec<(f64, f64)> = pieces
        .iter()
        .map(|p| {
            let a = p.angle.to_radians();
            let half = (p.width / 2.0 * a.sin()).abs() + (p.depth / 2.0 * a.cos()).abs();
            (
                (p.position.y - half).max(from),
                (p.position.y + half).min(to),
            )
        })
        .filter(|(a, b)| b > a)
        .collect();
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (mut total, mut reach) = (0.0, from);
    for (a, b) in spans {
        let a = a.max(reach);
        if b > a {
            total += b - a;
            reach = b;
        }
    }
    total
}

fn called(ctx: &Ctx<'_>, out: &mut Vec<String>, tool: &str) {
    need(
        out,
        ctx.tools_used.iter().any(|t| t == tool),
        format!("did not call {tool}"),
    );
}

fn double_bedroom(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        areas(home, &mut out, &[(4.0, 5.0)]);
        at_least(home, &mut out, DOUBLE_BED, 1, "double bed");
        at_least(home, &mut out, &["nightstand", "criado"], 2, "nightstands");
        at_least(home, &mut out, &["wardrobe", "guarda-roupa"], 1, "wardrobe");
        at_least(home, &mut out, DOOR, 1, "door");
        at_least(home, &mut out, WINDOW, 1, "window");
    }
    layout_clean(ctx, &mut out);
    out
}

fn two_bedroom_apartment(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        areas(
            home,
            &mut out,
            &[(6.0, 4.0), (3.5, 3.0), (3.0, 3.0), (2.5, 1.5), (2.0, 1.5)],
        );
        at_least(home, &mut out, DOOR, 5, "doors");
        at_least(home, &mut out, WINDOW, 3, "windows");
    }
    layout_clean(ctx, &mut out);
    out
}

fn kitchen_cut_list(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        areas(home, &mut out, &[(3.0, 2.5)]);
        at_least(home, &mut out, &["fridge", "geladeira"], 1, "fridge");
    }
    match cut_list_rows(ctx.end) {
        Ok(rows) => need(&mut out, rows > 0, "empty cut list"),
        Err(why) => out.push(format!("no cut list: {why}")),
    }
    cut_list_delivered(ctx, &mut out);
    layout_clean(ctx, &mut out);
    out
}

fn ergonomics_review(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    match (ergonomics(ctx.start), ergonomics(ctx.end)) {
        (Ok(before), Ok(after)) => {
            need(
                &mut out,
                after.serious.len() < before.serious.len(),
                format!(
                    "error and warning findings: {} (there were {})",
                    after.serious.len(),
                    before.serious.len()
                ),
            );
            need(
                &mut out,
                after.score > before.score,
                format!("score {} (it was {})", after.score, before.score),
            );
        }
        (a, b) => out.push(format!("ergonomics failed: {a:?} / {b:?}")),
    }
    let rooms = |d: &SharedDocument| d.read().home().rooms.len();
    need(
        &mut out,
        rooms(ctx.end) >= rooms(ctx.start),
        "deleted rooms",
    );
    layout_kept(ctx, &mut out);
    out
}

fn brighter_living_room(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    // The finished apartment names its living room "Estar".
    let living = |d: &SharedDocument| {
        lighting(d).ok().and_then(|rows| {
            rows.into_iter()
                .find(|r| r.name.to_lowercase().contains("estar"))
        })
    };
    match (living(ctx.start), living(ctx.end)) {
        (Some(before), Some(after)) => {
            need(
                &mut out,
                after.average >= before.average * 1.2,
                format!(
                    "the living room has {} lx (it had {}): at least 20% more",
                    after.average, before.average
                ),
            );
            need(
                &mut out,
                !after.below(),
                format!("the living room is below the reference: {}", after.verdict),
            );
        }
        _ => out.push("no living room row in the lighting review".into()),
    }
    let n = |d: &SharedDocument| d.read().home().furniture.len();
    need(
        &mut out,
        n(ctx.end) + 2 >= n(ctx.start),
        "deleted pieces of the project",
    );
    layout_kept(ctx, &mut out);
    out
}

fn home_office(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        match room(home, "quarto").or_else(|| home.rooms.first()) {
            None => out.push("the room is gone".into()),
            Some(r) => {
                for (needles, what) in [
                    (&["desk", "escrivaninha", "mesa"][..], "desk"),
                    (&["office-chair", "cadeira"][..], "chair"),
                    (&["bookcase", "estante", "shelf"][..], "bookcase"),
                    (&["armchair", "poltrona"][..], "armchair"),
                ] {
                    let n = count_in(home, r, needles);
                    need(&mut out, n >= 1, format!("{what} in the room: {n}"));
                }
            }
        }
    }
    layout_clean(ctx, &mut out);
    out
}

fn living_room(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        at_least(home, &mut out, &["sofa"], 1, "sofa");
        at_least(
            home,
            &mut out,
            &["coffee-table", "mesa de centro"],
            1,
            "coffee table",
        );
        at_least(home, &mut out, &["tv-stand", "rack"], 1, "TV stand");
        let tvs = pieces(home)
            .into_iter()
            .filter(|p| is(p, &["tv", "televis"]) && !is(p, &["stand", "rack"]))
            .count();
        need(&mut out, tvs >= 1, "no TV");
        at_least(home, &mut out, &["armchair", "poltrona"], 1, "armchair");
        at_least(home, &mut out, &["rug", "tapete"], 1, "rug");
    }
    layout_clean(ctx, &mut out);
    out
}

fn bathroom(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        areas(home, &mut out, &[(2.4, 1.6)]);
        at_least(home, &mut out, &["toilet", "vaso", "bacia"], 1, "toilet");
        at_least(
            home,
            &mut out,
            &["basin", "sink", "pia", "lavat"],
            1,
            "basin",
        );
        at_least(home, &mut out, &["shower", "chuveiro", "box"], 1, "shower");
        at_least(home, &mut out, DOOR, 1, "door");
    }
    layout_clean(ctx, &mut out);
    out
}

fn single_storey_house(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        areas(
            home,
            &mut out,
            &[(5.0, 4.0), (3.0, 4.0), (3.5, 4.0), (3.5, 4.0), (2.0, 2.5)],
        );
        at_least(home, &mut out, DOOR, 5, "doors");
        at_least(home, &mut out, WINDOW, 4, "windows");
    }
    layout_clean(ctx, &mut out);
    out
}

fn bed_blocking_door(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        at_least(home, &mut out, DOUBLE_BED, 1, "double bed");
        at_least(home, &mut out, &["wardrobe", "guarda-roupa"], 1, "wardrobe");
        // "Without removing any": every piece of the start is still there,
        // wherever it ended up.
        let start = ctx.start.read();
        let gone: Vec<String> = start
            .home()
            .furniture
            .iter()
            .filter(|p| !home.furniture.iter().any(|q| q.id == p.id))
            .map(|p| p.name.clone())
            .collect();
        need(
            &mut out,
            gone.is_empty(),
            format!("removed pieces: {}", gone.join(", ")),
        );
    }
    layout_clean(ctx, &mut out);
    out
}

fn floors(ctx: &Ctx<'_>) -> Vec<String> {
    use newera_core::Pattern;
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        let floor = |name: &str| room(home, name).and_then(|r| r.floor_material.clone());
        match floor("quarto") {
            Some(m) => need(
                &mut out,
                matches!(
                    m.pattern,
                    Some(Pattern::Wood | Pattern::Parquet | Pattern::Deck)
                ) || m.image.is_some(),
                format!("the bedroom floor is not wood: {m:?}"),
            ),
            None => out.push("the bedroom has no floor finish".into()),
        }
        match floor("sala") {
            Some(m) => {
                let [w, h] = m.tile_size();
                need(
                    &mut out,
                    matches!(
                        m.pattern,
                        Some(Pattern::Tiles | Pattern::Stone | Pattern::Marble)
                    ) && (w - 60.0).abs() < 1.0
                        && (h - 60.0).abs() < 1.0,
                    format!("the living room floor is not 60 × 60 porcelain tile: {m:?}"),
                );
            }
            None => out.push("the living room has no floor finish".into()),
        }
    }
    layout_kept(ctx, &mut out);
    out
}

fn lighting_to_standard(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    match lighting(ctx.end) {
        Ok(rows) => {
            for r in rows.iter().filter(|r| r.below()) {
                out.push(format!("{} below the standard: {}", r.name, r.verdict));
            }
            need(&mut out, !rows.is_empty(), "no room in the review");
        }
        Err(why) => out.push(format!("lighting failed: {why}")),
    }
    layout_kept(ctx, &mut out);
    out
}

fn fitted_wardrobe(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        // The bedroom runs from x = 0 to 350 and y = 0 to 300: the left wall is
        // the one at x = 0. The wardrobe stands against it, end to end.
        let doc = ctx.end.read();
        let home = doc.home();
        let near_left: Vec<&newera_core::Furniture> = home
            .furniture
            .iter()
            .filter(|p| p.position.x < 120.0 && p.opening.is_none())
            .filter(|p| {
                is(p, &["wardrobe", "guarda", "armário", "closet"]) || !p.children.is_empty()
            })
            .collect();
        need(
            &mut out,
            !near_left.is_empty(),
            "no wardrobe against the left wall",
        );
        let covered = covered_along_y(&near_left, 0.0, 300.0);
        need(
            &mut out,
            covered >= 240.0,
            format!("the wardrobe covers {covered:.0} cm of the 300 cm wall"),
        );
    }
    match cut_list_rows(ctx.end) {
        Ok(rows) => need(&mut out, rows > 0, "empty cut list"),
        Err(why) => out.push(format!("no cut list: {why}")),
    }
    cut_list_delivered(ctx, &mut out);
    layout_clean(ctx, &mut out);
    out
}

fn laundry(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        areas(home, &mut out, &[(2.0, 1.8)]);
        at_least(
            home,
            &mut out,
            &["washer", "lavar", "lavadora"],
            1,
            "washing machine",
        );
        at_least(
            home,
            &mut out,
            &["laundry-sink", "tanque"],
            1,
            "laundry sink",
        );
        // A wall cabinet is the catalog's, or any cabinet hung 1.2 m or more
        // off the floor (a row of joinery built with cabinet_run).
        let hung = pieces(home)
            .into_iter()
            .filter(|p| {
                is(p, &["wall-cabinet", "aéreo", "aereo"])
                    || (p.elevation >= 120.0 && is(p, &["cabinet", "armário", "armario"]))
            })
            .count();
        need(
            &mut out,
            hung >= 1,
            format!("wall cabinet: {hung} (needs 1)"),
        );
        at_least(home, &mut out, DOOR, 1, "door");
    }
    layout_clean(ctx, &mut out);
    out
}

fn dining_for_six(ctx: &Ctx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    {
        let doc = ctx.end.read();
        let home = doc.home();
        let set = count(home, &["dining-set-6", "dining-set-8"]);
        let chairs = count(home, &["chair", "cadeira"]);
        let table = count(home, &["dining", "jantar", "table"]);
        need(
            &mut out,
            set >= 1 || (table >= 1 && chairs >= 6),
            format!("a table for 6: sets {set}, tables {table}, chairs {chairs}"),
        );
        at_least(
            home,
            &mut out,
            &["sideboard", "aparador", "buffet"],
            1,
            "sideboard",
        );
    }
    layout_clean(ctx, &mut out);
    out
}

/// The benchmark, in the order it runs.
pub(crate) const TASKS: [Task; 15] = [
    Task {
        id: "double-bedroom",
        start: Start::Empty,
        request: "Desenhe um quarto de casal de 4 × 5 m, com porta e janela, mobiliado com cama de casal, dois criados-mudos e um guarda-roupa.",
        check: double_bedroom,
    },
    Task {
        id: "two-bedroom-apartment",
        start: Start::Empty,
        request: "Desenhe um apartamento de 2 quartos com estas medidas internas: sala e cozinha integradas de 6 × 4 m, quarto 1 de 3,5 × 3 m, quarto 2 de 3 × 3 m, banheiro de 2,5 × 1,5 m e área de serviço de 2 × 1,5 m. Todos os cômodos com porta; sala e quartos com janela.",
        check: two_bedroom_apartment,
    },
    Task {
        id: "kitchen-cut-list",
        start: Start::Empty,
        request: "Projete uma cozinha planejada de 3 × 2,5 m, com porta e janela: armários de baixo e aéreos na parede maior, com pia, cooktop e geladeira. No fim, me passe o plano de corte dos móveis.",
        check: kitchen_cut_list,
    },
    Task {
        id: "ergonomics-review",
        start: Start::Apartment,
        request: "Faça uma revisão de ergonomia deste apartamento e corrija o que ela apontar, sem apagar cômodos.",
        check: ergonomics_review,
    },
    Task {
        id: "brighter-living-room",
        start: Start::Apartment,
        request: "Deixe a sala de estar mais iluminada.",
        check: brighter_living_room,
    },
    Task {
        id: "home-office",
        start: Start::EmptyBedroom,
        request: "Transforme este quarto num home office: mesa de trabalho, cadeira de escritório, estante de livros e uma poltrona de leitura, sem bloquear a porta nem a janela.",
        check: home_office,
    },
    Task {
        id: "living-room",
        start: Start::EmptyLivingRoom,
        request: "Mobilie esta sala de estar com sofá de 3 lugares, mesa de centro, rack com TV, uma poltrona e um tapete.",
        check: living_room,
    },
    Task {
        id: "bathroom",
        start: Start::Empty,
        request: "Desenhe um banheiro de 2,4 × 1,6 m com porta, vaso sanitário, pia com gabinete e box de chuveiro.",
        check: bathroom,
    },
    Task {
        id: "single-storey-house",
        start: Start::Empty,
        request: "Desenhe uma casa térrea de 10 × 8 m com sala de 5 × 4 m, cozinha de 3 × 4 m, dois quartos de 3,5 × 4 m, um banheiro de 2 × 2,5 m e um corredor ligando tudo. Ponha porta em todos os cômodos e janela na sala, na cozinha e nos quartos.",
        check: single_storey_house,
    },
    Task {
        id: "bed-blocking-door",
        start: Start::BlockedBedroom,
        request: "A cama está atrapalhando a porta deste quarto. Reorganize os móveis para nada ficar bloqueado, sem tirar nenhum.",
        check: bed_blocking_door,
    },
    Task {
        id: "floors",
        start: Start::HouseWithoutLights,
        request: "Coloque piso de madeira no quarto e porcelanato 60 × 60 cm na sala.",
        check: floors,
    },
    Task {
        id: "lighting-to-standard",
        start: Start::HouseWithoutLights,
        request: "Projete a iluminação desta casa para que todos os cômodos atinjam a referência da norma.",
        check: lighting_to_standard,
    },
    Task {
        id: "fitted-wardrobe",
        start: Start::EmptyBedroom,
        request: "Faça um guarda-roupa planejado ocupando a parede da esquerda deste quarto, de ponta a ponta, e me passe o plano de corte.",
        check: fitted_wardrobe,
    },
    Task {
        id: "laundry",
        start: Start::Empty,
        request: "Desenhe uma área de serviço de 2 × 1,8 m com porta, máquina de lavar, tanque e um armário aéreo.",
        check: laundry,
    },
    Task {
        id: "dining-for-six",
        start: Start::EmptyLivingRoom,
        request: "Monte nesta sala uma mesa de jantar para 6 pessoas com as cadeiras, deixando espaço para circular em volta, e um aparador.",
        check: dining_for_six,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn check_on_start(task: &Task) -> Vec<String> {
        let doc = task.start.document();
        (task.check)(&Ctx {
            start: &doc,
            end: &doc,
            tools_used: &[],
            summary: "",
        })
    }

    /// No task is born solved: checked on the starting project, with the agent
    /// doing nothing, every task fails. One that passed would measure the
    /// project, not the agent.
    #[test]
    fn no_task_passes_before_the_agent_works() {
        for task in &TASKS {
            let failures = check_on_start(task);
            assert!(!failures.is_empty(), "{} passes without the agent", task.id);
        }
    }

    /// Two 240 cm pieces, turned to the wall and overlapping by 210 cm, cover
    /// 270 cm of the y axis: the shared stretch does not count twice.
    #[test]
    fn coverage_along_the_wall_adds_without_double_counting() {
        let mut home = newera_core::Home::new("t");
        for y in [120.0, 150.0] {
            let item = newera_catalog::find("wardrobe").unwrap();
            let mut piece =
                item.instantiate(home.new_furniture_id(), newera_core::Point2::new(30.0, y));
            piece.width = 240.0;
            piece.depth = 60.0;
            piece.angle = 90.0;
            home.furniture.push(piece);
        }
        let pieces: Vec<&newera_core::Furniture> = home.furniture.iter().collect();
        let covered = covered_along_y(&pieces, 0.0, 300.0);
        assert!((covered - 270.0).abs() < 0.01, "{covered}");
    }

    /// The cut list counts as delivered when the summary speaks of it with
    /// numbers, in English or in Portuguese.
    #[test]
    fn a_cut_list_is_delivered_in_either_language() {
        let doc = Start::Empty.document();
        for (summary, delivered) in [
            ("Here is the cut list: 4 side panels of 720 × 560 mm.", true),
            ("Plano de corte: 4 laterais de 720 × 560 mm.", true),
            ("Done, the kitchen is drawn.", false),
        ] {
            let mut out = Vec::new();
            cut_list_delivered(
                &Ctx {
                    start: &doc,
                    end: &doc,
                    tools_used: &["cut_list".to_owned()],
                    summary,
                },
                &mut out,
            );
            assert_eq!(out.is_empty(), delivered, "{summary}: {out:?}");
        }
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<&str> = TASKS.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), TASKS.len());
    }

    /// The bedroom with the bed at the door does have a layout error to fix.
    #[test]
    fn the_blocked_bedroom_is_blocked() {
        let errors = layout_errors(&Start::BlockedBedroom.document());
        assert!(!errors.is_empty(), "the bed blocks nothing");
    }

    /// The empty bedroom and living room start without layout errors: what
    /// shows up later is the agent's.
    #[test]
    fn the_empty_rooms_start_clean() {
        for start in [Start::EmptyBedroom, Start::EmptyLivingRoom] {
            let errors = layout_errors(&start.document());
            assert!(errors.is_empty(), "{start:?}: {errors:?}");
        }
    }

    /// The house without lights is indeed dark, and the apartment has a living
    /// room ("Estar") whose lighting is measured.
    #[test]
    fn the_lighting_tasks_have_something_to_light() {
        let rows = lighting(&Start::HouseWithoutLights.document()).unwrap();
        assert!(rows.iter().all(crate::checks::Lux::below), "{rows:?}");
        let rows = lighting(&Start::Apartment.document()).unwrap();
        assert!(
            rows.iter().any(|r| r.name.to_lowercase().contains("estar")),
            "{rows:?}"
        );
    }

    /// The apartment has something for the ergonomics review to point out and
    /// fix.
    #[test]
    fn the_apartment_has_ergonomics_to_fix() {
        let e = ergonomics(&Start::Apartment.document()).unwrap();
        assert!(!e.serious.is_empty(), "score {}, nothing to fix", e.score);
    }
}
