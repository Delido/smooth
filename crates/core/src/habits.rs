//! What is chosen in the search, and how often: what is used a lot comes first.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habits {
    /// How often as of the last time, and when that was, in seconds.
    used: BTreeMap<String, (f64, i64)>,
}
/// After this long something counts half as much.
const HALF: f64 = 14.0 * 86400.0;
const MOST: usize = 300;

impl Habits {
    fn weight(&self, key: &str, now: i64) -> f64 {
        self.used.get(key).map_or(0.0, |(n, at)| n * 0.5f64.powf((now - at).max(0) as f64 / HALF))
    }
    pub fn add(&mut self, key: &str, now: i64) {
        let n = self.weight(key, now) + 1.0;
        self.used.insert(key.into(), (n, now));
        if self.used.len() > MOST {
            let least = self.used.keys().min_by(|a, b| self.weight(a, now).total_cmp(&self.weight(b, now))).cloned();
            self.used.remove(&least.unwrap_or_default());
        }
    }
    /// 0–150: enough to go before something similar, not enough to go before what fits much better.
    pub fn boost(&self, key: &str, now: i64) -> i32 {
        let w = self.weight(key, now);
        (150.0 * w / (w + 3.0)) as i32
    }
    /// The most used first.
    pub fn best(&self, now: i64) -> Vec<&str> {
        let mut v: Vec<(&str, f64)> = self.used.keys().map(|k| (k.as_str(), self.weight(k, now))).filter(|x| x.1 > 0.3).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.into_iter().map(|x| x.0).collect()
    }
    pub fn is_empty(&self) -> bool {
        self.used.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: i64 = 86400;
    #[test]
    fn often_and_lately() {
        let mut h = Habits::default();
        for _ in 0..5 {
            h.add("old", 0);
        }
        let now = 60 * DAY;
        h.add("new", now);
        assert_eq!(h.best(now), ["new"], "two months later nobody remembers");
        h.add("new", now);
        h.add("other", now);
        assert_eq!(h.best(now), ["new", "other"]);
        assert!(h.boost("new", now) > h.boost("other", now) && h.boost("nothing", now) == 0);
        for _ in 0..1000 {
            h.add("new", now);
        }
        assert!(h.boost("new", now) <= 150);
    }
    #[test]
    fn it_does_not_grow_for_ever() {
        let mut h = Habits::default();
        for i in 0..1000 {
            h.add(&i.to_string(), i);
            h.add("kept", i);
        }
        assert!(h.used.len() <= MOST && h.used.contains_key("kept"));
        let text = serde_json::to_string(&h).unwrap();
        assert_eq!(serde_json::from_str::<Habits>(&text).unwrap().best(1000), h.best(1000));
    }
}
