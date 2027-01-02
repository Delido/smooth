//! Asking Claude or Ollama from the search, and about what is selected in another window.
use crate::app::{App, Tick};
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::addons::Addon;
use smooth_core::config::{Ai, Answers};
use smooth_core::date::{clock, Date};
use smooth_core::i18n::{language_code, tr};
use smooth_core::stash::StashKind;
use smooth_core::talk::{self, Heard, Local, Tool, Turn, Wrong, MOST, TASKS};
use smooth_platform::{clipboard, keys, secret, util, wins};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// When nothing more has come for so long, nothing will.
const PATIENCE: u64 = 90_000;
/// Ollama first has to get a large model from the disk.
const MORE_PATIENCE: u64 = 240_000;
/// After so many seconds a conversation is over, and the next question begins another one.
const OVER: i64 = 300;

/// On the way to what is selected in another window.
pub struct Fetching {
    from: isize,
    since: Instant,
    /// The keys to copy it were pressed: the state of the clipboard before, and when.
    asked: Option<(u32, Instant)>,
}
/// The one that is answering, with the number of its question.
static ANSWERING: Mutex<Option<(u64, Child)>> = Mutex::new(None);
/// The question that is waited for. Whoever works on another one can stop.
static WANTED: AtomicU64 = AtomicU64::new(0);

/// Where Claude Code is: on the path, or where its installer puts it.
pub fn program() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(r".local\bin"));
    let all: Vec<PathBuf> = home.into_iter().chain(std::env::split_paths(&path)).filter(|d| d.is_absolute()).collect();
    ["claude.exe", "claude.cmd"].iter().find_map(|name| all.iter().map(|d| d.join(name)).find(|p| p.is_file()))
}
/// What is asked, if the text in the search is for Claude.
pub fn meant<'a>(st: &State, typed: &'a str) -> Option<&'a str> {
    typed.trim_start().strip_prefix('?').filter(|_| st.cfg.ai.ask).map(str::trim)
}
/// The names of the tasks, here so that each is known in every language.
pub fn task_name(i: usize) -> &'static str {
    [tr("Improve the writing"), tr("Correct mistakes"), tr("Translate"), tr("Shorten"), tr("Summarise"), tr("Explain")][i]
}
pub fn what_is_wrong(w: &Wrong) -> String {
    match w {
        Wrong::Missing => tr("Claude Code is not on this PC").into(),
        Wrong::SignedOut => tr("Claude Code is not signed in. Start “claude” in a terminal once").into(),
        Wrong::NoOllama => tr("Ollama does not answer").into(),
        Wrong::Key => tr("The server wants an API key, or this one is not valid").into(),
        Wrong::NoModel => tr("Ollama has no model yet").into(),
        Wrong::Slow => tr("It takes too long to answer").into(),
        Wrong::Said(s) if s.is_empty() => tr("It gave no answer").into(),
        Wrong::Said(s) => s.clone(),
    }
}

fn stop() {
    if let Some((_, mut c)) = ANSWERING.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}
