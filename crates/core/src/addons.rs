//! Add-ons: folders with a script that answers a search. What such a folder says about itself, and what its script says.
use serde::Deserialize;
use std::collections::BTreeMap;

/// `addon.toml` in the folder of an add-on.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub name: String,
    /// Typed first in the search, with a space behind it.
    pub word: String,
    pub about: String,
    pub glyph: String,
    /// The program and what it is started with. Without it `main.ps1` is run.
    pub run: Vec<String>,
    /// It always answers with everything it has, and Smooth searches in that.
    pub whole: bool,
    pub settings: Vec<Setting>,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Setting {
    pub key: String,
    pub name: String,
    pub hint: String,
    /// Kept encrypted, and never shown again.
    pub secret: bool,
    /// It works without.
    pub optional: bool,
    /// The page where one gets it. `{server}` in it is the setting with that key.
    pub link: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Addon {
    /// The name of its folder.
    pub id: String,
    pub dir: String,
    pub is: Manifest,
}
impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let mut m: Manifest = toml::from_str(text).map_err(|e| e.message().to_string())?;
        m.word = m.word.trim().to_lowercase();
        if m.name.trim().is_empty() || m.word.is_empty() || m.word.contains(char::is_whitespace) {
            return Err("name, word?".into());
        }
        if m.settings.iter().any(|s| s.key.is_empty() || !s.key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
            return Err("settings.key?".into());
        }
        Ok(m)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    /// A page, a file or a program.
    Open(String),
    Copy(String),
    /// A program and what it is started with.
    Run(String, Vec<String>),
    /// The script itself, with these words.
    Again(String),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub title: String,
    pub sub: String,
    pub glyph: String,
    /// What it is called where its state can be asked for again. So it can be shown at the clock.
    pub watch: String,
    /// Names and what they do. The first is what Enter does.
    pub deeds: Vec<(String, Deed)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub items: Vec<Item>,
    /// A sentence for the user, after something was done.
    pub say: String,
}
/// More than this nobody reads.
const MOST: usize = 2000;

/// What a script has printed. An error is in its own words.
pub fn answer(text: &str) -> Result<Answer, String> {
    use serde_json::Value;
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}').trim()).map_err(|_| first_line(text))?;
    let words = |v: &Value, k: &str| match &v[k] {
        Value::String(s) => one_line(s),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let error = words(&v, "error");
    if !error.is_empty() {
        return Err(error);
    }
    let deed = |d: &Value| {
        let of = |k: &str| d[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        let args = || match &d["args"] {
            Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            Value::String(s) => vec![s.clone()],
            _ => vec![],
        };
        let what = of("open").map(Deed::Open).or_else(|| of("copy").map(Deed::Copy)).or_else(|| of("run").map(|r| Deed::Run(r, args()))).or_else(|| of("again").map(Deed::Again))?;
        Some((words(d, "name"), what))
    };
    let item = |i: &Value| {
        let i = Item { title: words(i, "title"), sub: words(i, "sub"), glyph: words(i, "glyph"), watch: words(i, "watch"), deeds: i["do"].as_array().into_iter().flatten().filter_map(deed).collect() };
        (!i.title.is_empty()).then_some(i)
    };
    Ok(Answer { items: v["items"].as_array().into_iter().flatten().filter_map(item).take(MOST).collect(), say: words(&v, "say") })
}
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect()
}
fn first_line(s: &str) -> String {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect()
}

/// What a script is asked, on its standard input: there nobody else can read the secrets, unlike in the command line.
pub fn question(query: &str, act: &str, language: &str, settings: &BTreeMap<String, String>) -> String {
    serde_json::json!({ "query": query, "act": act, "language": language, "settings": settings }).to_string()
}

/// `ssh web` belongs to the add-on with the word `ssh`; the rest is for it.
pub fn meant<'a, 'q>(all: impl IntoIterator<Item = &'a Addon>, typed: &'q str) -> Option<(&'a Addon, &'q str)> {
    let (word, rest) = typed.trim_start().split_once(char::is_whitespace)?;
    all.into_iter().find(|a| a.is.word == word.to_lowercase()).map(|a| (a, rest.trim()))
}

