//! Add-ons: scripts that answer in the search. They are run when somebody asks them something, and never otherwise.
use crate::app::{App, Tick};
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::ui::g;
use crate::views::topic;
use smooth_core::addons::{self, Addon, Answer, Manifest, Question};
use smooth_core::edit::TextBox;
use smooth_core::i18n::{language_code, text, tr};
use smooth_platform::{secret, util};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

macro_rules! shipped {
    ($($id:literal),+) => {
        /// Those that come with Smooth: the folder, and the two files in it.
        const SHIPPED: &[(&str, &str, &str)] = &[$(($id, include_str!(concat!("../../../addons/", $id, "/addon.toml")), include_str!(concat!("../../../addons/", $id, "/main.ps1")))),+];
    };
}
shipped!("ssh", "github", "onedev", "homeassistant", "proxmox", "trace", "paperless", "bookstack", "jellyfin", "runasadmin");
const RUN: &str = include_str!("../../../addons/run.ps1");
/// Nobody waits longer than that.
const PATIENCE: Duration = Duration::from_secs(20);
/// More than this no list needs.
const MOST: u64 = 8 << 20;
pub const HOW_TO: &str = "https://github.com/Delido/smooth/blob/main/docs/ADDONS.md";

/// Where those of the user are.
pub fn folder() -> PathBuf {
    util::data_dir().join("addons")
}
fn shipped_folder() -> PathBuf {
    util::data_dir().join("addons-shipped")
}
fn write(path: &Path, text: &str) {
    if std::fs::read(path).ok().as_deref() != Some(text.as_bytes()) {
        let _ = smooth_core::store::write_atomic(path, text.as_bytes());
    }
}

/// Look which ones there are. A folder of the user takes the place of a shipped one with the same name.
pub fn look(link: &Link) {
    let link = link.clone();
    util::thread("add-ons", move || {
        let ours = shipped_folder();
        write(&ours.join("run.ps1"), RUN);
        for (id, about, main) in SHIPPED {
            write(&ours.join(id).join("addon.toml"), about);
            write(&ours.join(id).join("main.ps1"), main);
        }
        link.send(Msg::Addons(read(&folder()), SHIPPED.iter().filter_map(|s| one(&ours.join(s.0)).ok()).collect()));
    });
}
fn one(dir: &Path) -> Result<Addon, (String, String)> {
    let id = dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let about = smooth_core::store::read(&dir.join("addon.toml")).unwrap_or_default();
    match Manifest::parse(&about) {
        Ok(is) => Ok(Addon { id, dir: dir.to_string_lossy().into_owned(), is }),
        Err(e) => Err((id, e)),
    }
}
fn read(dir: &Path) -> Vec<Result<Addon, (String, String)>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.join("addon.toml").is_file()).collect();
    v.sort();
    v.iter().map(|p| one(p)).collect()
}
pub fn key(id: &str, setting: &str) -> String {
    format!("{id}.{setting}")
}
/// Whether something has to be filled in before it can work.
pub fn missing(st: &State, a: &Addon) -> bool {
    a.is.settings.iter().any(|s| !s.optional && !st.cfg.addons.values.contains_key(&key(&a.id, &s.key)))
}
/// The add-ons that are switched on.
pub fn on(st: &State) -> impl Iterator<Item = &Addon> {
    st.addons.iter().filter(|a| st.cfg.addons.on.contains(&a.id))
}
/// Whom the text in the search is for, and what is asked.
pub fn meant<'a>(st: &'a State, typed: &'a str) -> Option<(&'a Addon, &'a str)> {
    addons::meant(on(st), typed)
}

/// Whose pictures need which lines to be asked for, and where.
static PICTURES: Mutex<Option<(String, String, Vec<String>)>> = Mutex::new(None);

/// A picture an add-on has the address of. Slow.
pub fn picture(id: &str, url: &str) -> Option<Vec<u8>> {
    let lines = PICTURES.lock().unwrap().clone().filter(|(a, base, _)| a == id && url.starts_with(base.as_str())).map(|p| p.2).unwrap_or_default();
    let errand = addons::errand(url, &lines)?;
    Some(crate::talk::fetch(&["-f", "-m", "12", "--max-filesize", "8000000"], &errand)).filter(|b| !b.is_empty())
}
/// The search that is running, so that the next one can end it.
static RUNNING: Mutex<Option<Arc<Mutex<Child>>>> = Mutex::new(None);

