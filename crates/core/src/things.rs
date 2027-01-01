//! Devices and sensors of Home Assistant at the clock: what they say, and when that is worth a word.
use crate::config::Thing;
use crate::i18n::tr;
use serde_json::Value;

/// So many fit next to the clock.
pub const SHOWN: usize = 3;
/// After so many questions without an answer nobody knows any more how things are.
pub const PATIENCE: u32 = 4;

/// How one of them is right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub id: String,
    pub state: String,
    pub unit: String,
    /// What Home Assistant says it is: `temperature`, `door`…
    pub class: String,
}
impl Now {
    /// It is there, and knows something.
    fn known(&self) -> bool {
        !matches!(self.state.as_str(), "" | "unknown" | "unavailable")
    }
    fn number(&self) -> Option<f64> {
        self.state.parse::<f64>().ok().filter(|n| n.is_finite())
    }
    /// In words, for the bar and for messages.
    pub fn words(&self, comma: bool) -> String {
        if !self.known() {
            return "–".into();
        }
        if let Some(n) = self.number() {
            let digits = if n.abs() >= 100.0 || n.fract() == 0.0 { 0 } else { 1 };
            let n = format!("{n:.digits$}");
            let n = if comma { n.replace('.', ",") } else { n };
            return if self.unit.is_empty() { n } else { format!("{n} {}", self.unit) };
        }
        let opens = matches!(self.class.as_str(), "door" | "window" | "garage_door" | "opening");
        match self.state.as_str() {
            "on" if opens => tr("Opened").into(),
            "off" if opens => tr("Closed").into(),
            "open" => tr("Opened").into(),
            "closed" => tr("Closed").into(),
            "on" => tr("On").into(),
            "off" => tr("Off").into(),
            "home" => tr("At home").into(),
            "not_home" => tr("Away").into(),
            // Washing machines and their like, each make in its own words.
            "finished" | "finish" | "done" | "complete" | "completed" | "run_complete" | "end" | "ended" | "program_ended" => tr("Finished").into(),
            "run" | "running" | "in_use" => tr("Running").into(),
            "pause" | "paused" => tr("Paused").into(),
            // `delayed_start` was not written for people, a sentence in a text field was.
            s if !s.contains(' ') => s.replace('_', " "),
            s => s.into(),
        }
    }
}

