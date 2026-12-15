//! The companion as a second desktop window. Placement, the mouse-to-touch mapping, and when a move
//! or resize is saved are pure so they can be tested without a display. The window itself is created
//! in the winit loop (`client/mod.rs`) and drawn by the same surface path as the Thor's second screen.

/// The Thor bottom screen, and the size the companion window opens at.
pub(super) const DEFAULT_W: u32 = 1240;
pub(super) const DEFAULT_H: u32 = 1080;
/// The narrow panel the companion layout already draws (`thor_logic` lays out 800×480).
pub(super) const MIN_W: u32 = 800;
pub(super) const MIN_H: u32 = 480;
/// Quiet time after the last move or resize before the rect is written. Not every event, and not every frame.
const QUIET_MS: u64 = 250;
/// Title bar, frame and a taskbar, in physical pixels. The placed origin is the window's outer top and the
/// size is the inner size, so an inner height of the whole monitor (a 1080p screen, the default 1080) runs
/// off the bottom. 120 covers a 1080p taskbar and caption at the scale that screen is usually used at.
const CHROME_H: u32 = 120;

/// A window or a monitor, in physical pixels. `x` and `y` are the outer origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PxBox {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Where the companion opens. A saved rect that still meets a connected monitor is clamped onto it.
/// One that meets none (that monitor is gone) is placed again, beside the game if it fits, otherwise over it.
pub(super) fn open_rect(saved: Option<[i32; 4]>, game: Option<PxBox>, monitors: &[PxBox]) -> PxBox {
    let fallback = PxBox { x: 0, y: 0, w: 1920, h: 1080 };
    let home = monitors.first().copied().unwrap_or(fallback);
    let game = game.unwrap_or(home);
    let on_game = monitors.iter().copied().find(|m| overlap_area(game, *m) > 0).unwrap_or(home);
    match saved {
        Some(r) => restore(from_saved(r), monitors, game, on_game),
        None => place_first(game, on_game, DEFAULT_W, DEFAULT_H),
    }
}

/// First open on `mon`: beside the game when the fitted window fits in the free side, otherwise over the game.
/// The size is shrunk to the monitor, and the result lies fully inside it.
pub(super) fn place_first(game: PxBox, mon: PxBox, want_w: u32, want_h: u32) -> PxBox {
    let (w, h) = fit(want_w, want_h, mon);
    let wi = w as i32;
    let right_free = right(mon).saturating_sub(right(game));
    let left_free = game.x.saturating_sub(mon.x);
    let (x, y) = if right_free >= wi {
        (right(game), game.y)
    } else if left_free >= wi {
        (game.x.saturating_sub(wi), game.y)
    } else {
        (game.x, game.y)
    };
    clamp_inside(PxBox { x, y, w, h }, mon)
}

fn restore(saved: PxBox, monitors: &[PxBox], game: PxBox, home: PxBox) -> PxBox {
    let Some(mon) = best_monitor(saved, monitors) else {
        return place_first(game, home, saved.w, saved.h);
    };
    clamp_inside(saved, mon)
}

fn best_monitor(r: PxBox, monitors: &[PxBox]) -> Option<PxBox> {
    monitors.iter().copied().filter(|m| overlap_area(r, *m) > 0).max_by_key(|m| overlap_area(r, *m))
}

fn fit(want_w: u32, want_h: u32, mon: PxBox) -> (u32, u32) {
    let max_h = mon.h.saturating_sub(CHROME_H).max(1);
    (want_w.min(mon.w).max(1), want_h.min(max_h).max(1))
}

fn clamp_inside(r: PxBox, mon: PxBox) -> PxBox {
    let (w, h) = fit(r.w, r.h, mon);
    let max_x = right(mon).saturating_sub(w as i32);
    // The origin is the outer top and `h` is the inner height. Leave CHROME_H under the inner area for the
    // title bar, frame and taskbar. A window already as tall as the monitor minus that chrome has to sit at
    // the top; otherwise a game that is not at y = 0 pushes the bottom off a 1080p screen.
    let max_y = bottom(mon).saturating_sub(h as i32).saturating_sub(CHROME_H as i32);
    PxBox { x: r.x.clamp(mon.x, max_x.max(mon.x)), y: r.y.clamp(mon.y, max_y.max(mon.y)), w, h }
}

fn right(b: PxBox) -> i32 {
    b.x.saturating_add(b.w as i32)
}

fn bottom(b: PxBox) -> i32 {
    b.y.saturating_add(b.h as i32)
}

