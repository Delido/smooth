//! Inside an add-on: its tabs, the lists behind its lines, and what it asks before it does something.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::addons::{Addon, Form, Input, Item, Question};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// A list that was opened from a line, and what was there before.
#[derive(Clone, Debug)]
pub struct Step {
    pub page: String,
    pub title: String,
    /// What was typed when it was opened, and the line that was chosen.
    typed: String,
    selected: usize,
}
/// Something is asked before the script does it.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// The line it is about, and what is going to happen with it.
    pub title: String,
    pub verb: String,
    pub form: Rc<Form>,
    since: Instant,
}
/// A question that comes up under a finger that is still on Enter is not answered by it.
const TWICE: Duration = Duration::from_millis(350);
/// What was done takes a moment to show.
const SETTLE: u64 = 700;
/// So many lists are remembered.
const LISTS: usize = 80;

/// What an add-on was asked last, and what it said.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub id: String,
    pub query: String,
    /// The list that was asked for.
    pub page: String,
    pub turn: u64,
    pub busy: bool,
    /// Since the search was opened.
    pub fresh: bool,
    pub got: Option<Result<Vec<Rc<Item>>, String>>,
    pub tab: usize,
    pub path: Vec<Step>,
    pub sheet: Option<Sheet>,
    /// How it went, and whether well. Nothing yet while it is being done.
    pub note: Option<Option<(String, bool)>>,
}
impl Sheet {
    pub fn new(title: String, verb: String, form: Rc<Form>) -> Sheet {
        Sheet { title, verb, form, since: Instant::now() }
    }
}
impl Asked {
    /// For pictures: inside a list with this name.
    pub fn show_way(&mut self, title: Option<&str>) {
        self.path = title.into_iter().map(|t| Step { page: "x".into(), title: t.into(), typed: String::new(), selected: 0 }).collect();
    }
    /// What the list is called that is on show.
    pub fn page_of(&self, a: &Addon) -> String {
        match self.path.last() {
            Some(s) => s.page.clone(),
            None => a.is.tabs.get(self.tab).map_or(String::new(), |t| t.key.clone()),
        }
    }
    /// Back to where it begins.
    pub fn leave(&mut self) {
        self.path.clear();
        (self.tab, self.sheet, self.note) = (0, None, None);
    }
}
pub fn is_choice(st: &State, i: u8) -> bool {
    st.asked.sheet.as_ref().and_then(|s| s.form.fields.get(i as usize)).is_some_and(|f| !f.options.is_empty())
}
fn chosen(f: &Input, now: &str) -> usize {
    f.options.iter().position(|o| o.0 == now).unwrap_or(0)
}