/// What is asked, with all that belongs to it.
struct Question {
    turn: u64,
    /// The time in words.
    now: String,
    look: Look,
    ai: Ai,
    about: String,
    before: Vec<Turn>,
    ask: String,
}
/// Where Ollama may look.
#[derive(Default)]
struct Look {
    agenda: Option<String>,
    addons: Vec<(Addon, BTreeMap<String, String>)>,
}
/// So often it may look before it has to answer, and so much is read to it each time.
const LOOKS: usize = 4;
const LINES: usize = 25;
const AGENDA: &str = "agenda";
impl Look {
    fn of(st: &State) -> Look {
        if !st.cfg.ai.looks || st.cfg.ai.by == Answers::Claude {
            return Look::default();
        }
        let ready = crate::addons::on(st).filter(|a| !crate::addons::missing(st, a));
        Look { agenda: Some(agenda(st)), addons: ready.map(|a| (a.clone(), crate::addons::values(st, a))).collect() }
    }
    fn tools(&self) -> Vec<Tool> {
        let agenda = self.agenda.iter().map(|_| Tool { name: AGENDA.into(), about: "The appointments of the next two weeks and the open to-dos of the user".into(), words: false });
        let addons = self.addons.iter().map(|(a, _)| Tool { name: talk::tool_name(&a.id), about: format!("Searches in {}. {}", a.is.name, a.is.about), words: true });
        agenda.chain(addons).collect()
    }
    /// What is there, and what the one is called who knew it. Nothing is ever done, whatever could be.
    fn up(&self, name: &str, words: &str) -> (String, String) {
        if let Some(a) = self.agenda.as_ref().filter(|_| name == AGENDA) {
            return (tr("Calendar").into(), a.clone());
        }
        let Some((a, values)) = self.addons.iter().find(|(a, _)| talk::tool_name(&a.id) == name) else { return (String::new(), "There is no such tool.".into()) };
        let page = a.is.tabs.first().map_or(String::new(), |t| t.key.clone());
        let whole = a.is.is_whole(&page);
        let asked = if whole { "" } else { words };
        let text = match crate::addons::answer_of(a, values.clone(), &smooth_core::addons::Question { query: asked.into(), page, ..Default::default() }, false) {
            Err(e) => format!("It did not work: {e}"),
            Ok(r) => {
                let fits = |t: &str| smooth_core::search::score(words, t).is_some();
                let mut v: Vec<String> = r.items.iter().map(|i| i.line()).collect();
                // Words that are nowhere were the wrong ones. Then it gets to see what there is.
                if whole && v.iter().any(|t| fits(t)) {
                    v.retain(|t| fits(t));
                }
                let more = v.len().saturating_sub(LINES);
                v.truncate(LINES);
                if more > 0 {
                    v.push(format!("and {more} more"));
                }
                if v.is_empty() {
                    "Nothing was found.".into()
                } else {
                    v.join("\n")
                }
            }
        };
        (a.is.name.clone(), text)
    }
}
fn day(d: Date) -> String {
    let names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    format!("{} {}", names[d.weekday()], d.key())
}
fn time(secs: i64) -> String {
    clock(secs.rem_euclid(86400) / 60, true)
}
fn agenda(st: &State) -> String {
    let today = Date::of(util::local_now());
    let mut v = vec!["Appointments:".to_string()];
    for d in (0..14).map(|n| today.add(n)) {
        for (start, end, title, place, _) in st.agenda(d) {
            let (a, b) = (d.at(0), d.add(1).at(0));
            // Without a time they are kept at midnight.
            let at = match (start, end) {
                (s, e) if s <= a && (e >= b || e == s) => "the whole day".to_string(),
                (s, e) if e > s => format!("{}-{}", time(s), time(e)),
                (s, _) => time(s),
            };
            v.push(format!("{}, {at}: {title}{}", day(d), if place.is_empty() { String::new() } else { format!(" ({place})") }));
        }
    }
    if v.len() == 1 {
        v.push("none".into());
    }
    v.push("Open to-dos:".into());
    let n = v.len();
    v.extend(st.todos.iter().filter(|t| !t.done).map(|t| format!("{} (from {})", t.text, t.day.key())));
    if v.len() == n {
        v.push("none".into());
    }
    v.join("\n")
}
fn answer(link: &Link, q: &Question) {
    let end = match q.ai.by {
        Answers::Claude => claude(link, q),
        Answers::Ollama => ollama(link, q),
        // If neither of them can, what is wrong with the first one is worth knowing.
        Answers::Auto => claude(link, q).or_else(|e| if WANTED.load(SeqCst) == q.turn { ollama(link, q).map_err(|_| e) } else { Err(e) }),
    };
    if let Err(w) = end {
        link.send(Msg::Talk(q.turn, Heard::Wrong(w)));
    }
}
fn claude(link: &Link, q: &Question) -> Result<(), Wrong> {
    let mut c = Command::new(program().ok_or(Wrong::Missing)?);
    c.args(talk::args(q.ai.model, &q.now)).current_dir(util::data_dir());
    // With a key it would use that, which is paid for by the word, and not the account.
    c.env_remove("ANTHROPIC_API_KEY").env_remove("CLAUDECODE");
    link.send(Msg::Talk(q.turn, Heard::From("Claude".into())));
    listen(link, q.turn, c, &talk::prompt(&q.about, &q.before, &q.ask), talk::heard)
}
fn ollama(link: &Link, q: &Question) -> Result<(), Wrong> {
    let door = Door::of(&q.ai).ok_or(Wrong::NoOllama)?;
    let (at, all) = door.models()?;
    let m = talk::choose(&all, &q.ai.ollama_model).ok_or(Wrong::NoModel)?;
    let who = format!("Ollama · {}", m.name);
    let (mut tools, mut more, mut looked) = (q.look.tools(), vec![], 0);
    link.send(Msg::Talk(q.turn, Heard::From(who.clone())));
    loop {
        let body = talk::chat(&m.name, &q.now, if looked < LOOKS { &tools } else { &[] }, &q.about, &q.before, &q.ask, &more);
        let (mut so_far, mut calls) = (String::new(), vec![]);
        let end = listen(link, q.turn, curl(&["-N"]), &talk::errand(&format!("{at}/chat"), &door.key, &body), |l| talk::heard_local(l, &mut so_far, &mut calls));
        if matches!(&end, Err(Wrong::Said(e)) if e.contains("does not support tools")) && !tools.is_empty() {
            tools.clear();
            continue;
        }
        if calls.is_empty() || looked >= LOOKS || WANTED.load(SeqCst) != q.turn {
            return end;
        }
        looked += 1;
        more.push(serde_json::json!({"role": "assistant", "content": so_far, "tool_calls": calls}));
        for (name, words) in calls.iter().filter_map(talk::call).take(LOOKS) {
            let (place, text) = q.look.up(&name, &words);
            // What it said before it looked is not the answer.
            link.send(Msg::Talk(q.turn, Heard::From(if place.is_empty() { who.clone() } else { format!("{who} · {place}") })));
            more.push(talk::found(&name, &text));
        }
    }
}
/// The one that comes with Windows. Our own way to the web leads only to encrypted addresses, which a server at home rarely
/// has. What it is to do it reads from its standard input.
fn curl(more: &[&str]) -> Command {
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    let mut c = Command::new(windows.join(r"System32\curl.exe"));
    c.args(["-q", "-sS", "--connect-timeout", "4", "--proto", "=http,https"]).args(more).args(["-K", "-"]).creation_flags(CREATE_NO_WINDOW.0);
    c
}
/// What came back; nothing if nothing did.
pub fn run_curl(more: &[&str], errand: &str) -> String {
    String::from_utf8_lossy(&fetch(more, errand)).into_owned()
}
pub fn fetch(more: &[&str], errand: &str) -> Vec<u8> {
    let run = || -> std::io::Result<Vec<u8>> {
        let mut c = curl(more).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        if let Some(mut i) = c.stdin.take() {
            i.write_all(errand.as_bytes())?;
        }
        Ok(c.wait_with_output()?.stdout)
    };
    run().unwrap_or_default()
}
/// The way to Ollama.
struct Door {
    at: String,
    key: String,
}
impl Door {
    fn of(ai: &Ai) -> Option<Door> {
        Some(Door { at: talk::address(&ai.ollama)?, key: secret::show(&ai.ollama_key).unwrap_or_default() })
    }
    fn get(&self, url: &str) -> String {
        run_curl(&["-m", "8"], &talk::errand(url, &self.key, ""))
    }
    /// What it has, and the address that answers: its own, or the one behind Open WebUI.
    fn models(&self) -> Result<(String, Vec<Local>), Wrong> {
        let mut wrong = Wrong::NoOllama;
        for way in ["api", "ollama/api"] {
            let at = format!("{}/{way}", self.at);
            let tags = self.get(&format!("{at}/tags"));
            if tags.is_empty() {
                break;
            }
            if let Some(v) = talk::models(&tags, "") {
                return Ok((at.clone(), talk::models(&tags, &self.get(&format!("{at}/ps"))).unwrap_or(v)));
            }
            if tags.trim_start().starts_with('{') {
                wrong = Wrong::Key;
            }
        }
        Err(wrong)
    }
}
/// For the settings.
pub fn look_for_models(link: &Link, ai: &Ai) {
    let (link, door) = (link.clone(), Door::of(ai));
    util::thread("models", move || link.send(Msg::Models(door.ok_or(Wrong::NoOllama).and_then(|d| d.models()).map(|m| m.1))));
}
/// Ask one of them, and pass on what it says while it is still talking.
fn listen(link: &Link, turn: u64, mut c: Command, question: &str, mut heard: impl FnMut(&str) -> Option<Heard>) -> Result<(), Wrong> {
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(|e| Wrong::Said(e.to_string()))?;
    let (input, out) = (child.stdin.take(), child.stdout.take());
    stop();
    *ANSWERING.lock().unwrap() = Some((turn, child));
    if WANTED.load(SeqCst) != turn {
        stop();
    }
    if let Some(mut i) = input {
        let _ = i.write_all(question.as_bytes());
    }
    let mut end = Err(Wrong::Said(String::new()));
    for line in out.into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
        match heard(&line) {
            Some(Heard::Wrong(w)) => end = Err(w),
            Some(h) => {
                if matches!(h, Heard::All(_)) {
                    end = Ok(());
                }
                link.send(Msg::Talk(turn, h));
            }
            None => {}
        }
    }
    // Its end is waited for, unless it was stopped, or another one has taken its place.
    let mine = ANSWERING.lock().unwrap().take_if(|a| a.0 == turn);
    if let Some((_, mut c)) = mine {
        let _ = c.wait();
    }
    end
}

