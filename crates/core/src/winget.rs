//! What winget, the package manager of Windows, prints. It has no output for programs, only tables for people, in the
//! language of Windows. So nothing here depends on words, only on where the columns are.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Package {
    pub name: String,
    pub id: String,
    /// The one that is installed, or in a search the one there is.
    pub version: String,
    /// The one it can be updated to; empty in a search.
    pub newer: String,
}

/// Where a package is on its way.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Others come first: Windows installs one thing at a time.
    Waiting,
    Running,
    Done,
    /// In place, but only complete after a restart of Windows.
    Restart,
    Failed(String),
}
impl Step {
    pub fn busy(&self) -> bool {
        matches!(self, Step::Waiting | Step::Running)
    }
}

/// How many cells of a terminal a letter takes: winget lines up its columns by these.
fn cells(c: char) -> usize {
    match c as u32 {
        0x300..=0x36f | 0x200b..=0x200f | 0xfe00..=0xfe0f => 0,
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1faff | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}
/// The line as cells. The second half of a wide letter is `None`.
fn spread(line: &str) -> Vec<Option<char>> {
    line.chars().flat_map(|c| [Some(c), None].into_iter().take(cells(c))).collect()
}
fn blank(l: &[Option<char>], i: usize) -> bool {
    l.get(i).is_none_or(|c| *c == Some(' '))
}

/// Every row of every table in there, cut into its columns.
fn rows(out: &str) -> Vec<Vec<String>> {
    // What moves while winget is working is drawn over itself, with a carriage return in between.
    let lines: Vec<_> = out.lines().map(|l| spread(l.trim_end().rsplit('\r').next().unwrap_or(""))).collect();
    let rule = |l: &[Option<char>]| l.len() > 8 && l.iter().all(|c| *c == Some('-'));
    let mut all = vec![];
    for (n, _) in lines.iter().enumerate().filter(|(n, l)| *n > 0 && rule(l)) {
        let head = &lines[n - 1];
        // Up to the head of the next table.
        let end = (n + 1..lines.len()).find(|i| rule(&lines[*i])).map_or(lines.len(), |i| (i - 1).max(n + 1));
        let body: Vec<_> = lines[n + 1..end].iter().filter(|l| !l.is_empty()).collect();
        let words = (0..head.len()).filter(|i| !blank(head, *i) && (*i == 0 || blank(head, i - 1)));
        // Some languages have names of two words, and below there may be sentences. The line under the rule is always a
        // row, so where it begins something there is a column. Whatever keeps to those is a row too, and the rows decide
        // about the rest: a column nobody writes across, and somebody writes in.
        let begins = |l: &[Option<char>], s: usize| s == 0 || blank(l, s - 1) && !blank(l, s);
        let (firm, open): (Vec<usize>, Vec<usize>) = words.partition(|s| *s == 0 || body.first().is_some_and(|l| begins(l, *s)));
        let kept: Vec<_> = body.iter().filter(|l| firm.iter().all(|s| *s == 0 || blank(l, s - 1))).collect();
        let mut starts = firm;
        starts.extend(open.into_iter().filter(|s| kept.iter().all(|l| blank(l, s - 1)) && kept.iter().any(|l| begins(l, *s))));
        starts.sort_unstable();
        for l in kept {
            let cut = |i: usize| {
                let (from, to) = (starts[i].min(l.len()), starts.get(i + 1).map_or(l.len(), |s| (*s).min(l.len())));
                l[from..to].iter().flatten().collect::<String>().trim().to_string()
            };
            all.push((0..starts.len()).map(cut).collect());
        }
    }
    all
}
/// Something winget can be asked for by its id. It becomes part of a command, so nothing odd gets through.
pub fn sound(id: &str) -> bool {
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '+');
    !id.is_empty() && !id.starts_with('-') && id.chars().all(plain)
}
fn packages(out: &str, newer: bool) -> Vec<Package> {
    let mut v: Vec<Package> = vec![];
    for mut r in rows(out).into_iter().filter(|r| r.len() >= if newer { 4 } else { 3 }) {
        let mut take = |i: usize| std::mem::take(&mut r[i]);
        let p = Package { name: take(0), id: take(1), version: take(2), newer: if newer { take(3) } else { String::new() } };
        if !p.name.is_empty() && sound(&p.id) && !p.version.is_empty() && (!newer || !p.newer.is_empty()) && !v.iter().any(|x| x.id == p.id) {
            v.push(p);
        }
    }
    v
}

