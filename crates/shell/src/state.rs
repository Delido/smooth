//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::packages::{Do, Package, Source, Step};
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Marks a file among the wanted pictures that is to be looked into.
pub const PEEK: &str = "peek:";

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    /// Behind the clock: notifications and the calendar.
    Day,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// Programs that can be updated or installed.
    Programs,
    /// Files for other computers, and from them.
    Share,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    /// All that is measured, when it shares an island.
    Readings,
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    /// Arrangements of windows, and what can be done with one of them.
    Arrangements,
    Arrangement(String),
    Stash(u64),
    /// What can be done with one of the results of the search.
    Hit(usize),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// A program in the list of those from package managers.
    Package(Package),
    /// Asks before that is removed.
    Unpack(Package),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Addons,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Packages,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 13] =
        [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Addons, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Packages, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    /// Where Ollama is, and the key to it.
    Ollama,
    OllamaKey,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The search for programs to install.
    Programs,
    /// The name for an arrangement of windows.
    Arrangement,
    /// A page of one's own for the search.
    Link,
    /// A setting of an add-on, by their numbers, and one that is not shown.
    Addon(u8, u8),
    Secret(u8, u8),
    /// The search for something that gets a shortcut.
    Keys,
    /// What an add-on wants to know before it does something.
    Form(u8),
}
impl Field {
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::OllamaKey | Field::Secret(..))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// Something about handing over files. Computers are named by their keys.
#[derive(Clone, Debug, PartialEq)]
pub enum Hand {
    Choose,
    /// That was done, perhaps for somebody already.
    Chosen(Option<String>, Vec<String>),
    Clear,
    To(String),
    /// Yes or no, and whether that is the answer from now on.
    Answer(bool, bool),
    Stop(u64),
    Forget(String),
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    /// Open something in the editor of this app: the arguments it takes.
    Folder(String, String),
    /// Look for programs with this name.
    FindProgram(String),
    /// Have these installed, updated or removed.
    Packages(Do, Vec<Package>),
    Shelf(Shelf),
    /// Show only what comes from there.
    From(Option<Source>),
    /// Ask again what is out of date.
    LookForPrograms,
    Hand(Hand),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    /// Type this into the search.
    Ask(String),
    Talk(Say),
    /// Start a program with these arguments.
    Run(String, Vec<String>),
    /// Have the script of an add-on do something.
    Again(String, String),
    /// One of the lists of an add-on, by its number.
    AddonTab(String, usize),
    /// A list behind a line, and what it is called.
    AddonGo(String, String),
    AddonBack,
    AddonFresh,
    /// Ask before something is done: the line it is about, and what that is called.
    AddonForm(String, String, Rc<smooth_core::addons::Form>),
    FormSend,
    FormPick(u8, String),
    /// Switch an add-on on or off.
    Addon(String, bool),
    /// The page of one add-on, or of all.
    AddonPage(Option<String>),
    /// Ask it whether it works.
    AddonCheck(String),
    /// Wait for the keys that are to stand for this, or no longer.
    Shortcut(String),
    /// Show where add-ons of the user go.
    AddonFolder,
    /// Put the window that was in front there.
    Tile(smooth_core::grab::Part),
    /// Do not let the computer sleep for so many seconds, or until this is switched off (0), or no longer.
    Awake(Option<i64>),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// Remember how the windows stand, under this name or a new one.
    Keep(Option<String>),
    /// Put them back like that.
    Arrange(String),
    Forget(String),
    /// The list of notifications.
    Notes,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    /// What `act` does, in a word.
    pub verb: String,
    pub kind: String,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, String, Act)>,
    pub score: i32,
    /// Under what it is remembered how often this is used; empty when it is not.
    pub key: String,
    /// The heading it stands under while nothing is typed.
    pub group: String,
    /// What an add-on has said about it.
    pub item: Option<Rc<smooth_core::addons::Item>>,
}

/// What can be said to the AI, and done with what it says.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    Ask(String),
    /// One of `talk::TASKS`, for the text it is about.
    Task(usize),
    Again,
    Stop,
    New,
    Copy,
    Paste,
    /// Fetch what is selected in the window in front.
    Selection,
}
/// The conversation with it. It is not written down.
#[derive(Clone, Debug, Default)]
pub struct Talk {
    /// The text it is about, if any.
    pub about: String,
    pub turns: Vec<smooth_core::talk::Turn>,
    /// Counts what was asked, so that a late answer is not taken for another one.
    pub turn: u64,
    pub busy: bool,
    pub wrong: Option<smooth_core::talk::Wrong>,
    /// Who answers.
    pub from: String,
    /// The last answer is there to take the place of the text.
    pub replaces: bool,
    /// When the last answer came.
    pub at: i64,
}
impl Talk {
    /// The last one, once it is complete.
    pub fn answer(&self) -> Option<&str> {
        self.turns.last().filter(|_| !self.busy && self.wrong.is_none()).map(|t| t.said.as_str()).filter(|s| !s.is_empty())
    }
}
pub use crate::pages::Asked;

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    Share,
    /// The list of notifications.
    Notes,
    /// Home Assistant in the search.
    Things,
    /// Something that has arrived.
    File(String),
}

