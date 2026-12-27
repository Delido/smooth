//! Installing and updating programs with winget.
use crate::app::{App, Tick};
use crate::jobs::{self, Winget};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::winget::Step;
use std::time::{Duration, Instant};

/// What winget said stays true for a while. It is asked while somebody looks, and now and then for the island.
const FRESH: Duration = Duration::from_secs(30 * 60);
/// How often the island asks by itself, and when again after there was no answer, or during a game.
const WATCH: u64 = 3 * 60 * 60_000;
const AGAIN: u64 = 20 * 60_000;

impl App {
    pub fn open_programs(&mut self) {
        self.st.drafts.insert(Field::Programs, TextBox::default());
        self.set_field(Some(Field::Programs));
        if self.st.programs.trouble || self.st.programs.looked.is_none_or(|t| t.elapsed() > FRESH) {
            self.look_for_programs();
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
        self.look_for_programs();
        self.after(Tick::Programs, WATCH);
    }
    pub fn look_for_programs(&mut self) {
        let p = &mut self.st.programs;
        if !p.looking {
            (p.looking, p.trouble) = (true, false);
            self.dirty |= topic::PROGRAMS;
            jobs::updates(&self.link);
        }
    }
    pub fn search_programs(&mut self) {
        let q = self.st.draft(Field::Programs).trim().to_string();
        let p = &mut self.st.programs;
        if q.is_empty() && p.looked.is_some() {
            // Only the search had failed.
            p.trouble = false;
        }
        if self.shown.panel.as_ref().is_none_or(|x| x.what != What::Programs) || q.chars().count() < 2 || p.query == q && !p.trouble {
            return;
        }
        (p.query, p.found, p.trouble) = (q.clone(), None, false);
        self.dirty |= topic::PROGRAMS;
        jobs::programs(&self.link, q);
    }
    pub fn install(&mut self, list: Vec<(String, String)>) {
        let p = &mut self.st.programs;
        let mut go = vec![];
        for (id, name) in list {
            if !p.steps.get(&id).is_some_and(Step::busy) {
                p.steps.insert(id.clone(), Step::Waiting);
                let update = p.updates.iter().any(|u| u.id == id);
                go.push((id, name, update));
            }
        }
        self.dirty |= topic::PROGRAMS;
        if !go.is_empty() {
            jobs::install(&self.link, go);
        }
    }
    pub fn winget(&mut self, m: Winget) {
        self.dirty |= topic::PROGRAMS;
        let p = &mut self.st.programs;
        match m {
            Winget::Updates(None) => {
                (p.looking, p.trouble) = (false, true);
                self.later(Tick::Programs, AGAIN);
            }
            Winget::Updates(Some((updates, installed))) => {
                (p.looking, p.looked) = (false, Some(Instant::now()));
                (p.updates, p.installed) = (updates, installed.into_iter().collect());
            }
            // Something else may be typed by now.
            Winget::Found(q, _) if q != p.query => {}
            Winget::Found(_, found) => (p.trouble, p.found) = (found.is_none(), found),
            Winget::Step(id, name, step) => {
                p.steps.insert(id.clone(), step.clone());
                let last = !p.busy();
                let seen = self.shown.panel.as_ref().is_some_and(|x| x.what == What::Programs);
                match step {
                    Step::Waiting | Step::Running => return,
                    Step::Failed(e) if !seen => self.say(&format!("{}: {name}", tr("That did not work")), &e),
                    Step::Done | Step::Restart => {
                        p.installed.insert(id);
                        if !seen {
                            let more = if step == Step::Restart { tr("Restart Windows to finish") } else { "" };
                            self.say(&tr("{} is ready").replace("{}", &name), more);
                        }
                    }
                    _ => {}
                }
                if last {
                    self.look_for_programs();
                }
            }
        }
    }
}
