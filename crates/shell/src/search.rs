//! What typing in Start finds.
use crate::addons;
use crate::state::*;
use crate::talk;
use crate::ui::g;
use smooth_core::config::Start;
use smooth_core::grab::Part;
use smooth_core::i18n::{text, tr};
use smooth_core::removal::Remove;
use smooth_core::{calc, quickadd, search};

/// Pages of Windows settings people look for, with words they might type.
const PAGES: &[(&str, &str, char)] = &[
    ("Display", "ms-settings:display", g::SCREEN),
    ("Sound", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "ms-settings:network", g::NETWORK),
    ("Wallpaper", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "ms-settings:personalization-colors", g::BRUSH),
    ("Installed apps", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "ms-settings:powersleep", g::POWER),
    ("Storage", "ms-settings:storagesense", g::DISK),
    ("Mouse", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Keyboard", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "ms-settings:printers", g::FILE),
    ("Accounts", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "windowsdefender:", g::SHIELD),
    ("Night light", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "ms-settings:taskbar", g::APPS),
    ("About this PC", "ms-settings:about", g::INFO),
];

fn hit(title: &str, sub: &str, icon: IconRef, kind: &str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, verb: tr("Open").into(), kind: kind.into(), more: vec![], score, key: String::new(), group: String::new(), item: None }
}
fn owned(more: Vec<(char, &'static str, Act)>) -> Vec<(char, String, Act)> {
    more.into_iter().map(|(g, l, a)| (g, l.into(), a)).collect()
}
/// The menu with everything that can be done with a result.
pub fn menu_of(h: &Hit, at: usize) -> Menu {
    match (&h.act, &h.icon) {
        (Act::Launch(id), _) => Menu::StartApp(id.clone()),
        (Act::Paste(id), _) => Menu::Stash(*id),
        (_, IconRef::File(p)) => Menu::File(p.clone()),
        _ => Menu::Hit(at),
    }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = owned(with_app(st, id).concat());
    h.key = format!("app:{id}");
    h
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let start = crate::views::start::pinned(st).iter().any(|p| p == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let bar = st.pins().iter().any(|p| p == id);
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(owned(with_app(st, id).concat())) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
pub fn file_hit(f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(&f.name, &dir, IconRef::File(f.path.clone()), if f.folder { tr("Folder") } else { tr("File") }, Act::Url(f.path.clone()), 60);
    h.more = owned(vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))]);
    h
}