fn overlap_area(a: PxBox, b: PxBox) -> i64 {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = right(a).min(right(b));
    let y1 = bottom(a).min(bottom(b));
    // Widen before the subtract. A corrupt rect can put the ends further apart than an i32 holds.
    let w = (i64::from(x1) - i64::from(x0)).max(0);
    let h = (i64::from(y1) - i64::from(y0)).max(0);
    w * h
}

fn from_saved(r: [i32; 4]) -> PxBox {
    PxBox { x: r[0], y: r[1], w: r[2].max(1) as u32, h: r[3].max(1) as u32 }
}

/// Coalesces a run of move and resize events into one rect, written once the run has been quiet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct MoveBurst {
    pending: Option<[i32; 4]>,
    at: Option<u64>,
}

impl MoveBurst {
    pub(super) fn push(&mut self, rect: [i32; 4], now_ms: u64) {
        self.pending = Some(rect);
        self.at = Some(now_ms);
    }

    /// The rect to write, once, when `now_ms` is at least [`QUIET_MS`] after the last [`Self::push`]
    /// and the rect is not the one already stored. `None` until then, and `None` again after it has been taken.
    pub(super) fn take(&mut self, now_ms: u64, written: Option<[i32; 4]>) -> Option<[i32; 4]> {
        let (Some(r), Some(at)) = (self.pending, self.at) else { return None };
        if now_ms.saturating_sub(at) < QUIET_MS {
            return None;
        }
        self.pending = None;
        self.at = None;
        (written != Some(r)).then_some(r)
    }

    /// The latest rect, without waiting out the quiet time. Closing the window is the end of the gesture.
    pub(super) fn take_now(&mut self, written: Option<[i32; 4]>) -> Option<[i32; 4]> {
        let r = self.pending.take()?;
        self.at = None;
        (written != Some(r)).then_some(r)
    }
}

/// Milliseconds since the first call. The burst stores these, not `Instant`, so a test can step the clock.
pub(super) fn millis() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    start.elapsed().as_millis() as u64
}

/// What a companion-window pointer event is. Left is one finger. Right is the companion's Back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pointer {
    LeftDown,
    LeftMove,
    LeftUp,
    Right,
}

/// Right click is Back, not a touch. The `Ok` action is the Android touch action the companion already reads
/// (0 down, 2 move, 1 up).
pub(super) fn pointer_action(p: Pointer) -> Result<i32, ()> {
    match p {
        Pointer::LeftDown => Ok(0),
        Pointer::LeftMove => Ok(2),
        Pointer::LeftUp => Ok(1),
        Pointer::Right => Err(()),
    }
}

/// One wheel notch, matching the game window: a line delta as it is, a pixel delta as lines of 40 px.
pub(super) fn wheel_notches(delta_y: f32, pixels: bool) -> f32 {
    if pixels { delta_y / 40.0 } else { delta_y }
}

    /// The system browser. Only http and https. The Wiki tab has no native view on the desktop.