impl App {
    /// The add-on that is open, and what was typed behind its word.
    fn inside(&self) -> Option<(Addon, String)> {
        if self.panel() != Some(&What::Start) {
            return None;
        }
        crate::addons::meant(&self.st, self.st.draft(Field::Search)).map(|(a, r)| (a.clone(), r.to_string()))
    }
    /// What was heard of a list is shown until there is something newer.
    pub fn remembered(&mut self, a: &Addon, page: &str, query: &str) {
        let key = (a.id.clone(), page.to_string(), query.to_string());
        self.st.asked.got = self.st.heard.get(&key).cloned().map(Ok);
    }
    pub fn keep_list(&mut self) {
        let s = &self.st.asked;
        if let Some(Ok(v)) = &s.got {
            if self.st.heard.len() >= LISTS {
                self.st.heard.clear();
            }
            self.st.heard.insert((s.id.clone(), s.page.clone(), s.query.clone()), v.clone());
        }
    }
    /// Another list of the same add-on, with this behind its word.
    fn turn_to(&mut self, a: &Addon, typed: &str, selected: usize) {
        let page = self.st.asked.page_of(a);
        let query = if a.is.is_whole(&page) { "" } else { typed };
        self.remembered(a, &page, query);
        let s = &mut self.st.asked;
        s.turn += 1;
        (s.fresh, s.busy, s.sheet, s.note) = (false, true, None, None);
        self.st.drafts.insert(Field::Search, TextBox::new(&format!("{} {typed}", a.is.word)));
        self.set_field(Some(Field::Search));
        self.dirty |= topic::EDIT | topic::SEARCH | topic::VIEW;
        self.edited(Field::Search);
        self.st.selected = selected.min(self.st.results.len().saturating_sub(1));
        self.later(Tick::Addon, 0);
    }
    pub fn addon_tab(&mut self, id: &str, tab: usize, at: crate::acts::At) {
        let Some(a) = crate::addons::on(&self.st).find(|a| a.id == id).cloned() else { return };
        let typed = self.inside().filter(|(b, _)| b.id == a.id).map(|x| x.1);
        if self.panel() != Some(&What::Start) {
            self.open(What::Start, Some(at.monitor), None);
        }
        if self.st.asked.id != a.id {
            self.st.asked = Asked { turn: self.st.asked.turn, id: a.id.clone(), ..Asked::default() };
        }
        self.st.asked.leave();
        self.st.asked.tab = tab.min(a.is.tabs.len().saturating_sub(1));
        self.turn_to(&a, &typed.unwrap_or_default(), 0);
    }
    pub fn addon_go(&mut self, page: String, title: String) {
        let Some((a, typed)) = self.inside() else { return };
        let selected = self.st.selected;
        self.st.asked.path.push(Step { page, title, typed, selected });
        self.turn_to(&a, "", 0);
    }
    /// One step back, or out of the add-on.
    pub fn addon_back(&mut self) {
        let Some((a, _)) = self.inside() else { return };
        if self.st.asked.sheet.is_some() {
            return self.close_sheet();
        }
        match self.st.asked.path.pop() {
            Some(s) => self.turn_to(&a, &s.typed, s.selected),
            None => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                self.dirty |= topic::EDIT;
                self.edited(Field::Search);
            }
        }
    }
    pub fn addon_fresh(&mut self) {
        if self.inside().is_some() {
            (self.st.asked.fresh, self.st.asked.busy) = (false, true);
            self.later(Tick::Addon, 0);
            self.dirty |= topic::SEARCH;
        }
    }

    // What is asked before.

    pub fn open_sheet(&mut self, title: String, verb: String, form: Rc<Form>) {
        for (i, f) in form.fields.iter().enumerate() {
            let begins = if f.options.is_empty() { &f.value } else { &f.options[chosen(f, &f.value)].0 };
            self.st.drafts.insert(Field::Form(i as u8), TextBox::new(begins));
        }
        // What was filled in already is less likely to be typed.
        let first = form.fields.iter().position(|f| f.options.is_empty() && f.value.is_empty()).unwrap_or(0);
        let any = !form.fields.is_empty();
        self.st.asked.note = None;
        self.st.asked.sheet = Some(Sheet::new(title, verb, form));
        self.set_field(any.then_some(Field::Form(first as u8)));
        self.dirty |= topic::VIEW | topic::SEARCH | topic::EDIT;
    }
    pub fn close_sheet(&mut self) {
        if self.st.asked.sheet.take().is_some() {
            self.st.drafts.retain(|f, _| !matches!(f, Field::Form(_)));
            self.st.field = None;
            self.set_field(Some(Field::Search));
            self.dirty |= topic::VIEW | topic::SEARCH | topic::EDIT;
        }
    }
    pub fn send_sheet(&mut self) {
        let Some(s) = self.st.asked.sheet.clone() else { return };
        if s.form.fields.is_empty() && s.since.elapsed() < TWICE {
            return;
        }
        let value = |i: usize| self.st.draft(Field::Form(i as u8)).trim().to_string();
        if let Some(i) = s.form.missing(value) {
            return self.set_field(Some(Field::Form(i as u8)));
        }
        let filled: BTreeMap<String, String> = s.form.fields.iter().enumerate().map(|(i, f)| (f.key.clone(), value(i))).collect();
        let id = self.st.asked.id.clone();
        self.close_sheet();
        self.addon_does(&id, Question { act: s.form.words.clone(), form: filled, page: self.st.asked.page.clone(), ..Question::default() });
    }
    pub fn pick_in_sheet(&mut self, i: u8, value: String) {
        self.st.drafts.insert(Field::Form(i), TextBox::new(&value));
        self.set_field(Some(Field::Form(i)));
        self.dirty |= topic::EDIT | topic::SEARCH;
    }
    fn next_choice(&mut self, i: u8, by: isize) {
        let Some(f) = self.st.asked.sheet.as_ref().and_then(|s| s.form.fields.get(i as usize)) else { return };
        let n = f.options.len() as isize;
        let at = (chosen(f, self.st.draft(Field::Form(i))) as isize + by).rem_euclid(n.max(1));
        if let Some(v) = f.options.get(at as usize).map(|o| o.0.clone()) {
            self.pick_in_sheet(i, v);
        }
    }
    /// A letter goes to the next choice that begins with it.
    pub fn letter_in_sheet(&mut self, i: u8, c: char) {
        let Some(f) = self.st.asked.sheet.as_ref().and_then(|s| s.form.fields.get(i as usize)) else { return };
        let (n, at) = (f.options.len(), chosen(f, self.st.draft(Field::Form(i))));
        let low = |c: char| c.to_lowercase().next();
        let next = (1..=n).map(|k| (at + k) % n).find(|k| f.options[*k].1.chars().next().and_then(low) == low(c));
        if let Some(v) = next.map(|k| f.options[k].0.clone()) {
            self.pick_in_sheet(i, v);
        }
    }

    // The keyboard.

    /// `true` if the key was meant for the add-on and not for the search.
    pub fn addon_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let Some((a, rest)) = self.inside() else { return false };
        if let Some(n) = self.st.asked.sheet.as_ref().map(|s| s.form.fields.len() as isize) {
            let at = match self.st.field {
                Some(Field::Form(i)) => i,
                _ => 0,
            };
            let choice = is_choice(&self.st, at);
            match k {
                VK_ESCAPE => self.close_sheet(),
                VK_RETURN => self.send_sheet(),
                VK_TAB | VK_UP | VK_DOWN if n > 0 => {
                    let by = if k == VK_UP || k == VK_TAB && shift { -1 } else { 1 };
                    self.set_field(Some(Field::Form((at as isize + by).rem_euclid(n) as u8)));
                    self.dirty |= topic::SEARCH;
                }
                VK_LEFT | VK_RIGHT if choice => self.next_choice(at, if k == VK_LEFT { -1 } else { 1 }),
                // Nothing is typed where nothing can be.
                _ => return n == 0 || choice,
            }
            return true;
        }
        let tabs = a.is.tabs.len() as isize;
        let inner = !self.st.asked.path.is_empty();
        let mut turn = |by: isize| self.addon_tab(&a.id, (self.st.asked.tab as isize + by).rem_euclid(tabs) as usize, self.keyboard());
        match k {
            VK_TAB if ctrl && !inner && tabs > 1 => turn(if shift { -1 } else { 1 }),
            VK_LEFT | VK_RIGHT if rest.is_empty() && !inner && tabs > 1 && !ctrl && !shift => turn(if k == VK_LEFT { -1 } else { 1 }),
            VK_ESCAPE if inner => self.addon_back(),
            VK_BACK if inner && rest.is_empty() => self.addon_back(),
            VK_R if ctrl => self.addon_fresh(),
            _ => return false,
        }
        true
    }
    /// What was done is said in the search if that is still open.
    pub fn addon_did(&mut self, said: Result<String, String>) {
        if self.inside().is_none_or(|(a, _)| a.id != self.st.asked.id) {
            return match said {
                Ok(t) if t.is_empty() => {}
                Ok(t) => self.say(&t, ""),
                Err(e) => self.say(tr("That did not work"), &e),
            };
        }
        let good = said.is_ok();
        self.st.asked.note = match said {
            Ok(t) if t.is_empty() => None,
            Ok(t) | Err(t) => Some(Some((t, good))),
        };
        self.st.asked.fresh = false;
        self.later(Tick::Addon, if good { SETTLE } else { 0 });
        self.dirty |= topic::SEARCH;
    }
}
