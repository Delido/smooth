//! Handing files to other computers in the same network. `platform/share.rs` does it, this decides when.
use crate::app::{file, App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::share::PORT;
use smooth_core::store;
use smooth_platform::share::{self as os, Event, Host, Me, Trouble};
use std::collections::HashSet;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often it is asked who is there while somebody looks, and how long an answer counts.
const AGAIN: u64 = 3000;
const THERE: Duration = Duration::from_secs(15);
/// So many transfers stay in the list.
const KEPT: usize = 4;

/// What it takes to be found by others.
pub struct Door {
    me: Arc<Me>,
    trusted: Arc<Mutex<HashSet<String>>>,
    /// Nobody can come in once this is gone.
    _listener: Option<os::Listener>,
}

/// The name of a person or a computer without what stands behind it.
pub fn short(name: &str) -> &str {
    name.split(" · ").next().unwrap_or(name)
}

impl App {
    /// Listen while the island is on the bar, and only then.
    pub fn door(&mut self) {
        // The old one has to be closed first, as only one can listen.
        self.door = None;
        let on = self.st.cfg.bar.order.contains(&Island::Share);
        let s = &mut self.st.share;
        (s.trouble, s.known) = (false, vec![]);
        self.dirty |= topic::SHARE;
        if !on {
            return;
        }
        let mut memory: smooth_core::share::Memory = store::load(&file("share.json"));
        let name = Some(self.st.cfg.general.name.trim()).filter(|n| !n.is_empty()).or_else(|| self.st.user.split(' ').next()).unwrap_or("");
        let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
        let Ok(me) = Me::new(&[name, &pc].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "), &memory.secret).map(Arc::new) else {
            s.trouble = true;
            return;
        };
        if memory.secret != me.secret() {
            memory.secret = me.secret();
            let _ = store::save(&file("share.json"), &memory);
        }
        let trusted = Arc::new(Mutex::new(memory.known.iter().filter(|k| k.trusted).map(|k| k.key.clone()).collect::<HashSet<_>>()));
        s.known = memory.known;
        // Automatic checks stay on this computer, and Windows does not ask about them.
        let at = if self.run.hands_off { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let listener = os::downloads().and_then(|to| os::listen(SocketAddr::from((at, PORT)), Host::new(me.clone(), trusted.clone(), to, self.link.post(Msg::Share))).ok());
        s.trouble = listener.is_none();
        self.door = Some(Door { me, trusted, _listener: listener });
    }
    fn remember(&mut self, change: impl Fn(&mut smooth_core::share::Memory)) {
        let mut m: smooth_core::share::Memory = store::load(&file("share.json"));
        change(&mut m);
        let _ = store::save(&file("share.json"), &m);
        if let Some(d) = &self.door {
            *d.trusted.lock().unwrap() = m.known.iter().filter(|k| k.trusted).map(|k| k.key.clone()).collect();
        }
        self.st.share.known = m.known;
        self.dirty |= topic::SHARE | topic::VIEW;
    }

    pub fn open_share(&mut self) {
        self.st.share.files.clear();
        if self.door.is_none() || self.st.share.trouble {
            self.door();
        }
        self.look_for_peers();
    }
    /// Goes on for as long as somebody looks.
    pub fn look_for_peers(&mut self) {
        if self.st.share.looking || self.panel() != Some(&What::Share) {
            return;
        }
        if let Some(d) = &self.door {
            self.st.share.looking = true;
            os::look(d.me.clone(), PORT, self.link.post(Msg::Share));
        }
        self.dirty |= topic::SHARE;
    }

    pub fn hand(&mut self, h: Hand, monitor: isize) {
        self.dirty |= topic::SHARE;
        match h {
            Hand::Choose => self.choose_files(None),
            Hand::Clear => self.st.share.files.clear(),
            Hand::To(key) if self.st.share.files.is_empty() => self.choose_files(Some(key)),
            Hand::To(key) => {
                let files = std::mem::take(&mut self.st.share.files);
                self.give(&key, files);
            }
            Hand::Answer(yes, always) => {
                let Some((id, tx)) = self.st.share.ask.take() else { return };
                if let Some(m) = self.st.share.moves.iter().find(|m| m.id == id).filter(|_| yes && always) {
                    let (key, who) = (m.key.clone(), m.who.clone());
                    self.remember(|m| m.met(&key, &who, true));
                }
                let _ = tx.send(yes);
            }
            Hand::Stop(id) => {
                if let Some(m) = self.st.share.moves.iter().find(|m| m.id == id) {
                    m.stop.stop();
                }
            }
            Hand::Forget(key) => self.remember(|m| m.forget(&key)),
            Hand::Chosen(key, files) => {
                self.open(What::Share, Some(monitor), None);
                match key {
                    Some(k) => self.give(&k, files),
                    None => self.st.share.files = files,
                }
            }
        }
    }
    fn choose_files(&mut self, key: Option<String>) {
        let link = self.link.clone();
        smooth_platform::util::thread("files", move || {
            let files = crate::pick::files();
            if !files.is_empty() {
                link.send(Msg::Chosen(key, files));
            }
        });
    }
    pub fn give(&mut self, key: &str, files: Vec<String>) {
        if let (Some(d), Some((p, _))) = (&self.door, self.st.share.peers.iter().find(|p| p.0.key == key)) {
            os::send(d.me.clone(), p.clone(), files, self.link.post(Msg::Share));
        }
    }

    pub fn shared(&mut self, e: Event) {
        self.dirty |= topic::SHARE;
        let seen = self.panel() == Some(&What::Share);
        let s = &mut self.st.share;
        match e {
            Event::Found(p) => match s.peers.iter_mut().find(|x| x.0.key == p.key) {
                Some(x) => *x = (p, Instant::now()),
                None => {
                    s.peers.push((p, Instant::now()));
                    s.peers.sort_by_key(|p| p.0.name.to_lowercase());
                }
            },
            Event::Looked => {
                s.peers.retain(|p| p.1.elapsed() < THERE);
                (s.looking, s.looked) = (false, true);
                if seen {
                    self.later(Tick::Share, AGAIN);
                }
            }
            Event::Begin(id, b) => {
                // Whoever is trusted cannot call themselves something else.
                let who = s.known.iter().find(|k| k.key == b.key && k.trusted).map_or(b.who, |k| k.name.clone());
                s.moves.insert(0, Move { id, out: b.out, who, key: b.key, title: b.title, count: b.count, size: b.size, done: None, code: None, stop: b.stop, end: None });
                while s.moves.len() > KEPT {
                    let Some(i) = s.moves.iter().rposition(|m| m.end.is_some()) else { break };
                    s.moves.remove(i);
                }
            }
            Event::Code(id, code) => {
                if let Some(m) = s.moves.iter_mut().find(|m| m.id == id) {
                    m.code = Some(code);
                }
            }
            Event::Ask(id, tx) => {
                s.ask = Some((id, tx));
                let Some(m) = s.moves.iter().find(|m| m.id == id) else { return };
                let (title, body) = (tr("{} would like to send you something").replace("{}", short(&m.who)), m.what());
                if !seen {
                    self.say_to(&title, &body, To::Share);
                }
            }
            Event::Moved(id, n) => {
                if let Some(m) = s.moves.iter_mut().find(|m| m.id == id) {
                    m.done = Some(n);
                }
            }
            Event::End(id, r) => {
                if s.ask.as_ref().is_some_and(|a| a.0 == id) {
                    s.ask = None;
                    if self.st.toast.as_ref().is_some_and(|t| t.to == To::Share) {
                        self.st.toast = None;
                        self.dirty |= topic::NOTES;
                    }
                }
                let s = &mut self.st.share;
                let Some(m) = s.moves.iter_mut().find(|m| m.id == id) else { return };
                m.end = Some(r.clone());
                let (out, who, key, body) = (m.out, m.who.clone(), m.key.clone(), m.what());
                let sorry = m.trouble();
                match r {
                    Ok(at) => {
                        if self.st.share.known.iter().all(|k| k.key != key) {
                            self.remember(|m| m.met(&key, &who, false));
                        }
                        if !seen {
                            let words = if out { tr("Sent to {}") } else { tr("Received from {}") };
                            self.say_to(&words.replace("{}", short(&who)), &body, at.map_or(To::Share, To::File));
                        }
                    }
                    // Somebody here has just decided that.
                    Err(Trouble::Stopped) => {}
                    Err(Trouble::Declined) if !out => {}
                    Err(_) if !seen => self.say_to(&sorry.unwrap_or_default(), &body, To::Share),
                    Err(_) => {}
                }
            }
        }
    }
    pub fn say_to(&mut self, title: &str, body: &str, to: To) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = to;
            t.until += Duration::from_secs(6);
        }
    }
}