pub(super) fn open_browser(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    // One argument, not `cmd /C start`. A wiki query with `&` would otherwise be split by the shell.
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("explorer.exe").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        log::warn!("companion wiki: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(x: i32, y: i32, w: u32, h: u32) -> PxBox {
        PxBox { x, y, w, h }
    }

    fn fully_inside(r: PxBox, m: PxBox) -> bool {
        r.x >= m.x && r.y >= m.y && right(r) <= right(m) && bottom(r) <= bottom(m)
    }

    #[test]
    fn first_open_sits_beside_the_game_when_the_side_has_room() {
        let m = mon(0, 0, 2560, 1440);
        let game = mon(0, 80, 1280, 720);
        let r = place_first(game, m, DEFAULT_W, DEFAULT_H);
        assert_eq!(r, mon(1280, 80, DEFAULT_W, DEFAULT_H));
        assert!(fully_inside(r, m));
        // The left side is the one with room when the game is against the right edge.
        let game = mon(1400, 40, 1160, 800);
        let r = place_first(game, m, DEFAULT_W, DEFAULT_H);
        assert_eq!(r.x, 1400 - DEFAULT_W as i32);
        assert_eq!((r.w, r.h), (DEFAULT_W, DEFAULT_H));
        assert!(fully_inside(r, m));
    }

    #[test]
    fn first_open_on_one_monitor_covers_the_game_when_the_side_is_too_narrow() {
        let m = mon(0, 0, 1920, 1080);
        let game = mon(100, 100, 1280, 720);
        let r = open_rect(None, Some(game), &[m]);
        // 540 px to the right and 100 to the left: 1240 fits in neither, so it opens over the game.
        assert!(r.x < game.x + game.w as i32 && right(game) > r.x);
        // The width fits. The height leaves the title bar and the taskbar on the screen.
        // game.y is 100: the chrome is reserved under the inner area, so the outer top is pulled up.
        assert_eq!((r.w, r.h), (DEFAULT_W, m.h - CHROME_H));
        assert!(i64::from(r.y) + i64::from(r.h) + i64::from(CHROME_H) <= i64::from(bottom(m)));
        assert!(fully_inside(r, m));
        // A short monitor shrinks the window, and a game that fills the screen still stays on it.
        let small = mon(0, 0, 1024, 768);
        let r = place_first(mon(0, 0, 1024, 768), small, DEFAULT_W, DEFAULT_H);
        assert_eq!(r, mon(0, 0, 1024, small.h - CHROME_H));
        assert!(fully_inside(r, small));
    }

    #[test]
    fn a_saved_rect_hanging_off_the_monitor_is_pulled_back_on() {
        let m = mon(0, 0, 1920, 1080);
        let saved = [m.w as i32 - 100, -40, DEFAULT_W as i32, DEFAULT_H as i32];
        let r = open_rect(Some(saved), Some(mon(0, 0, 800, 600)), &[m]);
        assert!(fully_inside(r, m));
        assert_eq!(r.w, DEFAULT_W);
        assert_eq!(r.h, m.h - CHROME_H);
        assert_eq!(r.x, 1920 - DEFAULT_W as i32);
        assert_eq!(r.y, 0);
    }

    #[test]
    fn a_saved_rect_on_a_missing_monitor_opens_on_a_current_one() {
        let m = mon(0, 0, 1920, 1080);
        let game = mon(0, 0, 1280, 720);
        // The old monitor sat to the right of this one. Nothing there now.
        let saved = [2400, 100, 600, 700];
        let r = open_rect(Some(saved), Some(game), &[m]);
        assert!(fully_inside(r, m));
        assert_eq!(r.x, 1280, "beside the game: the side has room");
        assert_eq!((r.w, r.h), (600, 700));
        // A rect that still meets a connected monitor is not moved to the other one.
        let other = mon(1920, 0, 1920, 1080);
        let kept = [2000, 10, 800, 600];
        let r = open_rect(Some(kept), Some(game), &[m, other]);
        assert_eq!(r, mon(2000, 10, 800, 600));
        assert!(fully_inside(r, other));
    }

    #[test]
    fn a_move_is_saved_once_when_the_burst_ends() {
        let mut b = MoveBurst::default();
        assert!(b.take(1_000, None).is_none());
        b.push([1, 2, 800, 480], 1_000);
        b.push([3, 4, 800, 480], 1_100);
        assert!(b.take(1_200, None).is_none(), "still inside the quiet time");
        assert_eq!(b.take(1_100 + QUIET_MS, None), Some([3, 4, 800, 480]));
        assert!(b.take(9_000, None).is_none(), "taken once");
        b.push([3, 4, 800, 480], 2_000);
        assert!(b.take(2_000 + QUIET_MS, Some([3, 4, 800, 480])).is_none(), "already stored");
        b.push([9, 9, 900, 500], 3_000);
        assert_eq!(b.take_now(Some([3, 4, 800, 480])), Some([9, 9, 900, 500]));
        assert!(b.take_now(None).is_none());
    }

    #[test]
    fn the_left_button_is_a_touch_and_the_right_button_is_back() {
        assert_eq!(pointer_action(Pointer::LeftDown), Ok(0));
        assert_eq!(pointer_action(Pointer::LeftMove), Ok(2));
        assert_eq!(pointer_action(Pointer::LeftUp), Ok(1));
        assert_eq!(pointer_action(Pointer::Right), Err(()));
        assert!((wheel_notches(120.0, true) - 3.0).abs() < 0.01);
        assert!((wheel_notches(-1.0, false) + 1.0).abs() < 0.01);
    }

    #[test]
    fn overlap_of_rects_wider_than_i32_does_not_overflow() {
        let a = PxBox { x: i32::MIN + 10, y: i32::MIN + 10, w: u32::MAX / 2, h: u32::MAX / 2 };
        let area = overlap_area(a, a);
        assert!(area > 0);
    }
}
