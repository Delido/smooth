//! Windows moved and resized by Alt and the mouse, and put into halves and thirds of the screen: where they end up.
use crate::{rect, Rect};

/// Which edges follow the pointer: −1 the left or upper one, 1 the other, 0 neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner(pub i8, pub i8);

/// The corner or edge nearest to the pointer. The middle of a window is as good as its lower right corner.
pub fn corner(r: Rect, x: f32, y: f32) -> Corner {
    let third = |at: f32, len: f32| match at / len.max(1.0) {
        t if t < 1.0 / 3.0 => -1,
        t if t > 2.0 / 3.0 => 1,
        _ => 0,
    };
    match (third(x - r.x, r.w), third(y - r.y, r.h)) {
        (0, 0) => Corner(1, 1),
        (a, b) => Corner(a, b),
    }
}
/// The window after its corner went by `dx`, `dy`. The edges on the other side stay, whatever size it insists on.
pub fn resized(r: Rect, c: Corner, dx: f32, dy: f32, least: (f32, f32), most: (f32, f32)) -> Rect {
    let side = |at: f32, len: f32, c: i8, d: f32, least: f32, most: f32| {
        let new = (len + d * c as f32).clamp(least.min(len), most.max(len));
        match c {
            0 => (at, len),
            -1 => (at + len - new, new),
            _ => (at, new),
        }
    };
    let ((x, w), (y, h)) = (side(r.x, r.w, c.0, dx, least.0, most.0), side(r.y, r.h, c.1, dy, least.1, most.1));
    rect(x, y, w, h)
}
/// A maximised window that is dragged away gets its size back, with the pointer at the same share of its width.
pub fn restored(full: Rect, size: (f32, f32), x: f32, y: f32) -> Rect {
    let along = ((x - full.x) / full.w.max(1.0)).clamp(0.0, 1.0);
    let down = (y - full.y).clamp(0.0, size.1);
    rect((x - size.0 * along).round(), (y - down).round(), size.0, size.1)
}
/// Edges that come close to those of the screen go right there. `seen` is what can be seen of the window.
pub fn snapped(seen: Rect, work: Rect, near: f32) -> (f32, f32) {
    let pull = |a: f32, len: f32, from: f32, to: f32| [from - a, to - (a + len)].into_iter().filter(|d| d.abs() <= near).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0);
    (pull(seen.x, seen.w, work.x, work.right()), pull(seen.y, seen.h, work.y, work.bottom()))
}