/// Arguments as one line, so that a program built for Windows takes them apart the same way again.
pub fn line(args: &[String]) -> String {
    args.iter().map(|a| quoted(a)).collect::<Vec<_>>().join(" ")
}
fn quoted(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '\n', '"']) {
        return a.into();
    }
    let (mut out, mut slashes) = (String::from("\""), 0);
    for c in a.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes + 1));
                slashes = 0;
            }
            _ => slashes = 0,
        }
        out.push(c);
    }
    out + &"\\".repeat(slashes) + "\""
}

/// A page of one's own with a word for it. `{query}` in the address is what was typed after the word.
pub fn link(url: &str, typed: &str) -> Option<String> {
    match (url.contains(HOLE), typed.is_empty()) {
        (true, true) => None,
        (true, false) => Some(url.replace(HOLE, &crate::search::encode(typed))),
        _ => Some(url.into()),
    }
}
pub const HOLE: &str = "{query}";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_folder_says_what_it_is() {
        let m = Manifest::parse("name = \"Wiki\"\nword = \" WIKI \"\n[[settings]]\nkey = \"server\"\nname = \"Address\"\n[[settings]]\nkey = \"token\"\nsecret = true").unwrap();
        assert_eq!((m.word.as_str(), m.whole, m.settings.len(), m.settings[1].secret), ("wiki", false, 2, true));
        for bad in ["name = \"x\"", "word = \"x\"", "name = \"x\"\nword = \"a b\"", "not toml [", "name = \"x\"\nword = \"x\"\n[[settings]]\nkey = \"a.b\""] {
            assert!(Manifest::parse(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn what_a_script_says() {
        let a = answer("\u{feff}{\"items\":[{\"title\":\"web01\",\"sub\":\"root\\n 10.0.0.1\",\"do\":[{\"name\":\"Connect\",\"run\":\"wt.exe\",\"args\":[\"ssh\",\"web01\"]},{\"copy\":\"web01\"},{\"name\":\"nothing\"}]},{\"sub\":\"no title\"}]}").unwrap();
        assert_eq!(a.items.len(), 1);
        assert_eq!(a.items[0].sub, "root 10.0.0.1");
        assert_eq!(a.items[0].deeds, [("Connect".into(), Deed::Run("wt.exe".into(), vec!["ssh".into(), "web01".into()])), (String::new(), Deed::Copy("web01".into()))]);
        assert_eq!(answer("{\"error\":\"401 Unauthorized\"}"), Err("401 Unauthorized".into()));
        assert_eq!(answer("\nTraceback\nmore"), Err("Traceback".into()));
        assert_eq!(answer(""), Err(String::new()));
        assert_eq!(answer("{\"say\":\"Started\"}").unwrap().say, "Started");
        for odd in ["[]", "1", "{\"items\":5}", "{\"items\":[1,null,{\"title\":7,\"do\":{}}]}"] {
            assert!(answer(odd).is_ok(), "{odd}");
        }
    }
    #[test]
    fn the_word_comes_first() {
        let all = [Addon { is: Manifest { word: "ssh".into(), ..Default::default() }, ..Default::default() }];
        assert_eq!(meant(&all, "ssh web 1").unwrap().1, "web 1");
        assert_eq!(meant(&all, "SSH ").unwrap().1, "");
        assert!(meant(&all, "ssh").is_none() && meant(&all, "sshd x").is_none());
    }
    #[test]
    fn arguments_arrive_as_they_left() {
        let l = |a: &[&str]| line(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(l(&["new-tab", "ssh", "web01"]), "new-tab ssh web01");
        assert_eq!(l(&["a b", "", "say \"hi\"", r"C:\my dir\", r"C:\dir\"]), r#""a b" "" "say \"hi\"" "C:\my dir\\" C:\dir\"#);
    }
    #[test]
    fn pages_with_a_hole() {
        assert_eq!(link("https://a/?q={query}", "b c").as_deref(), Some("https://a/?q=b%20c"));
        assert_eq!(link("https://a/?q={query}", ""), None);
        assert_eq!(link("https://a/", "b").as_deref(), Some("https://a/"));
    }
}
