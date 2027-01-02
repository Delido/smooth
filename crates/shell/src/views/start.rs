//! Start and search are one panel: typing turns the first into the second.
use crate::icons::BIG;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::config::Start;
use smooth_core::i18n::{text, tr};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;
/// The other look of it: one list, to be gone through by keyboard.
const LIST: (f32, f32) = (860.0, 540.0);
/// Next to it, while something is looked for: what the chosen result looks like.
const SIDE: f32 = 320.0;
const TOP: f32 = 58.0;
pub const FOOT: f32 = 46.0;
const ITEM: f32 = 42.0;
const HEAD: f32 = 32.0;
/// How far Page Down goes.
pub const PAGE: usize = 8;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

/// An answer needs room, so this always looks like the list.
fn talks(st: &State) -> bool {
    crate::talk::meant(st, st.draft(Field::Search)).is_some()
}
/// The lists of an add-on take each other's place.
pub fn list_key(st: &State) -> String {
    crate::addons::meant(st, st.draft(Field::Search)).map_or(String::new(), |(a, _)| format!("{}{}{}{:?}", a.id, st.asked.tab, st.asked.path.len(), st.asked.sheet.is_some()))
}
pub fn as_list(st: &State) -> bool {
    st.cfg.search.start == Start::List || talks(st) || crate::addons::meant(st, st.draft(Field::Search)).is_some()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if as_list(st) {
        // Always the same, so that nothing moves while typing.
        return (LIST.0.min(ctx.w - 24.0), LIST.1.min(ctx.h - 90.0));
    }
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let pins = pinned(st).len().div_ceil(COLS).clamp(1, 3) as f32;
    let recent = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = 30.0 + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    (640.0, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    if as_list(st) {
        return list(ui);
    }
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let list = 30.0
        + pinned(st).len().div_ceil(COLS).max(1) as f32 * TILE
        + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
        + if listed(st).is_empty() { 0.0 } else { 34.0 + listed(st).len().div_ceil(COLS) as f32 * TILE };
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in ways() {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn ways() -> [(char, &'static str, Act); 3] {
    [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ]
}

/// The headings and results from top to bottom.
fn lay(st: &State) -> (Vec<(Option<&str>, f32)>, f32) {
    let (mut y, mut group) = (0.0, "");
    let rows = st.results.iter().map(|h| {
        let head = (h.group != group && !h.group.is_empty()).then_some(h.group.as_str());
        group = &h.group;
        let at = y;
        y += ITEM + if head.is_some() { HEAD } else { 0.0 };
        (head, at)
    });
    let rows = rows.collect();
    (rows, y)
}
fn list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let mut top = a.cut_top(TOP).inset(16.0, 0.0);
    let inside = crate::addons::meant(st, st.draft(Field::Search));
    let addon = inside.map(|x| x.0);
    let talks = talks(st);
    let left = top.cut_left(26.0);
    if addon.is_some() || talks {
        ui.icon_button(left.center(30.0, 30.0).offset(-2.0, 0.0), g::BACK, tr("Back"), if addon.is_some() { Act::AddonBack } else { Act::Ask(String::new()) });
    } else {
        ui.p.icon(g::SEARCH, left, 17.0, c.dim);
    }
    top.cut_left(8.0);
    let hint = tr("Search apps, files and the web");
    let s = ui.spot(top, hint, 0.0, Act::Field(Field::Search));
    s.role = Role::Field;
    s.glow = None;
    ui.edit(top, Field::Search, hint, 17.0);
    if let Some((a, "")) = inside {
        // What is going to be searched, for as long as nothing is.
        let list = st.asked.path.last().map(|p| p.title.as_str()).or(a.is.tabs.get(st.asked.tab).filter(|_| st.asked.tab > 0).map(|t| text(&t.name)));
        top.cut_left(ui.p.measure(st.draft(Field::Search), 17.0, 400) + 8.0);
        ui.text(&tr("Search in {}").replace("{}", list.unwrap_or(&a.is.name)), top, 15.0, 400, c.faint);
    }
    ui.p.fill(rect(a.x, a.y, a.w, 1.0), 0.0, c.line);
    let mut foot = a.cut_bottom(FOOT);
    ui.p.fill(rect(foot.x, foot.y, foot.w, 1.0), 0.0, c.line);
    foot = foot.inset(12.0, 0.0);
    let sheet = addon.and(st.asked.sheet.as_ref());
    if let Some(x) = addon.filter(|x| sheet.is_none() && (!st.asked.path.is_empty() || x.is.tabs.len() > 1)) {
        let r = a.cut_top(super::addon::STRIP).inset(12.0, 0.0);
        super::addon::strip(ui, x, r);
        a.y -= 4.0;
        a.h += 4.0;
    }
    let mut a = a.inset(8.0, 6.0);
    if let Some(s) = sheet {
        super::addon::sheet(ui, s, a);
    }
    if let Some(h) = st.results.get(st.selected).filter(|_| sheet.is_none() && looks(st)) {
        let side = a.cut_right(SIDE.min(a.w * 0.42)).inset(2.0, 4.0);
        a.cut_right(8.0);
        ui.card(side);
        closer(ui, h, side.inset(14.0, 14.0));
    }
    let busy = addon.is_some_and(|a| st.asked.id != a.id || st.asked.busy);
    if talks && st.talk.turns.is_empty() && !st.talk.about.is_empty() {
        let side = a.cut_right(SIDE.min(a.w * 0.42)).inset(2.0, 4.0);
        a.cut_right(8.0);
        ui.card(side);
        let mut q = side.inset(14.0, 14.0);
        ui.text(tr("Selected text"), q.cut_top(20.0), 12.0, 600, c.dim);
        q.cut_top(4.0);
        beginning(ui, &st.talk.about, q);
    }
    if sheet.is_some() {
    } else if talks && !st.talk.turns.is_empty() {
        let w = a.w;
        ui.out.body = Some((a, conversation(ui, rect(a.x, a.y, w, 0.0), false)));
    } else if talks && st.results.is_empty() {
        ui.empty(a, g::BOLT, tr("Ask the AI"), tr("Type a question and press Enter"));
    } else if st.results.is_empty() {
        let (title, sub) = (if busy { tr("Looking around…") } else { tr("Nothing found") }, addon.map_or("", |a| a.is.name.as_str()));
        ui.empty(a, g::SEARCH, title, sub);
    } else {
        ui.out.body = Some((a, lay(st).1));
    }

    for (gl, l, act) in ways() {
        ui.icon_button(foot.cut_left(36.0).center(32.0, 32.0), gl, l, act).tip = Some(l.into());
    }
    foot.cut_left(10.0);
    if let Some(note) = addon.and(st.asked.note.as_ref()) {
        let r = foot.cut_left(foot.w * 0.45);
        match note {
            None => ui.text(tr("Working…"), r, 12.5, 600, c.dim),
            Some((t, good)) => ui.text(t, r, 12.5, 600, if *good { c.good } else { c.bad }),
        }
    }
    let Some(h) = st.results.get(st.selected).filter(|_| sheet.is_none()) else { return };
    let mut button = |label: &str, keys: &str, strong: bool, act: Act| {
        // The arrow is drawn small by the typeface.
        let size = if strong { 17.0 } else { 11.0 };
        let (w, k) = (ui.p.measure(label, 12.5, 600), ui.p.measure(keys, size, 600) + 12.0);
        let r = foot.cut_right(w + k + 28.0);
        let mut q = r.center(r.w, 32.0);
        ui.spot(q, label, 10.0, act);
        q.cut_left(10.0);
        ui.text(label, q.cut_left(w + 8.0), 12.5, 600, if strong { c.text } else { c.dim });
        let k = q.cut_left(k).center(k, 20.0);
        ui.p.fill(k, 6.0, c.track);
        ui.center(keys, k, size, 600, c.dim);
        foot.cut_right(4.0);
    };
    button(tr("Actions"), "Ctrl K", false, Act::Open(What::Menu(crate::search::menu_of(h, st.selected))));
    if !matches!(h.act, Act::None) {
        button(&h.verb, "↵", true, Act::Result(st.selected));
    }
    if talks {
        ui.text(if st.talk.from.is_empty() { tr("AI") } else { &st.talk.from }, foot, 12.5, 400, c.faint);
    }
    if let Some(a) = addon.filter(|_| st.asked.note.is_none()) {
        ui.text(if busy { tr("Looking around…") } else { &a.is.name }, foot, 12.5, 400, c.faint);
    }
}
/// Whether there is a closer look at the results. The whole time while typing, so that nothing jumps; for what add-ons
/// say, if they say more than lines.
fn looks(st: &State) -> bool {
    let q = st.draft(Field::Search);
    searching(st) && !q.trim_start().starts_with('>') && (crate::search::is_plain(st, q) || st.results.iter().any(|h| h.item.as_ref().is_some_and(|i| i.has_more())))
}
fn beginning(ui: &mut Ui, t: &str, a: Rect) {
    let t: String = t.chars().take(1800).collect();
    ui.p.clip(a);
    ui.p.text(&t, a.inset(3.0, 2.0), TextStyle { size: 12.0, weight: 400, align: Align::Left, color: ui.c.text, wrap: true });
    ui.p.unclip();
}
/// Questions and answers, the last ones at the top: that is where one looks, and where it stays while the answer grows.
/// Returns how high it is.
fn conversation(ui: &mut Ui, a: Rect, draw: bool) -> f32 {
    let (st, c) = (ui.st, ui.c);
    let (x, w) = (a.x + 10.0, a.w - 20.0);
    let mut y = a.y + 6.0;
    let mut put = |t: &str, size: f32, weight: u16, color: Color, gap: f32| {
        let h = ui.p.shared().measure(t, size, weight, Some(w)).1.ceil() + 1.0;
        let r = rect(x, y, w, h);
        if draw && ui.p.sees(r) {
            ui.p.text(t, r, TextStyle { size, weight, align: Align::Left, color, wrap: true });
        }
        y += h + gap;
    };
    for (i, t) in st.talk.turns.iter().rev().enumerate() {
        put(&t.title, 12.5, 600, if i == 0 { c.accent } else { c.dim }, 6.0);
        match &st.talk.wrong {
            Some(e) if i == 0 => put(&crate::talk::what_is_wrong(e), 14.0, 400, c.bad, 20.0),
            _ if t.said.is_empty() => put(tr("Thinking…"), 14.0, 400, c.faint, 20.0),
            _ => put(t.said.trim_start(), 14.0, 400, if i == 0 { c.text } else { c.dim }, 20.0),
        }
    }
    if !st.talk.about.is_empty() {
        let t: String = st.talk.about.chars().take(600).collect();
        put(tr("Selected text"), 12.0, 600, c.faint, 4.0);
        put(&t, 12.0, 400, c.faint, 6.0);
    }
    y - a.y
}
fn closer(ui: &mut Ui, h: &Hit, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if let Some(i) = &h.item {
        return super::addon::details(ui, h, i, a);
    }
    match (&h.act, &h.icon) {
        (Act::Paste(id), _) => {
            if let Some(i) = st.stash.get(*id) {
                super::clips::look(ui, i, a);
            }
        }
        (_, IconRef::File(p)) => file(ui, h, p, a),
        _ => {
            let mut a = a.center(a.w, 158.0);
            ui.picture(&h.icon, a.cut_top(80.0).center(72.0, 72.0));
            a.cut_top(14.0);
            ui.center(&h.title, a.cut_top(24.0), 16.0, 600, c.text);
            for s in [&h.sub, &h.kind].into_iter().filter(|s| !s.is_empty()) {
                ui.center(s, a.cut_top(20.0), 12.0, 400, c.dim);
            }
        }
    }
}
/// What is in a file or folder, as far as that can be told at a glance.
fn file(ui: &mut Ui, h: &Hit, path: &str, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let peek = st.peek(path);
    let mut facts = vec![];
    if let Some(p) = &peek {
        if let Some(v) = &p.inside {
            facts.push(if v.len() >= smooth_platform::peek::NAMES { format!("{}+", v.len()) } else { smooth_core::i18n::plural(v.len() as u64, "item", "items") });
        } else {
            // Nothing is said to be empty that is not.
            facts.push(bytes(if p.bytes > 0 { p.bytes.max(1024) } else { 0 }));
        }
        if p.changed > 0 {
            facts.push(when(st, p.changed));
        }
    }
    ui.center(&facts.join(" · "), a.cut_bottom(18.0), 11.5, 400, c.dim);
    ui.center(&h.sub, a.cut_bottom(18.0), 11.5, 400, c.faint);
    ui.center(&h.title, a.cut_bottom(22.0), 14.0, 600, c.text);
    a.cut_bottom(8.0);
    // Until it has been looked into, nobody knows whether it is here at all.
    let Some(p) = peek else { return };
    if let Some(v) = &p.inside {
        for (name, dir) in v {
            if a.h < 26.0 {
                break;
            }
            let mut r = a.cut_top(26.0);
            ui.p.icon(if *dir { g::FOLDER } else { g::FILE }, r.cut_left(20.0), 13.0, if *dir { c.accent } else { c.dim });
            r.cut_left(8.0);
            ui.text(name, r, 12.5, 400, c.text);
        }
        return;
    }
    if let Some(t) = &p.text {
        return beginning(ui, t, a);
    }
    // A large one that is still in the cloud would have to be fetched first.
    let large = (smooth_platform::peek::is_picture(path) && !p.away).then(|| st.icon(&format!("{BIG}{path}"))).flatten();
    match large.or_else(|| st.icon(&format!("preview:{path}"))) {
        Some(b) if smooth_platform::peek::is_picture(path) => super::clips::framed(ui, &b, a),
        Some(b) => ui.p.image_fit(&b, a.center(a.w.min(240.0), a.h.min(240.0)), 1.0),
        None => ui.p.icon(g::FILE, a, 34.0, c.faint),
    }
}
/// How long ago, or the day if that is long ago. `utc` in seconds.
fn when(st: &State, utc: i64) -> String {
    let now = super::bar::utc(st);
    if now - utc < 7 * 86400 {
        return super::home::ago(st, utc);
    }
    let form = smooth_core::config::General { date: smooth_core::config::DateShows::Numbers, weekday: false, year: true, ..Default::default() };
    smooth_core::i18n::bar_date(smooth_core::date::Date::of(utc + st.now - now), &form)
}
fn list_body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    if talks(st) && !st.talk.turns.is_empty() {
        conversation(ui, a, true);
        return;
    }
    for (i, (h, (head, y))) in st.results.iter().zip(lay(st).0).enumerate() {
        let mut y = a.y + y;
        if let Some(head) = head {
            ui.text(head, rect(a.x + 10.0, y + 2.0, a.w - 20.0, HEAD - 2.0), 12.0, 600, c.dim);
            y += HEAD;
        }
        let q = rect(a.x, y, a.w, ITEM).inset(0.0, 1.0);
        if i == st.selected {
            ui.out.ring = Some((q, 11.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 11.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = Act::Open(What::Menu(crate::search::menu_of(h, i)));
        if !ui.p.sees(q) {
            continue;
        }
        let mut r = q.inset(10.0, 0.0);
        let pic = r.cut_left(26.0);
        let own = h.item.as_ref().and_then(|i| super::addon::picture_key(st, i)).and_then(|k| st.icon(&k));
        match own {
            Some(b) => {
                let (w, h) = (b.w as f32, b.h as f32);
                let k = (28.0 / w).min(32.0 / h);
                ui.p.image(&b, pic.center(w * k, h * k), 4.0, 1.0);
            }
            None => ui.picture(&h.icon, pic.center(24.0, 24.0)),
        }
        r.cut_left(12.0);
        if let Some(i) = &h.item {
            let w = super::addon::tag(ui, i, r);
            r.cut_right(if w > 0.0 { w + 10.0 } else { 0.0 });
        }
        if !h.kind.is_empty() {
            let w = ui.p.measure(&h.kind, 12.0, 400) + 4.0;
            ui.right(&h.kind, r.cut_right(w), 12.0, 400, c.faint);
            r.cut_right(12.0);
        }
        if let Some(k) = smooth_core::combo::of(&st.cfg.keys, &h.key).filter(|_| !h.key.is_empty()) {
            let k = smooth_platform::keys::printed(k);
            let w = ui.p.measure(&k, 11.0, 600) + 14.0;
            let k_at = r.cut_right(w).center(w, 20.0);
            ui.p.fill(k_at, 6.0, c.track);
            ui.center(&k, k_at, 11.0, 600, c.dim);
            r.cut_right(10.0);
        }
        let w = (ui.p.measure(&h.title, 13.5, 600) + 2.0).min(r.w * if h.sub.is_empty() { 1.0 } else { 0.7 });
        ui.text(&h.title, r.cut_left(w), 13.5, 600, c.text);
        r.cut_left(10.0);
        if !h.sub.is_empty() && r.w > 30.0 {
            ui.text(&h.sub, r, 12.5, 400, c.dim);
        }
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    if as_list(st) {
        return list_body(ui);
    }
    let mut a = ui.p.area();
    ui.text(tr("Pinned"), a.cut_top(30.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    let pins = pinned(st);
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id);
        }
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in listed(st).chunks(COLS) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, &app.id);
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = Act::Open(What::Menu(crate::search::menu_of(h, i)));
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(&h.kind, 11.5, 400) + 4.0;
        ui.right(&h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { &h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, &h.verb, Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
