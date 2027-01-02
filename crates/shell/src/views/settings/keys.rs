//! Shortcuts of one's own: what has one, and what else could have one.
use super::*;
use smooth_core::combo::{self, No};

pub fn own(l: &mut List) {
    let st = l.ui.st;
    let q = st.draft(Field::Keys).trim();
    let mine: Vec<Hit> = st.cfg.keys.values().map(|k| crate::search::by_key(st, k).unwrap_or_else(|| gone(k))).collect();
    let others: Vec<Hit> = crate::search::assignable(st, q).into_iter().filter(|h| !st.cfg.keys.values().any(|k| *k == h.key)).take(if q.is_empty() { 6 } else { 12 }).collect();
    l.section(tr("Your shortcuts"));
    let new = st.recording.as_ref().filter(|r| !mine.iter().chain(&others).any(|h| h.key == **r)).and_then(|r| crate::search::by_key(st, r));
    for h in new.iter().chain(&mine) {
        line(l, h);
    }
    l.field(tr("Give something a shortcut"), tr("An app, a command, an add-on, a place for windows"), Field::Keys, tr("Search"));
    for h in &others {
        line(l, h);
    }
    l.note(tr("In Start too: Ctrl+K on a result. While a game has the screen, your shortcuts rest."));
}
/// Something that is no longer on this computer still has its shortcut, so that it can be taken away.
fn gone(key: &str) -> Hit {
    let name = key.split_once(':').map_or(key, |k| k.1);
    Hit {
        title: name.into(),
        sub: String::new(),
        icon: IconRef::Glyph(g::KEYBOARD),
        act: Act::None,
        verb: String::new(),
        kind: tr("Not on this computer").into(),
        more: vec![],
        score: 0,
        key: key.into(),
        group: String::new(),
        item: None,
    }
}

/// One thing with its shortcut, to be given, changed or taken away.
pub fn line(l: &mut List, h: &Hit) {
    let st = l.ui.st;
    let waits = st.recording.as_ref() == Some(&h.key);
    let has = combo::of(&st.cfg.keys, &h.key);
    let sub = match st.refused {
        _ if !waits => &h.kind,
        None => tr("Press the keys together; Esc cancels"),
        Some(No::Bare) => tr("Only together with Ctrl, Alt or the Windows key"),
        Some(No::Taken) => tr("Windows or other programs need that one"),
    };
    let label = match has {
        _ if waits => "…".to_string(),
        Some(c) => smooth_platform::keys::printed(c),
        None => tr("Assign").into(),
    };
    let w = (l.ui.p.measure(&label, 12.5, 600) + 28.0).max(64.0);
    let Some(r) = l.tile(&h.icon, &h.title, sub, w + 44.0 + ROW_PAD) else { return };
    let c = l.ui.c;
    let mut q = r.inset(ROW_PAD, 0.0);
    let x = q.cut_right(34.0);
    if has.is_some() && !waits {
        let k = h.key.clone();
        l.ui.icon_button(x.center(32.0, 32.0), g::CLOSE, tr("Remove"), Act::Set(Rc::new(move |c| combo::give(&mut c.keys, &k, None)))).detail = h.title.clone();
        q.cut_right(4.0);
    } else {
        q = rect(q.x, q.y, q.w + 34.0, q.h);
    }
    let b = q.cut_right(w).center(w, 32.0);
    if waits {
        l.ui.p.fill(b, 14.0, c.accent);
        l.ui.center(&label, b, 13.0, 600, c.on_accent);
        l.ui.spot(b, tr("Cancel"), 14.0, Act::Shortcut(h.key.clone()));
    } else {
        l.ui.button(b, None, &label, Kind::Normal, Act::Shortcut(h.key.clone())).detail = h.title.clone();
    }
}
