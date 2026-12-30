//! Programs from the package managers: what is out of date, what is installed, and with a few letters typed what there is.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::packages::{Do, Package, Source, Step};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const TOP: f32 = 44.0;
const HEAD: f32 = 40.0;
const CHIPS: f32 = 38.0;
const ROW: f32 = 58.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (680.0f32.min(ctx.w - 24.0), 620.0f32.min(ctx.h - 24.0))
}
fn query(st: &State) -> &str {
    st.draft(Field::Programs).trim()
}
/// What belongs on this shelf, from wherever it comes.
fn shelf(st: &State) -> Vec<&Package> {
    let p = &st.programs;
    let q = query(st).to_lowercase();
    match p.shelf {
        Shelf::Updates => st.outdated().collect(),
        Shelf::Installed => {
            p.installed.iter().filter(|x| !Programs::twice(&p.installed, x)).filter(|x| q.is_empty() || x.name.to_lowercase().contains(&q) || x.id.to_lowercase().contains(&q)).collect()
        }
        Shelf::New if p.query == query(st) => p.found.iter().collect(),
        Shelf::New => vec![],
    }
}
fn chosen(st: &State, p: &Package) -> bool {
    st.programs.only.is_none_or(|s| s == p.from)
}
fn list(st: &State) -> Vec<&Package> {
    shelf(st).into_iter().filter(|p| chosen(st, p)).collect()
}
fn names<'a>(v: impl IntoIterator<Item = &'a Source>) -> String {
    let mut v: Vec<_> = v.into_iter().copied().collect();
    v.sort_unstable();
    v.iter().map(|s| s.name()).collect::<Vec<_>>().join(", ")
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.programs;
    let mut a = ui.p.area().inset(PAD, PAD);
    let hint = if p.shelf == Shelf::Installed { tr("Search what is installed") } else { tr("Search programs to install") };
    ui.field(a.cut_top(TOP), Field::Programs, hint, Some(g::SEARCH), 15.0);
    a.cut_top(10.0);

    let mut head = a.cut_top(HEAD);
    let open: Vec<Package> = st.open_updates().filter(|p| chosen(st, p)).cloned().collect();
    if p.shelf == Shelf::Updates && open.len() > 1 {
        let label = tr("Update all");
        let w = ui.p.measure(label, 13.0, 600) + 34.0;
        ui.button(head.cut_right(w).center(w, 34.0), None, label, Kind::Primary, Act::Packages(Do::Update, open));
        head.cut_right(6.0);
    }
    if !p.asking() {
        let l = tr("Look again");
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::REFRESH, l, Act::LookForPrograms).tip = Some(l.into());
        head.cut_right(6.0);
    }
    let shelves = [(Shelf::Updates, tr("Updates")), (Shelf::Installed, tr("Installed")), (Shelf::New, tr("Install"))].map(|(s, l)| (l.to_string(), s == p.shelf, Act::Shelf(s)));
    let w = shelves.iter().map(|s| ui.p.measure(&s.0, 12.5, 600) + 30.0).fold(0.0, f32::max) * 3.0;
    let w = w.min(head.w);
    ui.segments(head.cut_left(w).center(w, 34.0), &shelves);
    a.cut_top(6.0);

    let all = shelf(st);
    let from: Vec<Source> = Source::ALL.into_iter().filter(|s| p.only == Some(*s) || all.iter().any(|p| p.from == *s)).collect();
    if from.len() > 1 || p.only.is_some() {
        chips(ui, &mut a, &from);
    }
    // Those that are slow or do not answer at all, while the others are there already.
    let waits: Vec<Source> = match (p.shelf, &p.searching) {
        (Shelf::New, Some(w)) if p.query == query(st) => w.iter().copied().collect(),
        (Shelf::New, _) => vec![],
        _ => p.looking.iter().copied().collect(),
    };
    let silent = tr("{} does not answer").replace("{}", &names(&p.silent));
    let n = list(st).len();
    if n > 0 {
        let line = match (waits.is_empty(), p.silent.is_empty() || p.shelf == Shelf::New) {
            (false, _) => format!("{} {}", tr("Working…"), names(&waits)),
            (true, false) => silent,
            _ => String::new(),
        };
        if !line.is_empty() {
            ui.text(&line, a.cut_bottom(22.0).inset(6.0, 0.0), 11.5, 400, c.faint);
        }
        ui.out.body = Some((a, n as f32 * ROW));
        return;
    }
    match p.shelf {
        // One letter finds half of everything, so nothing is asked for yet.
        Shelf::New if query(st).chars().count() < 2 => ui.empty(a, g::SEARCH, tr("Search programs to install"), &names(&p.sources)),
        Shelf::New if p.query != query(st) || p.searching.is_none() || !waits.is_empty() => ui.empty(a, g::SEARCH, tr("Search"), query(st)),
        Shelf::New => ui.empty(a, g::SEARCH, tr("Nothing found"), query(st)),
        Shelf::Installed if !query(st).is_empty() => ui.empty(a, g::SEARCH, tr("Nothing found"), query(st)),
        _ if p.asking() => ui.empty(a, g::REFRESH, tr("Looking for updates…"), &names(&waits)),
        _ if !p.silent.is_empty() => ui.empty(a, g::INFO, &silent, tr("Try again")),
        Shelf::Installed => ui.empty(a, g::PACKAGE, tr("Nothing found"), ""),
        Shelf::Updates => ui.empty(a, g::CHECK, tr("Everything is up to date"), &names(&p.sources)),
    }
}

