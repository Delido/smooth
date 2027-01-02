//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::packages::Do;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// The last folders of an editor, above everything else: they are what its menu is opened for.
fn folders(st: &State, id: &str) -> Vec<Option<Item>> {
    let head = Item { glyph: QUESTION, label: tr("Recent").into(), act: Act::None, bad: false };
    let labels = smooth_core::folders::labels(&st.folders);
    let line = |(f, label): (&smooth_core::folders::Folder, String)| Some(Item { glyph: if f.workspace { g::CODE } else { g::FOLDER }, label, act: Act::Folder(id.into(), f.args()), bad: false });
    match st.folders.as_slice() {
        [] => vec![],
        all => std::iter::once(Some(head)).chain(all.iter().zip(labels).map(line)).chain([None]).collect(),
    }
}
/// To give something a shortcut, or another one.
fn shortcut(st: &State, key: &str) -> Option<Item> {
    let label = match smooth_core::combo::of(&st.cfg.keys, key) {
        Some(c) => format!("{}: {}", tr("Shortcut"), smooth_platform::keys::printed(c)),
        None => tr("Assign a shortcut…").into(),
    };
    Some(Item { glyph: g::KEYBOARD, label, act: Act::Shortcut(key.into()), bad: false })
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = folders(st, id);
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = folders(st, id);
            v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(shortcut(st, &format!("app:{id}")));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Hit(at) => {
            let Some(h) = st.results.get(*at) else { return vec![] };
            let mut v = vec![i(g::RIGHT, &h.verb, Act::Result(*at))];
            if !h.more.is_empty() {
                v.push(None);
            }
            v.extend(h.more.iter().map(|(glyph, label, act)| Some(Item { glyph: *glyph, label: label.clone(), act: act.clone(), bad: *glyph == g::DELETE })));
            if h.item.is_some() {
                v.extend([None, i(g::REFRESH, &format!("{}  (Ctrl+R)", tr("Refresh")), Act::AddonFresh)]);
            }
            if !h.key.is_empty() {
                v.extend([None, shortcut(st, &h.key)]);
            }
            v
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                i(g::WINDOW, tr("Window layouts"), Act::Open(What::Menu(Menu::Arrangements))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            // Its island is the better way there.
            if !st.cfg.bar.order.contains(&smooth_core::config::Island::Programs) {
                v.insert(v.len() - 4, i(g::PACKAGE, tr("Update programs"), Act::Open(What::Programs)));
            }
            v
        }
        Menu::Arrangements => {
            let mut v: Vec<_> = st.arrangements.iter().map(|a| i(g::WINDOW, &a.name, Act::Arrange(a.name.clone()))).collect();
            if !v.is_empty() {
                v.push(None);
            }
            v.push(i(g::ADD, tr("Save the windows as they are"), Act::Keep(None)));
            v.push(i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))));
            v
        }
        Menu::Arrangement(name) => vec![
            i(g::WINDOW, tr("Put the windows back"), Act::Arrange(name.clone())),
            i(g::REFRESH, tr("Replace with the windows as they are"), Act::Keep(Some(name.clone()))),
            None,
            bad(g::DELETE, tr("Delete"), Act::Forget(name.clone())),
        ],
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Package(p) => {
            let mut v = vec![];
            let there = Programs::same(&st.programs.installed, p).or_else(|| Programs::same(&st.programs.updates, p));
            match super::programs::choice(st, p) {
                Some((Do::Update, u)) => {
                    let key = u.key();
                    let ignored = st.cfg.packages.ignored.contains(&key);
                    v.push(i(g::DOWNLOAD, tr("Update"), Act::Packages(Do::Update, vec![u])));
                    let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| {
                        c.packages.ignored.retain(|k| *k != key);
                        if !ignored {
                            c.packages.ignored.push(key.clone());
                        }
                    }));
                    v.push(if ignored { i(g::BELL, tr("Show updates again"), act) } else { i(g::HIDE, tr("Ignore updates"), act) });
                }
                Some((what, x)) => v.push(i(g::DOWNLOAD, tr("Install"), Act::Packages(what, vec![x]))),
                None => {}
            }
            v.push(i(g::COPY, tr("Copy the name"), Act::Copy(p.id.clone())));
            if let Some(x) = there {
                v.extend([None, bad(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Unpack(x.clone()))))]);
            }
            v
        }
        Menu::Unpack(p) => {
            let first = Item { glyph: QUESTION, label: tr("Uninstall {}?").replace("{}", &p.name), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Packages(Do::Remove, vec![p.clone()])), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_editor_begins_with_its_folders() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let id = "Microsoft.VisualStudioCode";
        let first = |st: &State, m: Menu| items(st, 0, &m).into_iter().flatten().map(|i| i.label).next().unwrap();
        assert_eq!(first(&st, Menu::App(id.into())), "Open");
        st.folders = smooth_core::folders::read(r#"{"entries":[{"folderUri":"file:///c%3A/a/smooth"}]}"#);
        for m in [Menu::App(id.into()), Menu::StartApp(id.into())] {
            let v: Vec<_> = items(&st, 0, &m).into_iter().flatten().collect();
            assert_eq!((v[0].label.as_str(), v[1].label.as_str()), ("Recent", "smooth"));
            assert!(matches!(&v[1].act, Act::Folder(app, args) if app == id && args == "--folder-uri \"file:///c%3A/a/smooth\""));
        }
        assert_eq!(first(&st, Menu::Power), "Lock");
    }
}
