//! A first look into a file, without opening it in a program.
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peek {
    pub bytes: u64,
    /// When it was changed, in seconds, UTC.
    pub changed: i64,
    /// Its beginning, if it is a text.
    pub text: Option<String>,
    /// What is in it, if it is a folder: names, folders first, and whether they are folders.
    pub inside: Option<Vec<(String, bool)>>,
    /// Only its name is on this computer. Reading it would fetch it from OneDrive or the like.
    pub away: bool,
}

/// Enough to fill the place for it.
const HEAD: usize = 8 << 10;
pub const NAMES: usize = 200;
/// FILE_ATTRIBUTE_OFFLINE, RECALL_ON_OPEN and RECALL_ON_DATA_ACCESS.
const AWAY: u32 = 0x1000 | 0x4_0000 | 0x40_0000;

pub fn peek(path: &str) -> Option<Peek> {
    let m = std::fs::metadata(path).ok()?;
    let changed = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
    let mut p = Peek { bytes: m.len(), changed, away: m.file_attributes() & AWAY != 0, ..Peek::default() };
    if m.is_dir() {
        let mut v: Vec<(String, bool)> = std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.metadata().is_ok_and(|m| m.file_attributes() & 2 == 0))
            .take(NAMES)
            .map(|f| (f.file_name().to_string_lossy().into_owned(), f.file_type().is_ok_and(|t| t.is_dir())))
            .collect();
        v.sort_by_key(|(n, dir)| (!dir, n.to_lowercase()));
        p.inside = Some(v);
    } else if !p.away {
        let mut head = vec![];
        let _ = std::fs::File::open(path).ok()?.take(HEAD as u64).read_to_end(&mut head);
        p.text = text(&head, m.len() as usize > head.len());
    }
    Some(p)
}

/// The text in these bytes, if they are one. `more`: they are only the beginning.
fn text(head: &[u8], more: bool) -> Option<String> {
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&head[2..].as_chunks().0.iter().map(|b| f(*b)).collect::<Vec<_>>());
    let s = match head {
        [] => return None,
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ if head.contains(&0) || head.starts_with(b"%PDF") || head.starts_with(b"{\\rtf") => return None,
        _ => match std::str::from_utf8(head) {
            Ok(s) => s.to_string(),
            // Cut in the middle of a letter.
            Err(e) if more && head.len() - e.valid_up_to() < 4 => String::from_utf8_lossy(&head[..e.valid_up_to()]).into_owned(),
            // Old texts have one byte for each letter.
            Err(_) if head.iter().filter(|b| **b < 9 || (14..32).contains(*b)).count() == 0 => head.iter().map(|b| *b as char).collect(),
            Err(_) => return None,
        },
    };
    let s: String = s.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\t', "    ").chars().filter(|c| *c == '\n' || !c.is_control()).collect();
    Some(s).filter(|s| !s.trim().is_empty())
}

pub fn is_picture(path: &str) -> bool {
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "heic", "avif"].contains(&ext.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_a_text() {
        let t = |b: &[u8]| text(b, false);
        assert_eq!(t("Grüße\r\n\tab".as_bytes()).unwrap(), "Grüße\n    ab");
        assert_eq!(t(b"\xFF\xFEa\0b\0").unwrap(), "ab");
        assert_eq!(t(b"\xEF\xBB\xBFx").unwrap(), "x");
        assert_eq!(t(b"Gr\xFC\xDFe").unwrap(), "Grüße");
        for no in [&b""[..], b"PK\x03\x04\0\0", b"%PDF-1.7", b"   \n", b"\x89\x01\x02\x03\xFF"] {
            assert_eq!(t(no), None);
        }
        // The last letter is only half there.
        assert_eq!(text(&"ä".as_bytes()[..1], true), None);
        assert_eq!(text(b"ab\xC3", true).unwrap(), "ab");
    }
    #[test]
    fn a_file_and_its_folder() {
        let dir = std::env::temp_dir().join(format!("smooth-peek-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "hallo").unwrap();
        let p = peek(&dir.join("a.txt").to_string_lossy()).unwrap();
        assert!(p.bytes == 5 && p.text.as_deref() == Some("hallo") && p.changed > 1_700_000_000 && !p.away && p.inside.is_none());
        assert_eq!(peek(&dir.to_string_lossy()).unwrap().inside.unwrap(), [("sub".to_string(), true), ("a.txt".to_string(), false)]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(peek(&dir.to_string_lossy()), None);
    }
}