impl App {
    /// Ask this: `title` is what is shown of it.
    fn ask(&mut self, title: String, ask: String, replaces: bool) {
        let now = util::local_now();
        let (now, look) = (format!("{}, {}", day(Date::of(now)), time(now)), Look::of(&self.st));
        let t = &mut self.st.talk;
        t.turn += 1;
        let q = Question { turn: t.turn, now, look, ai: self.st.cfg.ai.clone(), about: t.about.clone(), before: t.turns.clone(), ask: ask.clone() };
        t.turns.push(Turn { title, asked: ask, said: String::new() });
        (t.busy, t.wrong, t.replaces) = (true, None, replaces);
        t.from.clear();
        WANTED.store(q.turn, SeqCst);
        let link = self.link.clone();
        util::thread("talk", move || answer(&link, &q));
        self.later(Tick::Talk, self.talk_patience());
        self.ready_to_ask();
    }
    fn talk_patience(&self) -> u64 {
        if self.st.cfg.ai.by == Answers::Claude {
            PATIENCE
        } else {
            MORE_PATIENCE
        }
    }
    /// The search waits for a question.
    fn ready_to_ask(&mut self) {
        self.act(Act::Ask("? ".into()), self.keyboard());
    }
    pub fn talk(&mut self, s: Say) {
        match s {
            Say::Ask(q) => self.ask(q.clone(), q, false),
            Say::Task(i) => {
                if let Some(t) = TASKS.get(i) {
                    self.ask(task_name(i).into(), t.ask(language_code()), t.replaces);
                }
            }
            Say::Again => {
                if let Some(t) = self.st.talk.turns.pop() {
                    self.ask(t.title, t.asked, self.st.talk.replaces);
                }
            }
            Say::Stop => {
                self.talk_stops(None);
                self.ready_to_ask();
            }
            Say::New => {
                self.forget_talk();
                self.ready_to_ask();
            }
            Say::Copy => {
                if let Some(t) = self.st.talk.answer().map(str::to_string) {
                    self.act(Act::Copy(t), self.keyboard());
                }
            }
            Say::Paste => {
                if let Some(t) = self.st.talk.answer().map(str::to_string) {
                    self.paste_this(StashKind::Text(t));
                }
            }
            Say::Selection => self.fetch_selection(),
        }
    }
    /// Nobody is answering any more.
    fn talk_stops(&mut self, wrong: Option<Wrong>) {
        self.cancel(Tick::Talk);
        let t = &mut self.st.talk;
        t.turn += 1;
        (t.busy, t.wrong, t.at) = (false, wrong, util::now());
        // A question without any answer, that somebody stopped, was not meant.
        if t.wrong.is_none() {
            t.turns.pop_if(|t| t.said.is_empty());
        }
        WANTED.store(t.turn, SeqCst);
        util::thread("stop", stop);
        self.dirty |= topic::SEARCH;
    }
    fn forget_talk(&mut self) {
        if self.st.talk.busy {
            self.talk_stops(None);
        }
        self.st.talk = Talk { turn: self.st.talk.turn, ..Talk::default() };
    }
    pub fn talk_is_slow(&mut self) {
        if self.st.talk.busy {
            self.talk_stops(Some(Wrong::Slow));
            self.refresh_search();
        }
    }
    /// The search opens: what was said long ago is over.
    pub fn stale_talk(&mut self) {
        let t = &self.st.talk;
        if !t.busy && (t.turns.is_empty() || util::now() - t.at > OVER) {
            self.forget_talk();
        }
    }
    pub fn talk_said(&mut self, turn: u64, h: Heard) {
        let t = &mut self.st.talk;
        // Something else has been asked since then.
        if t.turn != turn || !t.busy {
            return;
        }
        let Some(last) = t.turns.last_mut() else { return };
        let end = match h {
            Heard::From(who) => {
                // Another one may have begun before it gave up.
                last.said.clear();
                t.from = who;
                self.dirty |= topic::SEARCH;
                return;
            }
            Heard::More(s) => {
                last.said += &s;
                self.dirty |= topic::SEARCH;
                return self.later(Tick::Talk, self.talk_patience());
            }
            Heard::All(s) => {
                last.said = s;
                None
            }
            Heard::Wrong(w) => {
                last.said.clear();
                Some(w)
            }
        };
        self.cancel(Tick::Talk);
        let t = &mut self.st.talk;
        let heard = end.as_ref().map_or_else(|| t.answer().unwrap_or_default().to_string(), what_is_wrong);
        (t.busy, t.wrong, t.at) = (false, end, util::now());
        let who = if t.from.is_empty() { tr("AI").to_string() } else { t.from.clone() };
        self.dirty |= topic::SEARCH;
        if self.panel() == Some(&What::Start) {
            self.refresh_search();
            crate::uia::announce(self, &heard);
        } else {
            self.say(&who, &heard);
        }
    }