/// An entity as Home Assistant names it, and nothing that would mean something in an address.
pub fn is_id(s: &str) -> bool {
    s.split_once('.').is_some_and(|(a, b)| [a, b].iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')))
}
/// What `curl` is told to ask for all of them over one connection. Each answer is a line.
pub fn errand(server: &str, token: &str, things: &[Thing]) -> Option<String> {
    let server = server.trim().trim_end_matches('/');
    // Nothing, or "http://" without anything after it.
    if server.is_empty() || server.ends_with(':') {
        return None;
    }
    let server = if server.contains("://") { server.to_string() } else { format!("https://{server}") };
    let fine = (server.starts_with("https://") || server.starts_with("http://")) && !server.contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\' | '{' | '}'));
    let token = token.trim();
    if !fine || token.is_empty() || !token.bytes().all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\') {
        return None;
    }
    let mut s = format!("header = \"Authorization: Bearer {token}\"\nwrite-out = \"\\n\"\n");
    for t in things.iter().filter(|t| is_id(&t.id)) {
        s += &format!("url = \"{server}/api/states/{}\"\n", t.id);
    }
    Some(s)
}
pub fn heard(answer: &str) -> Vec<Now> {
    let one = |l: &str| {
        let v: Value = serde_json::from_str(l).ok()?;
        let of = |k: &str| v["attributes"][k].as_str().unwrap_or("").to_string();
        Some(Now { id: v["entity_id"].as_str()?.into(), state: v["state"].as_str()?.trim().chars().take(200).collect(), unit: of("unit_of_measurement"), class: of("device_class") })
    };
    answer.lines().filter_map(one).collect()
}
/// What changed since the last time and is to be told: the name and the words. Numbers change all the time, and what was
/// out of reach for a moment has not changed by being back.
pub fn news(things: &[Thing], was: &[Now], now: &[Now], comma: bool) -> Vec<(String, String)> {
    let told = things.iter().filter(|t| t.tell).filter_map(|t| {
        let of = |v: &[Now]| v.iter().find(|n| n.id == t.id).cloned();
        let (a, b) = (of(was)?, of(now)?);
        (a.state != b.state && b.known() && b.number().is_none()).then(|| (t.name.clone(), b.words(comma)))
    });
    told.collect()
}
/// What is remembered: the last known state of each, for as long as it does not know a new one.
pub fn keep(was: &[Now], now: &[Now]) -> Vec<Now> {
    let old = was.iter().filter(|w| !now.iter().any(|n| n.id == w.id && n.known()));
    now.iter().filter(|n| n.known()).chain(old).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn thing(id: &str, tell: bool) -> Thing {
        Thing { id: id.into(), name: id.split('.').nth(1).unwrap().into(), show: true, tell }
    }
    fn now(id: &str, state: &str) -> Now {
        Now { id: id.into(), state: state.into(), ..Now::default() }
    }
    #[test]
    fn states_are_words_for_people() {
        let _g = crate::i18n::alone();
        crate::i18n::set_language("en");
        let say = |state: &str, unit: &str, class: &str| Now { id: "a.b".into(), state: state.into(), unit: unit.into(), class: class.into() }.words(true);
        assert_eq!(say("21.456", "°C", ""), "21,5 °C");
        assert_eq!((say("1234.6", "W", ""), say("48", "%", ""), say("7.0", "", "")), ("1235 W".into(), "48 %".into(), "7".into()));
        assert_eq!((say("on", "", "door"), say("on", "", "")), ("Opened".into(), "On".into()));
        assert_eq!((say("delayed_start", "", ""), say("The wash_up is done", "", "")), ("delayed start".into(), "The wash_up is done".into()));
        assert_eq!((say("run_complete", "", ""), say("running", "", "")), ("Finished".into(), "Running".into()));
        assert_eq!(say("unavailable", "W", ""), "–");
    }
    #[test]
    fn only_what_changed_is_told() {
        let _g = crate::i18n::alone();
        crate::i18n::set_language("en");
        let things = [thing("sensor.washer", true), thing("sensor.power", true), thing("light.hall", false)];
        let was = [now("sensor.washer", "run"), now("sensor.power", "5"), now("light.hall", "on")];
        let then = [now("sensor.washer", "finished"), now("sensor.power", "9"), now("light.hall", "off")];
        assert_eq!(news(&things, &was, &then, false), [("washer".to_string(), "Finished".to_string())]);
        assert!(news(&things, &[], &then, false).is_empty(), "the first time nothing is new");
        // Out of reach for a while, and back as before.
        let gone = keep(&was, &[now("sensor.washer", "unavailable")]);
        assert!(news(&things, &was, &[now("sensor.washer", "unavailable")], false).is_empty() && news(&things, &gone, &was, false).is_empty());
        assert_eq!(news(&things, &gone, &then, false).len(), 1);
    }
    #[test]
    fn it_is_asked_and_understood() {
        let all = [thing("sensor.a_1", false), Thing { id: "x\"\nurl = \"y".into(), ..thing("a.b", false) }, thing("light.b", false)];
        let s = errand("http://ha.local:8123/", " tok.en-1_ ", &all).unwrap();
        assert_eq!(s.lines().filter(|l| l.starts_with("url")).collect::<Vec<_>>(), ["url = \"http://ha.local:8123/api/states/sensor.a_1\"", "url = \"http://ha.local:8123/api/states/light.b\""]);
        assert!(errand("ha.example.com", "t", &all).unwrap().contains("https://ha.example.com/api"));
        for (server, token) in [("file:///c:", "t"), ("http://a b", "t"), ("http://", "t"), ("http://a", ""), ("http://a", "t\"\nx"), ("", "t")] {
            assert_eq!(errand(server, token, &all), None, "{server} {token}");
        }
        let got =
            heard("{\"entity_id\":\"sensor.a\",\"state\":\"20\",\"attributes\":{\"unit_of_measurement\":\"W\",\"device_class\":\"power\"}}\n{\"message\":\"Entity not found.\"}\n401: Unauthorized\n");
        assert_eq!(got, [Now { id: "sensor.a".into(), state: "20".into(), unit: "W".into(), class: "power".into() }]);
    }
}
