//! What Home Assistant says, next to the clock. It is asked only for what was chosen, with the address and the token of its add-on.
use crate::app::{App, Tick};
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Config, Thing};
use smooth_core::things::{self, Now, PATIENCE};
use smooth_platform::{secret, util};
use std::rc::Rc;
use std::time::Duration;

pub const ADDON: &str = "homeassistant";
const EVERY: u64 = 30_000;
/// Nobody has touched anything for so long: a message would be gone before it is read.
const GONE: Duration = Duration::from_secs(90);

/// What it was asked, and what there is to tell.
#[derive(Default)]
pub struct Things {
    /// The last known state of each, which a message is compared with.
    last: Vec<Now>,
    silent: u32,
    /// Names, words and when, for somebody who is not there.
    waiting: Vec<(String, String, i64)>,
}

/// Ask for them once. Nothing in return means that nobody answered.
fn ask(link: &Link, server: String, token: String, all: Vec<Thing>) {
    let link = link.clone();
    util::thread("things", move || {
        let errand = secret::show(&token).and_then(|t| things::errand(&server, &t, &all));
        link.send(Msg::Things(errand.map(|e| things::heard(&crate::talk::run_curl(&["-m", "15"], &e))).unwrap_or_default()));
    });
}
/// To show one at the clock, or to hear when it changes; or no longer.
pub fn change(id: &str, name: &str, f: impl Fn(&mut Thing) + 'static) -> Act {
    let new = Thing { id: id.into(), name: name.into(), show: false, tell: false };
    Act::Set(Rc::new(move |c: &mut Config| {
        let all = &mut c.things;
        let at = all.iter().position(|t| t.id == new.id).unwrap_or_else(|| {
            all.push(new.clone());
            all.len() - 1
        });
        f(&mut all[at]);
        all.retain(|t| t.show || t.tell);
    }))
}

impl App {
    fn watches(&self) -> Option<(String, String)> {
        let c = &self.st.cfg;
        let of = |k: &str| c.addons.values.get(&crate::addons::key(ADDON, k)).cloned();
        if c.things.is_empty() || !c.addons.on.iter().any(|a| a == ADDON) {
            return None;
        }
        Some((of("server")?, of("token")?))
    }
    pub fn ask_things(&mut self) {
        match self.watches() {
            Some((server, token)) => {
                ask(&self.link, server, token, self.st.cfg.things.clone());
                self.after(Tick::Things, EVERY);
            }
            None => {
                self.cancel(Tick::Things);
                self.things = Things::default();
                if !self.st.things.is_empty() {
                    self.st.things.clear();
                    self.dirty |= topic::CLOCK;
                }
            }
        }
    }
    pub fn things_are(&mut self, now: Vec<Now>) {
        // It may have been switched off while it was asked.
        if self.watches().is_none() {
            return;
        }
        let w = &mut self.things;
        w.silent = if now.is_empty() { w.silent + 1 } else { 0 };
        if !now.is_empty() {
            let at = util::local_now();
            let news = things::news(&self.st.cfg.things, &w.last, &now, smooth_core::i18n::decimal_comma());
            w.waiting.extend(news.into_iter().map(|(n, s)| (n, s, at)));
            w.last = things::keep(&w.last, &now);
        }
        if (!now.is_empty() || w.silent >= PATIENCE) && self.st.things != now {
            self.st.things = now;
            self.dirty |= topic::CLOCK;
        }
        self.tell_things();
    }
    /// Once somebody is there to read it.
    fn tell_things(&mut self) {
        if self.things.waiting.is_empty() || self.quiet() || util::idle() > GONE || self.st.toast.as_ref().is_some_and(|t| t.until > std::time::Instant::now()) {
            return;
        }
        let all = std::mem::take(&mut self.things.waiting);
        let now = util::local_now();
        let line = |(name, words, at): &(String, String, i64)| {
            let when = if now - at > 120 { format!(" · {}", self.st.clock(at.rem_euclid(86400) / 60)) } else { String::new() };
            (name.clone(), format!("{words}{when}"))
        };
        let lines: Vec<(String, String)> = all.iter().map(line).collect();
        match &lines[..] {
            [(name, words)] => self.say(&name.clone(), &words.clone()),
            many => {
                let last = many.iter().rev().take(3).map(|(n, w)| format!("{n}: {w}")).collect::<Vec<_>>().join(", ");
                self.say("Home Assistant", &last);
            }
        }
        if let Some(t) = &mut self.st.toast {
            t.to = To::Things;
            t.until += Duration::from_secs(4);
        }
    }
}
