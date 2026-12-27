//! Programs from winget: what is out of date, and with a few letters typed what can be installed.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::winget::{Package, Step};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const TOP: f32 = 44.0;
const HEAD: f32 = 40.0;
const ROW: f32 = 58.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (600.0f32.min(ctx.w - 24.0), 560.0f32.min(ctx.h - 24.0))
}
fn query(st: &State) -> &str {
    st.draft(Field::Programs).trim()
}
pub fn searching(st: &State) -> bool {
    !query(st).is_empty()
}
fn list(st: &State) -> &[Package] {
    let p = &st.programs;
    match searching(st) {
        true if p.query == query(st) => p.found.as_deref().unwrap_or(&[]),
        true => &[],
        false => &p.updates,
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.programs;
    let mut a = ui.p.area().inset(PAD, PAD);
    ui.field(a.cut_top(TOP), Field::Programs, tr("Search programs to install"), Some(g::SEARCH), 15.0);
    a.cut_top(10.0);
    if searching(st) {
        // One letter finds half of everything, so nothing is asked for yet.
        let waits = query(st).chars().count() < 2 || p.query != query(st) || p.found.is_none() && !p.trouble;
        if waits {
            return ui.empty(a, g::SEARCH, tr("Search"), query(st));
        }
    } else {
        let mut head = a.cut_top(HEAD);
        a.cut_top(4.0);
        let n = p.open().count();
        if n > 1 {
            let label = tr("Update all");
            let w = ui.p.measure(label, 13.0, 600) + 34.0;
            let all = p.open().map(|p| (p.id.clone(), p.name.clone())).collect();
            ui.button(head.cut_right(w).center(w, 34.0), None, label, Kind::Primary, Act::Winget(all));
            head.cut_right(6.0);
        }
        if !p.looking {
            let l = tr("Look again");
            ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::REFRESH, l, Act::LookForPrograms).tip = Some(l.into());
        }
        ui.text(tr("Updates"), head.inset(6.0, 0.0), 14.0, 600, c.text);
        if p.looking && p.updates.is_empty() {
            return ui.empty(a, g::REFRESH, tr("Looking for updates…"), "winget");
        }
    }
    if p.trouble {
        return ui.empty(a, g::INFO, tr("winget does not answer"), tr("Try again"));
    }
    let n = list(st).len();
    match (n, searching(st)) {
        (0, true) => ui.empty(a, g::SEARCH, tr("Nothing found"), query(st)),
        (0, false) => ui.empty(a, g::CHECK, tr("Everything is up to date"), "winget"),
        _ => ui.out.body = Some((a, n as f32 * ROW)),
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area();
    for p in list(st) {
        row(ui, p, a.cut_top(ROW).inset(0.0, 3.0));
    }
}

fn row(ui: &mut Ui, p: &Package, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 14.0, c.card);
    let mut q = r.inset(12.0, 0.0);
    let pic = q.cut_left(32.0).center(30.0, 30.0);
    match st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.name)) {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), pic),
        None => letter(ui.p, &c, &p.name, pic),
    }
    q.cut_left(12.0);
    let step = st.programs.steps.get(&p.id);
    let update = !p.newer.is_empty() || st.programs.updates.iter().any(|u| u.id == p.id);
    let there = st.programs.installed.contains(&p.id);
    // What can be done, or else how far it is.
    let (button, words) = match step {
        Some(Step::Waiting) => (None, tr("Waiting")),
        Some(Step::Running) => (None, tr("Working…")),
        Some(Step::Done | Step::Restart) => (None, tr("Finished")),
        Some(Step::Failed(_)) => (Some(Kind::Normal), tr("Try again")),
        None if update => (Some(Kind::Normal), tr("Update")),
        None if there => (None, tr("Installed")),
        None => (Some(Kind::Normal), tr("Install")),
    };
    let w = ui.p.measure(words, 13.0, 600) + 30.0;
    let side = q.cut_right(w);
    q.cut_right(10.0);
    match button {
        Some(kind) => ui.button(side.center(w, 32.0), None, words, kind, Act::Winget(vec![(p.id.clone(), p.name.clone())])).detail = p.name.clone(),
        None => ui.right(words, side, 12.5, 600, if step.is_some_and(Step::busy) { c.accent } else { c.dim }),
    }
    let (sub, col) = match step {
        Some(Step::Failed(e)) => (e.clone(), c.bad),
        Some(Step::Restart) => (tr("Restart Windows to finish").into(), c.warn),
        _ if !p.newer.is_empty() => (format!("{} → {}", p.version, p.newer), c.dim),
        _ => (format!("{} · {}", p.version, p.id), c.dim),
    };
    ui.text(&p.name, rect(q.x, r.cy() - 19.0, q.w, 20.0), 13.5, 600, c.text);
    ui.text(&sub, rect(q.x, r.cy() + 1.0, q.w, 17.0), 11.5, 400, col);
}
