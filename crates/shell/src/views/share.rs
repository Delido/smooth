//! Files for other computers in the network: who is there, what is on its way, and who would like to send something.
use crate::share::short;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::share::PORT;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const GAP: f32 = 10.0;
const HEAD: f32 = 34.0;
const ASK: f32 = 158.0;
const FILES: f32 = 62.0;
const ROW: f32 = 54.0;
const EMPTY: f32 = 96.0;
/// More computers than this do not fit.
const MOST: usize = 5;

/// The one that is asked about has a card of its own.
fn moves(st: &State) -> impl Iterator<Item = &Move> {
    let ask = st.share.ask.as_ref().map(|a| a.0);
    st.share.moves.iter().filter(move |m| Some(m.id) != ask)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.share.peers.len().min(MOST);
    let ask = if st.share.ask.is_some() { ASK + GAP } else { 0.0 };
    let people = if n == 0 { EMPTY } else { n as f32 * ROW };
    let m = moves(st).count() as f32;
    let way = if m > 0.0 { GAP + m * ROW } else { 0.0 };
    (420.0f32.min(ctx.w - 24.0), (PAD * 2.0 + ask + FILES + GAP + HEAD + people + way).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.share;
    let mut a = ui.p.area().inset(PAD, PAD);
    if let Some(m) = s.asked() {
        ask(ui, m, a.cut_top(ASK));
        a.cut_top(GAP);
    }
    files(ui, a.cut_top(FILES));
    a.cut_top(GAP);
    let head = a.cut_top(HEAD);
    ui.text(tr("Computers nearby"), head.inset(6.0, 0.0), 14.0, 600, c.text);
    if s.peers.is_empty() {
        let r = a.cut_top(EMPTY);
        match (s.trouble, s.looked) {
            (true, _) => ui.empty(r, g::INFO, tr("Files from others cannot arrive"), &tr("Another program is using port {}").replace("{}", &PORT.to_string())),
            (_, false) => ui.empty(r, g::SEARCH, tr("Looking around…"), ""),
            _ => ui.empty(r, g::SCREEN, tr("Nobody here yet"), tr("This island has to be on the bar there too")),
        }
    }
    for (p, _) in s.peers.iter().take(MOST) {
        peer(ui, p, a.cut_top(ROW).inset(0.0, 3.0));
    }
    if moves(st).next().is_some() {
        a.cut_top(GAP);
    }
    for m in moves(st) {
        on_its_way(ui, m, a.cut_top(ROW).inset(0.0, 3.0));
    }
}

/// Somebody waits for an answer.
fn ask(ui: &mut Ui, m: &Move, r: Rect) {
    let c = ui.c;
    ui.p.fill(r, 18.0, c.raised);
    let mut a = r.inset(14.0, 12.0);
    ui.text(&tr("{} would like to send you something").replace("{}", short(&m.who)), a.cut_top(20.0), 14.0, 600, c.text);
    ui.text(&m.what(), a.cut_top(19.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let mut line = a.cut_top(36.0);
    let code = m.code.as_deref().unwrap_or("");
    let w = ui.p.measure(code, 20.0, 600) + 24.0;
    let digits = line.cut_left(w);
    ui.p.fill(digits, 10.0, c.well);
    ui.center(code, digits, 20.0, 600, c.accent);
    line.cut_left(12.0);
    let note = tr("Only accept if the other screen shows the same code");
    let h = ui.p.shared().measure(note, 11.5, 400, Some(line.w)).1.min(line.h);
    ui.para(note, line.center(line.w, h), 11.5, c.dim);
    let mut row = a.cut_bottom(34.0);
    let all = [(tr("Decline"), Kind::Normal, (false, false)), (tr("Always accept"), Kind::Normal, (true, true)), (tr("Accept"), Kind::Primary, (true, false))];
    // Each as wide as its word needs, and what is left is shared.
    let widths = all.map(|x| ui.p.measure(x.0, 13.0, 600).ceil() + 18.0);
    let spare = ((row.w - 16.0 - widths.iter().sum::<f32>()) / 3.0).max(0.0);
    for ((label, kind, (yes, always)), w) in all.into_iter().zip(widths) {
        let r = row.cut_left(w + spare);
        row.cut_left(8.0);
        ui.button(r, None, label, kind, Act::Hand(Hand::Answer(yes, always))).detail = m.who.clone();
    }
}

/// What is going to be sent.
fn files(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 16.0, c.card);
    let mut q = r.inset(14.0, 0.0);
    ui.p.icon(g::FILE, q.cut_left(24.0), 18.0, c.accent);
    q.cut_left(10.0);
    let v = &st.share.files;
    let (title, sub) = match v.first() {
        None => {
            let label = tr("Choose files");
            ui.spot(r, label, 16.0, Act::Hand(Hand::Choose));
            (label.to_string(), tr("or drop them here"))
        }
        Some(f) => {
            let x = q.cut_right(32.0).center(32.0, 32.0);
            ui.icon_button(x, g::CLOSE, tr("Cancel"), Act::Hand(Hand::Clear));
            let name = std::path::Path::new(f).file_name().map_or(f.clone(), |n| n.to_string_lossy().into_owned());
            (if v.len() > 1 { format!("{name} +{}", v.len() - 1) } else { name }, tr("Click a computer to send them"))
        }
    };
    ui.text(&title, rect(q.x, r.cy() - 19.0, q.w, 20.0), 13.5, 600, c.text);
    ui.text(sub, rect(q.x, r.cy() + 1.0, q.w, 17.0), 11.5, 400, c.dim);
}

fn peer(ui: &mut Ui, p: &smooth_platform::share::Peer, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 14.0, c.card);
    let mut q = r.inset(12.0, 0.0);
    letter(ui.p, &c, short(&p.name), q.cut_left(30.0).center(30.0, 30.0));
    q.cut_left(12.0);
    ui.p.icon(g::RIGHT, q.cut_right(16.0), 12.0, c.faint);
    let known = st.share.known.iter().find(|k| k.key == p.key);
    let pc = p.name.split_once(" · ").map_or("", |x| x.1);
    let sub = match known {
        Some(k) if k.trusted => tr("Accepted without asking"),
        Some(_) => "",
        // Anybody can take any name, so it is worth a second look.
        None => tr("New here"),
    };
    let sub = [pc, sub].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    ui.text(short(&p.name), rect(q.x, r.cy() - 18.0, q.w, 19.0), 13.5, 600, c.text);
    ui.text(&sub, rect(q.x, r.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
    ui.spot(r, &p.name, 14.0, Act::Hand(Hand::To(p.key.clone())));
}

fn on_its_way(ui: &mut Ui, m: &Move, r: Rect) {
    let c = ui.c;
    ui.p.fill(r, 14.0, c.card);
    let mut q = r.inset(12.0, 0.0);
    let col = match &m.end {
        Some(Err(_)) => c.bad,
        Some(Ok(_)) => c.dim,
        None => c.accent,
    };
    ui.p.icon(if m.out { g::UP } else { g::DOWN }, q.cut_left(20.0), 14.0, col);
    q.cut_left(10.0);
    let side = q.cut_right(32.0).center(32.0, 32.0);
    match &m.end {
        None => drop(ui.icon_button(side, g::CLOSE, tr("Cancel"), Act::Hand(Hand::Stop(m.id)))),
        Some(Ok(Some(at))) => {
            let l = tr("Show in folder");
            ui.icon_button(side, g::FOLDER, l, Act::Reveal(at.clone())).tip = Some(l.into());
        }
        _ => {}
    }
    q.cut_right(6.0);
    let who = short(&m.who);
    let part = m.done.map(|d| if m.size == 0 { 1.0 } else { d as f32 / m.size as f32 });
    let sub = match (&m.end, part) {
        (Some(Ok(_)), _) => if m.out { tr("Sent to {}") } else { tr("Received from {}") }.replace("{}", who),
        (Some(Err(_)), _) => m.trouble().unwrap_or_default(),
        (None, Some(v)) => format!("{} · {}", if m.out { tr("To {}") } else { tr("From {}") }.replace("{}", who), super::bar::percent(v)),
        (None, None) => match &m.code {
            Some(code) => format!("{} · {code}", tr("Waiting for {}").replace("{}", who)),
            None => tr("Waiting for {}").replace("{}", who),
        },
    };
    let up = if m.end.is_none() && part.is_some() { 3.0 } else { 0.0 };
    ui.text(&m.what(), rect(q.x, r.cy() - 18.0 - up, q.w, 19.0), 13.0, 600, c.text);
    ui.text(&sub, rect(q.x, r.cy() + 1.0 - up, q.w, 16.0), 11.5, 400, if matches!(m.end, Some(Err(_))) { c.bad } else { c.dim });
    if let Some(v) = part.filter(|_| m.end.is_none()) {
        let b = rect(q.x, r.bottom() - 8.0, q.w, 3.0);
        ui.p.fill(b, 1.5, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v.min(1.0)).max(3.0), b.h), 1.5, c.accent);
    }
}
