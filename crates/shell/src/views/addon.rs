//! Inside an add-on: its lists side by side, a closer look at a line, and what is asked before something is done.
use crate::pages::Sheet;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::addons::{Addon, Item, Tone};
use smooth_core::color::Color;
use smooth_core::i18n::{text, tr};
use smooth_core::{rect, Rect};

pub const STRIP: f32 = 44.0;

/// The colour that says how something is.
fn tint(ui: &Ui, t: Tone) -> Color {
    match t {
        Tone::Plain => ui.c.dim,
        Tone::Good => ui.c.good,
        Tone::Bad => ui.c.bad,
        Tone::Wait => ui.c.warn,
        Tone::Accent => ui.c.accent,
    }
}
/// A word with a dot of its colour. Takes its place from the right, and says how wide it was.
pub fn tag(ui: &Ui, i: &Item, r: Rect) -> f32 {
    if i.tag.is_empty() {
        return 0.0;
    }
    let t = text(&i.tag);
    let dot = if i.tone == Tone::Plain { 0.0 } else { 13.0 };
    let w = (ui.p.measure(t, 11.5, 600) + 20.0 + dot).min(r.w * 0.45);
    let mut q = rect(r.right() - w, r.cy() - 11.0, w, 22.0);
    let col = tint(ui, i.tone);
    ui.p.fill(q, 11.0, if i.tone == Tone::Plain { ui.c.track } else { col.alpha(0.16) });
    if dot > 0.0 {
        ui.p.circle(q.x + 13.0, q.cy(), 3.5, col);
    }
    q.cut_left(9.0 + dot);
    q.cut_right(6.0);
    ui.text(t, q, 11.5, 600, if i.tone == Tone::Plain { ui.c.dim } else { ui.c.text });
    w
}
/// The lists of an add-on, or the way to the one that was opened from a line.
pub fn strip(ui: &mut Ui, a: &Addon, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.asked;
    if let Some(last) = s.path.last() {
        let first = a.is.tabs.get(s.tab).filter(|_| s.tab > 0).map_or(a.is.name.as_str(), |t| text(&t.name));
        let before: Vec<&str> = std::iter::once(first).chain(s.path[..s.path.len() - 1].iter().map(|p| p.title.as_str())).collect();
        let before = before.join("  ›  ") + "  ›  ";
        let w = (ui.p.measure(&before, 12.5, 400) + 1.0).min(r.w * 0.6);
        let b = r.cut_left(w);
        ui.text(&before, b, 12.5, 400, c.dim);
        ui.spot(b.center(b.w + 12.0, 28.0), tr("Back"), 9.0, Act::AddonBack);
        ui.text(&last.title, r, 12.5, 600, c.text);
        return;
    }
    let gap = 4.0;
    let wide = |ui: &Ui, i: usize| ui.p.measure(text(&a.is.tabs[i].name), 12.5, if i == s.tab { 600 } else { 400 }) + 24.0;
    let all: Vec<f32> = (0..a.is.tabs.len()).map(|i| wide(ui, i)).collect();
    // The chosen one is in sight, and some of the next one as well.
    let to = all.iter().take(s.tab + 2).map(|w| w + gap).sum::<f32>();
    let mut x = r.x - (to - r.w).max(0.0);
    ui.p.clip(r);
    for (i, w) in all.into_iter().enumerate() {
        let q = rect(x, r.cy() - 15.0, w, 30.0);
        x += w + gap;
        if q.x < r.x - 1.0 || q.x > r.right() {
            continue;
        }
        let on = i == s.tab;
        if on {
            ui.p.fill(q, 10.0, c.raised);
        }
        let name = text(&a.is.tabs[i].name);
        ui.center(name, q, 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let k = ui.spot(rect(q.x.max(r.x), q.y, q.right().min(r.right()) - q.x.max(r.x), q.h), name, 10.0, Act::AddonTab(a.id.clone(), i));
        k.role = Role::Radio(on);
    }
    ui.p.unclip();
}
/// Under what a picture of an item is kept.
pub fn picture_key(st: &State, i: &Item) -> Option<String> {
    (!i.picture.is_empty()).then(|| if i.picture.contains("://") { format!("{}{}|{}", crate::icons::NET, st.asked.id, i.picture) } else { format!("{}{}", crate::icons::BIG, i.picture) })
}
pub fn details(ui: &mut Ui, h: &Hit, i: &Item, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if let Some(key) = picture_key(st, i) {
        let alone = i.facts.is_empty() && i.text.is_empty();
        let pic = a.cut_top(if alone { a.h - 52.0 } else { (a.h * 0.46).min(230.0) });
        match st.icon(&key) {
            Some(b) => super::clips::framed(ui, &b, pic),
            None => ui.picture(&h.icon, pic.center(60.0, 60.0)),
        }
        a.cut_top(12.0);
    }
    let mut top = a.cut_top(22.0);
    let w = tag(ui, i, top);
    if w > 0.0 {
        top.cut_right(w + 8.0);
    }
    ui.text(&h.title, top, 14.5, 600, c.text);
    a.cut_top(8.0);
    for f in &i.facts {
        if f.name.is_empty() && f.value.is_empty() {
            a.cut_top(5.0);
            ui.p.fill(rect(a.x, a.y, a.w, 1.0), 0.0, c.line);
            a.cut_top(5.0);
            continue;
        }
        let high = if f.part.is_some() { 33.0 } else { 24.0 };
        if a.h < high {
            return;
        }
        let mut r = a.cut_top(high);
        if let Some(p) = f.part {
            let bar = r.cut_bottom(9.0);
            let bar = rect(bar.x, bar.y + 1.0, bar.w, 4.0);
            ui.p.fill(bar, 2.0, c.track);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * p).max(4.0), 4.0), 2.0, if p > 0.9 { c.bad } else { c.accent });
        }
        let name = text(&f.name);
        let w = ui.p.measure(name, 12.0, 400) + 12.0;
        ui.text(name, r.cut_left(w.min(r.w * 0.6)), 12.0, 400, c.dim);
        ui.right(text(&f.value), r, 12.0, 600, c.text);
    }
    if !i.text.is_empty() && a.h > 30.0 {
        if !i.facts.is_empty() {
            a.cut_top(8.0);
        }
        ui.p.clip(a);
        ui.p.text(&i.text, a, TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.text, wrap: true });
        ui.p.unclip();
    }
}
const FIELD: f32 = 62.0;
/// What is asked before something is done.
pub fn sheet(ui: &mut Ui, s: &Sheet, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = s.form.fields.len() as f32;
    let high = 58.0 + n * FIELD + if s.form.sure.is_empty() { 0.0 } else { 34.0 } + 50.0;
    let mut a = a.center(a.w.min(520.0), high.min(a.h));
    ui.center(text(&s.verb), a.cut_top(26.0), 17.0, 600, c.text);
    let over = a.cut_top(20.0);
    if s.title != text(&s.verb) {
        ui.center(&s.title, over, 12.5, 400, c.dim);
    }
    a.cut_top(12.0);
    if !s.form.sure.is_empty() {
        ui.center(text(&s.form.sure), a.cut_top(24.0), 13.5, 400, c.text);
        a.cut_top(10.0);
    }
    for (i, f) in s.form.fields.iter().enumerate() {
        if a.h < FIELD {
            break;
        }
        let id = Field::Form(i as u8);
        let mut r = a.cut_top(FIELD);
        r.cut_bottom(6.0);
        let name = text(&f.name);
        let title = if f.optional && f.options.is_empty() { format!("{name} ({})", tr("optional")) } else { name.to_string() };
        ui.text(&title, r.cut_top(20.0).inset(4.0, 0.0), 12.0, 600, c.dim);
        if f.options.is_empty() {
            ui.field(r, id, "", None, 13.5);
            if let Some(k) = ui.out.spots.iter_mut().rev().find(|k| matches!(k.act, Act::Field(f) if f == id)) {
                k.label = title;
            }
            continue;
        }
        let now = st.draft(id);
        let at = f.options.iter().position(|o| o.0 == now).unwrap_or(0);
        if st.field == Some(id) {
            ui.p.stroke(r.inset(-2.0, -2.0), 14.0, 1.5, c.accent);
        }
        let need: f32 = f.options.iter().map(|o| ui.p.measure(text(&o.1), 12.5, 600) + 24.0).fold(0.0, f32::max) * f.options.len() as f32;
        if need <= r.w {
            let items: Vec<_> = f.options.iter().enumerate().map(|(k, o)| (text(&o.1).to_string(), k == at, Act::FormPick(i as u8, o.0.clone()))).collect();
            ui.segments(r, &items);
            continue;
        }
        // Too many for one row: one after the other, or the next with the letter that is typed.
        ui.p.fill(r, 14.0, c.well);
        let near = |by: usize| Act::FormPick(i as u8, f.options[(at + by) % f.options.len()].0.clone());
        ui.icon_button(r.cut_left(36.0).center(30.0, 30.0), g::LEFT, tr("Back"), near(f.options.len() - 1));
        ui.icon_button(r.cut_right(36.0).center(30.0, 30.0), g::RIGHT, tr("Next"), near(1));
        ui.center(text(&f.options[at].1), r, 13.5, 600, c.text);
    }
    a.cut_top(8.0);
    let mut row = a.cut_top(36.0);
    let half = (row.w - 10.0) / 2.0;
    ui.button(row.cut_left(half), None, &format!("{}  (Esc)", tr("Cancel")), Kind::Normal, Act::AddonBack);
    row.cut_left(10.0);
    ui.button(row, None, &format!("{}  ↵", text(&s.verb)), Kind::Primary, Act::FormSend);
}
