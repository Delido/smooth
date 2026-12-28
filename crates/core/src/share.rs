//! Handing files to another computer in the same network: what is said on the way, and which names may be written.
use serde::{Deserialize, Serialize};

/// Where a Smooth that takes files listens, for questions (UDP) and for files (TCP).
pub const PORT: u16 = 41531;
/// More files than this are better sent as an archive.
pub const MOST: usize = 10_000;
const QUESTION: &str = "smooth-share 1 ";

/// Somebody looks for computers. `mark`: comes back in the answers.
pub fn question(mark: &str) -> String {
    format!("{QUESTION}{mark}")
}
pub fn asked(b: &[u8]) -> Option<&str> {
    let mark = std::str::from_utf8(b).ok()?.strip_prefix(QUESTION)?;
    (mark.len() == 16 && mark.bytes().all(|b| b.is_ascii_hexdigit())).then_some(mark)
}

/// The answer to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub mark: String,
    pub name: String,
    /// The public key, in hexadecimal letters. It is what a computer is known by.
    pub key: String,
    pub port: u16,
}
pub fn hello(b: &[u8], mark: &str) -> Option<Hello> {
    let mut h: Hello = serde_json::from_slice(b).ok()?;
    h.name = label(&h.name);
    let good = h.mark == mark && h.port > 0 && h.key.len() == 64 && h.key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    good.then_some(h)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// With the folders it is in, divided by `/`.
    pub name: String,
    pub size: u64,
}
/// What somebody would like to send.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub from: String,
    pub items: Vec<Item>,
}
impl Offer {
    /// From another computer, so nothing in it is taken for granted.
    pub fn read(b: &[u8]) -> Option<Offer> {
        let mut o: Offer = serde_json::from_slice(b).ok()?;
        o.from = label(&o.from);
        let whole = (1..=MOST).contains(&o.items.len()) && o.items.iter().all(|i| path(&i.name).is_some());
        (whole && o.items.iter().try_fold(0u64, |a, i| a.checked_add(i.size)).is_some()).then_some(o)
    }
    pub fn size(&self) -> u64 {
        self.items.iter().map(|i| i.size).sum()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    Yes,
    No,
    /// Another question is still open there.
    Busy,
    /// Everything has arrived.
    Done,
    /// It could not be written.
    Trouble,
}

/// Invisible signs, and those that turn the direction of writing and so can hide what a file is.
fn sly(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}
/// The name of a computer or a person, fit to be shown.
pub fn label(s: &str) -> String {
    let s: String = s.chars().filter(|c| !sly(*c)).take(40).collect();
    match s.trim() {
        "" => "?".into(),
        s => s.into(),
    }
}
/// A name from elsewhere as folders and a file that Windows can write, and that never lead out of where they are put.
pub fn path(name: &str) -> Option<Vec<String>> {
    let v: Vec<String> = name.split(['/', '\\']).filter(|p| !matches!(p.trim(), "" | "." | "..")).map(part).collect();
    (1..=32).contains(&v.len()).then_some(v)
}
fn part(s: &str) -> String {
    let s: String = s.chars().filter(|c| !sly(*c)).map(|c| if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') { '_' } else { c }).collect();
    // Windows drops dots and spaces at the end, and two names would become one.
    let mut s = s.trim_start().trim_end_matches(['.', ' ']).to_string();
    if s.chars().count() > 120 {
        let end = s.rfind('.').map(|i| s[i..].to_string()).filter(|e| e.chars().count() <= 12).unwrap_or_default();
        s = s.chars().take(120 - end.chars().count()).collect::<String>().trim_end_matches(['.', ' ']).to_string() + &end;
    }
    // These are devices, whatever comes after the dot.
    let stem = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ["COM", "LPT"].iter().any(|d| stem.strip_prefix(d).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))));
    if device || s.is_empty() {
        format!("_{s}")
    } else {
        s
    }
}
/// The name itself, or `name (2).txt` and so on if there is such a file already.
pub fn free(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, end) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    std::iter::once(name.to_string()).chain((2..).map(|n| format!("{stem} ({n}){end}"))).find(|n| !taken(n)).unwrap()
}