/// The commands of Smooth, each with its English name, which is understood in every language.
fn commands(st: &State) -> Vec<(&'static str, Hit)> {
    let list: [(&'static str, char, Act); 15] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Share files", g::SHARE, Act::Open(What::Share)),
        ("Update programs", g::DOWNLOAD, Act::Open(What::Programs)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Weather", g::SUN, Act::Open(What::Weather)),
        ("Task Manager", g::SPEED, Act::Url("taskmgr.exe".into())),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
    ];
    let mut v: Vec<_> = list
        .into_iter()
        .filter(|c| c.0 != "Weather" || st.weather.is_some())
        .map(|(name, glyph, act)| {
            // What ends the work of the day does not move up to where Enter is quickly pressed.
            let ends = matches!(act, Act::Session(Session::SignOut | Session::Restart | Session::ShutDown));
            let mut h = hit(tr(name), smooth_core::APP, IconRef::Glyph(glyph), tr("Command"), act, 0);
            if !ends {
                h.key = format!("command:{name}");
            }
            (name, h)
        })
        .collect();
    v.insert(1, ("Keep awake", awake(st, None)));
    if st.cfg.ai.ask {
        for (name, act) in [("Ask the AI about the selected text", Act::Talk(Say::Selection)), ("Ask the AI", Act::Ask("? ".into()))] {
            let mut h = hit(tr(name), smooth_core::APP, IconRef::Glyph(g::BOLT), tr("Command"), act, 0);
            h.key = format!("command:{name}");
            v.insert(1, (name, h));
        }
    }
    v.extend(Part::ALL.into_iter().map(|(part, name)| {
        let mut h = hit(tr(name), "", IconRef::Glyph(g::WINDOW), tr("Window"), Act::Tile(part), 0);
        h.key = format!("window:{name}");
        (name, h)
    }));
    v
}
/// Keeping the computer awake: on or off, or for as long as somebody has typed.
fn awake(st: &State, secs: Option<i64>) -> Hit {
    use smooth_core::i18n::exact;
    let until = st.awake_until();
    let on = until.is_some();
    let title = secs.map_or(tr("Keep awake").to_string(), |s| format!("{} {}", tr("Keep awake"), exact(s)));
    let mut h = hit(&title, until.as_deref().unwrap_or(""), IconRef::Glyph(g::EYE), tr("Command"), if on && secs.is_none() { Act::Awake(None) } else { Act::Awake(Some(secs.unwrap_or(0))) }, 0);
    h.verb = tr(if on && secs.is_none() { "Off" } else { "On" }).into();
    h.key = "command:Keep awake".into();
    h.more = [1800, 3600, 2 * 3600, 4 * 3600, 8 * 3600].into_iter().map(|s| (g::TIMER, exact(s), Act::Awake(Some(s)))).collect();
    h
}
/// The words that lead to an add-on or to a page of one's own.
fn words(st: &State) -> Vec<(String, Hit)> {
    let addons = addons::on(st).map(|a| {
        let mut h = hit(&a.is.name, text(&a.is.about), IconRef::Glyph(addons::glyph(&a.is.glyph).unwrap_or(g::PUZZLE)), tr("Add-on"), Act::Ask(format!("{} ", a.is.word)), 0);
        h.key = format!("addon:{}", a.id);
        (a.is.word.clone(), h)
    });
    let links = st.cfg.search.links.iter().map(|l| {
        let act = smooth_core::addons::link(&l.url, "").map_or(Act::Ask(format!("{} ", l.word)), Act::Url);
        let mut h = hit(&l.word, &l.url, IconRef::Glyph(g::GLOBE), tr("Web"), act, 0);
        h.key = format!("link:{}", l.word);
        (l.word.clone(), h)
    });
    addons.chain(links).collect()
}
fn page_hit((name, url, glyph): &(&'static str, &'static str, char)) -> Hit {
    let mut h = hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), 0);
    h.key = format!("page:{url}");
    h
}
/// A folder in the editor that knows it.
fn project(st: &State, app: &str, f: &smooth_core::folders::Folder) -> Hit {
    let mut h = hit(&f.name, f.path.as_deref().unwrap_or(&f.uri), IconRef::App(app.into()), &st.app_name(app), Act::Folder(app.into(), f.args()), 0);
    if let Some(p) = &f.path {
        h.more = owned(vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone())), (g::COPY, tr("Copy the path"), Act::Copy(p.clone()))]);
    }
    h.key = format!("project:{app}:{}", f.uri);
    h
}
/// Something that was copied.
fn clip_hit(i: &smooth_core::stash::StashItem, score: i32) -> Hit {
    use crate::views::clips::{about, title};
    use smooth_core::stash::StashKind;
    let icon = match (&i.kind, i.face()) {
        // Not a file, which it would be taken for one of those from the disk.
        (_, Some(p)) => IconRef::App(format!("preview:{p}")),
        (StashKind::Files(f), _) => IconRef::App(f.first().cloned().unwrap_or_default()),
        _ => IconRef::Glyph(g::PASTE),
    };
    let mut h = hit(&title(i), &about(i), icon, tr("Clipboard"), Act::Paste(i.id), score);
    h.verb = tr("Paste").into();
    h.more = vec![(g::COPY, tr("Copy").into(), Act::StashCopy(i.id))];
    h
}
/// All that is remembered by a key, except apps, which are many.
fn known(st: &State) -> impl Iterator<Item = (String, Hit)> + '_ {
    let words = words(st).into_iter();
    let commands = commands(st).into_iter().map(|(n, h)| (n.to_string(), h));
    words
        .chain(lists(st).into_iter().map(|h| (h.title.clone(), h)))
        .chain(layouts(st).map(|h| (h.title.clone(), h)))
        .chain(commands)
        .chain(PAGES.iter().map(|p| (p.0.to_string(), page_hit(p))))
        .filter(|(_, h)| !h.key.is_empty())
}
/// What a shortcut stands for.
pub fn by_key(st: &State, key: &str) -> Option<Hit> {
    match key.split_once(':')? {
        ("app", id) => Some(app_hit(st, id, 0)),
        ("project", _) => st.projects.iter().map(|(app, f)| project(st, app, f)).find(|h| h.key == key),
        _ => known(st).map(|k| k.1).find(|h| h.key == key),
    }
}
/// What can get a shortcut, the best first.
pub fn assignable(st: &State, q: &str) -> Vec<Hit> {
    if q.is_empty() {
        return known(st).map(|k| k.1).collect();
    }
    let apps = st.apps.iter().filter_map(|a| Some(app_hit(st, &a.id, search::score(q, &a.name)?)));
    let rest = known(st).filter_map(|(name, h)| Some(Hit { score: search::score(q, &h.title).max(search::score(q, &name))?, ..h }));
    let mut v: Vec<Hit> = apps.chain(rest).collect();
    sort(&mut v);
    v
}
fn layouts(st: &State) -> impl Iterator<Item = Hit> + '_ {
    st.arrangements.iter().map(|a| {
        let mut h = hit(&a.name, tr("Put the windows back"), IconRef::Glyph(g::WINDOW), tr("Window layout"), Act::Arrange(a.name.clone()), 0);
        h.key = format!("layout:{}", a.name);
        h
    })
}
/// What the list shows before anything is typed.
fn home(st: &State) -> Vec<Hit> {
    let under = |group: &'static str, v: Vec<Hit>| v.into_iter().map(move |h| Hit { group: group.into(), ..h });
    let pinned = crate::views::start::pinned(st);
    let commands: Vec<Hit> = words(st).into_iter().map(|w| w.1).chain(layouts(st)).chain(commands(st).into_iter().map(|c| c.1)).collect();
    // The parts of the screen are many, and typed rather than looked for.
    let shown = commands.iter().filter(|c| !matches!(c.act, Act::Tile(_))).cloned().collect();
    let often = st.habits.best(smooth_platform::util::now()).into_iter().filter_map(|k| match k.strip_prefix("app:") {
        Some(id) => (st.app(id).is_some() && !pinned.iter().any(|p| p == id)).then(|| app_hit(st, id, 0)),
        None => commands.iter().find(|c| c.key == k).cloned().or_else(|| PAGES.iter().map(page_hit).find(|p| p.key == k)),
    });
    let often: Vec<Hit> = often.take(6).collect();
    let recent = if st.cfg.search.recent { &st.recent[..st.recent.len().min(5)] } else { &[] };
    let recent = recent.iter().map(|(name, path)| file_hit(&smooth_platform::files::Hit { name: name.clone(), path: path.clone(), folder: false })).collect();
    let apps = if st.cfg.search.all_apps { st.apps.iter().map(|a| app_hit(st, &a.id, 0)).collect() } else { vec![] };
    under(tr("Pinned"), pinned.iter().map(|id| app_hit(st, id, 0)).collect())
        .chain(under(tr("Often used"), often))
        .chain(under(tr("Recent"), recent))
        .chain(under(tr("Commands"), shown))
        .chain(under(tr("All apps"), apps))
        .collect()
}
/// Whether what is typed is looked for everywhere, and not meant for somebody in particular.
pub fn is_plain(st: &State, typed: &str) -> bool {
    addons::meant(st, typed).is_none() && talk::meant(st, typed).is_none()
}
/// What can be said to the AI now, or done with its answer.
fn talk(st: &State, typed: &str) -> Vec<Hit> {
    let t = &st.talk;
    let say = |title: &str, glyph: char, verb: &str, s: Say| Hit { verb: verb.into(), ..hit(title, "", IconRef::Glyph(glyph), "", Act::Talk(s), 0) };
    let more = |v: Vec<(char, &'static str, Say)>| v.into_iter().map(|(g, l, s)| (g, l.to_string(), Act::Talk(s))).collect::<Vec<_>>();
    let fresh = (g::ADD, tr("New conversation"), Say::New);
    let (paste, copy) = ((g::PASTE, tr("Paste"), Say::Paste), (g::COPY, tr("Copy"), Say::Copy));
    if t.busy {
        return vec![Hit { more: more(vec![fresh]), ..say(tr("Thinking…"), g::BOLT, tr("Stop"), Say::Stop) }];
    }
    if !typed.is_empty() {
        let others = if t.turns.is_empty() { vec![] } else { vec![fresh] };
        return vec![Hit { more: more(others), ..say(typed, g::BOLT, tr("Ask"), Say::Ask(typed.into())) }];
    }
    if let Some(a) = t.answer() {
        // Nobody's text is replaced by what only talks about it.
        let (first, second) = if t.replaces { (paste, copy) } else { (copy, paste) };
        return vec![Hit { more: more(vec![second, (g::RESTART, tr("Ask again"), Say::Again), fresh]), ..say(a, g::BOLT, first.1, first.2) }];
    }
    if t.wrong.is_some() {
        return vec![Hit { more: more(vec![fresh]), ..say(tr("Ask again"), g::RESTART, tr("Ask again"), Say::Again) }];
    }
    if t.about.is_empty() {
        return vec![];
    }
    let glyphs = [g::EDIT, g::CHECK, g::GLOBE, g::TEXT, g::FILE, g::INFO];
    glyphs.into_iter().enumerate().map(|(i, glyph)| say(talk::task_name(i), glyph, tr("Ask"), Say::Task(i))).collect()
}
/// The lists of add-ons: too many to be shown before anything is typed.
fn lists(st: &State) -> Vec<Hit> {
    let of = |a: &smooth_core::addons::Addon| {
        let (id, name, glyph) = (a.id.clone(), a.is.name.clone(), a.is.glyph.clone());
        let one = move |(i, t): (usize, &smooth_core::addons::Tab)| {
            let icon = IconRef::Glyph(addons::glyph(&t.glyph).or_else(|| addons::glyph(&glyph)).unwrap_or(g::PUZZLE));
            let mut h = hit(&format!("{name}: {}", text(&t.name)), "", icon, tr("Add-on"), Act::AddonTab(id.clone(), i), 0);
            h.key = format!("addon:{id}/{}", t.key);
            h
        };
        a.is.tabs.iter().enumerate().skip(1).map(one).collect::<Vec<_>>()
    };
    addons::on(st).flat_map(of).collect()
}
/// What an add-on has said, or what was last heard of it.
fn said(st: &State, a: &smooth_core::addons::Addon, rest: &str) -> Vec<Hit> {
    use smooth_core::addons::Deed;
    let page = st.asked.page_of(a);
    let whole = a.is.is_whole(&page);
    let picture = |name: &str| IconRef::Glyph(addons::glyph(name).or_else(|| addons::glyph(&a.is.glyph)).unwrap_or(g::PUZZLE));
    let items = match &st.asked.got {
        Some(r) if st.asked.id == a.id => r,
        _ => return vec![],
    };
    let items = match items {
        Ok(v) => v,
        Err(e) => {
            let mut h = hit(text(e), &a.is.name, IconRef::Glyph(g::INFO), tr("Add-on"), Act::AddonPage(Some(a.id.clone())), 0);
            h.verb = tr("Settings").into();
            return vec![h];
        }
    };
    let mut v = vec![];
    for i in items {
        let score = if whole && !rest.is_empty() {
            // What stands below the name counts as well, but less.
            let Some(s) = search::score(rest, &i.title).or_else(|| search::score(rest, &format!("{} {}", i.title, i.sub)).map(|s| s / 4)) else { continue };
            s
        } else {
            0
        };
        let title = if i.own { text(&i.title) } else { &i.title };
        let mut deeds = i.deeds.iter().map(|(name, d)| {
            let (glyph, usual, act) = match d {
                Deed::Open(u) => (if u.contains("://") { g::GLOBE } else { g::FOLDER }, tr("Open"), Act::Url(u.clone())),
                Deed::Copy(t) => (g::COPY, tr("Copy"), Act::Copy(t.clone())),
                Deed::Run(p, args) => (g::TERMINAL, tr("Open"), Act::Run(p.clone(), args.clone())),
                Deed::Again(w) => (g::BOLT, tr("Open"), Act::Again(a.id.clone(), w.clone())),
                Deed::Page(p) => (g::RIGHT, tr("Open"), Act::AddonGo(p.clone(), title.to_string())),
                Deed::Form(f) => (if f.sure.is_empty() { g::EDIT } else { g::STOP }, tr("Open"), Act::AddonForm(title.to_string(), name.clone(), std::rc::Rc::new(f.clone()))),
            };
            (addons::deed_glyph(name).unwrap_or(glyph), if name.is_empty() { usual.to_string() } else { text(name).to_string() }, act)
        });
        let first = deeds.next();
        let mut h = hit(title, &i.sub, picture(&i.glyph), "", Act::None, score);
        if let Some((_, verb, act)) = first {
            (h.verb, h.act) = (verb, act);
        }
        h.more = deeds.collect();
        // In the order of how well they fit, headings would only come again and again.
        if rest.is_empty() || !whole {
            h.group = text(&i.section).into();
        }
        h.item = Some(i.clone());
        if a.id == crate::things::ADDON && smooth_core::things::is_id(&i.watch) {
            let t = st.cfg.things.iter().find(|t| t.id == i.watch);
            let (show, tell) = (t.is_some_and(|t| t.show), t.is_some_and(|t| t.tell));
            h.more.push((g::CLOCK, tr(if show { "No longer at the clock" } else { "Show at the clock" }).into(), crate::things::change(&i.watch, &i.title, move |t| t.show = !show)));
            h.more.push((g::BELL, tr(if tell { "No longer tell me when it changes" } else { "Tell me when it changes" }).into(), crate::things::change(&i.watch, &i.title, move |t| t.tell = !tell)));
        }
        v.push(h);
    }
    if whole {
        v.sort_by_key(|h| -h.score);
    }
    v
}

/// So many copied things are enough; the clipboard has a list of its own.
const CLIPS: usize = 5;
/// Everything that can be answered at once. Files arrive later, from `file_hit`, and so does what add-ons say.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    if let Some(q) = talk::meant(st, query) {
        return talk(st, q);
    }
    if let Some((a, rest)) = addons::meant(st, query) {
        return said(st, a, rest);
    }
    let q = query.trim();
    if q.is_empty() {
        return if st.cfg.search.start == Start::List { home(st) } else { vec![] };
    }
    // “> ipconfig” is for the shell, in a window that stays.
    if let Some(line) = q.strip_prefix('>').map(str::trim) {
        if line.is_empty() {
            return vec![];
        }
        let shell = |keep: &[&str]| Act::Run(keep[0].into(), keep[1..].iter().map(|s| s.to_string()).chain([line.to_string()]).collect());
        let mut h = hit(line, "PowerShell", IconRef::Glyph(g::TERMINAL), tr("Command"), shell(&["powershell.exe", "-NoLogo", "-NoExit", "-Command"]), 1000);
        h.verb = tr("Run").into();
        h.more = vec![(g::COPY, tr("Copy").into(), Act::Copy(line.into()))];
        return vec![h];
    }
    let mut v = vec![];
    if let Some(x) = calc::eval(q, smooth_platform::util::decimal_comma()) {
        let s = calc::show(x);
        let mut h = hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.replace(' ', "")), 1000);
        h.verb = tr("Copy").into();
        v.push(h);
    }
    let first = q.split_whitespace().next().unwrap_or("").to_lowercase();
    let rest = q.split_once(char::is_whitespace).map_or("", |r| r.1.trim());
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
    }
    // “keep awake 2h”, or only “awake 2h”.
    let name = tr("Keep awake").to_lowercase();
    let low = q.to_lowercase();
    let long = [name.as_str(), "keep awake", "awake"].iter().find_map(|n| low.strip_prefix(n)?.strip_prefix(' ')).and_then(quickadd::duration);
    if let Some(s) = long {
        v.push(Hit { score: 985, ..awake(st, Some(s)) });
    }
    if let Some(l) = st.cfg.search.links.iter().find(|l| l.word == first && !rest.is_empty()) {
        if let Some(u) = smooth_core::addons::link(&l.url, rest) {
            v.push(hit(&format!("{}: {rest}", l.word), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 960));
        }
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&format!("{name}: {rest}"), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    let now = smooth_platform::util::now();
    let often = |h: &Hit| st.habits.boost(&h.key, now);
    for a in &st.apps {
        if let Some(s) = search::score(q, &a.name) {
            // Something already open or pinned is more likely to be meant.
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            let mut h = app_hit(st, &a.id, s + known);
            h.score += often(&h);
            v.push(h);
        }
    }
    let mut add = |mut h: Hit, s: Option<i32>, less: i32| {
        if let Some(s) = s {
            h.score = s - less + often(&h);
            v.push(h);
        }
    };
    for (word, h) in words(st) {
        // The word itself means nothing else.
        let s = if word == low { Some(1100) } else { search::score(q, &h.title).max(search::score(q, &word)) };
        add(h, s, 10);
    }
    for h in lists(st) {
        // "Lights" finds it as well as the name of the add-on does.
        let s = search::score(q, &h.title).max(h.title.split_once(": ").and_then(|t| search::score(q, t.1)));
        add(h, s, 25);
    }
    for (name, h) in commands(st) {
        let s = search::score(q, &h.title).max(search::score(q, name));
        add(h, s, 30);
    }
    for h in layouts(st) {
        let s = search::score(q, &h.title);
        add(h, s, 20);
    }
    // The same folder may be known to two editors, and somebody has only those that are installed.
    for (app, f) in st.projects.iter().filter(|(app, _)| st.app(app).is_some()) {
        let s = search::score(q, &f.name);
        add(project(st, app, f), s, 15);
    }
    for p in PAGES {
        let h = page_hit(p);
        let s = search::score(q, &h.title).max(search::score(q, p.0));
        add(h, s, 45);
    }
    if q.chars().count() >= 3 {
        for w in &st.wins {
            if let Some(s) = search::score(q, &w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
        // What was kept for good is there to be used again. The rest stands below the files. Codes stay where they are.
        use smooth_core::stash::StashKind;
        let found = st.stash.find(q, Default::default()).into_iter().filter_map(|id| st.stash.get(id)).filter(|i| !matches!(i.kind, StashKind::Code { .. }));
        for (n, i) in found.take(CLIPS).enumerate() {
            let strong = match &i.kind {
                StashKind::Text(t) if i.pinned => search::score(q, &t.chars().take(200).collect::<String>()).filter(|s| *s > 100).map(|s| s - 60),
                _ => None,
            };
            v.push(clip_hit(i, strong.unwrap_or(55 - n as i32)));
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &tr("Search with {}").replace("{}", e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(q)), 40));
    if st.cfg.ai.ask {
        let mut h = hit(q, tr("Ask the AI"), IconRef::Glyph(g::BOLT), "", Act::Talk(Say::Ask(q.into())), 39);
        h.verb = tr("Ask").into();
        v.push(h);
    }
    if q.chars().count() >= 2 {
        v.push(hit(q, tr("Search programs to install"), IconRef::Glyph(g::DOWNLOAD), "", Act::FindProgram(q.into()), 39));
        for a in addons::on(st) {
            let icon = IconRef::Glyph(addons::glyph(&a.is.glyph).unwrap_or(g::PUZZLE));
            v.push(hit(q, &tr("Search with {}").replace("{}", &a.is.name), icon, tr("Add-on"), Act::Ask(format!("{} {q}", a.is.word)), 38));
        }
    }
    sort(&mut v);
    v
}
pub fn sort(v: &mut [Hit]) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
}
/// Recompute search results after the app list changed, keeping file hits that arrived earlier.
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !v.is_empty() && !query.trim().is_empty() && is_plain(st, query) {
        v.extend(previous.iter().filter(|h| matches!(h.icon, IconRef::File(_))).cloned());
        sort(&mut v);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("таймер 10"), "Timer 10m");
        assert_eq!(first("таймер 1ч 30м"), "Timer 1h 30m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(vec!["notepad".into()]);
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| !h.more.iter().any(|m| matches!(m.2, Act::StartPin(..)))));
    }
    #[test]
    fn what_is_used_often_comes_first() {
        let mut st = state();
        assert_eq!(results(&st, "not")[0].title, "Notion");
        let now = smooth_platform::util::now();
        for _ in 0..3 {
            st.habits.add("app:notepad", now);
        }
        assert_eq!(results(&st, "not")[0].title, "Notepad");
        assert_eq!(results(&st, "notion")[0].title, "Notion");
        // It has a place of its own, too, unless it is pinned anyway.
        let groups = |st: &State| results(st, "").iter().filter(|h| h.title == "Notepad").map(|h| h.group.clone()).collect::<Vec<_>>();
        assert_eq!(groups(&st), ["Often used", "All apps"]);
        st.cfg.bar.start_pins = Some(vec!["notepad".into()]);
        assert_eq!(groups(&st), ["Pinned", "All apps"]);
        // Nobody wants to restart the computer by pressing Win and Enter.
        assert!(commands(&st).iter().filter(|c| matches!(c.1.act, Act::Session(Session::Restart | Session::ShutDown | Session::SignOut))).all(|c| c.1.key.is_empty()));
        st.cfg.search.start = Start::Tiles;
        assert!(results(&st, "").is_empty());
    }
    #[test]
    fn keeping_awake_and_parts_of_the_screen() {
        let mut st = state();
        let act = |st: &State, q: &str| results(st, q)[0].act.clone();
        assert!(matches!(act(&st, "keep awake"), Act::Awake(Some(0))));
        assert!(matches!(act(&st, "awake 2h"), Act::Awake(Some(7200))));
        st.awake = Some(None);
        assert!(matches!(act(&st, "keep awake"), Act::Awake(None)));
        assert!(matches!(act(&st, "left half"), Act::Tile(Part::Left)));
    }
    #[test]
    fn a_question_mark_asks_the_ai() {
        use smooth_core::talk::{Turn, Wrong};
        let mut st = state();
        let says = |st: &State, q: &str| results(st, q).into_iter().filter_map(|h| if let Act::Talk(s) = h.act { Some(s) } else { None }).collect::<Vec<_>>();
        assert!(says(&st, "? why").is_empty() && says(&st, "why").is_empty(), "not while it is off");
        st.cfg.ai.ask = true;
        assert_eq!(says(&st, "? why"), [Say::Ask("why".into())]);
        assert!(results(&st, "why not").iter().position(|h| matches!(h.act, Act::Talk(_))) > Some(0), "never in the way");
        assert!(results(&st, "?").is_empty() && !is_plain(&st, " ?x") && is_plain(&st, "x?"));
        // With a text there is something to choose from, and with an answer something to do.
        st.talk.about = "a text".into();
        assert_eq!(says(&st, "? ").len(), smooth_core::talk::TASKS.len());
        st.talk.turns = vec![Turn { title: "q".into(), asked: "q".into(), said: "a".into() }];
        assert_eq!(says(&st, "?"), [Say::Copy]);
        st.talk.replaces = true;
        assert_eq!(says(&st, "?"), [Say::Paste]);
        assert_eq!(says(&st, "? shorter"), [Say::Ask("shorter".into())]);
        st.talk.wrong = Some(Wrong::Slow);
        assert_eq!(says(&st, "?"), [Say::Again]);
        st.talk.busy = true;
        assert_eq!(says(&st, "? x"), [Say::Stop]);
    }
    #[test]
    fn a_word_asks_an_add_on() {
        use smooth_core::addons::{Addon, Deed, Item, Manifest};
        let mut st = state();
        st.addons = vec![Addon { id: "ssh".into(), is: Manifest { name: "SSH".into(), word: "ssh".into(), whole: true, ..Default::default() }, ..Default::default() }];
        assert!(!results(&st, "ssh").iter().any(|h| matches!(h.act, Act::Ask(_))), "not while it is off");
        st.cfg.addons.on = vec!["ssh".into()];
        assert!(matches!(&results(&st, "ssh")[0].act, Act::Ask(t) if t == "ssh "));
        assert!(results(&st, "ssh ").is_empty(), "it has not said anything yet");
        let item = |t: &str, s: &str| Item {
            title: t.into(),
            sub: s.into(),
            deeds: vec![("Connect".into(), Deed::Run("wt.exe".into(), vec!["ssh".into(), t.into()])), (String::new(), Deed::Copy(t.into()))],
            ..Default::default()
        };
        st.asked = Asked { id: "ssh".into(), got: Some(Ok([item("web01", "prod"), item("db01", "prod web"), item("mail", "")].map(std::rc::Rc::new).into())), ..Default::default() };
        let titles = |q: &str| results(&st, q).iter().map(|h| h.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles("ssh "), ["web01", "db01", "mail"]);
        assert_eq!(titles("SSH web"), ["web01", "db01"]);
        let h = &results(&st, "ssh mail")[0];
        assert!(h.verb == "Connect" && h.more.len() == 1 && matches!(&h.act, Act::Run(p, a) if p == "wt.exe" && a[1] == "mail"));
        assert!(results(&st, "backup").iter().any(|h| matches!(&h.act, Act::Ask(t) if t == "ssh backup")));
        st.asked.got = Some(Err("401".into()));
        assert!(matches!(&results(&st, "ssh ")[0].act, Act::AddonPage(Some(id)) if id == "ssh"));
    }
    #[test]
    fn folders_of_the_editor_and_commands_for_the_shell() {
        let mut st = state();
        let id = "Microsoft.VisualStudioCode";
        st.projects = smooth_core::folders::read(r#"{"entries":[{"folderUri":"file:///c%3A/a/leisten"}]}"#).into_iter().map(|f| (id.to_string(), f)).collect();
        let found = |st: &State| results(st, "leist").iter().any(|h| matches!(&h.act, Act::Folder(a, _) if a == id));
        assert!(!found(&st), "without the editor");
        st.apps.push(smooth_platform::apps::App { id: id.into(), name: "Visual Studio Code".into(), ..Default::default() });
        assert!(found(&st));
        let v = results(&st, "> echo \"a b\"");
        assert!(v.len() == 1 && matches!(&v[0].act, Act::Run(p, a) if p == "powershell.exe" && a.last().unwrap() == "echo \"a b\""));
        assert!(results(&st, ">").is_empty());
    }
    #[test]
    fn a_shortcut_finds_what_it_is_for() {
        let mut st = state();
        let found = |st: &State, q: &str| assignable(st, q).into_iter().next().unwrap();
        // Whatever can get one is found again by its key.
        for q in ["", "notepad", "left", "clipb", "bluetooth"] {
            for h in assignable(&st, q) {
                assert_eq!(by_key(&st, &h.key).map(|x| x.title), Some(h.title));
            }
        }
        assert_eq!((found(&st, "notepad").key, found(&st, "clipb").key), ("app:notepad".into(), "command:Clipboard".into()));
        assert!(!assignable(&st, "").iter().any(|h| matches!(h.act, Act::Session(Session::ShutDown))), "too easily pressed by accident");
        assert!(by_key(&st, "addon:gone").is_none() && by_key(&st, "").is_none());
        st.projects = smooth_core::folders::read(r#"{"entries":[{"folderUri":"file:///c%3A/a/leisten"}]}"#).into_iter().map(|f| ("x".to_string(), f)).collect();
        let key = project(&st, "x", &st.projects[0].1).key;
        assert!(by_key(&st, &key).is_some());
    }
    #[test]
    fn what_was_copied_is_found() {
        use smooth_core::stash::StashKind;
        let mut st = state();
        st.stash.push(StashKind::Text("the harbour office opens at eight".into()), 1, None);
        st.stash.push(StashKind::Image(r"C:\x\a.png".into()), 2, None);
        st.stash.push(StashKind::Code { code: "123456".into(), from: "harbour".into() }, 3, None);
        let clips = |q: &str| results(&st, q).iter().filter(|h| matches!(h.act, Act::Paste(_))).count();
        assert_eq!((clips("harbour"), clips("picture"), clips("ha"), clips("123456")), (1, 1, 0, 0));
        let h = results(&st, "harbour").into_iter().find(|h| matches!(h.act, Act::Paste(_))).unwrap();
        assert!(matches!(menu_of(&h, 0), Menu::Stash(_)));
    }
    #[test]
    fn a_page_of_ones_own() {
        let mut st = state();
        st.cfg.search.links = vec![smooth_core::config::Link { word: "wiki2".into(), url: "https://a/?q={query}".into() }];
        assert!(matches!(&results(&st, "wiki2 b c")[0].act, Act::Url(u) if u == "https://a/?q=b%20c"));
        assert!(matches!(&results(&st, "wiki2")[0].act, Act::Ask(t) if t == "wiki2 "));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut st = state();
        st.cfg.ai.ask = true;
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0.to_string()).chain(commands(&st).iter().map(|c| c.0.to_string())).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit(&smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false }));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
