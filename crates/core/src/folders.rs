//! The folders and workspaces Visual Studio Code opened last, from the list it keeps for its own menu.
use serde_json::Value;

/// Where an editor keeps its list: files below the home folder, the newest place first.
pub struct Editor {
    /// The app on the bar.
    pub id: &'static str,
    pub files: &'static [&'static str],
}
const EDITORS: &[Editor] = &[
    Editor { id: "Microsoft.VisualStudioCode", files: &[r".vscode-shared\sharedStorage\state.vscdb", r"AppData\Roaming\Code\User\globalStorage\state.vscdb"] },
    Editor { id: "Microsoft.VisualStudioCodeInsiders", files: &[r"AppData\Roaming\Code - Insiders\User\globalStorage\state.vscdb"] },
];
pub fn editors() -> impl Iterator<Item = &'static Editor> {
    EDITORS.iter()
}
pub fn editor(app: &str) -> Option<&'static Editor> {
    EDITORS.iter().find(|e| e.id.eq_ignore_ascii_case(app))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub name: String,
    /// As the editor wrote it down, which also covers folders on other computers.
    pub uri: String,
    /// On this computer: where that is.
    pub path: Option<String>,
    /// A `.code-workspace` file instead of a folder.
    pub workspace: bool,
}
impl Folder {
    /// What the editor has to be started with.
    pub fn args(&self) -> String {
        format!("--{} \"{}\"", if self.workspace { "file-uri" } else { "folder-uri" }, self.uri)
    }
}

/// Reads the list, newest first. Single files are left out.
pub fn read(json: &str) -> Vec<Folder> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let one = |e: &Value| {
        let text = |v: &Value| v.as_str().map(str::to_string);
        let folder = e.get("folderUri").and_then(text);
        let workspace = folder.is_none();
        let uri = folder.or_else(|| e.get("workspace")?.get("configPath").and_then(text))?;
        // It goes into a command line.
        if uri.contains(['"', '\\']) || uri.chars().any(char::is_control) || !uri.contains("://") {
            return None;
        }
        let whole = decode(&uri);
        let last = whole.trim_end_matches('/').rsplit('/').next()?;
        let name = if workspace { last.strip_suffix(".code-workspace").unwrap_or(last) } else { last };
        (!name.is_empty()).then(|| Folder { name: name.into(), path: local(&whole), uri: uri.clone(), workspace })
    };
    v.get("entries").and_then(Value::as_array).map_or(vec![], |a| a.iter().filter_map(one).collect())
}
/// `file:///c:/Users` → `C:\Users`, `file://server/share` → `\\server\share`.
fn local(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path = match rest.strip_prefix('/') {
        Some(p) if p.as_bytes().get(1) == Some(&b':') => format!("{}{}", p[..1].to_uppercase(), &p[1..]),
        Some(_) => return None,
        None => format!("//{rest}"),
    };
    Some(path.replace('/', "\\"))
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = |c: Option<&u8>| c.and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(b.get(i + 1)), hex(b.get(i + 2))) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What each of them is called in a list: two of the same name also say where they are.
pub fn labels(v: &[Folder]) -> Vec<String> {
    let above = |f: &Folder| decode(&f.uri).trim_end_matches('/').rsplit('/').nth(1).unwrap_or("").to_string();
    let twice = |f: &Folder| v.iter().filter(|o| o.name.eq_ignore_ascii_case(&f.name)).count() > 1;
    v.iter().map(|f| if twice(f) { format!("{} · {}", f.name, above(f)) } else { f.name.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"entries":[
        {"folderUri":"file:///c%3A/Users/ada/Projekte/smooth"},
        {"folderUri":"file:///c%3A/Users/ada/Projekte/schlie%C3%9Ffach%20system"},
        {"fileUri":"file:///c%3A/Users/ada/notes.txt"},
        {"workspace":{"id":"1","configPath":"file:///d%3A/work/all.code-workspace"},"label":"x"},
        {"folderUri":"vscode-remote://ssh-remote%2Bpi/home/ada/smooth","remoteAuthority":"ssh-remote+pi"},
        {"folderUri":"file://nas/share/photos"},
        {"folderUri":"file:///c%3A/a\" --x"},
        {"folderUri":7}
    ]}"#;

    #[test]
    fn folders_and_workspaces() {
        let v = read(LIST);
        assert_eq!(v.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["smooth", "schließfach system", "all", "smooth", "photos"]);
        let path = |i: usize| v[i].path.as_deref();
        assert_eq!((path(0), path(1)), (Some(r"C:\Users\ada\Projekte\smooth"), Some(r"C:\Users\ada\Projekte\schließfach system")));
        assert_eq!((path(3), path(4)), (None, Some(r"\\nas\share\photos")));
        assert_eq!(v[0].args(), "--folder-uri \"file:///c%3A/Users/ada/Projekte/smooth\"");
        assert_eq!(v[2].args(), "--file-uri \"file:///d%3A/work/all.code-workspace\"");
    }
    #[test]
    fn the_same_name_twice() {
        assert_eq!(labels(&read(LIST)), ["smooth · Projekte", "schließfach system", "all", "smooth · ada", "photos"]);
    }
    #[test]
    fn anything_else_is_an_empty_list() {
        for s in ["", "[]", "{}", r#"{"entries":3}"#, r#"{"entries":[{"folderUri":"%"},{"folderUri":"file:///%zz%"},null]}"#] {
            assert!(read(s).iter().all(|f| f.path.is_none()), "{s}");
        }
        assert!(editor("microsoft.visualstudiocode").is_some() && editor("Notes").is_none());
    }
}
