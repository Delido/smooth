//! Files from one computer to another in the same network, without anybody in between.
//!
//! Everything after the first contact is encrypted with the Noise protocol (`XX`), in which both sides prove who they are
//! by their keys. Whether a key belongs to the right person is up to the people: both see the same six digits.
use crate::{util, Post};
use smooth_core::share::*;
use snow::{Builder, HandshakeState, TransportState};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Power::{SetThreadExecutionState, ES_SYSTEM_REQUIRED};
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

const NOISE: &str = "Noise_XX_25519_ChaChaPoly_BLAKE2s";
const PROLOGUE: &[u8] = b"smooth-share 1";
/// What fits in one message of Noise, with room for its seal.
const CHUNK: usize = 60_000;
/// Enough for the names of many files.
const LONGEST: usize = 6 << 20;
const QUICK: Duration = Duration::from_secs(10);
const SLOW: Duration = Duration::from_secs(30);
/// How long a question waits for somebody to answer it.
const PATIENCE: Duration = Duration::from_secs(120);
/// Connections at once; more than a family needs.
const CROWD: usize = 8;

/// This computer, as others see it.
#[derive(Clone, Debug)]
pub struct Me {
    pub name: String,
    secret: Vec<u8>,
    pub key: String,
}
impl Me {
    /// `secret`: from last time. Without a good one there is a new pair of keys.
    pub fn new(name: &str, secret: &str) -> io::Result<Me> {
        let secret = unhex(secret).filter(|s| s.len() == 32);
        let secret = match secret {
            Some(s) => s,
            None => builder().generate_keypair().map_err(wrong)?.private,
        };
        let key = public(&secret)?;
        Ok(Me { name: label(name), secret, key })
    }
    pub fn secret(&self) -> String {
        hex(&self.secret)
    }
}
fn builder() -> Builder<'static> {
    Builder::new(NOISE.parse().unwrap())
}
fn public(secret: &[u8]) -> io::Result<String> {
    use snow::resolvers::{CryptoResolver, DefaultResolver};
    let mut dh = DefaultResolver.resolve_dh(&snow::params::DHChoice::Curve25519).ok_or_else(|| wrong("no curve"))?;
    dh.set(secret);
    Ok(hex(dh.pubkey()))
}
fn wrong(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub name: String,
    pub key: String,
    pub at: SocketAddr,
}

/// Why nothing came of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    Declined,
    Busy,
    /// The other side is gone, or was never there.
    Gone,
    /// It answered with another key than before.
    Stranger,
    /// One of the two people has stopped it.
    Stopped,
    /// Reading or writing files did not work: what Windows says.
    Files(String),
}

/// Ends a transfer, whatever it is waiting for.
#[derive(Clone, Default)]
pub struct Stop(Arc<(AtomicBool, Mutex<Option<TcpStream>>)>);
impl Stop {
    fn new(s: Option<&TcpStream>) -> Stop {
        Stop(Arc::new((AtomicBool::new(false), Mutex::new(s.and_then(|s| s.try_clone().ok())))))
    }
    pub fn stop(&self) {
        self.0 .0.store(true, SeqCst);
        if let Some(s) = &*self.0 .1.lock().unwrap() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
    fn stopped(&self) -> bool {
        self.0 .0.load(SeqCst)
    }
    fn holds(&self, s: &TcpStream) {
        *self.0 .1.lock().unwrap() = s.try_clone().ok();
        if self.stopped() {
            self.stop();
        }
    }
}

pub struct Begin {
    pub out: bool,
    pub who: String,
    pub key: String,
    /// The first name, and how many files there are.
    pub title: String,
    pub count: usize,
    pub size: u64,
    pub stop: Stop,
}
pub enum Event {
    Found(Peer),
    /// The search is over.
    Looked,
    /// A transfer, known by its number from here on.
    Begin(u64, Begin),
    /// Both sides see these digits while the question is open.
    Code(u64, String),
    /// May they send that? Needs an answer.
    Ask(u64, Sender<bool>),
    /// So many bytes are there. The first one means that the answer was yes.
    Moved(u64, u64),
    /// Where the first file is now, for those that came here.
    End(u64, Result<Option<String>, Trouble>),
}

pub fn number() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, SeqCst) + 1
}
fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut b = [0; N];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(wrong)?;
    Ok(b)
}

