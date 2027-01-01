//! The add-ons: which there are, and a page for each of them.
use super::*;
use smooth_core::addons::{Addon, Setting};
use smooth_core::i18n::text;

fn picture(a: &Addon) -> IconRef {
    IconRef::Glyph(crate::addons::glyph(&a.is.glyph).unwrap_or(g::PUZZLE))
}
fn switch(a: &Addon, on: bool) -> Act {
    Act::Addon(a.id.clone(), !on)
}
/// A toggle of its own at the end of a card that does something else.
fn end_toggle(l: &mut List, r: Rect, a: &Addon, on: bool) {
    let r = rect(r.right() - 42.0 - 2.0 * ROW_PAD, r.y, 42.0 + 2.0 * ROW_PAD, r.h);
    l.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, &a.is.name, switch(a, on));
}

pub fn list(l: &mut List) {
    let st = l.ui.st;
    if let Some((i, a)) = st.addon_open.as_ref().and_then(|id| st.addons.iter().enumerate().find(|(_, a)| a.id == *id)) {
        return one(l, i, a);
    }
    l.note(tr("Scripts that answer in the search. Type the word of one and a space, and then what you are looking for. They only run while you ask them something."));
    l.a.cut_top(6.0);
    for a in &st.addons {
        let on = st.cfg.addons.on.contains(&a.id);
        let state = if !on {
            ""
        } else if crate::addons::missing(st, a) {
            tr("Settings are missing")
        } else {
            tr("Ready")
        };
        let w = l.ui.p.measure(state, 12.0, 600);
        let Some(r) = l.tile(&picture(a), &a.is.name, &format!("{} · {}", a.is.word, text(&a.is.about)), w + 76.0) else { continue };
        let c = l.ui.c;
        l.ui.right(state, rect(r.right() - 76.0 - w, r.y, w + 2.0, r.h), 12.0, 600, if state == tr("Ready") { c.dim } else { c.accent });
        l.ui.spot(r, &a.is.name, ROW_RADIUS, Act::AddonPage(Some(a.id.clone()))).detail = state.into();
        end_toggle(l, r, a, on);
    }
    for (id, why) in &st.addons_broken {
        l.button(id, &format!("{}: {why}", tr("Cannot be used")), tr("Open folder"), Act::Url(crate::addons::folder().join(id).to_string_lossy().into_owned()));
    }
    l.section(tr("Add-ons of your own"));
    l.button(tr("Folder for them"), tr("One folder for each, with an addon.toml and a script"), tr("Open folder"), Act::AddonFolder);
    l.button(tr("How to write one"), "", tr("Open"), Act::Url(crate::addons::HOW_TO.into()));
}

fn one(l: &mut List, i: usize, a: &Addon) {
    let st = l.ui.st;
    let on = st.cfg.addons.on.contains(&a.id);
    let mut r = l.a.cut_top(36.0);
    if !l.dry {
        let w = l.ui.p.measure(tr("All add-ons"), 13.0, 600) + 40.0;
        l.ui.button(r.cut_left(w).center(w, 32.0), Some(g::BACK), tr("All add-ons"), Kind::Quiet, Act::AddonPage(None));
    }
    if let Some(r) = l.tile(&picture(a), &a.is.name, text(&a.is.about), 76.0) {
        end_toggle(l, r, a, on);
    }
    l.note(&tr("Type “{}” and a space in the search, and then what you are looking for.").replace("{}", &a.is.word));
    if !a.is.settings.is_empty() {
        l.section(tr("Settings"));
    }
    for (j, s) in a.is.settings.iter().enumerate() {
        setting(l, a, s, (i as u8, j as u8));
    }
    if on {
        l.section(tr("Use it"));
        let sub = match st.checked.as_ref().filter(|x| x.0 == a.id).map(|x| &x.1) {
            None => tr("Asks it once, to see whether everything is right").to_string(),
            Some(None) => tr("Looking around…").to_string(),
            Some(Some(Ok(0))) => tr("It answers").to_string(),
            Some(Some(Ok(n))) => format!("{} · {}", tr("It answers"), plural(*n as u64, "item", "items")),
            Some(Some(Err(e))) => text(e).to_string(),
        };
        l.button(tr("Check it"), &sub, tr("Check"), Act::AddonCheck(a.id.clone()));
        l.button(tr("Try it"), &tr("Opens Start with “{}”").replace("{}", &a.is.word), tr("Open"), Act::Ask(format!("{} ", a.is.word)));
        if let Some(h) = crate::search::by_key(st, &format!("addon:{}", a.id)) {
            super::keys::line(l, &Hit { title: tr("Shortcut").into(), kind: tr("Opens it from anywhere").into(), icon: IconRef::Glyph(g::KEYBOARD), ..h });
        }
    }
    if on && a.id == crate::things::ADDON {
        things(l);
    }
    // Those that come with Smooth are written anew with every version.
    if std::path::Path::new(&a.dir).starts_with(crate::addons::folder()) {
        l.button(tr("Its folder"), "", tr("Open folder"), Act::Url(a.dir.clone()));
    }
}