/// Six digits to compare, from a sum both sides have worked out.
pub fn code(sum: &str) -> Option<String> {
    let n = u64::from_str_radix(sum.get(..15)?, 16).ok()? % 1_000_000;
    Some(format!("{:03} {:03}", n / 1000, n % 1000))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub key: String,
    pub name: String,
    /// Its files are taken without a question.
    pub trusted: bool,
}
/// Kept in `share.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The private key of this computer.
    pub secret: String,
    pub known: Vec<Known>,
}
impl Memory {
    pub fn known(&self, key: &str) -> Option<&Known> {
        self.known.iter().find(|k| k.key == key)
    }
    pub fn trusts(&self, key: &str) -> bool {
        self.known(key).is_some_and(|k| k.trusted)
    }
    /// Files went there or came from there. Trust is only ever added here.
    pub fn met(&mut self, key: &str, name: &str, trusted: bool) {
        match self.known.iter_mut().find(|k| k.key == key) {
            Some(k) => (k.name, k.trusted) = (name.into(), k.trusted || trusted),
            None => self.known.push(Known { key: key.into(), name: name.into(), trusted }),
        }
    }
    pub fn forget(&mut self, key: &str) {
        self.known.retain(|k| k.key != key);
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len().is_multiple_of(2) && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_stay_where_they_are_put() {
        let p = |s| path(s).map(|v| v.join("/"));
        assert_eq!(p("Fotos/2026/Baum.jpg").as_deref(), Some("Fotos/2026/Baum.jpg"));
        assert_eq!(p("../../Windows/a.dll").as_deref(), Some("Windows/a.dll"));
        assert_eq!(p(r"C:\Users\x\a.txt").as_deref(), Some("C_/Users/x/a.txt"));
        assert_eq!(p(r"\\server\share\.. \a.txt").as_deref(), Some("server/share/a.txt"));
        assert_eq!(p("a.txt:hidden").as_deref(), Some("a.txt_hidden"));
        assert_eq!(p("a.exe. . ").as_deref(), Some("a.exe"));
        assert_eq!(p("photo\u{202e}gpj.exe").as_deref(), Some("photogpj.exe"));
        assert_eq!(["NUL", "con.txt", "COM1.log", "com10", "CONTRACT.pdf"].map(|s| p(s).unwrap()), ["_NUL", "_con.txt", "_COM1.log", "com10", "CONTRACT.pdf"]);
        assert_eq!([p(""), p(".."), p("/./..")], [None, None, None]);
        let long = p(&format!("{}.jpeg", "ä".repeat(300))).unwrap();
        assert!(long.chars().count() == 120 && long.ends_with("ä.jpeg"));
        assert!(path(&"a/".repeat(33)).is_none());
    }
    #[test]
    fn nothing_is_overwritten() {
        let there = ["a.txt", "a (2).txt", "b", ".env"];
        assert_eq!(["a.txt", "b", "c.txt", ".env"].map(|n| free(n, |x| there.contains(&x))), ["a (3).txt", "b (2)", "c.txt", ".env (2)"]);
    }
    #[test]
    fn what_comes_over_the_network() {
        let mark = "0123456789abcdef";
        assert_eq!(asked(question(mark).as_bytes()), Some(mark));
        assert_eq!(asked(b"smooth-share 1 \"},{"), None);
        let h = Hello { mark: mark.into(), name: "Paul\n\u{202e}".into(), key: "ab".repeat(32), port: 5 };
        let b = serde_json::to_vec(&h).unwrap();
        assert_eq!(hello(&b, mark).unwrap().name, "Paul");
        assert_eq!(hello(&b, "another"), None);
        assert_eq!(hello(&serde_json::to_vec(&Hello { key: "AB".repeat(32), ..h }).unwrap(), mark), None);
        let o = |items: &[(&str, u64)]| {
            let items = items.iter().map(|(n, s)| Item { name: n.to_string(), size: *s }).collect();
            Offer::read(&serde_json::to_vec(&Offer { from: " ".into(), items }).unwrap())
        };
        assert_eq!(o(&[("a", 1), ("b/c", 2)]).map(|o| (o.size(), o.from)), Some((3, "?".into())));
        assert_eq!([o(&[]), o(&[("..", 1)]), o(&[("a", u64::MAX), ("b", 1)])], [None, None, None]);
    }
    #[test]
    fn who_is_known() {
        let mut m = Memory::default();
        m.met("k", "Paul", false);
        assert!(m.known("k").is_some() && !m.trusts("k"));
        m.met("k", "Paul", true);
        m.met("k", "Paul's laptop", false);
        assert!(m.trusts("k") && m.known.len() == 1 && m.known[0].name == "Paul's laptop");
        m.forget("k");
        assert!(!m.trusts("k"));
    }
    #[test]
    fn digits_and_letters() {
        assert_eq!(code("00000000000002affff").as_deref(), Some("000 042"));
        assert_eq!([code(""), code("zzzzzzzzzzzzzzzz")], [None, None]);
        assert_eq!(unhex(&hex(&[0, 171, 255])), Some(vec![0, 171, 255]));
        assert_eq!([unhex("abc"), unhex("zz"), unhex("€a")], [None, None, None]);
    }
}
