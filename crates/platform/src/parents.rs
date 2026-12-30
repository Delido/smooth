//! The way to the service of RunAsAdmin, which looks after the computer of a child.
use smooth_core::packages::{Do, Step};
use smooth_core::parents::{question, reply, Reply};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::time::Duration;

const PIPE: &str = r"\\.\pipe\RunAsAdmin";
const BUSY: i32 = windows::Win32::Foundation::ERROR_PIPE_BUSY.0 as i32;

fn open(name: &str) -> Option<File> {
    for _ in 0..20 {
        match OpenOptions::new().read(true).write(true).open(name) {
            Ok(f) => return Some(f),
            // It is there, but talks to somebody else at the moment.
            Err(e) if e.raw_os_error() == Some(BUSY) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return None,
        }
    }
    None
}
/// Lets the service do it and waits for the end, which can take as long as the parents need. `step` hears how far it is.
/// Without the service, or for an administrator, it is up to us.
pub fn ask(what: Do, id: &str, step: impl Fn(Step)) -> Reply {
    if crate::util::administrator() {
        return Reply::Ourselves;
    }
    talk(PIPE, what, id, step)
}
fn talk(name: &str, what: Do, id: &str, step: impl Fn(Step)) -> Reply {
    let Some((line, mut pipe)) = question(what, id).and_then(|q| Some((q, open(name)?))) else { return Reply::Ourselves };
    if pipe.write_all((line + "\n").as_bytes()).is_err() {
        return Reply::Ourselves;
    }
    let mut begun = false;
    for l in BufReader::new(pipe).lines().map_while(Result::ok) {
        match reply(&l) {
            Some(Reply::Step(s)) if s.busy() => {
                begun = true;
                step(s);
            }
            Some(end) => return end,
            None => break,
        }
    }
    // An older version hangs up. If it does so halfway, asking Windows instead would only be confusing.
    if begun {
        Reply::Step(Step::Failed(smooth_core::i18n::tr("{} does not answer").replace("{}", "RunAsAdmin")))
    } else {
        Reply::Ourselves
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use std::sync::Mutex;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::*;

    /// A service that says these lines and hangs up.
    fn service(name: &str, lines: &'static [&'static str]) -> std::thread::JoinHandle<String> {
        use std::os::windows::io::FromRawHandle;
        let pipe = unsafe { CreateNamedPipeW(&HSTRING::from(name), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, 1, 4096, 4096, 0, None) };
        assert!(!pipe.is_invalid());
        let mut f = unsafe { File::from_raw_handle(pipe.0) };
        std::thread::spawn(move || {
            // Says no when somebody is there already, which is just as good.
            let _ = unsafe { ConnectNamedPipe(HANDLE(f.as_raw_handle()), None) };
            let mut asked = String::new();
            BufReader::new(&f).read_line(&mut asked).unwrap();
            for l in lines {
                f.write_all(format!("{l}\n").as_bytes()).unwrap();
            }
            f.sync_all().unwrap();
            asked
        })
    }
    #[test]
    fn a_conversation() {
        let name = |n: u32| format!(r"\\.\pipe\smooth-test-{}-{n}", std::process::id());
        let s = service(
            &name(1),
            &[r#"{"State":"Approved","Message":"","Decision":"Asking"}"#, r#"{"State":"Approved","Message":"","Decision":"Installing"}"#, r#"{"State":"Approved","Message":"ok","Decision":"Done"}"#],
        );
        let steps = Mutex::new(vec![]);
        assert_eq!(talk(&name(1), Do::Install, "Git.Git", |s| steps.lock().unwrap().push(s)), Reply::Step(Step::Done));
        assert_eq!(*steps.lock().unwrap(), [Step::Asking, Step::Running]);
        assert_eq!(s.join().unwrap(), question(Do::Install, "Git.Git").unwrap() + "\n");

        // One that does not know the question, one that dies on the way, and none at all.
        let s = service(&name(2), &[]);
        assert_eq!(talk(&name(2), Do::Update, "Git.Git", |_| {}), Reply::Ourselves);
        s.join().unwrap();
        let s = service(&name(3), &[r#"{"State":"Approved","Message":"","Decision":"Asking"}"#]);
        assert!(matches!(talk(&name(3), Do::Install, "Git.Git", |_| {}), Reply::Step(Step::Failed(_))));
        s.join().unwrap();
        assert_eq!(talk(&name(4), Do::Update, "Git.Git", |_| {}), Reply::Ourselves);
    }
}