/// Files on their way to another computer, or from there.
#[derive(Clone)]
pub struct Move {
    pub id: u64,
    pub out: bool,
    pub who: String,
    pub key: String,
    /// The name of the first one.
    pub title: String,
    pub count: usize,
    pub size: u64,
    /// Bytes; `None` until the other side has agreed.
    pub done: Option<u64>,
    /// The digits both sides see.
    pub code: Option<String>,
    pub stop: os::share::Stop,
    pub end: Option<Result<Option<String>, os::share::Trouble>>,
}
impl Move {
    pub fn what(&self) -> String {
        let size = crate::ui::bytes(self.size);
        match self.count {
            1 => format!("{} · {size}", self.title),
            n => format!("{} · {} · {size}", self.title, smooth_core::i18n::plural(n as u64, "file", "files")),
        }
    }
    /// What went wrong, in words.
    pub fn trouble(&self) -> Option<String> {
        use os::share::Trouble::*;
        use smooth_core::i18n::tr;
        let Some(Err(e)) = &self.end else { return None };
        let words = match e {
            Declined if self.out => tr("{} has declined"),
            Declined => tr("Declined"),
            Busy => tr("{} still has another question to answer"),
            Gone => tr("The connection to {} is gone"),
            Stranger => tr("Somebody else answered in the name of {}"),
            Stopped => tr("Stopped"),
            Files(e) if e.is_empty() => tr("It could not be saved there"),
            Files(e) => return Some(e.clone()),
        };
        Some(words.replace("{}", crate::share::short(&self.who)))
    }
}
#[derive(Clone, Default)]
pub struct Share {
    /// Nobody can reach this computer.
    pub trouble: bool,
    pub looking: bool,
    /// Whether a search has been finished since the start.
    pub looked: bool,
    pub peers: Vec<(os::share::Peer, Instant)>,
    /// What is going to be sent.
    pub files: Vec<String>,
    pub moves: Vec<Move>,
    /// A question about one of them, and where the answer goes.
    pub ask: Option<(u64, std::sync::mpsc::Sender<bool>)>,
    pub known: Vec<smooth_core::share::Known>,
}
impl Share {
    pub fn busy(&self) -> bool {
        self.moves.iter().any(|m| m.end.is_none())
    }
    pub fn asked(&self) -> Option<&Move> {
        let id = self.ask.as_ref()?.0;
        self.moves.iter().find(|m| m.id == id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shelf {
    #[default]
    Updates,
    Installed,
    /// Everything there is, searched for by name.
    New,
}

/// What the package managers know.
#[derive(Clone, Debug, Default)]
pub struct Programs {
    pub shelf: Shelf,
    pub only: Option<Source>,
    pub updates: Vec<Package>,
    pub installed: Vec<Package>,
    /// Those that are on this computer; empty until somebody has looked.
    pub sources: Vec<Source>,
    /// When all of them had been asked.
    pub looked: Option<Instant>,
    /// Somebody is finding out which ones there are.
    pub starting: bool,
    /// These have not answered yet.
    pub looking: HashSet<Source>,
    /// What was searched for last, who has not answered yet, and what was found so far.
    pub query: String,
    pub searching: Option<HashSet<Source>>,
    pub found: Vec<Package>,
    /// These do not answer, the last time they were asked.
    pub silent: HashSet<Source>,
    /// What has been asked for since the start, by the key of the package.
    pub steps: HashMap<String, Step>,
}
impl Programs {
    pub fn busy(&self) -> bool {
        self.steps.values().any(Step::busy)
    }
    pub fn asking(&self) -> bool {
        self.starting || !self.looking.is_empty()
    }
    /// The new answer of a source takes the place of its old one. The others stay where they are, as somebody may be
    /// about to click one of them.
    pub fn replace(list: &mut Vec<Package>, from: Source, new: Vec<Package>) {
        let at = list.iter().position(|p| p.from == from).unwrap_or(list.len());
        list.retain(|p| p.from != from);
        list.splice(at..at, new);
    }
    /// It is gone, or nobody wants to hear of this source any more.
    pub fn forget(&mut self, gone: impl Fn(&Package) -> bool) {
        for l in [&mut self.updates, &mut self.installed, &mut self.found] {
            l.retain(|p| !gone(p));
        }
    }
    /// winget knows some apps of the Store as well. Then they are its business.
    pub fn twice(list: &[Package], p: &Package) -> bool {
        p.from == Source::Store && list.iter().any(|x| x.from == Source::Winget && x.name.eq_ignore_ascii_case(&p.name))
    }
    pub fn same<'a>(list: &'a [Package], p: &Package) -> Option<&'a Package> {
        list.iter().find(|x| x.from == p.from && x.id.eq_ignore_ascii_case(&p.id))
    }
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    /// What there is to say when there is nothing newer.
    pub fn nothing_newer(&self) -> &'static str {
        if self.release.is_some() {
            smooth_core::i18n::tr("This is the newest version")
        } else {
            smooth_core::i18n::tr("No version has been published yet")
        }
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,
    /// Looks into files that were found, by their paths; empty while on the way.
    pub peeks: RefCell<HashMap<String, Option<Rc<os::peek::Peek>>>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub gpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// Those that came until then were on show, in UTC.
    pub notes_seen: i64,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    /// How those at the clock are, as far as anybody knows.
    pub things: Vec<smooth_core::things::Now>,
    pub update: Update,
    pub programs: Programs,
    pub share: Share,
    /// The last folders of the editor whose menu is open.
    pub folders: Vec<smooth_core::folders::Folder>,
    /// Those of all editors, for the search, each with the app it belongs to.
    pub projects: Vec<(String, smooth_core::folders::Folder)>,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub arrangements: Vec<smooth_core::arrange::Arrangement>,
    pub habits: smooth_core::habits::Habits,
    pub addons: Vec<smooth_core::addons::Addon>,
    /// Folders that are none, and why.
    pub addons_broken: Vec<(String, String)>,
    pub asked: Asked,
    /// What add-ons have said, by their name, the list and what was looked for: shown until they say it again.
    pub heard: HashMap<(String, String, String), Vec<Rc<smooth_core::addons::Item>>>,
    pub talk: Talk,
    /// What Ollama has, when somebody looked.
    pub models: Option<Result<Vec<smooth_core::talk::Local>, smooth_core::talk::Wrong>>,
    /// The one whose page is open in the settings.
    pub addon_open: Option<String>,
    /// One that was asked whether it works, and how many things it had to say.
    pub checked: Option<(String, Option<Result<usize, String>>)>,
    /// What the next keys are to stand for, and why the last ones were not good.
    pub recording: Option<String>,
    pub refused: Option<smooth_core::combo::No>,
    /// The computer is kept awake: until when, in local time.
    pub awake: Option<Option<i64>>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    /// The same behind the clock.
    pub day_tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            peeks: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            gpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            notes_seen: 0,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            things: vec![],
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            programs: Programs::default(),
            share: Share::default(),
            folders: vec![],
            projects: vec![],
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            arrangements: vec![],
            habits: Default::default(),
            addons: vec![],
            addons_broken: vec![],
            asked: Asked::default(),
            heard: HashMap::new(),
            talk: Talk::default(),
            models: None,
            addon_open: None,
            checked: None,
            recording: None,
            refused: None,
            awake: None,
            timer: None,
            tab: Tab::Stash,
            day_tab: Tab::Notes,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    /// How long the computer is kept awake, in words.
    pub fn awake_until(&self) -> Option<String> {
        use smooth_core::i18n::tr;
        self.awake.map(|t| t.map_or(tr("Until you switch it off").into(), |t| tr("Until {}").replace("{}", &self.clock(minutes(t)))))
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// What is in a file, or nothing yet; it is asked for like a picture.
    pub fn peek(&self, path: &str) -> Option<Rc<os::peek::Peek>> {
        match self.peeks.borrow().get(path) {
            Some(p) => p.clone(),
            None => {
                self.wanted.borrow_mut().insert(format!("{PEEK}{path}"));
                None
            }
        }
    }
    /// Updates for programs, without those nobody wants to hear about.
    pub fn outdated(&self) -> impl Iterator<Item = &Package> {
        self.programs.updates.iter().filter(|p| !self.cfg.packages.ignored.contains(&p.key()) && !Programs::twice(&self.programs.updates, p))
    }
    /// Those that can still be made with one click.
    pub fn open_updates(&self) -> impl Iterator<Item = &Package> {
        self.outdated().filter(|p| !self.programs.steps.get(&p.key()).is_some_and(|s| s.busy() || matches!(s, Step::Done | Step::Restart)))
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// What stands next to the clock, unless there is a pill of its own for it.
    pub fn at_clock(&self) -> Option<Pill> {
        Some(self.pill()).filter(|p| self.cfg.bar.quiet_pill && *p != Pill::Idle)
    }
    /// The island that says what there is to say, and opens what belongs to that.
    pub fn speaker(&self) -> Island {
        if self.cfg.bar.quiet_pill {
            Island::Status
        } else {
            Island::Pill
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
    /// How many came since they were last looked at.
    pub fn unseen(&self) -> usize {
        self.notes.iter().filter(|n| n.at > self.notes_seen).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