/// What of Home Assistant is at the clock.
fn things(l: &mut List) {
    let st = l.ui.st;
    l.section(tr("At the clock"));
    l.note(tr("Type “ha” and a name in the search, press Ctrl+K on a device and choose whether its state stands at the clock, and whether you are told when it changes. Smooth then asks for it every 30 seconds."));
    for t in &st.cfg.things {
        let now = st.things.iter().find(|n| n.id == t.id).map_or(t.id.clone(), |n| n.words(smooth_core::i18n::decimal_comma()));
        let to = |show: bool, tell: bool| crate::things::change(&t.id, &t.name, move |t| (t.show, t.tell) = (show, tell));
        let ways = [("State", true, false), ("Message", false, true), ("Both", true, true), ("Off", false, false)];
        l.choose(&t.name, &now, &ways.map(|(n, show, tell)| (tr(n).to_string(), (t.show, t.tell) == (show, tell), to(show, tell))));
    }
}

/// A field as wide as the page: addresses and tokens are long.
fn setting(l: &mut List, a: &Addon, s: &Setting, at: (u8, u8)) {
    let r = l.a.cut_top(86.0).inset(0.0, 3.0);
    if l.dry {
        return;
    }
    let (st, c) = (l.ui.st, l.ui.c);
    l.ui.p.fill(r, ROW_RADIUS, c.card);
    let mut q = r.inset(ROW_PAD, 8.0);
    let mut top = q.cut_top(24.0);
    let key = crate::addons::key(&a.id, &s.key);
    let kept = s.secret && st.cfg.addons.values.contains_key(&key);
    if let Some(u) = link(st, a, s, at.0) {
        let name = tr("Where to get it");
        let w = l.ui.p.measure(name, 12.0, 600) + 16.0;
        let b = top.cut_right(w);
        l.ui.center(name, b, 12.0, 600, c.accent);
        l.ui.spot(b, name, 8.0, Act::Url(u));
    }
    let name = text(if s.name.is_empty() { &s.key } else { &s.name });
    let title = if s.optional { format!("{name} ({})", tr("optional")) } else { name.to_string() };
    l.ui.text(&title, top, 13.0, 400, c.text);
    q.cut_top(6.0);
    let mut line = q.cut_top(34.0);
    if kept {
        let gone = Act::Set(Rc::new(move |c: &mut Config| _ = c.addons.values.remove(&key)));
        l.ui.icon_button(line.cut_right(34.0).center(32.0, 32.0), g::DELETE, tr("Remove"), gone).tip = Some(tr("Remove").into());
        line.cut_right(6.0);
    }
    let f = if s.secret { Field::Secret(at.0, at.1) } else { Field::Addon(at.0, at.1) };
    l.ui.field(line, f, if kept { tr("Saved and encrypted. Type a new one to replace it") } else { &s.hint }, kept.then_some(g::LOCK), 13.0);
    if let Some(s) = l.ui.out.spots.last_mut() {
        s.detail = title;
    }
}
/// Where a token is made: an address in which `{server}` is what was typed next to it.
fn link(st: &State, a: &Addon, s: &Setting, i: u8) -> Option<String> {
    let mut u = s.link.clone();
    for (j, s) in a.is.settings.iter().enumerate().filter(|(_, s)| !s.secret) {
        u = u.replace(&format!("{{{}}}", s.key), st.draft(Field::Addon(i, j as u8)).trim().trim_end_matches('/'));
    }
    (u.starts_with("https://") || u.starts_with("http://")).then_some(u)
}
