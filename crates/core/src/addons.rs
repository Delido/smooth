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
    /// Several lists under one word. The first is the one it begins with.
    pub tabs: Vec<Tab>,
    pub settings: Vec<Setting>,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tab {
    /// What the script finds in `$page`.
    pub key: String,
    pub name: String,
    pub glyph: String,
    /// Where this differs from the others.
    pub whole: Option<bool>,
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
        if m.tabs.iter().enumerate().any(|(i, t)| t.name.is_empty() || m.tabs[..i].iter().any(|o| o.key == t.key)) {
            return Err("tabs.key, tabs.name?".into());
        }
        Ok(m)
    }
    /// Whether all there is comes at once on this page. On one that was opened from a line it always does.
    pub fn is_whole(&self, page: &str) -> bool {
        match self.tabs.iter().find(|t| t.key == page) {
            Some(t) => t.whole.unwrap_or(self.whole),
            None => self.whole || !page.is_empty(),
        }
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
    /// Another list of the script, which these words stand for.
    Page(String),
    /// The script itself, but something is asked before: for values, or only whether that is really meant.
    Form(Form),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    /// What the script is called with.
    pub words: String,
    /// The question. With one, and without fields, something is about to happen that somebody might regret.
    pub sure: String,
    pub fields: Vec<Input>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub key: String,
    pub name: String,
    pub value: String,
    /// Values to choose from, and what they are called. Without any, one types.
    pub options: Vec<(String, String)>,
    pub optional: bool,
}
impl Form {
    /// The first field that still has to be filled in. Among choices, nothing may be one of them.
    pub fn missing(&self, value: impl Fn(usize) -> String) -> Option<usize> {
        self.fields.iter().enumerate().position(|(i, f)| !f.optional && value(i).trim().is_empty() && !f.options.iter().any(|o| o.0.is_empty()))
    }
}
/// How things are, and so which colour says it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tone {
    #[default]
    Plain,
    Good,
    Bad,
    Wait,
    Accent,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fact {
    /// Without a name and a value it is a gap.
    pub name: String,
    pub value: String,
    /// How much of it is used, 0-1: drawn as a bar.
    pub part: Option<f32>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub title: String,
    /// The title is a word of the add-on and may be translated. Otherwise it is the user's, who may call a list "Search".
    pub own: bool,
    pub sub: String,
    pub glyph: String,
    /// What it is called where its state can be asked for again. So it can be shown at the clock.
    pub watch: String,
    /// The heading it stands under.
    pub section: String,
    /// A word at the end of the line, and how good that is.
    pub tag: String,
    pub tone: Tone,
    /// A file or an address.
    pub picture: String,
    /// What is next to the list while it is chosen.
    pub facts: Vec<Fact>,
    pub text: String,
    /// Names and what they do. The first is what Enter does.
    pub deeds: Vec<(String, Deed)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub items: Vec<Item>,
    /// A sentence for the user, after something was done.
    pub say: String,
    /// Pictures whose address begins like this get these lines along with the question, and no others do.
    pub pictures: Option<(String, Vec<String>)>,
}
impl Item {
    /// All that is known about it in one line, for who cannot see it.
    pub fn line(&self) -> String {
        let facts = self.facts.iter().filter(|f| !f.value.is_empty() && f.value != self.tag).map(|f| format!("{}: {}", f.name, f.value));
        [&self.title, &self.sub, &self.tag].into_iter().filter(|t| !t.is_empty()).cloned().chain(facts.take(6)).collect::<Vec<_>>().join(" | ")
    }
    /// Whether there is more to see than a line.
    pub fn has_more(&self) -> bool {
        !self.facts.is_empty() || !self.text.is_empty() || !self.picture.is_empty()
    }
}
/// More than this nobody reads.
const MOST: usize = 2000;
const FACTS: usize = 24;
const LONG: usize = 4000;
const FIELDS: usize = 8;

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
        let pairs = |v: &Value| -> Vec<(String, String)> {
            let one = |o: &Value| match o {
                Value::Array(a) => Some((plain(a.first()?)?, plain(a.get(1).or(a.first())?)?)),
                o => plain(o).map(|s| (s.clone(), s)),
            };
            v.as_array().into_iter().flatten().filter_map(one).collect()
        };
        let field = |f: &Value| {
            let i = Input { key: words(f, "key"), name: words(f, "name"), value: words(f, "value"), options: pairs(&f["options"]), optional: f["optional"] == true };
            (!i.key.is_empty()).then_some(i)
        };
        let again = |w: String| {
            let form = Form { words: w, sure: words(d, "sure"), fields: d["fields"].as_array().into_iter().flatten().filter_map(field).take(FIELDS).collect() };
            if form.sure.is_empty() && form.fields.is_empty() {
                Deed::Again(form.words)
            } else {
                Deed::Form(form)
            }
        };
        let what = of("open")
            .map(Deed::Open)
            .or_else(|| of("copy").map(Deed::Copy))
            .or_else(|| of("run").map(|r| Deed::Run(r, args())))
            .or_else(|| of("page").map(Deed::Page))
            .or_else(|| of("again").map(again))?;
        Some((words(d, "name"), what))
    };
    let item = |i: &Value| {
        let fact = |f: &Value| Fact { name: words(f, "name"), value: words(f, "value"), part: f["part"].as_f64().filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 1.0) as f32) };
        let i = Item {
            title: words(i, "title"),
            sub: words(i, "sub"),
            glyph: words(i, "glyph"),
            watch: words(i, "watch"),
            section: words(i, "section"),
            own: i.get("own").and_then(|v| v.as_bool()).unwrap_or(false),
            tag: words(i, "tag"),
            tone: match i["tone"].as_str() {
                Some("good") => Tone::Good,
                Some("bad") => Tone::Bad,
                Some("wait") => Tone::Wait,
                Some("accent") => Tone::Accent,
                _ => Tone::Plain,
            },
            picture: words(i, "picture"),
            facts: i["facts"].as_array().into_iter().flatten().map(fact).take(FACTS).collect(),
            text: i["text"].as_str().map(|t| t.trim().chars().filter(|c| *c == '\n' || !c.is_control()).take(LONG).collect()).unwrap_or_default(),
            deeds: i["do"].as_array().into_iter().flatten().filter_map(deed).collect(),
        };
        (!i.title.is_empty()).then_some(i)
    };
    let pictures = &v["pictures"];
    let base = words(pictures, "base");
    // What ends a line would begin another one, and only a whole address says whom the lines are for.
    let lines = pictures["headers"].as_object().into_iter().flatten().filter_map(|(k, v)| Some(format!("{k}: {}", v.as_str()?))).filter(|l| !l.contains(char::is_control)).collect();
    let pictures = (base.contains("://") && base.ends_with('/')).then_some((base, lines));
    Ok(Answer { pictures, items: v["items"].as_array().into_iter().flatten().filter_map(item).take(MOST).collect(), say: words(&v, "say") })
}
fn plain(v: &serde_json::Value) -> Option<String> {
    v.as_str().map(one_line).or_else(|| v.is_number().then(|| v.to_string()))
}
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect()
}
fn first_line(s: &str) -> String {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect()
}