/// Where things come from, to choose one of them. Those that do not fit go on in another line.
fn chips(ui: &mut Ui, a: &mut Rect, from: &[Source]) {
    let c = ui.c;
    let only = ui.st.programs.only;
    let mut r = a.cut_top(CHIPS).inset(0.0, 5.0);
    let full = r.w;
    for s in std::iter::once(None).chain(from.iter().map(|s| Some(*s))) {
        let label = s.map_or(tr("All"), Source::name);
        let w = ui.p.measure(label, 12.0, 600) + 22.0;
        if w > r.w && r.w < full {
            r = a.cut_top(CHIPS - 5.0).inset(0.0, 2.5);
        }
        let (q, on) = (r.cut_left(w), s == only);
        r.cut_left(5.0);
        ui.p.fill(q, 14.0, if on { c.accent } else { c.well });
        ui.center(label, q, 12.0, if on { 600 } else { 400 }, if on { c.on_accent } else { c.dim });
        ui.spot(q, label, 14.0, Act::From(s)).role = Role::Radio(on);
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area();
    for p in list(st) {
        row(ui, p, a.cut_top(ROW).inset(0.0, 3.0));
    }
}

/// What can be done with this one, other than leaving it alone.
pub fn choice(st: &State, p: &Package) -> Option<(Do, Package)> {
    let all = &st.programs;
    match Programs::same(&all.updates, p) {
        Some(u) => Some((Do::Update, u.clone())),
        None if Programs::same(&all.installed, p).is_some() => None,
        None => Some((Do::Install, p.clone())),
    }
}
/// Not every source knows everything.
fn parts(v: &[&str]) -> String {
    v.iter().copied().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}
fn row(ui: &mut Ui, p: &Package, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let step = st.programs.steps.get(&p.key());
    let can = choice(st, p);
    // What can be done, or else how far it is.
    let verb = |d: &Option<(Do, Package)>| match d {
        Some((Do::Update, _)) => tr("Update"),
        Some(_) => tr("Install"),
        None => tr("Installed"),
    };
    let (button, words) = match step {
        Some(Step::Waiting) => (false, tr("Waiting")),
        Some(Step::Asking) => (false, tr("Asking your parents…")),
        Some(Step::Running) => (false, tr("Working…")),
        Some(Step::Done | Step::Restart) => (false, tr("Finished")),
        // Everything here is installed. That needs no saying.
        _ if can.is_none() && st.programs.shelf == Shelf::Installed => (false, ""),
        _ => (can.is_some(), verb(&can)),
    };
    ui.p.fill(r, 14.0, c.card);
    let menu = || Act::Open(What::Menu(Menu::Package(p.clone())));
    let mut q = r.inset(12.0, 0.0);
    if !step.is_some_and(Step::busy) {
        // Under the buttons: a right click anywhere on the row opens its menu.
        ui.spot(r, &format!("{}, {}", p.name, p.from.name()), 14.0, Act::None).alt = menu();
        let l = tr("More");
        let s = ui.icon_button(q.cut_right(32.0).center(30.0, 30.0), g::MORE, l, menu());
        (s.tip, s.detail) = (Some(l.into()), p.name.clone());
        q.cut_right(4.0);
    }
    if !words.is_empty() {
        let w = ui.p.measure(words, 13.0, 600) + 30.0;
        let side = q.cut_right(w);
        q.cut_right(10.0);
        match can {
            Some((what, x)) if button => ui.button(side.center(w, 32.0), None, words, Kind::Normal, Act::Packages(what, vec![x])).detail = p.name.clone(),
            _ => ui.right(words, side, 12.5, 600, if step.is_some_and(Step::busy) { c.accent } else { c.dim }),
        }
    }
    if !ui.p.sees(r) {
        return;
    }
    let pic = q.cut_left(32.0).center(30.0, 30.0);
    match st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.name)) {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), pic),
        None => letter(ui.p, &c, &p.name, pic),
    }
    q.cut_left(12.0);
    let newer = Programs::same(&st.programs.updates, p).filter(|_| st.programs.shelf != Shelf::New);
    let (sub, col) = match (step, newer) {
        (Some(Step::Failed(e)), _) => (e.clone(), c.bad),
        (Some(Step::Restart), _) => (tr("Restart Windows to finish").into(), c.warn),
        (_, Some(u)) => (parts(&[p.from.name(), &[&*u.version, &*u.newer].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" → ")]), c.dim),
        _ if p.id == p.name => (parts(&[p.from.name(), &p.version]), c.dim),
        _ => (parts(&[p.from.name(), &p.version, &p.id]), c.dim),
    };
    ui.text(&p.name, rect(q.x, r.cy() - 19.0, q.w, 20.0), 13.5, 600, c.text);
    ui.text(&sub, rect(q.x, r.cy() + 1.0, q.w, 17.0), 11.5, 400, col);
}