pub fn downloads() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}

// The encrypted line.

struct Line {
    s: TcpStream,
    t: TransportState,
    sealed: Vec<u8>,
}
fn put(s: &mut TcpStream, b: &[u8]) -> io::Result<()> {
    let mut f = Vec::with_capacity(b.len() + 2);
    f.extend((b.len() as u16).to_be_bytes());
    f.extend(b);
    s.write_all(&f)
}
fn get(s: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut n = [0; 2];
    s.read_exact(&mut n)?;
    let mut b = vec![0; u16::from_be_bytes(n) as usize];
    s.read_exact(&mut b)?;
    Ok(b)
}
fn say(h: &mut HandshakeState, s: &mut TcpStream) -> io::Result<()> {
    let mut b = [0; 512];
    let n = h.write_message(&[], &mut b).map_err(wrong)?;
    put(s, &b[..n])
}
fn hear(h: &mut HandshakeState, s: &mut TcpStream) -> io::Result<()> {
    let b = get(s)?;
    h.read_message(&b, &mut [0; 512]).map(|_| ()).map_err(wrong)
}

impl Line {
    /// Agree on keys. Gives the key of the other side and the digits to compare.
    fn open(mut s: TcpStream, me: &Me, first: bool) -> io::Result<(Line, String, String)> {
        s.set_nonblocking(false)?;
        s.set_nodelay(true)?;
        s.set_read_timeout(Some(QUICK))?;
        s.set_write_timeout(Some(SLOW))?;
        let b = builder().local_private_key(&me.secret).and_then(|b| b.prologue(PROLOGUE)).map_err(wrong)?;
        let mut h = if first { b.build_initiator() } else { b.build_responder() }.map_err(wrong)?;
        if first {
            say(&mut h, &mut s)?;
            hear(&mut h, &mut s)?;
            say(&mut h, &mut s)?;
        } else {
            hear(&mut h, &mut s)?;
            say(&mut h, &mut s)?;
            hear(&mut h, &mut s)?;
        }
        let key = hex(h.get_remote_static().ok_or_else(|| wrong("no key"))?);
        let hash = h.get_handshake_hash().to_vec();
        let mut l = Line { s, t: h.into_transport_mode().map_err(wrong)?, sealed: vec![0; 65535] };
        // Somebody in the middle would have to make two sums end in the same six digits. As the first side
        // has to commit itself before it hears the other's number, there is only one try and no time to calculate.
        let mine: [u8; 32] = random()?;
        let (a, b) = if first {
            l.write(util::sha256(&mine).as_bytes())?;
            let theirs = l.read(LONGEST)?;
            l.write(&mine)?;
            (mine.to_vec(), theirs)
        } else {
            let promise = l.read(LONGEST)?;
            l.write(&mine)?;
            let theirs = l.read(LONGEST)?;
            if promise.is_empty() || util::sha256(&theirs).as_bytes() != promise {
                return Err(wrong("a broken promise"));
            }
            (theirs, mine.to_vec())
        };
        if a.len() != 32 || b.len() != 32 {
            return Err(wrong("not a number"));
        }
        let code = code(&util::sha256(&[hash, a, b].concat())).ok_or_else(|| wrong("no sum"))?;
        Ok((l, key, code))
    }
    fn seal(&mut self, b: &[u8]) -> io::Result<()> {
        // The length goes in front in the same write, or every piece would be two packets.
        let n = self.t.write_message(b, &mut self.sealed[2..]).map_err(wrong)?;
        self.sealed[..2].copy_from_slice(&(n as u16).to_be_bytes());
        self.s.write_all(&self.sealed[..n + 2])
    }
    fn unseal(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut n = [0; 2];
        self.s.read_exact(&mut n)?;
        let n = u16::from_be_bytes(n) as usize;
        self.s.read_exact(&mut self.sealed[..n])?;
        self.t.read_message(&self.sealed[..n], out).map_err(wrong)
    }
    /// A message of any length. The first byte of each piece says whether another one follows.
    fn write(&mut self, b: &[u8]) -> io::Result<()> {
        let mut parts = b.chunks(CHUNK).peekable();
        if parts.peek().is_none() {
            return self.seal(&[0]);
        }
        while let Some(p) = parts.next() {
            let more = parts.peek().is_some() as u8;
            self.seal(&[&[more], p].concat())?;
        }
        Ok(())
    }
    fn read(&mut self, most: usize) -> io::Result<Vec<u8>> {
        let (mut all, mut b) = (vec![], vec![0; 65535]);
        loop {
            let n = self.unseal(&mut b)?;
            if n == 0 || all.len() + n > most {
                return Err(wrong("too long"));
            }
            all.extend(&b[1..n]);
            if b[0] == 0 {
                return Ok(all);
            }
        }
    }
    fn tell(&mut self, a: Answer) -> io::Result<()> {
        self.write(&serde_json::to_vec(&a)?)
    }
    fn told(&mut self) -> io::Result<Answer> {
        Ok(serde_json::from_slice(&self.read(100)?)?)
    }
    /// The other side has hung up while nothing was to be said.
    fn dead(&self) -> bool {
        let _ = self.s.set_nonblocking(true);
        let r = self.s.peek(&mut [0]);
        let _ = self.s.set_nonblocking(false);
        match r {
            Ok(n) => n == 0,
            Err(e) => e.kind() != io::ErrorKind::WouldBlock,
        }
    }
}

