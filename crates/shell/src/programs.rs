//! Installing, updating and removing programs with the package managers.
use crate::app::{App, Tick};
use crate::jobs::{self, News};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Config, Island};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::packages::{Do, Package, Source, Step};
use std::time::{Duration, Instant};

/// What they said stays true for a while. They are asked while somebody looks, and now and then for the island.
const FRESH: Duration = Duration::from_secs(30 * 60);
/// How often the island asks by itself, and when again after there was no answer, or during a game.
const WATCH: u64 = 3 * 60 * 60_000;
const AGAIN: u64 = 20 * 60_000;

impl App {
    pub fn open_programs(&mut self) {
        self.st.drafts.insert(Field::Programs, TextBox::default());
        self.set_field(Some(Field::Programs));
        (self.st.programs.shelf, self.st.programs.only) = (Shelf::Updates, None);
        if !self.st.programs.silent.is_empty() || self.st.programs.looked.is_none_or(|t| t.elapsed() > FRESH) {
            self.look_for_programs(None);
        }
    }
    pub fn watch_programs(&mut self) {
        // Switched on again, the island asks at once.
        if !self.st.cfg.bar.order.contains(&Island::Programs) {
            return;
        }
        if self.game || self.st.programs.busy() {
            return self.after(Tick::Programs, AGAIN);
        }
        self.look_for_programs(None);
        self.after(Tick::Programs, WATCH);
    }
    /// Ask one of them, or all.
    pub fn look_for_programs(&mut self, only: Option<Source>) {
        let p = &mut self.st.programs;
        if match only {
            Some(s) => p.looking.contains(&s),
            None => p.asking(),
        } {
            return;
        }
        p.starting = true;
        self.dirty |= topic::PROGRAMS;
        jobs::updates(&self.link, self.st.cfg.packages.off.clone(), only);
    }
    /// Another text in the field. What is installed is only filtered by it; otherwise it is a search for something new.
    pub fn programs_typed(&mut self) {
        let empty = self.st.draft(Field::Programs).trim().is_empty();
        let p = &mut self.st.programs;
        match p.shelf {
            Shelf::Updates if !empty => (p.shelf, p.only) = (Shelf::New, None),
            Shelf::New if empty => (p.shelf, p.only) = (Shelf::Updates, None),
            _ => {}
        }
        if self.st.programs.shelf == Shelf::New {
            self.later(Tick::Packages, 500);
        }
        self.dirty |= topic::PROGRAMS;
    }
    pub fn shelf(&mut self, s: Shelf) {
        let p = &mut self.st.programs;
        if s != p.shelf {
            if s == Shelf::Updates {
                self.st.drafts.insert(Field::Programs, TextBox::default());
            }
            (p.shelf, p.only) = (s, None);
            self.dirty |= topic::PROGRAMS | topic::EDIT;
        }
        self.set_field(Some(Field::Programs));
        if s == Shelf::New {
            self.search_programs();
        }
    }
    pub fn search_programs(&mut self) {
        let q = self.st.draft(Field::Programs).trim().to_string();
        let p = &mut self.st.programs;
        if p.shelf != Shelf::New || self.shown.panel.as_ref().is_none_or(|x| x.what != What::Programs) || q.chars().count() < 2 || p.query == q {
            return;
        }
        (p.query, p.searching, p.only) = (q.clone(), None, None);
        p.found.clear();
        self.dirty |= topic::PROGRAMS;
        jobs::packages(&self.link, self.st.cfg.packages.off.clone(), q);
    }
    pub fn change_programs(&mut self, what: Do, list: Vec<Package>) {
        let p = &mut self.st.programs;
        let mut go = vec![];
        for x in list {
            if !p.steps.get(&x.key()).is_some_and(Step::busy) {
                p.steps.insert(x.key(), Step::Waiting);
                go.push(x);
            }
        }
        self.dirty |= topic::PROGRAMS;
        if !go.is_empty() {
            jobs::change(&self.link, what, go);
        }
    }
    /// Other sources are switched on or off.
    pub fn sources_changed(&mut self, was: &Config) {
        let (was, now) = (&was.packages.off, self.st.cfg.packages.off.clone());
        if *was == now {
            return;
        }
        let p = &mut self.st.programs;
        p.forget(|x| now.contains(&x.from));
        p.silent.retain(|s| !now.contains(s));
        p.query.clear();
        if was.iter().any(|s| !now.contains(s)) {
            p.looked = None;
            if self.st.cfg.bar.order.contains(&Island::Programs) {
                self.later(Tick::Programs, 0);
            }
        }
    }
    pub fn packages(&mut self, m: News) {
        self.dirty |= topic::PROGRAMS;
        let off = |s: &Source| self.st.cfg.packages.off.contains(s);
        let p = &mut self.st.programs;
        match m {
            News::Asking(v, all) => {
                p.starting = false;
                if all {
                    (p.sources, p.looked) = (v.clone(), Some(Instant::now()));
                }
                p.looking.extend(v);
            }
            // Switched off in the meantime.
            News::State(s, _) if off(&s) => _ = p.looking.remove(&s),
            News::State(s, answer) => {
                p.looking.remove(&s);
                match answer {
                    Some((mut late, mut all)) => {
                        p.silent.remove(&s);
                        for l in [&mut late, &mut all] {
                            l.sort_by_cached_key(|x| x.name.to_lowercase());
                        }
                        Programs::replace(&mut p.updates, s, late);
                        Programs::replace(&mut p.installed, s, all);
                    }
                    None => _ = p.silent.insert(s),
                }
                if !p.asking() && p.silent.contains(&Source::Winget) {
                    self.later(Tick::Programs, AGAIN);
                }
            }
            // Something else may be typed by now.
            News::Searching(q, _) | News::Found(q, ..) if q != p.query => {}
            News::Searching(_, v) => p.searching = Some(v.into_iter().collect()),
            News::Found(_, s, found) => {
                if let Some(w) = &mut p.searching {
                    w.remove(&s);
                }
                if !off(&s) {
                    // At the end, so that nothing moves away from under the pointer.
                    p.found.extend(found.unwrap_or_default());
                }
            }
            News::Step(what, x, step) => {
                p.steps.insert(x.key(), step.clone());
                let seen = self.shown.panel.as_ref().is_some_and(|x| x.what == What::Programs);
                match &step {
                    Step::Waiting | Step::Asking | Step::Running => return,
                    Step::Failed(e) if !seen => self.say(&format!("{}: {}", tr("That did not work"), x.name), e),
                    Step::Failed(_) => {}
                    Step::Done | Step::Restart => {
                        if what == Do::Remove {
                            // It can be installed again.
                            p.steps.remove(&x.key());
                            for l in [&mut p.updates, &mut p.installed] {
                                l.retain(|y| y.key() != x.key());
                            }
                        } else if Programs::same(&p.installed, &x).is_none() {
                            let version = if x.newer.is_empty() { x.version.clone() } else { x.newer.clone() };
                            p.installed.push(Package { version, newer: String::new(), ..x.clone() });
                        }
                        if !seen {
                            let more = if step == Step::Restart { tr("Restart Windows to finish") } else { "" };
                            let words = if what == Do::Remove { tr("{} is uninstalled") } else { tr("{} is ready") };
                            self.say(&words.replace("{}", &x.name), more);
                        }
                    }
                }
                let p = &self.st.programs;
                let more = p.updates.iter().chain(&p.installed).chain(&p.found).any(|y| y.from == x.from && p.steps.get(&y.key()).is_some_and(Step::busy));
                if !more {
                    self.look_for_programs(Some(x.from));
                }
            }
        }
    }
}
