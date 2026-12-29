//! Arrangements of windows: where each one stood, so that all of them can go back there later.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    /// What Windows calls the app, or else its file.
    pub app: String,
    /// Tells the windows of one program apart. A title may be nobody's business, so only its hash is kept.
    pub title: u64,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub maximized: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arrangement {
    pub name: String,
    pub spots: Vec<Spot>,
}

/// The same in every version of the program, unlike the hash of the standard library.
pub fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Which window goes to which spot. `open` are the app and the hash of the title of each window. First those that are the
/// same window for sure, then whatever else that program has open. Every window and every spot is used once.
pub fn assign(spots: &[Spot], open: &[(String, u64)]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for exact in [true, false] {
        for (s, spot) in spots.iter().enumerate() {
            if out.iter().any(|o| o.1 == s) {
                continue;
            }
            let fits = |(w, o): &(usize, &(String, u64))| !out.iter().any(|x| x.0 == *w) && o.0.eq_ignore_ascii_case(&spot.app) && (!exact || o.1 == spot.title);
            if let Some((w, _)) = open.iter().enumerate().find(fits) {
                out.push((w, s));
            }
        }
    }
    out
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}
/// Keep it under its name, in place of the one that had the name before.
pub fn keep(all: &mut Vec<Arrangement>, new: Arrangement) {
    match all.iter_mut().find(|a| same(&a.name, &new.name)) {
        Some(a) => *a = new,
        None => all.push(new),
    }
}
/// `Layout 1`, or the next number that is free.
pub fn free_name(all: &[Arrangement], pattern: &str) -> String {
    let name = |n: usize| pattern.replace("{}", &n.to_string());
    (1..).map(name).find(|n| !all.iter().any(|a| same(&a.name, n))).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spot(app: &str, title: &str) -> Spot {
        Spot { app: app.into(), title: hash(title), ..Default::default() }
    }
    fn open(app: &str, title: &str) -> (String, u64) {
        (app.into(), hash(title))
    }
    #[test]
    fn windows_find_their_spots() {
        let spots = [spot("code", "a"), spot("code", "b"), spot("game", "x"), spot("gone", "")];
        // The other way round, one with a new title, and a program that is not part of it.
        let now = [open("code", "b"), open("mail", "m"), open("CODE", "new"), open("game", "x"), open("code", "third")];
        let mut got = assign(&spots, &now);
        got.sort();
        assert_eq!(got, [(0, 1), (2, 0), (3, 2)]);
        assert!(assign(&spots, &[]).is_empty() && assign(&[], &now).is_empty());
    }
    #[test]
    fn names_are_kept_once() {
        let a = |name: &str, n: usize| Arrangement { name: name.into(), spots: vec![Spot::default(); n] };
        let mut all = vec![];
        keep(&mut all, a("Work", 1));
        keep(&mut all, a("Layout 1", 1));
        keep(&mut all, a("WORK", 3));
        assert_eq!(all, [a("WORK", 3), a("Layout 1", 1)]);
        assert_eq!(free_name(&all, "Layout {}"), "Layout 2");
    }
    #[test]
    fn survives_the_file() {
        let all = vec![Arrangement { name: "Ü".into(), spots: vec![Spot { x: -1920, title: u64::MAX, maximized: true, ..spot("a", "t") }] }];
        let text = serde_json::to_string(&all).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Arrangement>>(&text).unwrap(), all);
    }
}