    // What is selected.

    /// Have it copied in the window the user is in. Until the keys that asked for it are released, others would be added to them.
    fn fetch_selection(&mut self) {
        let front = wins::foreground();
        let from = if self.screens.iter().any(|s| s.input == front) { self.before() } else { front };
        if self.run.hands_off || !self.can_type_into(from) {
            return self.say(tr("That did not work"), tr("Smooth cannot read what is selected there"));
        }
        self.close(false);
        self.fetching = Some(Fetching { from, since: Instant::now(), asked: None });
        wins::activate(from);
        self.later(Tick::Fetch, 0);
    }
    pub fn go_on_fetching(&mut self) {
        let Some(mut f) = self.fetching.take() else { return };
        let too_late = f.asked.map_or(f.since.elapsed() > Duration::from_secs(3), |a| a.1.elapsed() > Duration::from_millis(900));
        if too_late {
            return self.say(tr("Nothing is selected"), tr("Select some text first"));
        }
        match f.asked {
            None if wins::foreground() == f.from && !keys::busy() => {
                f.asked = Some((clipboard::sequence(), Instant::now()));
                keys::copy();
            }
            Some((before, _)) if clipboard::sequence() != before => {
                // While it is still being put there, it cannot be read.
                if let Some(clipboard::Clip::Text(t)) = clipboard::read(self.link_host()) {
                    return self.about(t.trim().to_string());
                }
            }
            _ => {}
        }
        self.fetching = Some(f);
        self.after(Tick::Fetch, 15);
    }
    /// A text to ask something about.
    fn about(&mut self, text: String) {
        if text.is_empty() {
            return self.say(tr("Nothing is selected"), tr("Select some text first"));
        }
        if text.chars().count() > MOST {
            return self.say(tr("That is too much text"), "");
        }
        self.forget_talk();
        self.ready_to_ask();
        // Opening the search has cleared up.
        self.st.talk.about = text;
        self.ready_to_ask();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tasks_have_their_names() {
        for (i, t) in TASKS.iter().enumerate() {
            assert_eq!(task_name(i), t.name);
        }
    }
    fn heard(got: &std::sync::mpsc::Receiver<Msg>) -> Vec<Heard> {
        got.try_iter().filter_map(|m| if let Msg::Talk(_, h) = m { Some(h) } else { None }).collect()
    }
    fn question(turn: u64, ai: Ai) -> Question {
        WANTED.store(turn, SeqCst);
        Question { turn, now: "noon".into(), look: Look::default(), ai, about: "Der Hund bellen laut.".into(), before: vec![], ask: TASKS[1].ask("de") }
    }
    #[test]
    fn ollama_answers_over_the_network() {
        use std::io::Read;
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let mut asked = vec![];
            for _ in 0..5 {
                let (mut s, _) = door.accept().unwrap();
                let (mut got, mut b) = (vec![], [0; 4096]);
                let whole = |g: &[u8]| {
                    let t = String::from_utf8_lossy(g).into_owned();
                    let (head, body) = t.split_once("\r\n\r\n")?;
                    let n = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok()).unwrap_or(0);
                    (body.len() >= n).then_some(t)
                };
                let t = loop {
                    let n = s.read(&mut b).unwrap();
                    got.extend(&b[..n]);
                    if let Some(t) = whole(&got) {
                        break t;
                    }
                };
                let say = match t.split(' ').nth(1).unwrap() {
                    // Open WebUI stands in front of this one.
                    "/api/tags" => "<!doctype html>",
                    "/ollama/api/tags" => r#"{"models":[{"name":"good:8b","size":5}]}"#,
                    "/ollama/api/ps" => r#"{"models":[]}"#,
                    _ if !t.contains("\"role\":\"tool\"") => {
                        "{\"message\":{\"content\":\"\",\"tool_calls\":[{\"function\":{\"name\":\"agenda\",\"arguments\":{}}}]},\"done\":false}\n{\"message\":{\"content\":\"\"},\"done\":true}\n"
                    }
                    _ => "{\"message\":{\"content\":\"Der Hund \"},\"done\":false}\n{\"message\":{\"content\":\"bellt.\"},\"done\":true}\n",
                };
                write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{say}", say.len()).unwrap();
                asked.push(t);
            }
            asked
        });
        let (link, got) = Link::new(0);
        let ai = Ai { by: Answers::Ollama, ollama: at, ollama_key: secret::hide("sk-1").unwrap(), ..Ai::default() };
        answer(&link, &Question { look: Look { agenda: Some("Dentist at 9".into()), addons: vec![] }, ..question(1, ai) });
        let asked = server.join().unwrap();
        assert!(asked[3].starts_with("POST /ollama/api/chat") && asked[3].contains("bellen laut") && !asked[3].contains("Dentist"));
        assert!(asked[4].contains("Dentist at 9") && asked.iter().all(|a| a.contains("Authorization: Bearer sk-1\r\n")));
        let from = |s: &str| Heard::From(format!("Ollama · good:8b{s}"));
        assert_eq!(heard(&got), [from(""), from(&format!(" · {}", tr("Calendar"))), Heard::More("Der Hund ".into()), Heard::All("Der Hund bellt.".into())]);
    }
    #[test]
    #[ignore = "asks Claude something, with the account of whoever runs it"]
    fn claude_answers() {
        let (link, got) = Link::new(0);
        answer(&link, &question(7, Ai { model: smooth_core::config::Model::Haiku, ..Ai::default() }));
        let all = heard(&got);
        assert!(all.iter().any(|h| matches!(h, Heard::More(_))) && all.last() == Some(&Heard::All("Der Hund bellt laut.".into())), "{all:?}");
    }
}