/// Tells how far it is, a few times a second.
struct Meter<'a> {
    id: u64,
    done: u64,
    last: Instant,
    post: &'a Post<Event>,
}
impl<'a> Meter<'a> {
    fn new(id: u64, post: &'a Post<Event>) -> Self {
        post(Event::Moved(id, 0));
        Meter { id, done: 0, last: Instant::now(), post }
    }
    fn add(&mut self, n: usize) {
        self.done += n as u64;
        if self.last.elapsed() > Duration::from_millis(200) {
            self.last = Instant::now();
            (self.post)(Event::Moved(self.id, self.done));
            // The computer should not fall asleep in the middle of it.
            unsafe { SetThreadExecutionState(ES_SYSTEM_REQUIRED) };
        }
    }
}

// Listening.

/// Answers those who look for computers and takes files, until it is dropped.
pub struct Listener {
    stop: Arc<AtomicBool>,
    pub at: SocketAddr,
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        // Both threads sleep in a call that only something arriving can end.
        let to = SocketAddr::from((Ipv4Addr::LOCALHOST, self.at.port()));
        let _ = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|s| s.send_to(b"", to));
        let _ = TcpStream::connect_timeout(&to, Duration::from_millis(500));
    }
}

/// `trusted`: the keys whose files need no question.
#[derive(Clone)]
pub struct Host {
    pub me: Arc<Me>,
    pub trusted: Arc<Mutex<HashSet<String>>>,
    pub to: PathBuf,
    pub post: Post<Event>,
    asking: Arc<AtomicBool>,
}
impl Host {
    pub fn new(me: Arc<Me>, trusted: Arc<Mutex<HashSet<String>>>, to: PathBuf, post: Post<Event>) -> Host {
        Host { me, trusted, to, post, asking: Default::default() }
    }
}