/// A part of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    FirstThird,
    MiddleThird,
    LastThird,
    /// As large as it is, in the middle.
    Centre,
    Full,
    /// The same place on the next screen.
    Next,
}
impl Part {
    pub const ALL: [(Part, &'static str); 14] = [
        (Part::Left, "Left half"),
        (Part::Right, "Right half"),
        (Part::Top, "Top half"),
        (Part::Bottom, "Bottom half"),
        (Part::TopLeft, "Top left quarter"),
        (Part::TopRight, "Top right quarter"),
        (Part::BottomLeft, "Bottom left quarter"),
        (Part::BottomRight, "Bottom right quarter"),
        (Part::FirstThird, "Left third"),
        (Part::MiddleThird, "Middle third"),
        (Part::LastThird, "Right third"),
        (Part::Centre, "Centre the window"),
        (Part::Full, "Maximise the window"),
        (Part::Next, "Window to the next screen"),
    ];
    /// Where that is. `size` is how large the window is now.
    pub fn of(self, a: Rect, size: (f32, f32)) -> Rect {
        let part = |x: f32, y: f32, w: f32, h: f32| {
            // Neighbours share an edge, however the numbers are rounded.
            let (l, t, r, b) = ((a.x + a.w * x).round(), (a.y + a.h * y).round(), (a.x + a.w * (x + w)).round(), (a.y + a.h * (y + h)).round());
            rect(l, t, r - l, b - t)
        };
        const T: f32 = 1.0 / 3.0;
        match self {
            Part::Left => part(0.0, 0.0, 0.5, 1.0),
            Part::Right => part(0.5, 0.0, 0.5, 1.0),
            Part::Top => part(0.0, 0.0, 1.0, 0.5),
            Part::Bottom => part(0.0, 0.5, 1.0, 0.5),
            Part::TopLeft => part(0.0, 0.0, 0.5, 0.5),
            Part::TopRight => part(0.5, 0.0, 0.5, 0.5),
            Part::BottomLeft => part(0.0, 0.5, 0.5, 0.5),
            Part::BottomRight => part(0.5, 0.5, 0.5, 0.5),
            Part::FirstThird => part(0.0, 0.0, T, 1.0),
            Part::MiddleThird => part(T, 0.0, T, 1.0),
            Part::LastThird => part(2.0 * T, 0.0, T, 1.0),
            Part::Centre => {
                let (w, h) = (size.0.min(a.w), size.1.min(a.h));
                rect((a.x + (a.w - w) / 2.0).round(), (a.y + (a.h - h) / 2.0).round(), w, h)
            }
            Part::Full | Part::Next => a,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: Rect = rect(100.0, 100.0, 900.0, 600.0);
    const FREE: ((f32, f32), (f32, f32)) = ((200.0, 100.0), (9999.0, 9999.0));
    #[test]
    fn the_nearest_corner_follows() {
        assert_eq!(corner(R, 120.0, 110.0), Corner(-1, -1));
        assert_eq!(corner(R, 550.0, 690.0), Corner(0, 1));
        assert_eq!(corner(R, 550.0, 400.0), Corner(1, 1));
        assert_eq!(resized(R, Corner(1, 1), 50.0, -20.0, FREE.0, FREE.1), rect(100.0, 100.0, 950.0, 580.0));
        assert_eq!(resized(R, Corner(-1, 0), 50.0, 99.0, FREE.0, FREE.1), rect(150.0, 100.0, 850.0, 600.0));
    }
    #[test]
    fn the_other_side_stays_at_the_smallest_size() {
        let r = resized(R, Corner(-1, -1), 5000.0, 5000.0, FREE.0, FREE.1);
        assert_eq!((r.w, r.h, r.right(), r.bottom()), (200.0, 100.0, R.right(), R.bottom()));
        let r = resized(R, Corner(1, 1), 500.0, 500.0, FREE.0, (1000.0, 700.0));
        assert_eq!((r.w, r.h), (1000.0, 700.0));
        // One that is smaller than it says it can be does not jump.
        assert_eq!(resized(rect(0.0, 0.0, 50.0, 50.0), Corner(1, 1), 0.0, 0.0, FREE.0, FREE.1), rect(0.0, 0.0, 50.0, 50.0));
    }
    #[test]
    fn a_maximised_window_comes_along() {
        let r = restored(rect(0.0, 0.0, 1920.0, 1040.0), (800.0, 600.0), 960.0, 10.0);
        assert_eq!(r, rect(560.0, 0.0, 800.0, 600.0));
        let low = restored(rect(0.0, 0.0, 1920.0, 1040.0), (800.0, 600.0), 1920.0, 1000.0);
        assert!(low.x + low.w >= 1920.0 && low.bottom() >= 1000.0);
    }
    #[test]
    fn edges_of_the_screen_pull() {
        let work = rect(0.0, 0.0, 1920.0, 1040.0);
        assert_eq!(snapped(rect(8.0, 300.0, 500.0, 400.0), work, 12.0), (-8.0, 0.0));
        assert_eq!(snapped(rect(1410.0, 645.0, 500.0, 400.0), work, 12.0), (10.0, -5.0));
        assert_eq!(snapped(rect(200.0, 300.0, 500.0, 400.0), work, 12.0), (0.0, 0.0));
    }
    #[test]
    fn parts_fill_the_screen() {
        let a = rect(1921.0, 7.0, 1367.0, 733.0);
        let area = |p: &[Part]| p.iter().map(|p| p.of(a, (0.0, 0.0))).map(|r| r.w * r.h).sum::<f32>();
        use Part::*;
        for all in [&[Left, Right][..], &[Top, Bottom], &[TopLeft, TopRight, BottomLeft, BottomRight], &[FirstThird, MiddleThird, LastThird], &[Full]] {
            assert_eq!(area(all), a.w * a.h, "{all:?}");
        }
        assert_eq!(Centre.of(rect(0.0, 0.0, 1000.0, 800.0), (400.0, 2000.0)), rect(300.0, 0.0, 400.0, 800.0));
    }
}
