//! Alt and the mouse: a window is moved or resized from anywhere in it. The hook for the mouse is only there while Alt is
//! held, so that it costs nothing the rest of the time.
use crate::util::{hwnd, text};
use crate::{keys, wins};
use smooth_core::config::Drag;
use smooth_core::grab::{self, Corner};
use smooth_core::{rect, Rect};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static THREAD: AtomicU32 = AtomicU32::new(0);
static LEFT: AtomicBool = AtomicBool::new(false);
/// The hook is there, or about to be.
static LISTENS: AtomicBool = AtomicBool::new(false);
/// A step is waiting to be made; a mouse can report a thousand moves a second.
static WAITS: AtomicBool = AtomicBool::new(false);

const LISTEN: u32 = WM_APP + 1;
const REST: u32 = WM_APP + 2;
const BEGIN: u32 = WM_APP + 3;
const STEP: u32 = WM_APP + 4;
const CLICK: u32 = WM_APP + 5;
/// So far the pointer goes before a click becomes a drag.
const SLACK: i32 = 4;
const NEAR: f32 = 12.0;

struct Hold {
    window: isize,
    moves: bool,
    from: POINT,
    now: POINT,
    /// It went far enough to be meant.
    begun: bool,
    let_go: bool,
    /// What is known since it began.
    place: Option<Place>,
}
#[derive(Clone, Copy)]
struct Place {
    r: Rect,
    /// The invisible edges.
    edges: [f32; 4],
    corner: Corner,
    least: (f32, f32),
    most: (f32, f32),
}
thread_local! {
    static HOLD: RefCell<Option<Hold>> = const { RefCell::new(None) };
}

fn tell(m: u32) {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, m, WPARAM(0), LPARAM(0));
        }
    }
}
/// The left Alt key went down or up. Called for every key, so it has to be quick.
pub(crate) fn alt(down: bool) {
    if THREAD.load(Relaxed) == 0 || LISTENS.load(Relaxed) == down {
        return;
    }
    if down {
        LISTENS.store(true, Relaxed);
    }
    tell(if down { LISTEN } else { REST });
}

/// The window under the pointer, if it is one to be moved.
fn target(p: POINT) -> Option<isize> {
    unsafe {
        let w = GetAncestor(WindowFromPoint(p), GA_ROOT);
        if w.is_invalid() || w == GetShellWindow() || w == GetDesktopWindow() {
            return None;
        }
        let mut b = [0u16; 64];
        let n = GetClassNameW(w, &mut b).max(0) as usize;
        let class = text(&b[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "#32768" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow") {
            return None;
        }
        let pid = wins::pid(w);
        let id = crate::util::id(w);
        // Windows would not let us, and full screen is full screen.
        let ours = pid == std::process::id();
        (!ours && wins::fullscreen(id).is_none() && (!wins::elevated(pid) || wins::elevated(std::process::id()))).then_some(id)
    }
}
fn held(v: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(v.0 as i32) < 0 }
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let m = &*(l.0 as *const MSLLHOOKSTRUCT);
        #[cfg(test)]
        tests::SEEN.lock().unwrap().push((w.0 as u32, m.pt.x, m.pt.y, m.flags & LLMHF_INJECTED != 0));
        if code == HC_ACTION as i32 && m.dwExtraInfo != keys::OURS && event(w.0 as u32, m.pt) {
            return LRESULT(1);
        }
        CallNextHookEx(None, code, w, l)
    }
}
/// `true` when nobody else is to hear of it.
fn event(what: u32, p: POINT) -> bool {
    let left = LEFT.load(Relaxed);
    let (moves, sizes) = if left { ((WM_LBUTTONDOWN, WM_LBUTTONUP), (WM_RBUTTONDOWN, WM_RBUTTONUP)) } else { ((WM_RBUTTONDOWN, WM_RBUTTONUP), (WM_MBUTTONDOWN, WM_MBUTTONUP)) };
    let busy = HOLD.with_borrow_mut(|hold| {
        hold.as_mut().map(|h| {
            if what == WM_MOUSEMOVE {
                h.now = p;
                if !h.begun && (p.x - h.from.x).abs().max((p.y - h.from.y).abs()) > SLACK {
                    h.begun = true;
                    tell(BEGIN);
                } else if h.begun && !WAITS.swap(true, Relaxed) {
                    tell(STEP);
                }
            } else if what == if h.moves { moves.1 } else { sizes.1 } {
                (h.now, h.let_go) = (p, true);
                tell(if h.begun { STEP } else { CLICK });
                return true;
            }
            false
        })
    });
    if let Some(ours) = busy {
        return ours;
    }
    if !held(VK_LMENU) {
        // Its release went to somebody who keeps the keyboard to itself.
        tell(REST);
        return false;
    }
    let moves = match what {
        _ if what == moves.0 => true,
        _ if what == sizes.0 => false,
        _ => return false,
    };
    if [VK_CONTROL, VK_SHIFT, VK_LWIN, VK_RWIN].into_iter().any(held) {
        return false;
    }
    let Some(window) = target(p) else { return false };
    HOLD.set(Some(Hold { window, moves, from: p, now: p, begun: false, let_go: false, place: None }));
    true
}

fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// Find out all there is to know, and have a maximised window ready to be moved.
fn begin(h: &Hold) -> Option<Place> {
    unsafe {
        let w = hwnd(h.window);
        // Or letting go of Alt would open the menu of the program.
        keys::mask_key();
        crate::util::foreground(w);
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let mut q = RECT::default();
        let seen = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok();
        let mut edges = if seen { [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0) as f32) } else { [0.0; 4] };
        let mut place = from(r);
        let (x, y) = (h.from.x as f32, h.from.y as f32);
        if IsZoomed(w).as_bool() {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            GetWindowPlacement(w, &mut p).ok()?;
            if h.moves {
                let n = from(p.rcNormalPosition);
                place = grab::restored(place, (n.w, n.h), x, y);
            } else {
                place = work_area(h.from)?;
            }
            edges = [0.0; 4];
            (p.flags, p.showCmd) = (WPF_ASYNCWINDOWPLACEMENT, SW_SHOWNOACTIVATE.0 as u32);
            p.rcNormalPosition = RECT { left: place.x as i32, top: place.y as i32, right: place.right() as i32, bottom: place.bottom() as i32 };
            SetWindowPlacement(w, &p).ok()?;
        }
        let mut m = MINMAXINFO {
            ptMinTrackSize: POINT { x: GetSystemMetrics(SM_CXMINTRACK), y: GetSystemMetrics(SM_CYMINTRACK) },
            ptMaxTrackSize: POINT { x: GetSystemMetrics(SM_CXMAXTRACK), y: GetSystemMetrics(SM_CYMAXTRACK) },
            ..Default::default()
        };
        if !h.moves {
            // How small it wants to be at least. Otherwise it would walk away when it is pushed together from the left.
            SendMessageTimeoutW(w, WM_GETMINMAXINFO, WPARAM(0), LPARAM(&mut m as *mut _ as isize), SMTO_ABORTIFHUNG, 100, None);
        }
        let size = |p: POINT| (p.x as f32, p.y as f32);
        Some(Place { r: place, edges, corner: grab::corner(place, x, y), least: size(m.ptMinTrackSize), most: size(m.ptMaxTrackSize) })
    }
}
fn work_area(p: POINT) -> Option<Rect> {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut i).as_bool().then(|| from(i.rcWork))
    }
}
fn step(h: &Hold) {
    let Some(p) = h.place else { return };
    let (dx, dy) = ((h.now.x - h.from.x) as f32, (h.now.y - h.from.y) as f32);
    let quiet = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    let (r, how) = if h.moves {
        let mut r = p.r.offset(dx, dy);
        if let Some(work) = work_area(h.now) {
            let [l, t, rr, b] = p.edges;
            let (x, y) = grab::snapped(rect(r.x + l, r.y + t, r.w - l - rr, r.h - t - b), work, NEAR);
            r = r.offset(x, y);
        }
        // On a screen with another scale a window changes its size by itself.
        (r, quiet | SWP_NOSIZE)
    } else {
        (grab::resized(p.r, p.corner, dx, dy, p.least, p.most), quiet)
    };
    unsafe {
        let _ = SetWindowPos(hwnd(h.window), None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, how);
    }
}
/// It was only a click, so whoever it was for gets it after all.
fn click(moves: bool) {
    let (down, up) = match (LEFT.load(Relaxed), moves) {
        (true, true) => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        (true, false) | (false, true) => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        (false, false) => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };
    let one = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, dwExtraInfo: keys::OURS, ..Default::default() } } };
    unsafe {
        SendInput(&[one(down), one(up)], size_of::<INPUT>() as i32);
    }
}