/// What a script is asked, on its standard input: there nobody else can read the secrets, unlike in the command line.
pub fn question(to: &Question, language: &str, settings: &BTreeMap<String, String>) -> String {
    serde_json::json!({ "query": to.query, "page": to.page, "act": to.act, "form": to.form, "language": language, "settings": settings }).to_string()
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    pub query: String,
    /// The key of a tab, or what a line said its page is called.
    pub page: String,
    pub act: String,
    /// What was filled in.
    pub form: BTreeMap<String, String>,
}

/// What `curl` is told to fetch one picture, with these lines along with the question.
pub fn errand(url: &str, lines: &[String]) -> Option<String> {
    let fine = (url.starts_with("https://") || url.starts_with("http://")) && !url.contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\' | '{' | '}' | '[' | ']'));
    let quoted = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    fine.then(|| lines.iter().filter(|l| !l.contains(char::is_control)).map(|l| format!("header = \"{}\"\n", quoted(l))).collect::<String>() + &format!("url = \"{url}\"\n"))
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
    fn a_script_may_say_more() {
        let a = answer(r#"{"items":[{"title":"web","section":"Running","tag":"ok","tone":"good","text":"a\nb","facts":[{"name":"CPU","value":"4 %","part":1.5},{}],
            "do":[{"name":"In","page":"snap 1"},{"name":"Stop","again":"stop 1","sure":"Really?"},{"name":"New","again":"new","fields":[{"key":"a","name":"A","options":["x",["y","Why"],3]},{"name":"no key"},{"key":"b","optional":true}]}]}],
            "pictures":{"base":"https://a/","headers":{"Authorization":"Token x","Bad":"a\nurl = b"}}}"#)
        .unwrap();
        let i = &a.items[0];
        assert_eq!((i.section.as_str(), i.tone, i.text.as_str(), i.facts.len(), i.facts[0].part, i.has_more()), ("Running", Tone::Good, "a\nb", 2, Some(1.0), true));
        assert_eq!(i.line(), "web | ok | CPU: 4 %");
        assert_eq!(i.deeds[0].1, Deed::Page("snap 1".into()));
        assert!(matches!(&i.deeds[1].1, Deed::Form(f) if f.sure == "Really?" && f.fields.is_empty()));
        let Deed::Form(f) = &i.deeds[2].1 else { panic!() };
        assert_eq!(f.fields[0].options, [("x", "x"), ("y", "Why"), ("3", "3")].map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!((f.fields.len(), f.missing(|_| String::new()), f.missing(|_| "1".into())), (2, Some(0), None));
        let none = Form { fields: vec![Input { options: vec![(String::new(), "-".into())], ..f.fields[0].clone() }], ..f.clone() };
        assert_eq!(none.missing(|_| String::new()), None);
        assert_eq!(a.pictures, Some(("https://a/".into(), vec!["Authorization: Token x".into()])));
        assert_eq!(answer(r#"{"pictures":{"base":"https://a","headers":{}}}"#).unwrap().pictures, None, "https://a.evil would begin like that too");
    }
    #[test]
    fn pictures_are_asked_for() {
        let lines = ["Authorization: MediaBrowser Token=\"a\"".to_string(), "X: a\nurl = b".into()];
        assert_eq!(errand("https://a/b?c=1", &lines).unwrap(), "header = \"Authorization: MediaBrowser Token=\\\"a\\\"\"\nurl = \"https://a/b?c=1\"\n");
        assert!(["file:///c:/x", "https://a/\"\nx", "https://a/{1,2}"].iter().all(|u| errand(u, &[]).is_none()));
    }
    #[test]
    fn tabs_have_their_own_ways() {
        let m = Manifest::parse("name='a'\nword='a'\n[[tabs]]\nname='All'\n[[tabs]]\nkey='x'\nname='X'\nwhole=true").unwrap();
        assert_eq!((m.is_whole(""), m.is_whole("x"), m.is_whole("opened 1")), (false, true, true));
        assert!(Manifest::parse("name='a'\nword='a'\n[[tabs]]\nname='A'\n[[tabs]]\nname='B'").is_err());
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
