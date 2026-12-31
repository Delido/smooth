//! A key with others held down, as somebody chose it for something of the shell.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// The number Windows has for the key.
    pub key: u16,
}

/// Keys that are not called by their letter or number.
const NAMES: &[(u16, &str)] = &[
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x13, "Pause"),
    (0x1B, "Esc"),
    (0x20, "Space"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2C, "Print"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
];

/// Why a combination cannot be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// It would be in the way of typing.
    Bare,
    /// Windows or every program needs it.
    Taken,
}

impl Combo {
    pub fn parse(s: &str) -> Option<Combo> {
        let mut c = Combo::default();
        let mut parts = s.split('+').map(str::trim).peekable();
        while let Some(p) = parts.next() {
            if parts.peek().is_none() {
                c.key = number(p)?;
                return Some(c);
            }
            match p.to_lowercase().as_str() {
                "ctrl" => c.ctrl = true,
                "alt" => c.alt = true,
                "shift" => c.shift = true,
                "win" => c.win = true,
                _ => return None,
            }
        }
        None
    }
    /// As it is kept in the settings. `parse` understands it.
    pub fn text(self) -> String {
        self.with(&name(self.key))
    }
    /// The same with another name for the key, such as the one that is printed on it.
    pub fn with(self, key: &str) -> String {
        let held = [(self.win, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")];
        held.into_iter().filter(|h| h.0).map(|h| h.1).chain([key]).collect::<Vec<_>>().join("+")
    }
    pub fn check(self) -> Result<Combo, No> {
        let function = (0x70..=0x87).contains(&self.key);
        let (only_alt, only_ctrl) = (self.alt && !self.ctrl && !self.win, self.ctrl && !self.alt && !self.win && !self.shift);
        match self.key {
            // Win+L never gets here in time, Alt+F4, Alt+Tab, Alt+Esc and Alt+Space belong to all windows.
            0x4C if self.win && !self.ctrl && !self.alt && !self.shift => Err(No::Taken),
            0x73 | 0x09 | 0x1B | 0x20 if only_alt => Err(No::Taken),
            0x1B if self.ctrl || self.win => Err(No::Taken),
            // Copying, pasting and the like.
            _ if only_ctrl && !function => Err(No::Taken),
            // Nobody has those by accident; the first twelve mean something to programs.
            _ if function && self.key >= 0x7C => Ok(self),
            _ if self.ctrl || self.alt || self.win => Ok(self),
            _ => Err(No::Bare),
        }
    }
}
fn name(key: u16) -> String {
    match key {
        0x30..=0x39 | 0x41..=0x5A => char::from(key as u8).to_string(),
        0x60..=0x69 => format!("Num{}", key - 0x60),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        _ => NAMES.iter().find(|n| n.0 == key).map_or_else(|| format!("Key{key}"), |n| n.1.into()),
    }
}
fn number(s: &str) -> Option<u16> {
    let one = s.to_uppercase();
    if let [b @ (b'0'..=b'9' | b'A'..=b'Z')] = one.as_bytes() {
        return Some(*b as u16);
    }
    let after = |p: &str, most: u16| one.strip_prefix(p)?.parse::<u16>().ok().filter(|n| *n <= most);
    NAMES
        .iter()
        .find(|n| n.1.eq_ignore_ascii_case(s))
        .map(|n| n.0)
        .or_else(|| after("NUM", 9).map(|n| 0x60 + n))
        .or_else(|| after("F", 24).filter(|n| *n > 0).map(|n| 0x6F + n))
        .or_else(|| after("KEY", 254).filter(|n| *n > 0))
}

/// All that were chosen: the combination, and what it is for.
pub type Combos = BTreeMap<String, String>;

pub fn of(all: &Combos, what: &str) -> Option<Combo> {
    all.iter().find(|(_, w)| *w == what).and_then(|(c, _)| Combo::parse(c))
}
/// Each thing has one combination, and each combination is for one thing.
pub fn give(all: &mut Combos, what: &str, c: Option<Combo>) {
    all.retain(|k, w| w != what && Combo::parse(k) != c);
    if let Some(c) = c {
        all.insert(c.text(), what.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        for s in ["Ctrl+Alt+T", "Win+Shift+F5", "Alt+Left", "Win+Ctrl+Alt+Shift+9", "Ctrl+Alt+Num3", "F13", "Ctrl+Alt+Key186", "Win+Space"] {
            assert_eq!(Combo::parse(s).unwrap().text(), s);
        }
        assert_eq!(Combo::parse(" alt + ctrl + t ").unwrap().text(), "Ctrl+Alt+T");
        for s in ["", "Ctrl+", "Strg+T", "Ctrl+Foo", "F25", "F0", "Key999", "Ctrl+Alt"] {
            assert_eq!(Combo::parse(s), None, "{s}");
        }
        assert_eq!(Combo::parse("Ctrl+Alt+Key186").unwrap().with("Ü"), "Ctrl+Alt+Ü");
    }
    #[test]
    fn typing_and_windows_come_first() {
        let c = |s: &str| Combo::parse(s).unwrap().check();
        for s in ["T", "Shift+T", "F5", "Shift+F5", "Space"] {
            assert_eq!(c(s), Err(No::Bare), "{s}");
        }
        for s in ["Ctrl+C", "Win+L", "Alt+F4", "Alt+Tab", "Alt+Space", "Ctrl+Shift+Esc"] {
            assert_eq!(c(s), Err(No::Taken), "{s}");
        }
        for s in ["Ctrl+Alt+T", "Win+T", "Alt+T", "Ctrl+Shift+T", "Ctrl+F5", "F13", "Win+Space", "Win+Ctrl+L"] {
            assert!(c(s).is_ok(), "{s}");
        }
    }
    #[test]
    fn one_for_each() {
        let mut all = Combos::new();
        give(&mut all, "a", Combo::parse("Ctrl+Alt+A"));
        give(&mut all, "a", Combo::parse("Ctrl+Alt+B"));
        assert_eq!((all.len(), of(&all, "a").unwrap().text()), (1, "Ctrl+Alt+B".into()));
        give(&mut all, "b", Combo::parse("Ctrl+Alt+B"));
        assert_eq!((of(&all, "a"), all.len()), (None, 1));
        give(&mut all, "b", None);
        assert!(all.is_empty());
    }
}