/// The answer of `winget upgrade`.
pub fn updates(out: &str) -> Vec<Package> {
    packages(out, true)
}
/// The answer of `winget search`.
pub fn found(out: &str) -> Vec<Package> {
    packages(out, false)
}
/// The ids in the answer of `winget list`.
pub fn installed(out: &str) -> Vec<String> {
    packages(out, false).into_iter().map(|p| p.id).collect()
}

/// What came of installing something: the code winget ended with, and what it said.
pub fn outcome(code: i32, out: &str) -> Step {
    match code as u32 {
        0 => Step::Done,
        // It wants a restart to finish, or has already begun one.
        0x8A15_0109 | 0x8A15_010B => Step::Restart,
        n => {
            // The last thing it says is the reason. Bars and turning lines have no words in them.
            let words = |l: &&str| l.chars().filter(|c| c.is_alphabetic()).count() > 5;
            let last = out.split(['\r', '\n']).map(str::trim).rfind(words);
            Step::Failed(last.map_or_else(|| format!("winget 0x{n:08X}"), |l| l.chars().take(200).collect()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GERMAN: &str = "\
Name   ID                        Version Verfügbar Quelle\r
---------------------------------------------------------\r
OpenAL CreativeTechnology.OpenAL Unknown 1.1       winget\r
1 Aktualisierungen verfügbar.\r
";
    fn p(name: &str, id: &str, version: &str, newer: &str) -> Package {
        Package { name: name.into(), id: id.into(), version: version.into(), newer: newer.into() }
    }

    #[test]
    fn a_single_update_with_a_sentence_below() {
        assert_eq!(updates(GERMAN), [p("OpenAL", "CreativeTechnology.OpenAL", "Unknown", "1.1")]);
    }
    #[test]
    fn a_search_without_the_source() {
        let out = "\
Name                                                               ID                             Version
------------------------------------------------------------------------------------------------------------
Visual D - Visual Studio Integration of the D Programming Language Dlang.VisualD                  1.5.0
Microsoft Visual Studio Code Insiders CLI                          Microsoft.VisualStudioCode.CLI 1.150.0-insider
<zusätzliche Einträge wegen Ergebnisgrenzwert abgeschnitten>
";
        let v = found(out);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1], p("Microsoft Visual Studio Code Insiders CLI", "Microsoft.VisualStudioCode.CLI", "1.150.0-insider", ""));
    }
    /// Names of columns can have two words, and letters can be two cells wide.
    #[test]
    fn columns_in_korean() {
        let out = "\
이름        장치 ID         버전  사용 가능 원본
--------------------------------------------------
메모장 앱   Some.Notepad    1.0   1.2       winget
7-Zip       7zip.7zip       24.01 24.09     winget
2 업그레이드를 사용할 수 있습니다.
";
        assert_eq!(updates(out), [p("메모장 앱", "Some.Notepad", "1.0", "1.2"), p("7-Zip", "7zip.7zip", "24.01", "24.09")]);
    }
    /// Pinned packages come in a table of their own.
    #[test]
    fn two_tables_and_a_moving_bar() {
        let out = "\r   - \r   \\ \rName  Id      Version Available Source\n-------------------------------------\nGit   Git.Git 2.1     2.2       winget\n1 upgrades available.\n1 package has a version that cannot be determined.\n\nThe following need to be named:\nName    Id        Version Available Source\n------------------------------------------\nDiscord Discord.D 1.0     1.1       winget\n";
        assert_eq!(updates(out).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["Git.Git", "Discord.D"]);
    }
    #[test]
    fn nothing_and_nonsense() {
        for s in ["", "\r\n", "Es wurde kein Paket gefunden.", "----------", "a\n----------", "-----------\n-----------\n", "x\n-----------\n-----------\n", "Name Id\n---------\nx y"] {
            assert!(updates(s).is_empty() && found(s).is_empty(), "{s:?}");
        }
    }
    #[test]
    fn only_ids_that_are_safe_to_pass_on() {
        assert!(sound("Notepad++.Notepad++") && sound("7zip.7zip"));
        for bad in ["", "--all", "a b", "a\"b", "MSIX\\x", "Micro…"] {
            assert!(!sound(bad), "{bad}");
        }
    }
    #[test]
    fn how_it_ended() {
        assert_eq!(outcome(0, "whatever"), Step::Done);
        assert_eq!(outcome(0x8A150109u32 as i32, ""), Step::Restart);
        assert_eq!(outcome(1, "Download\r  ██▒▒ 1 MB\r\nDer Vorgang wurde abgebrochen.\r\n  - \r\n"), Step::Failed("Der Vorgang wurde abgebrochen.".into()));
        assert_eq!(outcome(0x8A15002Bu32 as i32, " ██ "), Step::Failed("winget 0x8A15002B".into()));
    }
}
