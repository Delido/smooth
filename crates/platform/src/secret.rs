//! Secrets in files that others may get to see: encrypted by Windows, for this user of this computer.
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

const MARK: &str = "dpapi:";

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}
fn take(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(b.pbData as _)));
        v
    }
}
pub fn hide(s: &str) -> Option<String> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(s.as_bytes()), PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.ok()?;
    Some(MARK.to_string() + &take(out).iter().map(|b| format!("{b:02x}")).collect::<String>())
}
/// `None` when it was hidden by somebody else, on another computer, or is no secret.
pub fn show(s: &str) -> Option<String> {
    let hex = s.strip_prefix(MARK).filter(|h| h.len() % 2 == 0 && h.is_ascii())?;
    let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(&bytes?), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.ok()?;
    String::from_utf8(take(out)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let h = hide("gehéim 🔑").unwrap();
        assert!(h.starts_with(MARK) && !h.contains("geh"));
        assert_eq!(show(&h).as_deref(), Some("gehéim 🔑"));
        for bad in ["", "plain", "dpapi:", "dpapi:zz", "dpapi:0", "dpapi:00ff", "dpapi:ää"] {
            assert_eq!(show(bad), None, "{bad}");
        }
    }
}