/// `at`: port 0 takes any that is free.
pub fn listen(at: SocketAddr, host: Host) -> io::Result<Listener> {
    // The threads of one that was just dropped may need a moment to let go.
    let mut tries = 0;
    let tcp = loop {
        match TcpListener::bind(at) {
            Err(e) if e.kind() == io::ErrorKind::AddrInUse && tries < 5 => tries += 1,
            r => break r?,
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let at = tcp.local_addr()?;
    let udp = UdpSocket::bind(at)?;
    let stop = Arc::new(AtomicBool::new(false));
    let (end, me) = (stop.clone(), host.me.clone());
    util::thread("share: name", move || {
        let mut b = [0; 128];
        loop {
            // Windows also reports here that an earlier answer could not be delivered.
            let r = udp.recv_from(&mut b);
            if end.load(SeqCst) {
                return;
            }
            match r {
                Ok((n, from)) if near(from.ip()) => {
                    if let Some(mark) = asked(&b[..n]) {
                        let h = Hello { mark: mark.into(), name: me.name.clone(), key: me.key.clone(), port: at.port() };
                        let _ = udp.send_to(&serde_json::to_vec(&h).unwrap_or_default(), from);
                    }
                }
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    });
    let end = stop.clone();
    util::thread("share: door", move || {
        let crowd = Arc::new(AtomicUsize::new(0));
        loop {
            let r = tcp.accept();
            if end.load(SeqCst) {
                return;
            }
            let Ok((s, from)) = r else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            if !near(from.ip()) || crowd.load(SeqCst) >= CROWD {
                continue;
            }
            crowd.fetch_add(1, SeqCst);
            let (host, crowd) = (host.clone(), crowd.clone());
            util::thread("share: take", move || {
                take(s, &host);
                crowd.fetch_sub(1, SeqCst);
            });
        }
    });
    Ok(Listener { stop, at })
}
/// Only the own network, even if the computer can be reached from the internet.
fn near(a: IpAddr) -> bool {
    matches!(a, IpAddr::V4(a) if a.is_private() || a.is_link_local() || a.is_loopback())
}

fn take(s: TcpStream, host: &Host) {
    // Whoever does not get this far is not worth a word.
    let Ok((mut l, key, code)) = Line::open(s, &host.me, false) else { return };
    let Some(offer) = l.read(LONGEST).ok().and_then(|b| Offer::read(&b)) else { return };
    let trusted = host.trusted.lock().unwrap().contains(&key);
    if !trusted && host.asking.swap(true, SeqCst) {
        let _ = l.tell(Answer::Busy);
        return;
    }
    let (id, stop, post) = (number(), Stop::new(Some(&l.s)), &host.post);
    let title = path(&offer.items[0].name).map_or(String::new(), |p| p[0].clone());
    post(Event::Begin(id, Begin { out: false, who: offer.from.clone(), key, title, count: offer.items.len(), size: offer.size(), stop: stop.clone() }));
    let yes = trusted || {
        let (tx, rx) = channel();
        post(Event::Code(id, code));
        post(Event::Ask(id, tx));
        let since = Instant::now();
        let r = loop {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(yes) => break Some(yes),
                Err(RecvTimeoutError::Timeout) if !l.dead() && since.elapsed() < PATIENCE => {}
                Err(_) => break None,
            }
        };
        host.asking.store(false, SeqCst);
        match r {
            Some(yes) => yes,
            None => {
                let _ = l.tell(Answer::No);
                return post(Event::End(id, Err(if stop.stopped() { Trouble::Stopped } else { Trouble::Gone })));
            }
        }
    };
    if !yes {
        let _ = l.tell(Answer::No);
        return post(Event::End(id, Err(Trouble::Declined)));
    }
    let r = l.tell(Answer::Yes).map_err(|_| Trouble::Gone).and_then(|()| store(&mut l, &offer, &host.to, &mut Meter::new(id, post)));
    let r = match r {
        Ok(p) => l.tell(Answer::Done).map(|()| Some(p.to_string_lossy().into_owned())).map_err(|_| Trouble::Gone),
        Err(Trouble::Files(e)) => {
            let _ = l.tell(Answer::Trouble);
            Err(Trouble::Files(e))
        }
        Err(e) => Err(e),
    };
    post(Event::End(id, r.map_err(|e| if stop.stopped() { Trouble::Stopped } else { e })));
}

fn files(e: io::Error) -> Trouble {
    Trouble::Files(e.to_string())
}
/// Gives the first thing that is there now: a file or the folder it is in.
fn store(l: &mut Line, offer: &Offer, to: &Path, meter: &mut Meter) -> Result<PathBuf, Trouble> {
    fs::create_dir_all(to).map_err(files)?;
    let _ = l.s.set_read_timeout(Some(SLOW));
    // A folder keeps its files together, also when there was one of that name already.
    let mut folders: HashMap<String, String> = HashMap::new();
    let (mut first, mut b) = (None, vec![0; 65535]);
    for i in &offer.items {
        let mut p = path(&i.name).ok_or(Trouble::Gone)?;
        let name = p.pop().ok_or(Trouble::Gone)?;
        let mut dir = to.to_path_buf();
        if !p.is_empty() {
            let top = p.remove(0);
            // Windows does not tell large and small letters apart.
            let real = folders.entry(top.to_lowercase()).or_insert_with(|| free(&top, |n| to.join(n).exists()));
            dir.push(&*real);
            first.get_or_insert_with(|| dir.clone());
            dir.extend(p);
            fs::create_dir_all(&dir).map_err(files)?;
        }
        let part = |n: &str| dir.join(format!("{n}.part"));
        let name = free(&name, |n| dir.join(n).exists() || part(n).exists());
        let (file, half) = (dir.join(&name), part(&name));
        let r = write(l, &half, i.size, &mut b, meter).and_then(|()| fs::rename(&half, &file).map_err(files));
        if r.is_err() {
            let _ = fs::remove_file(&half);
            return r.map(|()| file);
        }
        first.get_or_insert(file);
    }
    first.ok_or(Trouble::Gone)
}
fn write(l: &mut Line, to: &Path, size: u64, b: &mut [u8], meter: &mut Meter) -> Result<(), Trouble> {
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(to).map_err(files)?;
    let mut left = size;
    while left > 0 {
        let n = l.unseal(b).map_err(|_| Trouble::Gone)?;
        if n == 0 || n as u64 > left {
            return Err(Trouble::Gone);
        }
        f.write_all(&b[..n]).map_err(files)?;
        left -= n as u64;
        meter.add(n);
    }
    drop(f);
    // As browsers do, so that Windows is careful with a program that came this way. Not every disk can keep that.
    let mut mark = to.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    let _ = fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
    Ok(())
}

// Looking for others, and sending.

/// Ask who is there. Each one is reported as often as it answers.
pub fn look(me: Arc<Me>, port: u16, post: Post<Event>) {
    util::thread("share: look", move || {
        seek(&me.key, port, &post);
        post(Event::Looked);
    });
}
fn seek(own: &str, port: u16, post: &Post<Event>) {
    let Ok(mark) = random::<8>().map(|m| hex(&m)) else { return };
    // What is sent to everybody leaves by one network only, so each gets its own. This name stands for all addresses of this computer.
    let all = ("..localmachine", 0).to_socket_addrs().into_iter().flatten().filter(|a| near(a.ip())).chain([SocketAddr::from((Ipv4Addr::LOCALHOST, 0))]);
    let socks: Vec<(UdpSocket, SocketAddr)> = all
        .filter_map(|a| {
            let s = UdpSocket::bind(a).ok()?;
            s.set_broadcast(true).ok()?;
            s.set_nonblocking(true).ok()?;
            let to = if a.ip().is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::BROADCAST };
            Some((s, SocketAddr::from((to, port))))
        })
        .collect();
    // A packet can get lost, so it is asked more than once.
    for wait in [300, 700, 1200] {
        for (s, to) in &socks {
            let _ = s.send_to(question(&mark).as_bytes(), to);
        }
        let until = Instant::now() + Duration::from_millis(wait);
        while Instant::now() < until {
            for (s, _) in &socks {
                let mut b = [0; 1024];
                while let Ok((n, from)) = s.recv_from(&mut b) {
                    if let Some(h) = hello(&b[..n], &mark).filter(|h| h.key != own && near(from.ip())) {
                        post(Event::Found(Peer { name: h.name, key: h.key, at: SocketAddr::new(from.ip(), h.port) }));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

/// Files, and what is in folders, with the names they are to have on the other side.
fn collect(list: &[String]) -> io::Result<Vec<(PathBuf, Item)>> {
    fn add(p: PathBuf, name: String, out: &mut Vec<(PathBuf, Item)>) -> io::Result<()> {
        let m = fs::metadata(&p)?;
        if m.is_dir() {
            let mut inside = fs::read_dir(&p)?.collect::<io::Result<Vec<_>>>()?;
            inside.sort_by_key(|e| e.file_name());
            for e in inside {
                // A link in a folder may lead anywhere, even back to it.
                if !e.file_type()?.is_symlink() {
                    add(e.path(), format!("{name}/{}", e.file_name().to_string_lossy()), out)?;
                }
            }
        } else if out.len() == MOST {
            return Err(wrong(format!("> {MOST}")));
        } else {
            out.push((p, Item { name, size: m.len() }));
        }
        Ok(())
    }
    let mut out = vec![];
    for p in list {
        let p = PathBuf::from(p);
        // A whole drive has no name of its own.
        let name = p.file_name().map_or_else(|| p.to_string_lossy().replace([':', '\\'], ""), |n| n.to_string_lossy().into_owned());
        add(p, name, &mut out)?;
    }
    if out.is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(out)
}

/// Send files and what is in folders.
pub fn send(me: Arc<Me>, to: Peer, list: Vec<String>, post: Post<Event>) {
    util::thread("share: send", move || {
        let (id, stop) = (number(), Stop::new(None));
        let title = list.first().map_or(String::new(), |p| Path::new(p).file_name().map_or(p.clone(), |n| n.to_string_lossy().into_owned()));
        let begin = |count, size| post(Event::Begin(id, Begin { out: true, who: to.name.clone(), key: to.key.clone(), title: title.clone(), count, size, stop: stop.clone() }));
        let r = match collect(&list) {
            Ok(items) => {
                begin(items.len(), items.iter().map(|i| i.1.size).sum());
                give(&me, &to, items, id, &stop, &post)
            }
            Err(e) => {
                begin(list.len(), 0);
                Err(files(e))
            }
        };
        post(Event::End(id, r.map(|()| None).map_err(|e| if stop.stopped() { Trouble::Stopped } else { e })));
    });
}
fn give(me: &Me, to: &Peer, items: Vec<(PathBuf, Item)>, id: u64, stop: &Stop, post: &Post<Event>) -> Result<(), Trouble> {
    let gone = |_: io::Error| Trouble::Gone;
    let s = TcpStream::connect_timeout(&to.at, Duration::from_secs(5)).map_err(gone)?;
    stop.holds(&s);
    let (mut l, key, code) = Line::open(s, me, true).map_err(gone)?;
    if key != to.key {
        return Err(Trouble::Stranger);
    }
    let (paths, items): (Vec<_>, Vec<_>) = items.into_iter().unzip();
    let sizes: Vec<u64> = items.iter().map(|i| i.size).collect();
    let offer = serde_json::to_vec(&Offer { from: me.name.clone(), items }).map_err(|e| files(e.into()))?;
    if offer.len() + CHUNK > LONGEST {
        return Err(files(wrong(format!("> {MOST}"))));
    }
    l.write(&offer).map_err(gone)?;
    post(Event::Code(id, code));
    let _ = l.s.set_read_timeout(Some(PATIENCE + QUICK));
    match l.told().map_err(gone)? {
        Answer::Yes => {}
        Answer::Busy => return Err(Trouble::Busy),
        _ => return Err(Trouble::Declined),
    }
    let mut meter = Meter::new(id, post);
    let mut b = vec![0; CHUNK];
    for (p, size) in paths.iter().zip(sizes) {
        let mut f = fs::File::open(p).map_err(files)?;
        let mut left = size;
        while left > 0 {
            let most = left.min(CHUNK as u64) as usize;
            let n = f.read(&mut b[..most]).map_err(files)?;
            if n == 0 {
                // It has become shorter in the meantime.
                return Err(files(io::ErrorKind::UnexpectedEof.into()));
            }
            if l.seal(&b[..n]).is_err() {
                // The other side may have said why before it hung up.
                let _ = l.s.set_read_timeout(Some(Duration::from_secs(1)));
                return Err(if matches!(l.told(), Ok(Answer::Trouble)) { Trouble::Files(String::new()) } else { Trouble::Gone });
            }
            left -= n as u64;
            meter.add(n);
        }
    }
    match l.told().map_err(gone)? {
        Answer::Done => Ok(()),
        _ => Err(Trouble::Files(String::new())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    // Everything stays on 127.0.0.1, or Windows would ask about the firewall.
    const HERE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);

    fn post() -> (Post<Event>, Receiver<Event>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        (Arc::new(move |e| drop(tx.lock().unwrap().send(e))), rx)
    }
    fn next(rx: &Receiver<Event>) -> Event {
        rx.recv_timeout(Duration::from_secs(20)).expect("nothing happened")
    }
    fn end(rx: &Receiver<Event>) -> Result<Option<String>, Trouble> {
        loop {
            if let Event::End(_, r) = next(rx) {
                return r;
            }
        }
    }
    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("smooth-share-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn file(&self, name: &str, b: &[u8]) -> String {
            let p = self.0.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, b).unwrap();
            p.to_string_lossy().into_owned()
        }
        fn list(&self) -> Vec<String> {
            let mut v: Vec<String> = fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            v.sort();
            v
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    struct Pair {
        anna: Arc<Me>,
        paul: Peer,
        trusted: Arc<Mutex<HashSet<String>>>,
        to: Dir,
        rx: Receiver<Event>,
        listener: Listener,
    }
    fn pair(name: &str) -> Pair {
        let (anna, paul) = (Arc::new(Me::new("Anna", "").unwrap()), Arc::new(Me::new("Paul", "").unwrap()));
        let (to, trusted, (post, rx)) = (Dir::new(name), Arc::new(Mutex::new(HashSet::new())), post());
        let listener = listen(HERE, Host::new(paul.clone(), trusted.clone(), to.0.clone(), post)).unwrap();
        let paul = Peer { name: "Paul".into(), key: paul.key.clone(), at: listener.at };
        Pair { anna, paul, trusted, to, rx, listener }
    }

    #[test]
    fn keys_last() {
        let a = Me::new("Anna", "").unwrap();
        let b = Me::new("Anna", &a.secret()).unwrap();
        assert_eq!((&a.key, a.key.len()), (&b.key, 64));
        assert_ne!(a.key, Me::new("Anna", "broken").unwrap().key);
    }

    #[test]
    fn files_arrive_as_they_were() {
        let p = pair("arrive");
        let from = Dir::new("arrive-from");
        let big: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 / 3) as u8).collect();
        let list = [from.file("big.bin", &big), from.file("empty.txt", b""), from.file("other/big.bin", b"another one"), from.file("Fotos/a/b.txt", b"b"), from.file("Fotos/c.txt", b"c")];
        let folder = from.0.join("Fotos").to_string_lossy().into_owned();
        p.to.file("Fotos/old.txt", b"old");
        p.to.file("empty.txt", b"was here before");
        let (post, rx) = post();
        send(p.anna.clone(), p.paul.clone(), vec![list[0].clone(), list[1].clone(), list[2].clone(), folder], post);

        let Event::Begin(id, b) = next(&p.rx) else { panic!() };
        assert_eq!((b.who.as_str(), &b.key, b.title.as_str(), b.count, b.size), ("Anna", &p.anna.key, "big.bin", 5, 3_000_013));
        let Event::Code(_, theirs) = next(&p.rx) else { panic!() };
        let Event::Ask(i, answer) = next(&p.rx) else { panic!() };
        assert_eq!(i, id);
        let mine = loop {
            if let Event::Code(_, c) = next(&rx) {
                break c;
            }
        };
        assert_eq!(mine, theirs);
        assert_eq!(p.to.list(), ["Fotos", "empty.txt"], "nothing is written before the answer");
        answer.send(true).unwrap();
        assert_eq!(end(&rx), Ok(None));
        assert_eq!(end(&p.rx), Ok(Some(p.to.0.join("big.bin").to_string_lossy().into_owned())));
        assert_eq!(p.to.list(), ["Fotos", "Fotos (2)", "big (2).bin", "big.bin", "empty (2).txt", "empty.txt"]);
        let read = |n: &str| fs::read(p.to.0.join(n)).unwrap();
        assert!(read("big.bin") == big);
        assert!(read("big.bin:Zone.Identifier").ends_with(b"ZoneId=3\r\n"));
        assert_eq!([read("big (2).bin"), read("empty (2).txt"), read("empty.txt")], [b"another one".to_vec(), vec![], b"was here before".to_vec()]);
        assert_eq!([read("Fotos (2)/a/b.txt"), read("Fotos (2)/c.txt"), read("Fotos/old.txt")], [b"b".to_vec(), b"c".to_vec(), b"old".to_vec()]);
    }

    #[test]
    fn only_the_trusted_are_not_asked_about() {
        let p = pair("trust");
        let from = Dir::new("trust-from");
        let f = from.file("a.txt", b"a");
        let (post, rx) = post();
        let go = || send(p.anna.clone(), p.paul.clone(), vec![f.clone()], post.clone());
        go();
        let answer = loop {
            if let Event::Ask(_, a) = next(&p.rx) {
                break a;
            }
        };
        // Meanwhile there is no second question.
        go();
        assert_eq!(end(&rx), Err(Trouble::Busy));
        answer.send(false).unwrap();
        assert_eq!((end(&rx), end(&p.rx)), (Err(Trouble::Declined), Err(Trouble::Declined)));
        assert!(p.to.list().is_empty());
        p.trusted.lock().unwrap().insert(p.anna.key.clone());
        go();
        assert_eq!(end(&rx), Ok(None));
        loop {
            match next(&p.rx) {
                Event::Ask(..) => panic!("asked about somebody who is trusted"),
                Event::End(_, r) => break assert!(r.is_ok()),
                _ => {}
            }
        }
        assert_eq!(p.to.list(), ["a.txt"]);
    }

    #[test]
    fn stopping_and_strangers() {
        let p = pair("stop");
        let from = Dir::new("stop-from");
        let f = from.file("a.txt", b"a");
        let (post, rx) = post();
        // Somebody else answers under Paul's name.
        send(p.anna.clone(), Peer { key: "0".repeat(64), ..p.paul.clone() }, vec![f.clone()], post.clone());
        assert_eq!(end(&rx), Err(Trouble::Stranger));
        send(p.anna.clone(), p.paul.clone(), vec!["C:/no/such/file".into()], post.clone());
        assert!(matches!(end(&rx), Err(Trouble::Files(_))));
        // The question goes away with the one who asked.
        send(p.anna.clone(), p.paul.clone(), vec![f.clone()], post.clone());
        let Event::Begin(_, b) = next(&rx) else { panic!() };
        while !matches!(next(&p.rx), Event::Ask(..)) {}
        b.stop.stop();
        assert_eq!((end(&rx), end(&p.rx)), (Err(Trouble::Stopped), Err(Trouble::Gone)));
        // Nonsense does not disturb it, and once it is dropped nobody is there.
        TcpStream::connect(p.listener.at).unwrap().write_all(&[0, 200, 1, 2, 3]).unwrap();
        let at = p.listener.at;
        drop(p.listener);
        std::thread::sleep(Duration::from_millis(200));
        assert!(UdpSocket::bind(at).is_ok() && TcpListener::bind(at).is_ok());
        send(p.anna.clone(), p.paul.clone(), vec![f], post);
        assert_eq!(end(&rx), Err(Trouble::Gone));
        assert!(p.to.list().is_empty());
    }

    #[test]
    fn a_broken_transfer_leaves_nothing() {
        let p = pair("broken");
        p.trusted.lock().unwrap().insert(p.anna.key.clone());
        let s = TcpStream::connect(p.paul.at).unwrap();
        let (mut l, _, _) = Line::open(s, &p.anna, true).unwrap();
        let items = vec![Item { name: "..\\..\\x/half.bin".into(), size: 100 }];
        l.write(&serde_json::to_vec(&Offer { from: "Anna".into(), items }).unwrap()).unwrap();
        assert_eq!(l.told().unwrap(), Answer::Yes);
        l.seal(&[1; 50]).unwrap();
        drop(l);
        assert_eq!(end(&p.rx), Err(Trouble::Gone));
        assert_eq!(p.to.list(), ["x"]);
        assert_eq!(fs::read_dir(p.to.0.join("x")).unwrap().count(), 0);
    }

    /// Sends a small file to a copy of Smooth that runs here with `SMOOTH_TEST=1` and trusts this key:
    /// `cargo test -p smooth-platform -- --ignored --nocapture to_a_running_copy`.
    #[test]
    #[ignore]
    fn to_a_running_copy() {
        let me = Arc::new(Me::new("Test", &"07".repeat(32)).unwrap());
        println!("key {}", me.key);
        let (post, rx) = post();
        look(me.clone(), PORT, post.clone());
        let peer = loop {
            match next(&rx) {
                Event::Found(p) => break p,
                Event::Looked => return println!("nobody there"),
                _ => {}
            }
        };
        println!("found {}", peer.name);
        let from = Dir::new("running");
        send(me, peer, vec![from.file("smooth-share-test.txt", b"hello")], post);
        println!("{:?}", end(&rx));
    }

    #[test]
    fn they_find_each_other() {
        let p = pair("find");
        let (post, rx) = post();
        look(p.anna.clone(), p.listener.at.port(), post.clone());
        let Event::Found(f) = next(&rx) else { panic!() };
        assert_eq!(f, p.paul);
        while !matches!(next(&rx), Event::Looked) {}
        assert!(near("192.168.1.5".parse().unwrap()) && !near("8.8.8.8".parse().unwrap()) && !near("::1".parse().unwrap()));
    }
}
