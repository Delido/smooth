//! Programs, modules and tools from all the package managers there are on Windows: what each of them has to be asked, and
//! what its answer means. Running them is the work of the shell.
use crate::winget;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Winget,
    Scoop,
    Choco,
    PowerShell,
    Npm,
    Pip,
    Dotnet,
    Cargo,
}
impl Source {
    pub const ALL: [Source; 8] = [Source::Winget, Source::Scoop, Source::Choco, Source::PowerShell, Source::Npm, Source::Pip, Source::Dotnet, Source::Cargo];
    pub fn name(self) -> &'static str {
        match self {
            Source::Winget => "winget",
            Source::Scoop => "Scoop",
            Source::Choco => "Chocolatey",
            Source::PowerShell => "PowerShell",
            Source::Npm => "npm",
            Source::Pip => "pip",
            Source::Dotnet => ".NET",
            Source::Cargo => "cargo",
        }
    }
    /// The programs that speak for it, the better one first.
    pub fn programs(self) -> &'static [&'static str] {
        match self {
            Source::Winget => &["winget.exe"],
            Source::Scoop => &["scoop.cmd"],
            Source::Choco => &["choco.exe"],
            Source::PowerShell => &["pwsh.exe", "powershell.exe"],
            Source::Npm => &["npm.cmd"],
            Source::Pip => &["py.exe", "python.exe"],
            Source::Dotnet => &["dotnet.exe"],
            Source::Cargo => &["cargo.exe"],
        }
    }
    /// Something it can be asked for by its id. The id becomes part of a command, so nothing odd gets through.
    pub fn sound(self, id: &str) -> bool {
        match (self, id.strip_prefix('@').and_then(|r| r.split_once('/'))) {
            // `@scope/name`
            (Source::Npm, Some((scope, name))) => winget::sound(scope) && winget::sound(name),
            _ => winget::sound(id),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Package {
    pub from: Source,
    pub name: String,
    pub id: String,
    /// The one that is installed, or in a search the one there is.
    pub version: String,
    /// The one it can be updated to; empty in a search.
    pub newer: String,
}
impl Package {
    /// Two sources may use the same id for different things.
    pub fn key(&self) -> String {
        key(self.from, &self.id)
    }
    fn plain(from: Source, id: &str, version: &str) -> Package {
        Package { from, name: id.into(), id: id.into(), version: version.into(), newer: String::new() }
    }
}
fn key(from: Source, id: &str) -> String {
    format!("{}:{}", from.name().to_lowercase(), id.to_lowercase())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Install,
    Update,
    Remove,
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

/// Finds the newest of these modules, both with the new commands and with those of Windows PowerShell. What is asked for
/// comes in a variable of the environment, never as part of the script.
const PS_HEAD: &str = "$ErrorActionPreference='SilentlyContinue';$ProgressPreference='SilentlyContinue';\
[Console]::OutputEncoding=[Text.Encoding]::UTF8;$q=$env:SMOOTH_PACKAGE;$new=[bool](Get-Command Get-InstalledPSResource);\
if(!$new -and !(Get-Command Get-InstalledModule)){exit 9};";
const PS_LIST: &str = "$all=if($new){Get-InstalledPSResource}else{Get-InstalledModule};\
$have=$all|Where-Object Name|Group-Object Name|ForEach-Object{$_.Group|Sort-Object {[version]$_.Version} -Descending|Select-Object -First 1};";
/// What is asked of one source to learn what it has installed and what is out of date.
pub fn questions(from: Source) -> Vec<Vec<String>> {
    let ps = |s: &str| shell(&format!("{PS_HEAD}{PS_LIST}{s}"));
    match from {
        Source::Winget => vec![winget(&["upgrade"]), winget(&["list"])],
        Source::Scoop => vec![words(&["update"]), words(&["status"]), words(&["export"])],
        Source::Choco => vec![words(&["outdated", "-r"]), words(&["list", "-r"])],
        Source::PowerShell => vec![ps("$n=@($have|ForEach-Object Name);$late=@{};\
if($n){$(if($new){Find-PSResource -Name $n}else{Find-Module -Name $n})|ForEach-Object{$late[$_.Name]=$_.Version}};\
'ok';$have|ForEach-Object{\"$($_.Name)`t$($_.Version)`t$($late[$_.Name])\"}")],
        Source::Npm => vec![words(&["outdated", "-g", "--json"]), words(&["ls", "-g", "--json", "--depth=0"])],
        // What only came along with something else stays as that wants it.
        Source::Pip => vec![pip(&["list", "--outdated", "--not-required", "--format=json"]), pip(&["list", "--not-required", "--format=json"])],
        Source::Dotnet => vec![words(&["tool", "list", "-g"])],
        Source::Cargo => vec![words(&["install", "--list"])],
    }
}
/// These two only tell what is installed. For each of those the newest is asked for like this.
pub fn newest(from: Source, id: &str) -> Option<Vec<String>> {
    match from {
        Source::Dotnet | Source::Cargo => Some(search(from, id)),
        _ => None,
    }
}
pub fn search(from: Source, q: &str) -> Vec<String> {
    match from {
        // With the sign for equals nothing that is typed can be taken for an option.
        Source::Winget => winget(&["search", &format!("--query={q}"), "--count", "40"]),
        Source::Scoop => words(&["search", q]),
        Source::Choco => words(&["search", q, "-r", "--page-size=20", "--page=0", "--order-by-popularity"]),
        Source::PowerShell => shell(&format!(
            "{PS_HEAD}'ok';$w='*'+[WildcardPattern]::Escape($q)+'*';$(if($new){{Find-PSResource -Name $w -Type Module}}else{{Find-Module -Name $w}})|\
Sort-Object {{$_.Name -ne $q}},{{$_.Name -notlike \"$q*\"}}|Select-Object -First 20|ForEach-Object{{\"$($_.Name)`t$($_.Version)`t\"}}"
        )),
        Source::Npm => words(&["search", q, "--json", "--searchlimit=20"]),
        // There is no search, only the question whether something of that name exists.
        Source::Pip => pip(&["index", "versions", q]),
        Source::Dotnet => words(&["tool", "search", q, "--take", "20"]),
        Source::Cargo => words(&["search", q, "--limit", "20"]),
    }
}
/// Whether what was typed may be handed to it. The others get it as a word of its own, which must not look like an option.
pub fn askable(from: Source, q: &str) -> bool {
    match from {
        Source::Winget => true,
        Source::Pip => from.sound(q),
        Source::Npm if from.sound(q) => true,
        _ => !q.starts_with('-') && q.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '+' | '#')),
    }
}
pub fn command(what: Do, p: &Package) -> Vec<String> {
    let id = p.id.as_str();
    match (p.from, what) {
        (Source::Winget, Do::Remove) => winget(&["uninstall", "--id", id, "--exact", "--silent"]),
        (Source::Winget, _) => winget(&[if what == Do::Update { "upgrade" } else { "install" }, "--id", id, "--exact", "--silent", "--accept-package-agreements"]),
        (Source::Scoop, _) => words(&[["install", "update", "uninstall"][what as usize], id]),
        (Source::Choco, _) => words(&[["install", "upgrade", "uninstall"][what as usize], id, "-y", "--no-progress", "--limit-output"]),
        (Source::PowerShell, _) => {
            let s = match what {
                Do::Install => "if($new){Install-PSResource -Name $q -Scope CurrentUser -TrustRepository -AcceptLicense}else{Install-Module -Name $q -Scope CurrentUser -Force}",
                Do::Update => "if($new){Update-PSResource -Name $q -TrustRepository -AcceptLicense}else{Update-Module -Name $q -Force}",
                Do::Remove => "if($new){Uninstall-PSResource -Name $q -Version '*'}else{Uninstall-Module -Name $q -AllVersions -Force}",
            };
            shell(&format!("{PS_HEAD}$ErrorActionPreference='Stop';try{{{s};exit 0}}catch{{$_.Exception.Message;exit 1}}"))
        }
        (Source::Npm, Do::Remove) => words(&["uninstall", "-g", id]),
        (Source::Npm, _) => words(&["install", "-g", &format!("{id}@latest")]),
        (Source::Pip, Do::Remove) => pip(&["uninstall", "-y", id]),
        (Source::Pip, _) => pip(&["install", "--upgrade", id]),
        (Source::Dotnet, _) => words(&["tool", ["install", "update", "uninstall"][what as usize], "-g", id]),
        (Source::Cargo, Do::Remove) => words(&["uninstall", id]),
        (Source::Cargo, _) => words(&["install", id]),
    }
}
fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}
fn winget(w: &[&str]) -> Vec<String> {
    words(&[w, &["--source", "winget", "--accept-source-agreements", "--disable-interactivity"]].concat())
}
fn pip(w: &[&str]) -> Vec<String> {
    words(&[&["-m", "pip"], w, &["--disable-pip-version-check", "--no-input", "--no-color"]].concat())
}
fn shell(script: &str) -> Vec<String> {
    words(&["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
}

/// Whether this code means that there is an answer.
pub fn answered(from: Source, code: i32) -> bool {
    match from {
        // It ends with this when there is nothing to list.
        Source::Winget => matches!(code as u32, 0 | 0x8A15_0014),
        // One, or two, says that something is out of date, or that nothing was found.
        Source::Npm | Source::Scoop | Source::Pip => matches!(code, 0 | 1),
        Source::Choco => matches!(code, 0 | 2),
        _ => code == 0,
    }
}
/// The answers to `questions`, in the same order: what is out of date, and what is installed.
pub fn state(from: Source, out: &[String]) -> Option<(Vec<Package>, Vec<Package>)> {
    let at = |i: usize| out.get(i).map_or("", String::as_str);
    let (late, mut all) = match from {
        Source::Winget => (winget::updates(at(0)), winget::found(at(1))),
        Source::Scoop => (scoop(at(1), true), exported(at(2))?),
        Source::Choco => (bars(at(0), true), bars(at(1), false)),
        Source::PowerShell => {
            let all = tabs(at(0))?;
            let late = all.iter().filter(|p| compare(&p.newer, &p.version).is_gt()).cloned().collect();
            (late, all)
        }
        Source::Npm => (npm(at(0), true)?, npm(at(1), false)?),
        Source::Pip => (pips(at(0))?, pips(at(1))?),
        Source::Dotnet => (vec![], table(from, at(0))),
        Source::Cargo => (vec![], crates(at(0))),
    };
    let good = |v: Vec<Package>| v.into_iter().filter(|p| from.sound(&p.id)).collect::<Vec<_>>();
    all.iter_mut().for_each(|p| p.newer.clear());
    Some((good(late), good(all)))
}
/// The answer to `search`.
pub fn found(from: Source, out: &str) -> Vec<Package> {
    let v = match from {
        Source::Winget => winget::found(out),
        Source::Scoop => scoop(out, false),
        Source::Choco => bars(out, false),
        Source::PowerShell => tabs(out).unwrap_or_default(),
        Source::Npm => {
            let v: Value = serde_json::from_str(out).unwrap_or_default();
            v.as_array().into_iter().flatten().filter_map(|p| Some(Package::plain(from, p["name"].as_str()?, p["version"].as_str()?))).collect()
        }
        // `name (1.2.3)`, and the older ones below.
        Source::Pip => {
            let one = |l: &str| l.trim().strip_suffix(')')?.split_once(" (").map(|(n, v)| Package::plain(from, n, v));
            out.lines().find_map(one).into_iter().collect()
        }
        Source::Dotnet => table(from, out),
        Source::Cargo => {
            let one = |l: &str| {
                let (id, rest) = l.split_once(" = \"")?;
                Some(Package::plain(from, id, rest.split_once('"')?.0))
            };
            out.lines().filter_map(one).collect()
        }
    };
    v.into_iter().filter(|p| from.sound(&p.id)).collect()
}
/// The installed package with the newest version among those found, if that is a later one.
pub fn outdated(p: &Package, found: &[Package]) -> Option<Package> {
    let new = found.iter().find(|f| f.id.eq_ignore_ascii_case(&p.id))?;
    compare(&new.version, &p.version).is_gt().then(|| Package { newer: new.version.clone(), ..p.clone() })
}

/// Which of two versions is the later one. Numbers count as numbers, and a version with a word behind it comes before the
/// one without.
pub fn compare(a: &str, b: &str) -> Ordering {
    let cut = |s: &str| {
        let s = s.trim().trim_start_matches('v');
        let s = s.split('+').next().unwrap_or("");
        let (n, pre) = s.split_once('-').unwrap_or((s, ""));
        let mut n: Vec<u64> = n.split('.').map(|p| p.chars().take_while(char::is_ascii_digit).fold(0u64, |n, c| n.saturating_mul(10).saturating_add(c as u64 - 48))).collect();
        while n.last() == Some(&0) {
            n.pop();
        }
        (n, pre.to_string())
    };
    let pieces = |s: &str| s.split('.').map(|p| p.parse::<u64>().map_or((1, 0, p.to_string()), |n| (0, n, String::new()))).collect::<Vec<_>>();
    let ((a, x), (b, y)) = (cut(a), cut(b));
    a.cmp(&b).then_with(|| x.is_empty().cmp(&y.is_empty())).then_with(|| pieces(&x).cmp(&pieces(&y)))
}

/// `name|version`, or `name|version|newer|pinned`.
fn bars(out: &str, late: bool) -> Vec<Package> {
    let one = |l: &str| {
        let r: Vec<&str> = l.trim().split('|').collect();
        match (late, r.as_slice()) {
            (true, [id, v, new, pinned, ..]) if v != new && *pinned != "true" => Some(Package { newer: new.to_string(), ..Package::plain(Source::Choco, id, v) }),
            (false, [id, v]) => Some(Package::plain(Source::Choco, id, v)),
            _ => None,
        }
    };
    out.lines().filter_map(one).collect()
}
/// What our own script prints. Without the first line it did not get that far.
fn tabs(out: &str) -> Option<Vec<Package>> {
    let mut l = out.lines().map(|l| l.trim_end_matches('\r')).skip_while(|l| *l != "ok");
    l.next()?;
    let one = |l: &str| {
        let r: Vec<&str> = l.split('\t').collect();
        (r.len() == 3).then(|| Package { newer: r[2].into(), ..Package::plain(Source::PowerShell, r[0], r[1]) })
    };
    Some(l.filter_map(one).collect())
}
fn npm(out: &str, late: bool) -> Option<Vec<Package>> {
    // With nothing to say it may say nothing.
    let v: Value = if out.trim().is_empty() { Value::Object(Default::default()) } else { serde_json::from_str(out).ok()? };
    let (all, now) = if late { (&v, "current") } else { (&v["dependencies"], "version") };
    if v["error"]["code"].is_string() {
        return None;
    }
    let one = |(id, p): (&String, &Value)| {
        let (now, new) = (p[now].as_str()?, p["latest"].as_str().unwrap_or(""));
        (!late || compare(new, now).is_gt()).then(|| Package { newer: new.into(), ..Package::plain(Source::Npm, id, now) })
    };
    Some(all.as_object().into_iter().flatten().filter_map(one).collect())
}
fn pips(out: &str) -> Option<Vec<Package>> {
    let v: Value = serde_json::from_str(out.trim()).ok()?;
    let one = |p: &Value| {
        let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
        Package { from: Source::Pip, name: s("name"), id: s("name"), version: s("version"), newer: s("latest_version") }
    };
    Some(v.as_array()?.iter().map(one).collect())
}
/// Like those of winget, with the id in front.
fn table(from: Source, out: &str) -> Vec<Package> {
    winget::rows(out).iter().filter(|r| r.len() >= 2 && !r[1].is_empty()).map(|r| Package::plain(from, &r[0], &r[1])).collect()
}
/// `name v1.2.3:`, and what belongs to it below. Behind the version of one that was built from a folder stands that folder.
fn crates(out: &str) -> Vec<Package> {
    let one = |l: &str| {
        let (id, v) = l.strip_suffix(':').filter(|l| !l.starts_with(' '))?.split_once(" v")?;
        (!v.contains(' ')).then(|| Package::plain(Source::Cargo, id, v))
    };
    out.lines().map(str::trim_end).filter_map(one).collect()
}
fn exported(out: &str) -> Option<Vec<Package>> {
    let v: Value = serde_json::from_str(out.get(out.find('{')?..)?).ok()?;
    let one = |p: &Value| Some(Package::plain(Source::Scoop, p["Name"].as_str()?, p["Version"].as_str()?));
    Some(v["apps"].as_array().into_iter().flatten().filter_map(one).collect())
}
/// A table as PowerShell draws it: every column has a line of its own under its name.
fn scoop(out: &str, late: bool) -> Vec<Package> {
    let lines: Vec<Vec<char>> = out.lines().map(|l| bare(l).trim_end().chars().collect()).collect();
    let mut v = vec![];
    let Some(rule) = lines.iter().position(|l| l.starts_with(&['-'; 2]) && l.iter().all(|c| matches!(c, '-' | ' '))) else { return v };
    let r = &lines[rule];
    let starts: Vec<usize> = (0..r.len()).filter(|i| r[*i] == '-' && (*i == 0 || r[i - 1] == ' ')).collect();
    for l in lines[rule + 1..].iter().take_while(|l| !l.is_empty()) {
        let cell = |n: usize| {
            let from = starts.get(n).map_or(l.len(), |s| (*s).min(l.len()));
            let to = starts.get(n + 1).map_or(l.len(), |s| (*s).min(l.len()));
            l[from..to].iter().collect::<String>().trim().to_string()
        };
        let (id, version, newer) = (cell(0), cell(1), if late { cell(2) } else { String::new() });
        // One without a newer version is listed for another reason.
        if !version.is_empty() && !version.contains('…') && (!late || !newer.is_empty()) {
            v.push(Package { newer, ..Package::plain(Source::Scoop, &id, &version) });
        }
    }
    v
}
/// Without the codes for colours.
fn bare(s: &str) -> String {
    let mut out = String::new();
    let mut c = s.chars();
    while let Some(x) = c.next() {
        if x == '\x1b' {
            c.by_ref().find(char::is_ascii_alphabetic);
        } else {
            out.push(x);
        }
    }
    out
}

/// What came of it: the code the program ended with, and what it said.
pub fn outcome(from: Source, code: i32, out: &str) -> Step {
    // The one that asks for a restart, and the one that has begun with it.
    let restart = match from {
        Source::Winget => [0x8A15_0109, 0x8A15_010B],
        Source::Choco => [3010, 1641],
        _ => [0, 0],
    };
    match code as u32 {
        0 => Step::Done,
        n if restart.contains(&n) => Step::Restart,
        n => {
            let words = |l: &&str| l.chars().filter(|c| c.is_alphabetic()).count() > 5;
            let said = bare(out);
            let mut lines = said.split(['\r', '\n']).map(str::trim).filter(words);
            // Most say the reason last. npm ends with where to read more, and cargo goes on after its error.
            let reason = match from {
                Source::Npm => lines.find(|l| l.starts_with("npm error") && !l.starts_with("npm error code")),
                Source::Pip | Source::Cargo => said.split(['\r', '\n']).map(str::trim).rfind(|l| l.to_lowercase().starts_with("error")).or_else(|| lines.next_back()),
                _ => lines.next_back(),
            };
            Step::Failed(reason.map_or_else(|| format!("{} 0x{n:08X}", from.name()), |l| l.chars().take(200).collect()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn short(v: &[Package]) -> Vec<(&str, &str, &str)> {
        v.iter().map(|p| (p.id.as_str(), p.version.as_str(), p.newer.as_str())).collect()
    }
    fn state_of(from: Source, out: &[&str]) -> (Vec<Package>, Vec<Package>) {
        state(from, &out.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn later_versions() {
        for (a, b) in [("1.10", "1.9"), ("2", "1.9.9"), ("1.0.1", "1.0"), ("1.0.0", "1.0.0-rc.1"), ("1.0.0-rc.10", "1.0.0-rc.9"), ("v2.0", "1.0"), ("7.0.0", "7.0.0-preview")] {
            assert_eq!((compare(a, b), compare(b, a)), (Ordering::Greater, Ordering::Less), "{a} {b}");
        }
        for (a, b) in [("1.0", "1.0.0"), ("v1.2", "1.2"), ("1.0+a", "1.0+b"), ("", "")] {
            assert_eq!(compare(a, b), Ordering::Equal, "{a} {b}");
        }
    }
    #[test]
    fn chocolatey() {
        let (late, all) = state_of(Source::Choco, &["git|2.1|2.2|false\r\nkept|1|2|true\r\nsame|1|1|false\r\n", "Directory 'C:\\lib' does not exist.\r\ngit|2.1\r\nkept|1\r\n"]);
        assert_eq!(short(&late), [("git", "2.1", "2.2")]);
        assert_eq!(short(&all), [("git", "2.1", ""), ("kept", "1", "")]);
    }
    #[test]
    fn npm_and_its_scopes() {
        let late = r#"{"typescript":{"current":"6.0.0","wanted":"7.1.2","latest":"7.1.2"},"@github/copilot":{"current":"1.1.0-beta","latest":"1.0.0"}}"#;
        let list = r#"{"name":"npm","dependencies":{"@github/copilot":{"version":"1.1.0-beta"},"typescript":{"version":"6.0.0"}}}"#;
        let (late, all) = state_of(Source::Npm, &[late, list]);
        assert_eq!(short(&late), [("typescript", "6.0.0", "7.1.2")], "never back to an older one");
        assert_eq!(all.len(), 2);
        assert_eq!(state_of(Source::Npm, &["", "{}"]), (vec![], vec![]));
        assert_eq!(state(Source::Npm, &[r#"{"error":{"code":"ENOTFOUND"}}"#.into(), "{}".into()]), None);
        assert_eq!(short(&found(Source::Npm, r#"[{"name":"typescript","version":"7.1.2"},{"name":"bad name","version":"1"}]"#)), [("typescript", "7.1.2", "")]);
    }
    #[test]
    fn python() {
        let (late, all) = state_of(Source::Pip, &[r#"[{"name": "numpy", "version": "2.5.5", "latest_version": "2.6.0", "latest_filetype": "wheel"}]"#, r#"[{"name": "numpy", "version": "2.5.5"}]"#]);
        assert_eq!((short(&late), short(&all)), (vec![("numpy", "2.5.5", "2.6.0")], vec![("numpy", "2.5.5", "")]));
        assert_eq!(state(Source::Pip, &["Python was not found".into(), String::new()]), None);
        assert_eq!(short(&found(Source::Pip, "fastapi (0.170.1)\r\nAvailable versions: 0.170.1, 0.170.0\r\n")), [("fastapi", "0.170.1", "")]);
    }
    #[test]
    fn modules_of_powershell() {
        let (late, all) = state_of(Source::PowerShell, &["a warning\r\nok\r\nWinSCP\t6.3.6.0\t6.5.1.0\r\nPowerShellGet\t2.2.6\t2.2.5\r\nMine\t1.0\t\r\n"]);
        assert_eq!(short(&late), [("WinSCP", "6.3.6.0", "6.5.1.0")]);
        assert_eq!(short(&all), [("WinSCP", "6.3.6.0", ""), ("PowerShellGet", "2.2.6", ""), ("Mine", "1.0", "")]);
        assert_eq!(state(Source::PowerShell, &["something else".into()]), None);
    }
    #[test]
    fn tools_of_dotnet() {
        let out = "\
Paket-ID                         Aktuelle Version      Autoren        Downloads      Überprüft
----------------------------------------------------------------------------------------------
dotnet-ef                        11.0.1                Microsoft      151955542      x        
efcoretsgen                      1.8.0                 yanbu0         31742                   
";
        let v = found(Source::Dotnet, out);
        assert_eq!(short(&v), [("dotnet-ef", "11.0.1", ""), ("efcoretsgen", "1.8.0", "")]);
        let (_, all) = state_of(Source::Dotnet, &["Paket-ID       Version      Befehle\n-----------------------------------\ndotnet-ef      9.0.0        dotnet-ef\n"]);
        assert_eq!(outdated(&all[0], &v).unwrap().newer, "11.0.1");
        assert_eq!(outdated(&v[0], &v), None);
        assert!(state_of(Source::Dotnet, &["Paket-ID      Version      Befehle\n----------------------------------\n"]).1.is_empty());
    }
    #[test]
    fn crates_with_programs() {
        let (_, all) = state_of(Source::Cargo, &["ripgrep v14.1.0:\n    rg.exe\nmine v0.1.0 (C:\\mine):\n    mine.exe\n"]);
        assert_eq!(short(&all), [("ripgrep", "14.1.0", "")]);
        assert_eq!(short(&found(Source::Cargo, "ripgrep = \"16.0.0\"       # searches\n... and 974 crates more\n")), [("ripgrep", "16.0.0", "")]);
    }
    #[test]
    fn scoop_in_colour() {
        let status = "Scoop is up to date.\n\n\x1b[32;1mName\x1b[0m   Installed Version Latest Version Missing Dependencies Info\n\x1b[32;1m----\x1b[0m   ----------------- -------------- -------------------- ----\n7zip   22.01             23.01\nbroken 1.0                                                   Install failed\n\nmore words\n";
        let (late, all) = state_of(Source::Scoop, &["", status, r#"{"apps":[{"Name":"7zip","Version":"22.01"},{"Name":"broken","Version":"1.0"}]}"#]);
        assert_eq!(short(&late), [("7zip", "22.01", "23.01")]);
        assert_eq!(all.len(), 2);
        assert_eq!(short(&found(Source::Scoop, "Results from local buckets...\n\nName Version Source Binaries\n---- ------- ------ --------\n7zip 23.01   main\n")), [("7zip", "23.01", "")]);
    }
    #[test]
    fn only_sound_words_get_into_a_command() {
        assert!(Source::Npm.sound("@github/copilot") && !Source::Winget.sound("@github/copilot"));
        for bad in ["@/x", "@a/b/c", "a&b", "--force", "a b", "x@latest", "..\\x\"", "@-a/b"] {
            assert!(Source::ALL.iter().all(|s| !s.sound(bad)), "{bad}");
        }
        for bad in ["--help", "a&calc", "a%PATH%", "a\"b", "a|b"] {
            assert!(Source::ALL.iter().all(|s| *s == Source::Winget || !askable(*s, bad)), "{bad}");
        }
        assert!(askable(Source::Choco, "visual studio") && !askable(Source::Pip, "visual studio") && askable(Source::Npm, "@github/copilot"));
    }
    #[test]
    fn what_is_run() {
        let p = |from, id: &str| Package::plain(from, id, "1");
        let run = |what, from, id| command(what, &p(from, id)).join(" ");
        assert!(run(Do::Update, Source::Winget, "Git.Git").starts_with("upgrade --id Git.Git --exact --silent"));
        assert_eq!(run(Do::Update, Source::Npm, "typescript"), "install -g typescript@latest");
        assert_eq!(run(Do::Remove, Source::Dotnet, "dotnet-ef"), "tool uninstall -g dotnet-ef");
        assert_eq!(run(Do::Update, Source::Scoop, "7zip"), "update 7zip");
        assert!(run(Do::Install, Source::Choco, "git").starts_with("install git -y"));
        // It comes by another way.
        assert!(!run(Do::Install, Source::PowerShell, "Pester").contains("Pester"));
    }
    #[test]
    fn how_it_ended() {
        assert_eq!(outcome(Source::Npm, 0, ""), Step::Done);
        assert_eq!(outcome(Source::Choco, 3010, ""), Step::Restart);
        assert_eq!(outcome(Source::Winget, 0x8A150109u32 as i32, ""), Step::Restart);
        assert_eq!(outcome(Source::Winget, 1, "Download\r  ██▒▒ 1 MB\r\nDer Vorgang wurde abgebrochen.\r\n  - \r\n"), Step::Failed("Der Vorgang wurde abgebrochen.".into()));
        assert_eq!(outcome(Source::Winget, 0x8A15002Bu32 as i32, " ██ "), Step::Failed("winget 0x8A15002B".into()));
        let npm = "npm error code E404\nnpm error 404 Not Found - GET https://registry\nnpm error A complete log of this run can be found in: C:\\x\n";
        assert_eq!(outcome(Source::Npm, 1, npm), Step::Failed("npm error 404 Not Found - GET https://registry".into()));
        assert_eq!(outcome(Source::Pip, 1, "ERROR: No matching distribution found for x\n"), Step::Failed("ERROR: No matching distribution found for x".into()));
    }
}