fn command(a: &Addon) -> Command {
    let dir = Path::new(&a.dir);
    let mut c = match a.is.run.split_first() {
        None => {
            let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
            let mut c = Command::new(windows.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
            c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(shipped_folder().join("run.ps1")).arg("-Main").arg(dir.join("main.ps1"));
            c
        }
        Some((p, args)) => {
            let own = dir.join(p);
            let mut c = if own.is_file() { Command::new(own) } else { Command::new(p) };
            c.args(args);
            c
        }
    };
    c.current_dir(dir).env("PYTHONUTF8", "1");
    c
}
fn run(a: &Addon, question: &str, replaces: bool) -> Result<Answer, String> {
    let mut c = command(a);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    let (input, out, err) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let child = Arc::new(Mutex::new(child));
    if replaces {
        if let Some(old) = RUNNING.lock().unwrap().replace(child.clone()) {
            let _ = old.lock().unwrap().kill();
        }
    }
    if let Some(mut i) = input {
        // One that does not want to know hangs up.
        let _ = i.write_all(question.as_bytes());
    }
    fn all(r: Option<impl Read + Send + 'static>) -> std::sync::mpsc::Receiver<String> {
        let (tx, rx) = std::sync::mpsc::channel();
        util::thread("listen", move || {
            let mut v = vec![];
            let _ = r.map(|r| r.take(MOST).read_to_end(&mut v));
            let _ = tx.send(String::from_utf8_lossy(&v).into_owned());
        });
        rx
    }
    let (out, err) = (all(out), all(err));
    let said = out.recv_timeout(PATIENCE);
    {
        let mut c = child.lock().unwrap();
        if said.is_err() {
            let _ = c.kill();
        }
        let _ = c.wait();
    }
    let said = said.map_err(|_| tr("It takes too long to answer").to_string())?;
    addons::answer(&said).map_err(|e| {
        let e = if e.is_empty() { err.recv_timeout(Duration::from_millis(500)).ok().and_then(|e| e.lines().map(str::trim).find(|l| !l.is_empty()).map(String::from)).unwrap_or_default() } else { e };
        if e.is_empty() {
            tr("It gave no answer").into()
        } else {
            e
        }
    })
}

/// What is filled in for it, secrets still encrypted.
pub fn values(st: &State, a: &Addon) -> BTreeMap<String, String> {
    a.is.settings.iter().filter_map(|s| Some((s.key.clone(), st.cfg.addons.values.get(&key(&a.id, &s.key))?.clone()))).collect()
}
/// Waits for its answer.
pub fn answer_of(a: &Addon, values: BTreeMap<String, String>, to: &Question, replaces: bool) -> Result<Answer, String> {
    let hidden = |k: &str| a.is.settings.iter().any(|s| s.key == *k && s.secret);
    let values = values.into_iter().filter_map(|(k, v)| if hidden(&k) { secret::show(&v).map(|v| (k, v)) } else { Some((k, v)) }).collect();
    run(a, &addons::question(to, language_code(), &values), replaces)
}

impl App {
    /// What is typed is for an add-on: ask it.
    pub fn ask_addon(&mut self) {
        let typed = self.st.draft(Field::Search).to_string();
        let Some((a, rest)) = meant(&self.st, &typed).map(|(a, r)| (a.clone(), r.to_string())) else { return };
        if self.st.asked.id != a.id {
            self.st.asked = Asked { turn: self.st.asked.turn, ..Asked::default() };
        }
        let page = self.st.asked.page_of(&a);
        let query = if a.is.is_whole(&page) { String::new() } else { rest };
        let s = &self.st.asked;
        if s.id == a.id && s.fresh && s.query == query && s.page == page {
            return;
        }
        if s.id != a.id || s.page != page || s.got.is_none() {
            self.remembered(&a, &page, &query);
        }
        let s = &mut self.st.asked;
        s.turn += 1;
        (s.id, s.page, s.query, s.fresh, s.busy) = (a.id.clone(), page.clone(), query.clone(), true, true);
        let turn = s.turn;
        self.refresh_search();
        self.dirty |= topic::SEARCH;
        self.send_addon(a, Question { query, page, ..Question::default() }, true, move |r| Msg::Addon(Some(turn), r));
    }
    fn send_addon(&mut self, a: Addon, to: Question, replaces: bool, then: impl FnOnce(Result<Answer, String>) -> Msg + Send + 'static) {
        let values = values(&self.st, &a);
        let link = self.link.clone();
        util::thread("add-on", move || {
            link.send(then(answer_of(&a, values, &to, replaces)));
        });
    }
    /// Something of an add-on was chosen that its script does itself.
    pub fn addon_does(&mut self, id: &str, to: Question) {
        let a = on(&self.st).find(|a| a.id == id).cloned();
        if let Some(a) = a {
            self.st.asked.note = Some(None);
            self.dirty |= topic::SEARCH;
            self.send_addon(a, to, false, |r| Msg::Addon(None, r));
        }
    }
    /// Ask it for nothing in particular, only to see whether it answers.
    pub fn check_addon(&mut self, id: &str) {
        let Some(a) = self.st.addons.iter().find(|a| a.id == id).cloned() else { return };
        self.st.checked = Some((id.into(), None));
        self.dirty |= topic::VIEW;
        let id = id.to_string();
        let first = Question { page: a.is.tabs.first().map_or(String::new(), |t| t.key.clone()), ..Question::default() };
        self.send_addon(a, first, false, |r| Msg::AddonChecked(id, r.map(|a| a.items.len())));
    }
    pub fn addon_said(&mut self, turn: Option<u64>, r: Result<Answer, String>) {
        let Some(turn) = turn else {
            return self.addon_did(r.map(|a| text(&a.say).to_string()).map_err(|e| text(&e).to_string()));
        };
        let s = &mut self.st.asked;
        // Something else has been asked since then.
        if s.turn != turn {
            return;
        }
        if let Ok(a) = &r {
            *PICTURES.lock().unwrap() = a.pictures.clone().map(|(base, lines)| (s.id.clone(), base, lines));
        }
        (s.busy, s.got) = (false, Some(r.map(|a| a.items.into_iter().map(Rc::new).collect())));
        self.keep_list();
        // Somebody may have gone to a line already, and it may be somewhere else now.
        let chosen = self.st.results.get(self.st.selected).filter(|_| self.st.selected > 0).map(|h| (h.title.clone(), h.sub.clone()));
        self.refresh_search();
        if let Some((title, sub)) = chosen {
            let same = |exact: bool| self.st.results.iter().position(|h| h.title == title && (!exact || h.sub == sub));
            if let Some(i) = same(true).or_else(|| same(false)) {
                self.st.selected = i;
            }
        }
        self.dirty |= topic::SEARCH;
    }
    pub fn found_addons(&mut self, own: Vec<Result<Addon, (String, String)>>, shipped: Vec<Addon>) {
        let (mut all, mut broken) = (vec![], vec![]);
        for x in own {
            match x {
                Ok(a) => all.push(a),
                Err(e) => broken.push(e),
            }
        }
        let rest: Vec<Addon> = shipped.into_iter().filter(|s| !all.iter().any(|a: &Addon| a.id == s.id)).collect();
        // Fields go by the number of an add-on, so nothing may move while somebody types into one.
        all = [rest, all].concat();
        if (&all, &broken) != (&self.st.addons, &self.st.addons_broken) {
            self.set_field(None);
            (self.st.addons, self.st.addons_broken) = (all, broken);
            self.dirty |= topic::VIEW;
        }
        self.fill_addon_fields();
        self.refresh_search();
    }
    /// What the fields in the settings begin with. Secrets are not shown again.
    pub fn fill_addon_fields(&mut self) {
        for (i, a) in self.st.addons.iter().enumerate() {
            for (j, s) in a.is.settings.iter().enumerate().filter(|(_, s)| !s.secret) {
                let f = Field::Addon(i as u8, j as u8);
                if self.st.field != Some(f) {
                    let v = self.st.cfg.addons.values.get(&key(&a.id, &s.key)).map_or("", |s| s.as_str());
                    self.st.drafts.insert(f, TextBox::new(v));
                }
            }
        }
    }
    /// A field with a setting of an add-on was left.
    pub fn keep_addon_field(&mut self, f: Field, typed: String) {
        let (Field::Addon(i, j) | Field::Secret(i, j)) = f else { return };
        let Some((id, s)) = self.st.addons.get(i as usize).and_then(|a| Some((a.id.clone(), a.is.settings.get(j as usize)?.clone()))) else { return };
        let k = key(&id, &s.key);
        if !s.secret {
            return self.set(|c| {
                if typed.is_empty() {
                    c.addons.values.remove(&k);
                } else {
                    c.addons.values.insert(k, typed);
                }
            });
        }
        self.st.drafts.insert(f, TextBox::default());
        if typed.is_empty() {
            return;
        }
        match secret::hide(&typed) {
            Some(v) => self.set(|c| _ = c.addons.values.insert(k, v)),
            None => self.say(tr("That could not be saved"), ""),
        }
    }
    /// Asked when the search opens, so that what has changed since the last time is found.
    pub fn stale_addon(&mut self) {
        self.st.asked.fresh = false;
        self.st.asked.leave();
        self.cancel(Tick::Addon);
    }
}

/// For pictures: those that come with Smooth, and what one could say.
pub fn demo() -> Vec<Addon> {
    SHIPPED.iter().filter_map(|(id, about, _)| Some(Addon { id: id.to_string(), dir: String::new(), is: Manifest::parse(about).ok()? })).collect()
}
pub fn demo_hosts() -> Asked {
    use smooth_core::addons::{Deed, Item};
    let one = |t: &str, s: &str| Item {
        title: t.into(),
        sub: s.into(),
        glyph: "server".into(),
        deeds: vec![("Connect".into(), Deed::Copy(t.into())), ("Copy the command".into(), Deed::Copy(t.into()))],
        ..Item::default()
    };
    let all = vec![one("web01", "root@10.0.0.4 · Web server · Production"), one("db01", "postgres@10.0.0.5 · Database · Production"), one("backup", "root@10.0.0.9")];
    Asked { id: "ssh".into(), fresh: true, got: Some(Ok(all.into_iter().map(Rc::new).collect())), ..Asked::default() }
}

/// For pictures: a file, named by `SMOOTH_ANSWER`, with an add-on, its page and what its script said.
pub fn demo_answer(st: &mut State, sheet: bool) -> Option<()> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var_os("SMOOTH_ANSWER")?).ok()?).ok()?;
    st.addons = demo();
    let a = st.addons.iter().find(|a| v["addon"] == a.id.as_str())?.clone();
    st.cfg.addons.on = vec![a.id.clone()];
    let got = addons::answer(&v["answer"].to_string()).map(|a| a.items.into_iter().map(Rc::new).collect());
    st.asked = Asked { id: a.id.clone(), fresh: true, got: Some(got), tab: v["tab"].as_u64().unwrap_or(0) as usize, ..Asked::default() };
    st.asked.show_way(v["path"].as_str());
    let typed = format!("{} {}", a.is.word, v["typed"].as_str().unwrap_or(""));
    st.field = Some(Field::Search);
    st.results = crate::search::results(st, &typed);
    st.drafts.insert(Field::Search, TextBox::new(&typed));
    st.selected = v["selected"].as_u64().unwrap_or(0) as usize;
    if sheet {
        let h = st.results.get(st.selected)?;
        let acts = std::iter::once(&h.act).chain(h.more.iter().map(|m| &m.2));
        let n = v["deed"].as_u64().unwrap_or(0) as usize;
        let (title, verb, form) = acts.filter_map(|a| if let Act::AddonForm(t, v, f) = a { Some((t.clone(), v.clone(), f.clone())) } else { None }).nth(n)?;
        for (i, f) in form.fields.iter().enumerate() {
            st.drafts.insert(Field::Form(i as u8), TextBox::new(&f.value));
        }
        st.field = (!form.fields.is_empty()).then_some(Field::Form(0));
        st.asked.sheet = Some(crate::pages::Sheet::new(title, verb, form));
    }
    Some(())
}
/// What something is usually shown with, by its name.
pub fn deed_glyph(name: &str) -> Option<char> {
    Some(match name {
        "Delete" | "Remove" => g::DELETE,
        "Restart" | "Refresh" | "Run again" => g::RESTART,
        "Start now" | "Resume" | "Run" | "Go on" => g::PLAY,
        "Shut down" | "Off" | "On" => g::POWER,
        "Stop" | "Stop at once" => g::STOP,
        "Pause" | "Play or pause" => g::PAUSE,
        "Next" => g::NEXT,
        "Previous" => g::PREV,
        "Console" => g::TERMINAL,
        "Download" => g::DOWNLOAD,
        n if n.starts_with("New ") => g::ADD,
        _ => return None,
    })
}
/// The picture an add-on asks for: one of these words, or the number of a glyph in Segoe Fluent Icons.
pub fn glyph(name: &str) -> Option<char> {
    Some(match name {
        "terminal" => g::TERMINAL,
        "server" => g::COMPUTER,
        "code" => g::CODE,
        "file" => g::FILE,
        "folder" => g::FOLDER,
        "globe" => g::GLOBE,
        "link" => g::LINK,
        "person" => g::PERSON,
        "picture" => g::PICTURE,
        "todo" => g::TODO,
        "book" => g::BOOK,
        "ok" => g::CHECK,
        "bad" => g::CLOSE,
        "wait" => g::CLOCK,
        "key" => g::KEY,
        "bolt" => g::BOLT,
        // Glyphs have their own range.
        hex => char::from_u32(u32::from_str_radix(hex, 16).ok()?).filter(|c| ('\u{E700}'..='\u{F8FF}').contains(c))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn addon(dir: &str, run: &[&str]) -> Addon {
        Addon { id: "x".into(), dir: dir.into(), is: Manifest { run: run.iter().map(|s| s.to_string()).collect(), ..Default::default() } }
    }
    /// What others call something is not translated, and neither is what only looks like a word.
    const NAMES: [&str; 20] = [
        "In Progress",
        "Issue",
        "PullRequest",
        "Release",
        "BoxSet",
        "Episode",
        "Completed",
        "Transcode",
        "Desktop",
        "MyDocuments",
        "Float",
        "InterNetwork",
        "Jellyfin",
        "Smooth",
        "RanToCompletion",
        "Success",
        "TimeExceeded",
        "TtlExpired",
        "Up",
        "X-RAA-Token",
    ];
    /// The words of a script that are shown: they begin with a capital and are not all capitals.
    fn shown(main: &str) -> Vec<String> {
        let code = main.lines().filter(|l| !l.trim_start().starts_with('#') && !l.contains("Get-Command") && !l.contains("Get-ItemProperty"));
        // PowerShell writes an apostrophe within a text as two of them.
        let words = code.flat_map(|l| l.split('\'').skip(1).step_by(2));
        words
            .filter(|t| t.starts_with(|c: char| c.is_ascii_uppercase()) && t.chars().any(|c| c.is_ascii_lowercase()) && !t.contains(['=', '/', '$', '{']) && !NAMES.contains(t))
            .map(str::to_string)
            .collect()
    }
    #[test]
    fn the_shipped_ones_say_what_they_are() {
        for (id, about, main) in SHIPPED {
            let m = Manifest::parse(about).unwrap();
            assert!(glyph(&m.glyph).is_some() && main.contains("Item "), "{id}");
            // Everything that is shown is known in every language, unless it is a name.
            let names = m.settings.iter().map(|s| s.name.as_str()).chain([m.about.as_str()]);
            for t in names.chain(["Settings are missing", "The certificate has another fingerprint", "Issues", "Builds", "Releases", "Pull requests"]) {
                assert!(smooth_core::i18n::known(t), "{id}: {t}");
            }
            for w in m.tabs.iter().map(|t| t.name.clone()).chain(shown(main)) {
                assert!(smooth_core::i18n::known(&w), "{id}: {w}");
            }
        }
        assert!(RUN.is_ascii(), "PowerShell 5.1 would misread it");
        assert_eq!((glyph("E774"), glyph("41"), glyph("")), (Some('\u{E774}'), None, None));
    }
    #[test]
    fn a_program_is_asked_and_answers() {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        // `findstr` says what it is told, so the question comes back.
        let echo = addon(&dir, &["findstr", "."]);
        assert_eq!(run(&echo, "{\"say\":\"hé\"}", false).unwrap().say, "hé");
        assert_eq!(run(&echo, "{\"error\":\"no\"}", false), Err("no".into()));
        assert!(run(&addon(&dir, &["there-is-no-such-program"]), "", false).is_err());
        assert_eq!(run(&addon(&dir, &["cmd", "/c", "echo oops 1>&2"]), "", false), Err("oops".into()));
    }
}