/// Listen for it as the settings say, or not at all.
pub fn set(how: Drag) {
    LEFT.store(how == Drag::Left, Relaxed);
    let on = how != Drag::Off;
    if on == (THREAD.load(Relaxed) != 0) {
        return;
    }
    if !on {
        tell(WM_QUIT);
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("drag", move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let mut m = MSG::default();
        // Makes the queue that messages go to.
        let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut there: Option<HHOOK> = None;
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                LISTEN if there.is_none() => there = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0).ok(),
                // What is being dragged goes on until the button is let go of.
                REST if HOLD.with_borrow(Option::is_none) => {
                    if let Some(h) = there.take() {
                        let _ = UnhookWindowsHookEx(h);
                    }
                    LISTENS.store(false, Relaxed);
                }
                BEGIN | STEP | CLICK => {
                    WAITS.store(false, Relaxed);
                    // Asking windows things lets the hook run in between, which needs what is held.
                    let Some(mut h) = HOLD.with_borrow(|h| h.as_ref().map(|h| Hold { ..*h })) else { continue };
                    if h.begun && h.place.is_none() {
                        h.place = begin(&h);
                        HOLD.with_borrow_mut(|x| {
                            if let Some(x) = x {
                                x.place = h.place;
                                (h.now, h.let_go) = (x.now, x.let_go);
                            }
                        });
                    }
                    if h.begun {
                        step(&h);
                    }
                    if h.let_go {
                        HOLD.set(None);
                        if !h.begun {
                            click(h.moves);
                        }
                        if !held(VK_LMENU) {
                            tell(REST);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(h) = there {
            let _ = UnhookWindowsHookEx(h);
        }
        HOLD.set(None);
        LISTENS.store(false, Relaxed);
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::grab::Part;
    use std::os::windows::process::CommandExt;
    use std::time::{Duration, Instant};

    /// What the hook was told: the message, where, and whether a program made it.
    pub static SEEN: std::sync::Mutex<Vec<(u32, i32, i32, bool)>> = std::sync::Mutex::new(vec![]);

    const FORM: &str = "Add-Type -A System.Windows.Forms; $f=[Windows.Forms.Form]::new(); $f.Text='smooth-drag-test'; $f.TopMost=$true; $f.StartPosition='Manual'; \
        $f.SetBounds(300,300,500,400); $t=[Windows.Forms.Timer]::new(); $t.Interval=20000; $t.add_Tick({$f.Close()}); $t.Start(); [void]$f.ShowDialog()";
    fn wait(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
    fn place(w: isize) -> Rect {
        let mut r = RECT::default();
        unsafe { GetWindowRect(hwnd(w), &mut r).unwrap() };
        from(r)
    }
    fn mouse(f: MOUSE_EVENT_FLAGS) {
        let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
        unsafe { SendInput(&[i], size_of::<INPUT>() as i32) };
    }
    fn alt_key(down: bool) {
        let ki = KEYBDINPUT { wVk: VK_LMENU, dwFlags: if down { Default::default() } else { KEYEVENTF_KEYUP }, ..Default::default() };
        unsafe { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }], size_of::<INPUT>() as i32) };
        alt(down);
        wait(60);
    }
    fn go(from: (i32, i32), by: (i32, i32), down: MOUSE_EVENT_FLAGS, up: MOUSE_EVENT_FLAGS) {
        // Moves that are set are not seen by a hook, so they are sent, from 0 to 65535 across the screen.
        let to = |x: i32, y: i32| unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let mi = MOUSEINPUT { dx: (x * 65536 + w / 2) / w, dy: (y * 65536 + h / 2) / h, dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, ..Default::default() };
            SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }], size_of::<INPUT>() as i32);
            wait(12);
        };
        to(from.0, from.1);
        alt_key(true);
        mouse(down);
        for i in 1..=10 {
            to(from.0 + by.0 * i / 10, from.1 + by.1 * i / 10);
        }
        mouse(up);
        wait(60);
        alt_key(false);
        wait(150);
    }
    /// Moves the pointer for a second, over a window of its own: `cargo test -p smooth-platform -- --ignored moves_and_resizes`.
    #[test]
    #[ignore]
    fn moves_and_resizes() {
        unsafe {
            let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
            let _ = GetLastInputInfo(&mut l);
            let idle = windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(l.dwTime);
            assert!(idle > 20_000, "somebody is using this computer ({idle} ms ago)");
            let mut form = std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", FORM]).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
            let t = Instant::now();
            let w = loop {
                if let Ok(w) = FindWindowW(None, windows::core::w!("smooth-drag-test")) {
                    break w.0 as isize;
                }
                assert!(t.elapsed() < Duration::from_secs(8));
                wait(50);
            };
            wait(500);
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            set(Drag::Right);
            let a = place(w);
            let (x, y) = ((a.x + a.w * 0.75) as i32, (a.y + a.h * 0.75) as i32);
            go((x, y), (90, 60), MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP);
            let b = place(w);
            go((x + 90, y + 60), (50, 40), MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP);
            let c = place(w);
            let gone = !LISTENS.load(Relaxed);
            set(Drag::Off);
            let _ = SetCursorPos(p.x, p.y);
            let mut parts = vec![];
            for part in [Part::Left, Part::Full, Part::Right, Part::Centre] {
                assert!(wins::tile(w, part));
                wait(400);
                parts.push((place(w), IsZoomed(hwnd(w)).as_bool()));
            }
            let work = work_area(POINT { x: 400, y: 400 }).unwrap();
            let _ = form.kill();
            let _ = form.wait();
            let seen = std::mem::take(&mut *SEEN.lock().unwrap());
            println!("from {x} {y}: {seen:?}");
            println!("{a:?}\n{b:?}\n{c:?}\n{work:?}\n{parts:?}");
            assert!(seen.iter().all(|s| s.3), "somebody is using this computer: the mouse was moved meanwhile");
            let near = |a: f32, b: f32| (a - b).abs() <= 2.0;
            assert!(near(b.x, a.x + 90.0) && near(b.y, a.y + 60.0) && b.w == a.w && b.h == a.h, "moved");
            assert!(near(c.x, b.x) && near(c.w, b.w + 50.0) && near(c.h, b.h + 40.0), "resized");
            assert!(gone && THREAD.load(Relaxed) == 0, "nothing listens once Alt is up");
            let half = |r: Rect| (r.w - work.w / 2.0).abs() < 24.0 && (r.h - work.h).abs() < 24.0;
            assert!(half(parts[0].0) && parts[1].1 && half(parts[2].0) && !parts[2].1, "parts");
            assert!((parts[2].0.right() - work.right()).abs() < 12.0 && (parts[3].0.cx() - work.cx()).abs() < 12.0, "right, centre");
        }
    }
}
