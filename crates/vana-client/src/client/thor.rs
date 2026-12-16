//! The AYN Thor's second screen. Android's other display gets a `Presentation` and a `SurfaceView`
//! (`ThorScreen.java`). Its `ANativeWindow` becomes a second wgpu surface on the game's device. The pages are
//! drawn with the client's own menu frames and font (`thor_ui`), after the main frame. Nothing here talks to
//! the server. With no second display, or with `second_screen` off, the game loop is unchanged.

use super::equipsets::Set;

/// Map pixels across the companion map. 512 is the whole image (retail's fit). 48 is the closest,
/// the same floor as the game's minimap (owner asked for closer than retail's 4×; the map is drawn sharp).
pub(super) const MAP_SPAN: (f32, f32) = (48.0, 512.0);
/// The view a too-close saved span opens at. About a third of the map, wide enough to read.
pub(super) const MAP_SPAN_DEFAULT: f32 = 192.0;

/// A saved minimap span. Anything closer than [`MAP_SPAN`] opens at the wide default; anything
/// wider than the whole image clamps to it.
pub(super) fn companion_span(span: f32) -> f32 {
    if span < MAP_SPAN.0 { MAP_SPAN_DEFAULT } else { span.min(MAP_SPAN.1) }
}

/// One wheel notch, the same factor the minimap mod uses (`span * 1.25 ^ -notches`), kept inside
/// the companion's readable range.
pub(super) fn zoom_span(span: f32, notches: f32) -> f32 {
    (span * 1.25_f32.powf(-notches)).clamp(MAP_SPAN.0, MAP_SPAN.1)
}

/// Equipment slot to the retail 4×4 grid (column, row). Child id is `1 + col * 4 + row` (`equipwin`'s grid).
pub(super) fn grid_cell(slot: usize) -> (usize, usize) {
    let child = crate::inventory::SLOT_CHILD.get(slot).copied().unwrap_or(1) as usize;
    let i = child.saturating_sub(1);
    (i / 4, i % 4)
}

/// How well `set` matches what is worn. `Some(n)` is a match with `n` concrete slots (state 1 equip, state 2 empty).
/// State 0 (keep) is ignored. A set that specifies nothing does not match.
pub(super) fn set_score(set: &Set, worn: &[Option<u16>; 16]) -> Option<u16> {
    let mut score = 0u16;
    for slot in 0..16 {
        let state = set.state(slot);
        if state == 0 {
            continue;
        }
        score += 1;
        let want = set.entry(slot).2;
        let have = worn[slot].unwrap_or(0);
        let ok = match state {
            1 => have == want,
            2 => worn[slot].is_none(),
            _ => true,
        };
        if !ok {
            return None;
        }
    }
    (score > 0).then_some(score)
}

/// The name of the matching set with the most concrete slots. Ties keep the earlier set.
pub(super) fn best_set_name(sets: impl Iterator<Item = Set>, worn: &[Option<u16>; 16]) -> Option<String> {
    let mut best: Option<(u16, String)> = None;
    for set in sets {
        let Some(score) = set_score(&set, worn) else { continue };
        let name = crate::dat::font::decode_sjis(set.raw_name());
        let name = name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        if best.as_ref().is_none_or(|(n, _)| score > *n) {
            best = Some((score, name));
        }
    }
    best.map(|(_, name)| name)
}

use super::{Gfx, Phase};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// A finger, a fling, or a held crossbar layer. The same gap as the trigger read.
const ACTIVE: Duration = super::thor_cross::READ_GAP;
/// The world moved (mobs walking, bars ticking) but nobody is touching the panel: 10 Hz is plenty for dots.
const MOVING: Duration = Duration::from_millis(100);
const IDLE: Duration = Duration::from_millis(200);
#[cfg(target_os = "android")]
#[link(name = "android")]
#[cfg(target_os = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut jni::sys::JNIEnv, surface: jni::sys::jobject) -> *mut std::ffi::c_void;
    fn ANativeWindow_release(window: *mut std::ffi::c_void);
}

#[derive(Clone, Copy)]
pub(crate) struct TouchEv {
    pub(crate) action: i32,
    pub(crate) id: i32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// 1 finger, 2 stylus, 4 eraser.
    pub(crate) tool: u8,
    /// When the sample reached us (fling speed). None in tests that do not care.
    pub(crate) at: Option<std::time::Instant>,
}

struct View {
    window: usize,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    overlay: Option<super::map::Overlay>,
    map_key: String,
    map_size: [usize; 2],
    map_rgba: Option<std::sync::Arc<Vec<u8>>>,
    map_region: Option<super::map::Region>,
    hash: Option<u64>,
    /// The last frame had nothing new, so the next ones can wait out the idle gap before hashing again.
    idle: bool,
    presented: Option<Instant>,
    span_dirty: bool,
    worn_key: Option<[u16; 16]>,
    set_name: Option<String>,
}

struct Shared {
    window: usize,
    width: u32,
    height: u32,
    density: f32,
    hot_until: Option<Instant>,
    view: Option<View>,
    model: super::thor_ui::Model,
    /// Companion zoom while the saved minimap span is outside the companion's range. Kept off `minimap_span`
    /// so a pinch does not replace a main-map zoom of 52 with 192.
    span_hold: Option<f32>,
    /// L2 or R2 is held, so the zoom is not written until it lifts.
    pad_zoom: bool,
    /// When the Map tab's auto Wide Scan last sent c2s 0x0F4.
    auto_scan_at: Option<Instant>,
    /// Do not rebuild the surface before this. A failed open or paint sets it so the next game frames
    /// wait instead of warning again.
    retry_at: Option<Instant>,
}

impl Shared {
    const fn empty() -> Self {
        Self {
            window: 0,
            width: 0,
            height: 0,
            density: 1.0,
            hot_until: None,
            view: None,
            model: super::thor_ui::Model::new(),
            span_hold: None,
            pad_zoom: false,
            auto_scan_at: None,
            retry_at: None,
        }
    }
}

/// Back closes an open companion overlay, and a touch that just closed one keeps this press too.
/// With nothing open, Back belongs to the game.
#[cfg(target_os = "android")]
pub(super) fn system_back(world: &mut super::World) -> bool {
    shared().model.system_back(Some(world))
}

/// Notes the server menu before the pad is polled.
#[cfg(target_os = "android")]
pub(super) fn sync_menu(world: &super::World) {
    shared().model.sync_menu(world);
}

/// True while B should stay with the sheet, including the rest of the press that closed it.
#[cfg(target_os = "android")]
pub(super) fn blocks_pad_cancel() -> bool {
    shared().model.blocks_pad_cancel()
}

/// B while the pad is with the game. True when this frame's B must not reach the game.
#[cfg(target_os = "android")]
pub(super) fn eat_cancel(world: &mut super::World, down: bool) -> bool {
    shared().model.eat_cancel(down, Some(world))
}

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    static SHARED: Mutex<Shared> = Mutex::new(Shared::empty());
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

struct TouchQ {
    ev: Vec<TouchEv>,
    /// Set when the queue overflowed and was cleared. The game thread resets pointer state, then drops the flag.
    reset: bool,
}

fn touches() -> &'static Mutex<TouchQ> {
    static TOUCHES: Mutex<TouchQ> = Mutex::new(TouchQ { ev: Vec::new(), reset: false });
    &TOUCHES
}

pub(super) fn touch_pending() -> bool {
    let q = touches().lock().unwrap_or_else(|e| e.into_inner());
    q.reset || !q.ev.is_empty()
}

/// Set from the game frame before the top screen draws. The bottom screen is up, so a GM menu opens there.
pub(super) fn set_showing(up: bool) {
    SHOWING.store(up, std::sync::atomic::Ordering::Relaxed);
}

/// The bottom screen is drawing this frame.
pub(super) fn companion_showing() -> bool {
    SHOWING.load(std::sync::atomic::Ordering::Relaxed)
}

static SHOWING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The companion has a native window of non-zero size. While the main surface is gone, the loop schedules a
/// frame only when this is true and `second_screen` is on.
pub(super) fn has_window() -> bool {
    let g = shared();
    g.window != 0 && g.width > 0 && g.height > 0
}

fn release_window(window: usize) {
    #[cfg(target_os = "android")]
    if window != 0 {
        // SAFETY: `window` is an ANativeWindow we acquired with ANativeWindow_fromSurface, and the wgpu
        // surface that used it has already been dropped.
        unsafe { ANativeWindow_release(window as *mut std::ffi::c_void) };
    }
    #[cfg(not(target_os = "android"))]
    let _ = window;
}

/// Drops the wgpu surface first, then releases the native window. Holds the companion lock, so a present
/// on the game thread finishes before the window goes away.
fn drop_surface(g: &mut Shared) {
    g.model.cancel();
    g.view = None;
    release_window(g.window);
    g.window = 0;
    g.width = 0;
    g.height = 0;
    clear_touches();
    reset_wiki();
    #[cfg(not(target_os = "android"))]
    {
        *desktop_window().lock().unwrap_or_else(|e| e.into_inner()) = None;
        clear_desktop_input();
    }
}

pub(super) fn after_frame(
    phase: &mut Phase,
    cfg: &mut crate::config::Config,
    gfx: &mut Gfx,
    gu: Option<&mut super::game_ui::GameUi>,
    foreground: bool,
) -> Option<Instant> {
    #[cfg(target_os = "android")]
    sync_enabled(cfg.second_screen, cfg.second_screen_user);
    let host_on = host_enabled(cfg);
    // Every game frame, whatever tab is up: a scanned NM seen in the entity list stays off the scan dots.
    if let Phase::World(w) = phase {
        let (zone, ents) = (w.pos_zone, &w.entities);
        note_scan_seen(&mut w.scan, zone, |id| ents.contains_key(&id));
    }
    if !host_on {
        let mut g = shared();
        g.model.note_screen(false);
        push_wiki(&super::thor_ui::WikiCmd {
            show: false,
            url: String::new(),
            back: false,
            forward: false,
            home: false,
            rect: [0; 4],
        });
        drop(g);
        push_ime(Default::default());
        refuse_ime_input();
        return None;
    }
    let mut g = shared();
    if g.window == 0 || g.width == 0 || g.height == 0 {
        g.model.note_screen(false);
        drop(g);
        refuse_ime_input();
        return None;
    }
    g.model.note_screen(true);
    // Before the pacing wait: the scan is due on the clock, not on a companion frame.
    if let Phase::World(w) = phase {
        let map_tab = g.model.tab == 0;
        auto_scan_tick(&mut g.auto_scan_at, w, cfg.thor_auto_scan, map_tab, foreground, Instant::now());
    }
    if g.view.as_ref().is_none_or(|v| v.window != g.window) {
        // The last open or paint failed. Wait out that deadline instead of warning on every game frame.
        if let Some(at) = g.retry_at.filter(|t| Instant::now() < *t) {
            drop(g);
            return Some(at);
        }
        g.view = None;
        match View::open(gfx, g.window, g.width, g.height) {
            Ok(v) => {
                g.view = Some(v);
                g.retry_at = None;
            }
            Err(e) => {
                log::warn!("thor: creating the companion surface: {e}");
                // Queued touches would make about_to_wait wake at once instead of waiting for this retry.
                // The UP in that queue is discarded, so the finger is not still held.
                g.model.cancel();
                let at = Instant::now() + Duration::from_millis(500);
                g.retry_at = Some(at);
                drop(g);
                clear_touches();
                // No frame until the retry: queued keyboard lines are refused now, so Java keeps them.
                refuse_ime_input();
                return Some(at);
            }
        }
    }
    let width = g.width.max(1);
    let height = g.height.max(1);
    {
        let view = g.view.as_mut().unwrap();
        if view.config.width != width || view.config.height != height {
            view.config.width = width;
            view.config.height = height;
            view.surface.configure(&gfx.gpu.device, &view.config);
        }
    }
    let now = Instant::now();
    if let Phase::World(w) = phase {
        g.model.ensure_band(Some(&*w));
        if g.model.flush_camp(Some(w), now) {
            g.hot_until = Some(now + Duration::from_millis(400));
        }
        // Before the pump, so turning the Pets tab off ends the queue on this frame instead of sending once more.
        g.model.note_job_tabs(cfg, Some(w));
        // Before the idle skip, so a queued Apply still meets the one-second gate and the five-second echo.
        if g.model.tick_pup(w.as_mut(), now) {
            g.hot_until = Some(now + Duration::from_millis(400));
        }
    }
    // A camp or GM reply has to wake an idle panel. The hash below includes it, so this is the only redraw.
    if g.model.pull_inbox() {
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    let pending = touch_pending() || ime_pending() || desk_pending();
    // A finger still down (held Backspace) is touched, even after the 400 ms hot window.
    // A fling animates like a held finger (ACTIVE pacing), and only while it moves.
    let finger = g.model.finger_down() || g.model.flinging();
    // One trigger read per READ_GAP, only while the overlay is allowed. Not every game frame.
    // A change paints on this frame, so the diamonds appear and disappear with the triggers.
    // The world reference stays inside the arm. Binding it across the match does not live long enough.
    let held_changed = match phase {
        Phase::World(w) => g.model.poll_cross_held(Some(w.as_ref())),
        _ => g.model.poll_cross_held(None),
    };
    // Off the Crossbar tab a held layer keeps the active interval, so recast text on the overlay ticks.
    let overlay_held = g.model.cross_held.is_some() && g.model.tab != super::thor_logic::CROSSBAR_TAB;
    let hot = g.hot_until.is_some_and(|t| now < t);
    // The game calls this every frame. Skip the entity walk until this companion frame is actually due.
    // A trigger change does not wait: the overlay has to match the buttons on this frame.
    // A held layer does not take the idle skip: the countdown has to repaint on the active interval.
    if !pending && !hot && !finger && !held_changed && !overlay_held {
        if let Some(view) = g.view.as_ref()
            && let Some(at) = view.presented
        {
            let interval = if view.idle { IDLE } else { MOVING };
            if at.elapsed() < interval {
                return Some(at + interval);
            }
        }
    }
    let stored = stored_span(phase, cfg);
    // A saved span outside 48..512 is shown wide, and a later pinch stays on the companion. It is not written
    // back onto the minimap. A span already in range still is: the two zooms share one number, as before.
    let outside = !span_in_range(stored);
    if !outside {
        g.span_hold = None;
    }
    let span_now = g.span_hold.unwrap_or_else(|| companion_span(stored));
    let screen = [width, height];
    let region = g.view.as_ref().and_then(|v| v.map_region);
    if let Some(ui) = gu.as_deref() {
        g.model.note_region_tables(ui.region_groups().len(), ui.map_regions().len());
    }
    // One read of the pool for this frame's hash. The tick and the paint reuse it until a pass.
    match phase {
        Phase::World(w) => {
            g.model.begin_loot_frame(Some(w.as_ref()));
            g.model.note_target(cfg.thor_target_card, Some(w.as_ref()), now);
        }
        _ => {
            g.model.begin_loot_frame(None);
            g.model.note_target(cfg.thor_target_card, None, now);
        }
    }
    let hash = state_hash(phase, &g.model, span_now, region, screen, g.density) ^ view_key(g.view.as_ref());
    let dirty = pending || hot || finger || held_changed || g.view.as_ref().is_none_or(|v| v.hash != Some(hash));
    // Zero so a trigger press or release is drawn on this frame, once the read has seen it.
    let interval = if held_changed {
        Duration::ZERO
    } else if pending || hot || finger || overlay_held {
        ACTIVE
    } else if dirty {
        MOVING
    } else {
        IDLE
    };
    if let Some(at) = g.view.as_ref().and_then(|v| v.presented)
        && at.elapsed() < interval
    {
        return Some(at + interval);
    }

    let mut span = span_now;
    let tab0 = g.model.tab;
    // Pinch zoom is applied per event, and only while the map tab is up.
    let (events, stamps) = take_touches();
    if !events.is_empty() {
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    let layout = super::thor_logic::screen_for([width, height], g.density, g.model.shown());
    let noted = drain_noted();
    g.model.absorb(noted, cfg);
    // Which Android keyboard lines were taken. Java empties its box only for those.
    let mut ime_answers: Vec<(i32, bool, bool)> = Vec::new();
    {
        let mut world = match phase {
            Phase::World(w) => Some(w.as_mut()),
            _ => None,
        };
        // A long press that did something is remembered on the model, so the lift is not also a tap.
        let density = g.density;
        g.model.note_density(density);
        let _ =
            g.model.apply_stamped(world.as_deref_mut(), cfg, &events, &stamps, layout.size, [width, height], &mut span);
        let typed = take_ime_input();
        if !typed.is_empty() {
            g.hot_until = Some(now + Duration::from_millis(400));
        }
        // Once a line is refused, the rest of this batch is refused too (not judged): Java puts them back
        // in order behind it, so a later line can't be read against the state the refused one was meant to set.
        let mut refused = false;
        for (seq, text, enter) in typed {
            let taken = !refused && g.model.ime_input(world.as_deref_mut(), &text, enter);
            refused |= !taken;
            // A refused Tell line is not joined with other text when Java puts it back.
            let tell = !taken && g.model.ime_tell_line(&text);
            ime_answers.push((seq, taken, tell));
        }
    }
    #[cfg(not(target_os = "android"))]
    desktop_input(&mut g, phase, layout.size, [width, height], now);
    if g.model.tab != tab0 {
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    prepare_map(phase, g.view.as_mut().unwrap());
    refresh_set(phase, g.view.as_mut().unwrap());
    let paint = paint_side(&mut g, gfx, gu, phase, span, [width, height], &layout);
    match paint {
        Ok(true) => {}
        // The menu renderer is created by the main UI. Keep this surface and try again shortly.
        // The keyboard lines above were applied already: answer them, or Java would send them again.
        Ok(false) => {
            drop(g);
            answer_ime(&ime_answers);
            return Some(Instant::now() + Duration::from_millis(50));
        }
        Err(e) => {
            log::warn!("thor: companion frame: {e}");
            // The window stays. The surface is dropped and rebuilt on a later frame.
            // Pointer state used to live on the view, so dropping it ended the hold.
            g.model.abandon();
            g.view = None;
            let at = Instant::now() + Duration::from_millis(500);
            g.retry_at = Some(at);
            drop(g);
            clear_touches();
            answer_ime(&ime_answers);
            return Some(at);
        }
    }
    let tab_now = g.model.tab;
    let pad_zoom = g.pad_zoom;
    let wiki = g.model.take_wiki([width, height], layout.size, layout.menu);
    let ime = g.model.take_ime([width, height], layout.size, layout.menu, matches!(phase, Phase::World(_)));
    IME_READY.store(ime.show && ime.enabled, Ordering::Relaxed);
    let region = g.view.as_ref().and_then(|v| v.map_region);
    let hashed = state_hash(phase, &g.model, span, region, screen, g.density) ^ view_key(g.view.as_ref());
    let flinging = g.model.flinging();
    let held = g.model.finger_down();
    let triggers = g.model.cross_held.is_some();
    let overlay_tick = triggers && tab_now != super::thor_logic::CROSSBAR_TAB;
    let gesturing = g.model.pinching() || held;
    {
        let view = g.view.as_mut().unwrap();
        view.hash = Some(hashed);
        view.presented = Some(Instant::now());
        let zoomed = (span - span_now).abs() > 0.01;
        view.idle = !(dirty || tab_now != tab0 || zoomed || held || flinging || overlay_tick);
        if zoomed {
            view.span_dirty = true;
        }
        let save_zoom = view.span_dirty && !gesturing && !held && !pad_zoom;
        if save_zoom {
            view.span_dirty = false;
        }
        if !outside && save_zoom {
            apply_span(phase, cfg, span, true);
        } else if !outside && zoomed {
            apply_span(phase, cfg, span, false);
        }
    }
    if outside && (span - span_now).abs() > 0.01 {
        g.span_hold = Some(span.clamp(MAP_SPAN.0, MAP_SPAN.1));
    }
    drop(g);
    // JNI after the companion mutex is released. setSecondScreen and setWiki both hop to the UI thread.
    push_wiki(&wiki);
    push_ime(ime);
    answer_ime(&ime_answers);
    let next = if dirty || tab_now != tab0 || (span - span_now).abs() > 0.01 || held || flinging || triggers {
        ACTIVE
    } else {
        IDLE
    };
    Some(Instant::now() + next)
}

/// Auto Wide Scan: while the companion's Map tab shows, Wide Scan runs by itself every `secs` (config
/// `thor_auto_scan`), silently: no window, no busy strip, the map's scanlist untouched. No scan while tracking.
fn auto_scan_tick(
    at: &mut Option<Instant>,
    w: &mut super::World,
    secs: u16,
    map_tab: bool,
    foreground: bool,
    now: Instant,
) {
    let since = |t: Option<Instant>| t.map(|t| now.saturating_duration_since(t).as_secs_f32());
    let i = super::thor_logic::AutoScanIn {
        map_tab,
        foreground,
        in_world: w.in_scene(),
        event: super::event::active(w),
        zoning: w.zoning_since.is_some(),
        top_map: w.map.is_some(),
        list_open: w.scan.list_state == 1,
        tracking: track_held(&w.scan, now),
        // Our own ask counts as a scan: a held list keeps its arrival (for its age-out), not the ask.
        since_scan: since(w.scan.changed.max(*at)),
        since_auto: since(*at),
    };
    if !super::thor_logic::auto_scan_due(secs, &i) {
        return;
    }
    if let Some((id, body)) = auto_scan_packet(&mut w.scan, (w.pos.x, w.pos.z), now) {
        let _ = w.net.commands.send(super::NetCommand::Packet { id, body });
        *at = Some(now);
    }
}

/// How long an unconfirmed track ask keeps auto scans off.
const TRACK_ASK_HOLD_SECS: f32 = 10.0;

/// For the auto scan only: a track asked for or running. An ask the server has not confirmed within 2 s is gone
/// (it refuses silently; the same 2 s rule as the modern panel), so it no longer holds auto scans until zoning.
fn track_held(scan: &super::widescan::Scan, now: std::time::Instant) -> bool {
    scan.track.index != 0
        && (scan.tracking().is_some()
            // 10 s, not extras.rs's 2 s: an auto scan resets the track, so a slow link's late confirm must still land.
            || scan.asked.is_none_or(|t| now.saturating_duration_since(t).as_secs_f32() < TRACK_ASK_HOLD_SECS))
}

/// The silent auto scan's c2s 0x0F4, through the client's own `start` (a fresh list), marked silent. The last list
/// stays until the server answers (`start_held`), and the new origin (where we stand) is taken then. Never 0x0F6
/// (the last list still open) and never over a track: None then, nothing changed.
fn auto_scan_packet(
    scan: &mut super::widescan::Scan,
    origin: (f32, f32),
    now: std::time::Instant,
) -> Option<(u16, Vec<u8>)> {
    if scan.list_state == 1 || track_held(scan, now) {
        return None;
    }
    let id = scan.start_held(origin);
    debug_assert_eq!(id, 0x0F4);
    scan.silent = true;
    Some((id, 1u32.to_le_bytes().to_vec()))
}

#[cfg(target_os = "android")]
fn sync_enabled(on: bool, asked: bool) {
    static APPLIED: Mutex<Option<(bool, bool)>> = Mutex::new(None);
    {
        let applied = APPLIED.lock().unwrap_or_else(|e| e.into_inner());
        if *applied == Some((on, asked)) {
            return;
        }
    }
    if set_java(on, asked).is_ok() {
        *APPLIED.lock().unwrap_or_else(|e| e.into_inner()) = Some((on, asked));
    }
}

#[cfg(target_os = "android")]
fn set_java(on: bool, asked: bool) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        env.call_method(
            activity,
            "setSecondScreen",
            "(ZZ)V",
            &[jni::objects::JValue::from(on), jni::objects::JValue::from(asked)],
        )?;
        Ok(())
    })
}

/// Config → Export. Diagnostics and the redacted config go to Download. Secrets are stripped.
#[cfg(target_os = "android")]
pub(super) fn write_exports(cfg: &crate::config::Config, diag: bool, config: bool) {
    if config {
        match write_download("vana-thor-config.json", cfg.redacted_json().as_bytes()) {
            Ok(p) => log::info!("thor: wrote {}", p.display()),
            Err(e) => log::warn!("thor: export config: {e}"),
        }
    }
    if diag {
        let text = diagnostics_body(cfg);
        match write_download("vana-thor-diagnostics.txt", text.as_bytes()) {
            Ok(p) => log::info!("thor: wrote {}", p.display()),
            Err(e) => log::warn!("thor: export diagnostics: {e}"),
        }
    }
}

#[cfg(target_os = "android")]
fn write_download(name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    let mut last = String::from("no download directory");
    for dir in ["/sdcard/Download", "/storage/emulated/0/Download"] {
        let path = std::path::PathBuf::from(dir).join(name);
        if let Err(e) = std::fs::create_dir_all(dir) {
            last = e.to_string();
            continue;
        }
        match std::fs::write(&path, bytes) {
            Ok(()) => return Ok(path),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

#[cfg(target_os = "android")]
fn diagnostics_body(cfg: &crate::config::Config) -> String {
    let device = device_dump();
    let (head, log_src) = device.split_once("\n---log---\n").unwrap_or((device.as_str(), ""));
    let mut logs: Vec<(u64, String)> = Vec::new();
    for line in log_src.lines() {
        push_diag_log(&mut logs, line);
    }
    for line in crate::android_log::recent_lines() {
        push_diag_log(&mut logs, &line);
    }
    logs.sort_by_key(|l| l.0);
    if logs.len() > 300 {
        logs.drain(0..logs.len() - 300);
    }
    let log_text = logs.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join("\n");
    let text = format!(
        "{head}\nsecond_screen={}\nframe_limit={}\nthor_fps_migrated={}\n\nlog\n{log_text}\n",
        cfg.second_screen, cfg.frame_limit, cfg.thor_fps_migrated
    );
    crate::config::redact_secrets(&text, &cfg.secret_strings())
}

#[cfg(target_os = "android")]
fn push_diag_log(out: &mut Vec<(u64, String)>, line: &str) {
    if line.is_empty() {
        return;
    }
    let (ms, rest) = line.split_once('\t').unwrap_or(("0", line));
    out.push((ms.parse::<u64>().unwrap_or(0), rest.to_string()));
}

#[cfg(target_os = "android")]
fn device_dump() -> String {
    crate::android_fs::with_activity(|env, activity| {
        let v = env.call_method(activity, "diagnosticsDump", "()Ljava/lang/String;", &[])?.l()?;
        let j = jni::objects::JString::from(v);
        Ok(env.get_string(&j)?.to_string_lossy().into_owned())
    })
    .unwrap_or_else(|e| format!("device info unavailable: {e:#}\n"))
}

fn stored_span(phase: &Phase, cfg: &crate::config::Config) -> f32 {
    match phase {
        Phase::World(w) => w.minimap_span,
        _ => cfg.minimap_span,
    }
}

/// True when the saved minimap span is already a legal companion zoom, so a companion pinch may update it.
fn span_in_range(span: f32) -> bool {
    span >= MAP_SPAN.0 && span <= MAP_SPAN.1
}

fn apply_span(phase: &mut Phase, cfg: &mut crate::config::Config, span: f32, save: bool) {
    let span = span.clamp(MAP_SPAN.0, MAP_SPAN.1);
    if let Phase::World(w) = phase {
        w.minimap_span = span;
        if save {
            w.minimap_dirty = true;
        }
    } else if (cfg.minimap_span - span).abs() > 0.01 {
        cfg.minimap_span = span;
        if save && let Err(e) = cfg.save() {
            log::warn!("thor: saving the zoom: {e:#}");
        }
    }
}

/// What the view itself holds that a tab draws: the map picture's key (a later HD image of the same region) and the
/// matched equip-set name. Both change without anything in the world moving.
fn view_key(view: Option<&View>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    if let Some(v) = view {
        v.map_key.hash(&mut s);
        v.set_name.hash(&mut s);
    }
    s.finish()
}

fn state_hash(
    phase: &Phase,
    model: &super::thor_ui::Model,
    span: f32,
    region: Option<super::map::Region>,
    screen: [u32; 2],
    density: f32,
) -> u64 {
    // Only what the open tab draws. A mob walking off the map, or anywhere while another tab is up,
    // must not keep the panel dirty (that holds it at 10 Hz).
    let mut h = (model.tab as u64) << 56 | (span.round() as u64) ^ model.stamp();
    // A press or release dirties every tab. The stamp folds the same bit; this is the one the frame loop names.
    h = mix(h, model.cross_held.map(|side| side as u64 + 1).unwrap_or(0));
    h ^= WIKI_EXTERNAL.load(Ordering::Relaxed) as u64;
    h ^= density.to_bits() as u64;
    // Every tab, not only the map. A resize has to dirty the frame or the new swapchain sits unpresented.
    h = mix(h, screen[0] as u64);
    h = mix(h, screen[1] as u64);
    let Phase::World(w) = phase else { return h ^ 0x9e37 };
    // The floating card is drawn on every tab. A new drop, a lot, or a pass has to wake the panel.
    h = mix(h, model.loot_card_bits());
    // The Teaches line is drawn on every tab. An idle target leaves this unchanged.
    h = mix(h, super::thor_blue::notice_key(w, model.blue_notice));
    // A server menu covers every tab. Its open, cursor, and text have to wake the panel, or the
    // bottom screen stays on the page underneath while the top screen has already hidden its window.
    h = hash_gmtell(h, w);
    match model.tab {
        0 => {
            let mut h = hash_map(h, w, span, region, screen, density, model.map_pan());
            // A tracked monster can leave the map window. Its position still has to wake the panel,
            // or the edge arrow freezes until something else on screen moves.
            if let Some((how, id, name)) = model.track_wake() {
                h = mix(h, how as u64 ^ id as u64);
                let step = |h: u64, x: f32, z: f32| mix(mix(h, (x * 10.0) as i32 as u64), (z * 10.0) as i32 as u64);
                h = match how {
                    1 => w.entities.get(&id).map(|e| step(h, e.pos.x, e.pos.z)).unwrap_or(h),
                    2 | 3 => {
                        let mut acc = h;
                        for e in w.entities.values().filter(|e| e.name == name) {
                            acc = step(acc, e.pos.x, e.pos.z);
                        }
                        mix(acc, w.scan.generation)
                    }
                    _ => h,
                };
                h
            } else {
                h
            }
        }
        1 => {
            let h = hash_gear(h, w);
            // The equipped grid does not read bags or job-data.txt. The Upgrades chip does.
            if model.gear_upgrades() {
                mix(h, super::thor_upgrades::wake_hash(true, &super::thor_upgrades::wake_of(w)))
            } else {
                h
            }
        }
        2 => hash_party(h, w),
        3 => hash_items(h, w, model.bag),
        4 => hash_keys(h, w),
        // Chat: the filtered log. Other tabs must not wake on battle text.
        super::thor_logic::CHAT_TAB => {
            h = mix(h, w.chat.len() as u64);
            h = mix(h, w.chat.edits());
            h = mix(h, w.chat.start() as u64);
            mix(h, model.chat.bits())
        }
        // Wiki: its quick links are the quest and mission titles in the log.
        5 => {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            super::thor_ui::quest_titles(Some(w)).hash(&mut s);
            mix(h, s.finish())
        }
        super::thor_logic::PROGRESS_TAB => mix(h, model.progress_wake(w)),
        super::thor_logic::TREASURE_TAB => hash_pool(h, w, model),
        super::thor_logic::BESTIARY_TAB => {
            let stamp = super::gmdata::catalog_stamp();
            mix(mix(mix(h, w.bestiary.generation() ^ w.bestiary.mark() << 32), stamp), w.pos_zone as u64)
        }
        super::thor_logic::CROSSBAR_TAB => {
            // The held layer is in the hash above. poll_cross_held fills it on this tab too, while the editor is closed.
            let mut h = h;
            h = mix(h, (w.my_pet != 0) as u64);
            if let Some(s) = w.stats.as_ref() {
                h = mix(h, s.main.0 as u64);
                h = mix(h, s.sub.0 as u64);
            }
            h = mix(h, model.cross_stamp);
            h = mix(h, model.cross_edit_bits());
            if model.cross_recast {
                let sec = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                h = mix(h, sec);
            }
            if let Some((_, mp, tp, _, _)) = w.vitals {
                h = mix(h, mp as u64);
                h = mix(h, tp as u64);
            }
            h
        }
        super::thor_logic::PETS_TAB => {
            // Pet sync, the automaton block, buffs and known abilities. A running recast mixes the
            // unix second only on this tab, the same way the crossbar's countdown does.
            // The loadout queue is mixed here only, so another tab does not repaint on each step.
            let h = mix(h, super::thor_pets::wake_hash(true, &super::thor_pets::wake_of(w)));
            // A job-data.txt added or replaced while the tab is open has to repaint the totals.
            let h = mix(h, super::jobdata::stamp());
            mix(h, model.pup_bits())
        }
        super::thor_logic::BLUE_TAB => {
            // Known spells, the set block, skill 43, the record and the target. Idle inputs
            // leave this unchanged, so the panel is not repainted.
            let h = mix(h, super::thor_blue::wake_hash(true, &super::thor_blue::wake_of(w)));
            let h = mix(h, super::jobdata::stamp());
            mix(h, model.blue_bits())
        }
        super::thor_logic::TIME_TAB => {
            // Countdown text, once a real second, and only on this tab. Other tabs leave it out.
            // The key is the shown lines, so a second that does not change them does not repaint.
            let (local_hour, local_minute) = super::thor_time::local_hm();
            let now = super::thor_time::Now {
                vana: w.clock.map(|_| super::vana_now(w)),
                local_hour,
                local_minute,
                weather: w.weather,
            };
            mix(h, super::thor_time::minute_key(&now))
        }
        // The GM page shows the target's name as the prefill.
        super::thor_logic::GM_TAB => {
            let mut h = h;
            if let Some(name) = w.target.and_then(|id| w.entities.get(&id)).map(|e| e.name.as_str()) {
                for b in name.bytes().take(32) {
                    h = mix(h, b as u64);
                }
            }
            h
        }
        _ => h,
    }
}

fn hash_map(
    mut h: u64,
    w: &super::World,
    span: f32,
    region: Option<super::map::Region>,
    screen: [u32; 2],
    density: f32,
    pan: [f32; 2],
) -> u64 {
    h ^= w.pos_zone as u64;
    h = mix(h, (w.pos.x * 10.0) as i32 as u64);
    h = mix(h, (w.pos.z * 10.0) as i32 as u64);
    let face = w.net.me.lock().ok().map(|m| super::event::rad_of(m.dir)).unwrap_or(0.0);
    h = mix(h, (face * 8.0) as i32 as u64);
    h = mix(h, w.target.unwrap_or(0) as u64);
    h = mix(h, w.party.own_flags as u64);
    h = mix(h, super::thor_map::party_gen());
    for m in w.party.members() {
        h = mix(h, m.id as u64 ^ (m.flags as u64) << 32 ^ (m.zone as u64) << 48 ^ (m.away as u64) << 40);
    }
    let Some(region) = region else { return h };
    // A mob walking off the picture must not hold the panel at 10 Hz. The window is the zoom, widened
    // by the pan and by the 8 px `map_page` keeps past the picture. Dots themselves stay unwindowed.
    let Some(half) = hash_halves(span, region, screen, density, pan) else { return h };
    let me = (w.pos.x, w.pos.z);
    let mut acc = 0u64;
    for (id, e) in &w.entities {
        if *id == w.my_id || !map_keeps(w, *id, e) || !in_hash_box(me, (e.pos.x, e.pos.z), half) {
            continue;
        }
        acc ^= mix_dot(*id, e.pos.x, e.pos.z, e.claim, e.motion.status, e.marks.yell, e.flags, e.mob);
    }
    // Wide Scan NMs: a new list, its age-out, and which of its NMs a live entity hides (anywhere in the zone).
    let fresh = scan_fresh(w);
    h = mix(h, w.scan.generation ^ (fresh as u64) << 63);
    if fresh {
        let live = scan_hidden(w.entities.keys(), &w.scan.seen);
        h = mix(h, scan_live_hash(w.pos_zone, w.scan.entries.values(), &live));
    }
    mix(h, acc)
}

fn hash_gear(mut h: u64, w: &super::World) -> u64 {
    if let Some((hp, mp, tp, _, _)) = w.vitals {
        h = mix(h, hp as u64);
        h = mix(h, mp as u64);
        h = mix(h, tp as u64);
    }
    for slot in 0..16 {
        h = mix(h, worn_id(w, slot).unwrap_or(0) as u64);
    }
    if let Some(st) = w.stats.as_ref() {
        h = mix(h, st.atk as u64);
        h = mix(h, st.def as u64);
        for (i, v) in st.base.iter().enumerate() {
            h = mix(h, *v as u64 ^ (st.adj[i] as u64) << 16 ^ i as u64);
        }
        for (i, v) in st.elem.iter().enumerate() {
            h = mix(h, *v as u64 ^ i as u64);
        }
    }
    // Job levels (s2c 0x01B), the highlight (live main/sub, or the jobs packet until 0x061 names
    // one) and craft slots 48..57 (s2c 0x062). The same choice as gear_level_view.
    let main_sub = match w.job_info {
        Some(j) => Some(super::thor_logic::gear_job_marks(
            j.main,
            j.sub,
            &j.levels,
            w.stats.as_ref().map(|s| s.main),
            w.stats.as_ref().map(|s| s.sub),
        )),
        None => w.stats.as_ref().map(|s| (s.main, s.sub)),
    };
    h = mix(
        h,
        super::thor_logic::gear_levels_stamp(
            w.job_info.map(|j| (j.flags, j.levels)),
            main_sub,
            w.skill_base.as_ref().map(|b| b.as_slice()),
        ),
    );
    h
}

fn hash_party(mut h: u64, w: &super::World) -> u64 {
    h = mix(h, w.target.unwrap_or(0) as u64);
    if let Some(e) = w.target.and_then(|id| w.entities.get(&id)) {
        h = mix(h, e.hpp as u64 ^ (e.name.len() as u64) << 8);
    }
    for (i, m) in w.party.party().enumerate().take(6) {
        h = mix(
            h,
            m.id as u64
                ^ ((m.hpp as u64) << 24)
                ^ ((m.mpp as u64) << 16)
                ^ m.tp as u64
                ^ (m.zone as u64) << 40
                ^ i as u64,
        );
        // A member joining in the same slot with the same bars: the name is what changes on screen.
        for b in m.name.bytes() {
            h = mix(h, b as u64);
        }
    }
    h
}

fn hash_items(mut h: u64, w: &super::World, bag: u8) -> u64 {
    h = mix(h, w.inv.gil() as u64);
    h ^= w.mh_floors as u64;
    h = mix(h, w.inv.sizes2.get(4).copied().unwrap_or(0) as u64);
    for (i, s) in w.inv.sizes.iter().enumerate() {
        h = mix(h, (*s as u64) << 8 ^ i as u64);
    }
    // The open bag only. A change in another container is not on this page.
    let mut acc = 0u64;
    for (&(c, i), &(id, count)) in &w.inv.slots {
        if c != bag {
            continue;
        }
        acc ^= mix(0, (i as u64) << 16 ^ id as u64 ^ count as u64);
    }
    // The Sort button's state (greyed while pending or in an event) and the order a sort just set.
    h = mix(h, super::thor_ui::pack_gate(w, bag) as u64);
    for (n, i) in w.inv.order.get(&bag).into_iter().flatten().enumerate() {
        h = mix(h, (n as u64) << 8 ^ *i as u64);
    }
    mix(h, acc)
}

fn hash_gmtell(mut h: u64, w: &super::World) -> u64 {
    let Some(prompt) = w.gmtell.open.as_ref() else {
        return mix(h, 0);
    };
    h = mix(h, 1);
    h = mix(h, prompt.cursor as u64);
    h = mix(h, prompt.options.len() as u64);
    for b in prompt.question.bytes().take(80) {
        h = mix(h, b as u64);
    }
    for opt in prompt.options.iter().take(8) {
        h = mix(h, opt.len() as u64);
        for b in opt.bytes().take(40) {
            h = mix(h, b as u64);
        }
    }
    h
}

fn hash_keys(mut h: u64, w: &super::World) -> u64 {
    h ^= w.typing as u64;
    h = mix(h, w.chat_input.len() as u64);
    for b in w.chat_input.bytes().take(64) {
        h = mix(h, b as u64);
    }
    h
}

/// Pool slots, and the second while a drop is showing. An empty pool does not redraw every second.
/// File stamps are the ones the tab cached; this does not touch the disk.
fn hash_pool(mut h: u64, w: &super::World, model: &super::thor_ui::Model) -> u64 {
    let live = w.treasure.iter().any(|s| s.state == 2 && s.item != 0);
    if live {
        let sec = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        h = mix(h, sec);
    }
    for (i, s) in w.treasure.iter().enumerate() {
        h = mix(h, i as u64);
        h = mix(h, s.state as u64);
        h = mix(h, s.item as u64);
        h = mix(h, s.qty as u64);
        h = mix(h, s.start as u64);
        h = mix(h, s.acted as u64);
        h = mix(h, s.own_lot as u16 as u64);
        h = mix(h, s.high_lot as u64);
        h = mix(h, s.high_id as u64);
        for b in s.high_name.bytes().take(24) {
            h = mix(h, b as u64);
        }
    }
    h = w.lua.mix_window(h, "loot-tracker", "loot");
    h = mix(h, model.loot_char_stamp);
    h = mix(h, model.loot_acct_stamp);
    h = mix(h, model.loot_rules_stamp);
    h
}

fn mix(h: u64, v: u64) -> u64 {
    h.wrapping_mul(0x100000001b3).wrapping_add(v)
}

fn worn_id(w: &super::World, slot: usize) -> Option<u16> {
    let (c, i) = w.inv.equip.get(slot).copied().flatten()?;
    let (id, _) = w.inv.slots.get(&(c, i)).copied()?;
    (id != 0).then_some(id)
}

fn worn_ids(w: &super::World) -> [Option<u16>; 16] {
    std::array::from_fn(|slot| worn_id(w, slot))
}

fn paint_side(
    g: &mut Shared,
    gfx: &mut Gfx,
    gu: Option<&mut super::game_ui::GameUi>,
    phase: &Phase,
    span: f32,
    screen: [u32; 2],
    layout: &super::thor_logic::ScreenLayout,
) -> Result<bool, String> {
    let Some(gu) = gu else { return Ok(false) };
    // The frame borrows the surface inside `g`. The page model is lifted out so the draw can borrow it too.
    let mut model = std::mem::replace(&mut g.model, super::thor_ui::Model::new());
    let density = g.density;
    let result = (|| {
        let view = g.view.as_mut().ok_or("no companion view")?;
        let frame = match view.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            other => return Err(format!("no frame ({other:?})")),
        };
        let target = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let format = view.config.format;
        let dots = dots_for(phase, view, span, screen, density, model.map_pan());
        let set_name = view.set_name.clone();
        let map_name = view.map_key.clone();
        let map_size = view.map_size;
        let map_rgba = view.map_rgba.clone();
        let map_region = view.map_region;
        let facing = facing_of(phase);
        let pos = match phase {
            Phase::World(w) => (w.pos.x, w.pos.z),
            _ => (0.0, 0.0),
        };
        let external = WIKI_EXTERNAL.load(Ordering::Relaxed);
        let mut encoder =
            gfx.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("thor") });
        let drawn = gu.render_side(
            &gfx.gpu,
            format,
            &mut encoder,
            &target,
            layout.size,
            screen,
            wgpu::Color { r: 0.05, g: 0.04, b: 0.03, a: 1.0 },
            |gu| {
                let map = match (map_rgba.as_ref(), map_region) {
                    (Some(rgba), Some(region)) if !map_name.is_empty() => Some(super::thor_ui::MapIn {
                        name: &map_name,
                        size: map_size,
                        rgba,
                        region,
                        pos,
                        facing,
                        dots: &dots,
                    }),
                    _ => None,
                };
                let world = match phase {
                    Phase::World(w) => Some(w.as_ref()),
                    _ => None,
                };
                model.hand = super::thor_focus::focused();
                model.draw(world, gu, layout, screen, span, map, set_name.as_deref(), external);
            },
        );
        if !drawn {
            drop(frame);
            return Ok(false);
        }
        gfx.gpu.queue.submit(std::iter::once(encoder.finish()));
        gfx.gpu.queue.present(frame);
        Ok(true)
    })();
    g.model = model;
    result
}

fn facing_of(phase: &Phase) -> f32 {
    let Phase::World(w) = phase else { return 0.0 };
    w.net.me.lock().ok().map(|m| super::event::rad_of(m.dir)).unwrap_or(0.0)
}

/// One map dot. The notable-monster name is the catalog entry for the full server id.
fn dot_of(id: u32, x: f32, z: f32, kind: super::thor_ui::Mark, target: bool) -> super::thor_ui::Dot {
    super::thor_ui::Dot { id, x, z, kind, target, nm: super::nmcat::name(id), scan: false }
}

/// NMs from the last Wide Scan list (s2c 0x0F4) that no live dot already shows: monsters only, at the scan's
/// position (origin + offset), inside the map window `half` around `me`. Each entry's ActIndex is mapped to the
/// server id with the zone, then looked up in the NM catalog. Drawn hollow (`scan`) until the live one is in range.
fn scan_nm_dots<'a>(
    zone: u16,
    entries: impl IntoIterator<Item = &'a super::widescan::Entry>,
    origin: (f32, f32),
    live: &std::collections::HashSet<u32>,
    me: (f32, f32),
    half: (f32, f32),
) -> Vec<super::thor_ui::Dot> {
    let mut out = Vec::new();
    for e in entries {
        if e.kind != 2 {
            continue;
        }
        let id = super::thor_logic::npc_id(zone, e.index);
        if live.contains(&id) {
            continue;
        }
        let Some(name) = super::nmcat::name(id) else { continue };
        let (x, z) = (origin.0 + e.dx as f32, origin.1 + e.dz as f32);
        if (x - me.0).abs() > half.0 || (z - me.1).abs() > half.1 {
            continue;
        }
        out.push(super::thor_ui::Dot {
            id,
            x,
            z,
            kind: super::thor_ui::Mark::Mob,
            target: false,
            nm: Some(name),
            scan: true,
        });
    }
    out
}

/// The scan list is still drawn: not empty, and it last changed (`Scan::changed`, stamped when the list arrives)
/// within [`thor_logic::SCAN_TTL_SECS`] + [`thor_logic::SCAN_GRACE_SECS`] (or a track holds auto scans), whether or
/// not the map was open then.
fn scan_fresh(w: &super::World) -> bool {
    scan_fresh_at(&w.scan, std::time::Instant::now())
}

fn scan_fresh_at(scan: &super::widescan::Scan, now: std::time::Instant) -> bool {
    // While a track holds auto scans the list cannot refresh, so it stays drawn (no TTL) until the
    // track ends; otherwise TTL + grace.
    !scan.entries.is_empty()
        && (track_held(scan, now)
            || scan.changed.is_some_and(|t| super::thor_logic::scan_fresh(now.saturating_duration_since(t))))
}

/// The zone actors (id >> 24 == 1) in the entity list, shown or not: a hidden, untargetable or dead NM still there
/// suppresses its Wide Scan spot (it is no longer where the scan saw it).
fn live_npcs<'a>(ids: impl IntoIterator<Item = &'a u32>) -> std::collections::HashSet<u32> {
    ids.into_iter().copied().filter(|id| id >> 24 == 1).collect()
}

/// Owner rule ("the NM disappeared once the corpse despawned"): a listed monster that has been in the entity list
/// at any point since the scan (live, dead or hidden) never gets its scan dot back for that scan; once its corpse
/// despawns it is gone from the map until a new scan lists it again. `Scan::start` and the zone change clear it.
fn note_scan_seen(scan: &mut super::widescan::Scan, zone: u16, present: impl Fn(u32) -> bool) {
    let super::widescan::Scan { entries, seen, .. } = scan;
    for e in entries.values().filter(|e| e.kind == 2) {
        let id = super::thor_logic::npc_id(zone, e.index);
        if present(id) {
            seen.insert(id);
        }
    }
}

/// The scanned ids whose scan spot is not drawn: in the entity list now, or seen there since the scan.
fn scan_hidden<'a>(
    ids: impl IntoIterator<Item = &'a u32>,
    seen: &std::collections::HashSet<u32>,
) -> std::collections::HashSet<u32> {
    let mut live = live_npcs(ids);
    live.extend(seen.iter().copied());
    live
}

/// The Wide Scan NMs a live entity hides (`scan_nm_dots` skips them), order-free: when one spawns or despawns
/// anywhere, the map hash changes even though the entity is outside the window.
fn scan_live_hash<'a>(
    zone: u16,
    entries: impl IntoIterator<Item = &'a super::widescan::Entry>,
    live: &std::collections::HashSet<u32>,
) -> u64 {
    let mut acc = 0u64;
    for e in entries {
        let id = super::thor_logic::npc_id(zone, e.index);
        if e.kind == 2 && live.contains(&id) {
            acc ^= mix(0x5ca1, id as u64);
        }
    }
    acc
}

/// One kept dot in the map hash: id, 0.1-yalm position, claim, status, call for help, flags, mob bit.
fn mix_dot(id: u32, x: f32, z: f32, claim: u32, status: u8, yell: bool, flags: u8, mob: bool) -> u64 {
    let mut eh = mix(0, id as u64);
    eh = mix(eh, (x * 10.0) as i32 as u64);
    eh = mix(eh, (z * 10.0) as i32 as u64);
    eh = mix(eh, claim as u64);
    mix(eh, status as u64 ^ ((yell as u64) << 8) ^ ((flags as u64) << 16) ^ ((mob as u64) << 24))
}

/// `map_halves`, widened by `|pan|` and the 8 px clip `map_page` uses, both converted to yalms.
/// The centre stays on the player: a pan can bring in a mob that was just outside the zoom, on either side.
fn hash_halves(
    span: f32,
    region: super::map::Region,
    screen: [u32; 2],
    density: f32,
    pan: [f32; 2],
) -> Option<(f32, f32)> {
    let (half_w, half_h) = map_halves(span, region, screen, density)?;
    let ppu = super::minimap::px_per_unit(&region);
    let map = super::thor_logic::map_layout(&super::thor_logic::screen_layout(screen, density)).map;
    let z = map[2] / span.max(1.0);
    let yalm = |px: f32| px / (z * ppu).max(1e-6);
    Some((half_w + yalm(pan[0].abs() + 8.0), half_h + yalm(pan[1].abs() + 8.0)))
}

fn in_hash_box(me: (f32, f32), at: (f32, f32), half: (f32, f32)) -> bool {
    (at.0 - me.0).abs() <= half.0 && (at.1 - me.1).abs() <= half.1
}

/// The dots `dots_for` keeps. `keep` is [`map_keeps`]. Order is the entity map's order.
fn kept_dots<'a>(
    my_id: u32,
    target: Option<u32>,
    entities: impl IntoIterator<Item = (&'a u32, &'a super::Entity)>,
    keep: impl Fn(u32, &super::Entity) -> bool,
    mark: impl Fn(u32, &super::Entity) -> super::thor_ui::Mark,
) -> Vec<super::thor_ui::Dot> {
    let mut dots = Vec::new();
    for (&id, e) in entities {
        if id == my_id || !keep(id, e) {
            continue;
        }
        dots.push(dot_of(id, e.pos.x, e.pos.z, mark(id, e), target == Some(id)));
    }
    dots
}

/// Half-width and half-height of the map window, in world units, plus a yalm so an edge marker is not popped.
fn map_halves(span: f32, region: super::map::Region, screen: [u32; 2], density: f32) -> Option<(f32, f32)> {
    let ppu = super::minimap::px_per_unit(&region);
    if ppu <= 0.0 {
        return None;
    }
    let map = super::thor_logic::map_layout(&super::thor_logic::screen_layout(screen, density)).map;
    let half_w = span * 0.5 / ppu + 1.0;
    let half_h = half_w * map[3] / map[2].max(1.0);
    Some((half_w, half_h))
}

/// What the minimap draws: `radar::shown`, not parked, and a compass colour with monsters forced on.
/// Parked is a despawn no event is holding (`event::is_parked`), which is what the radar and `game.entities`
/// skip. `event::hides` is not used: /hidetrust takes the model and leaves the radar dot. A status-0x31 NPC
/// has no colour, so it is not drawn. The zone nibble is not checked: zoning clears the entity list.
/// The zoom window is not part of it.
fn map_keeps(w: &super::World, id: u32, e: &super::Entity) -> bool {
    let coloured =
        super::radar::colour(super::radar::kind_bits(w, id, e), e.monstrosity, e.motion.status, true).is_some();
    entity_kept(e, super::event::is_parked(w, id), coloured)
}

/// `radar::shown`, and not parked, and the minimap has a colour for it.
fn entity_kept(e: &super::Entity, parked: bool, coloured: bool) -> bool {
    super::radar::shown(e) && !parked && coloured
}

/// Retail name colours, as distinct shapes: party cyan, alliance blue, other players white, NPCs green,
/// mobs pale yellow / red / alliance blend / magenta / orange (unclaimed, our claim, another alliance
/// party, someone else, call for help).
fn mark_of(w: &super::World, id: u32, e: &super::Entity) -> super::thor_ui::Mark {
    use super::thor_ui::Mark;
    // Same order as the name plate: dead, then claim, then party, then call for help.
    if matches!(e.motion.status, 2 | 3) {
        return Mark::Dead;
    }
    let monster = e.flags & 1 != 0 || e.mob;
    if monster && e.claim != 0 {
        let own = w.party.own_flags & 3;
        let member = w.party.members().find(|m| m.id == e.claim);
        let same = member.is_some_and(|m| m.flags & 3 == own);
        // name_colour: us or our party is red, another alliance party is the red/magenta blend, else magenta.
        return match super::thor_map::claim_tint(e.claim, w.my_id, same, member.is_some()) {
            super::thor_map::ClaimTint::Alliance => Mark::Allied,
            super::thor_map::ClaimTint::Other => Mark::Other,
            _ => Mark::Ours,
        };
    }
    if id >> 24 == 0 {
        if w.party.party().any(|m| m.id == id) {
            return Mark::Party;
        }
        if w.party.members().any(|m| m.id == id) {
            return Mark::Alliance;
        }
        return Mark::Pc;
    }
    if e.marks.yell {
        return Mark::Aggro;
    }
    if monster { Mark::Mob } else { Mark::Npc }
}

fn dots_for(
    phase: &Phase,
    view: &View,
    span: f32,
    screen: [u32; 2],
    density: f32,
    pan: [f32; 2],
) -> Vec<super::thor_ui::Dot> {
    let Some(region) = view.map_region else { return Vec::new() };
    let Phase::World(w) = phase else { return Vec::new() };
    dots_for_world(w, region, span, screen, density, pan)
}

/// Live dots are every entity the minimap would show, not only those inside the zoom: the picture clips them.
/// Wide Scan spots use the panned centre, so a pan brings in an NM the unpanned window would miss.
fn dots_for_world(
    w: &super::World,
    region: super::map::Region,
    span: f32,
    screen: [u32; 2],
    density: f32,
    pan: [f32; 2],
) -> Vec<super::thor_ui::Dot> {
    let Some(half) = map_halves(span, region, screen, density) else { return Vec::new() };
    // The live entity wins over its scan spot, wherever it is now and whether or not it is drawn; one seen since the
    // scan (a despawned corpse) keeps it off too.
    let live = scan_hidden(w.entities.keys(), &w.scan.seen);
    let mut dots =
        kept_dots(w.my_id, w.target, w.entities.iter(), |id, e| map_keeps(w, id, e), |id, e| mark_of(w, id, e));
    for dot in &dots {
        if let Some(name) = dot.nm {
            note_nm(w.pos_zone, dot.id, name);
        }
    }
    // Out past the entity range: the NMs Wide Scan found, until the scan ages out. None when the job has no scan.
    if scan_fresh(w) {
        let map = super::thor_logic::map_layout(&super::thor_logic::screen_layout(screen, density)).map;
        let centre = super::thor_map::panned_centre(&region, map[2], span, pan, (w.pos.x, w.pos.z));
        dots.extend(scan_nm_dots(w.pos_zone, w.scan.entries.values(), w.scan.origin, &live, centre, half));
    }
    dots
}

/// Once per zone: an NM id just became a map dot. `log::debug` is silent unless FFXI_LOG=debug.
fn note_nm(zone: u16, id: u32, name: &str) {
    use std::sync::Mutex;
    static SEEN: Mutex<(u16, Vec<u32>)> = Mutex::new((u16::MAX, Vec::new()));
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.0 != zone {
        *seen = (zone, Vec::new());
    }
    if seen.1.contains(&id) {
        return;
    }
    seen.1.push(id);
    log::debug!("companion map: NM {name} id {id} ({id:#x}) zone {zone}");
}

fn take_touches() -> (Vec<super::thor_ui::Touch>, Vec<Option<Instant>>) {
    let (batch, reset) = {
        let mut q = touches().lock().unwrap_or_else(|e| e.into_inner());
        let reset = q.reset;
        q.reset = false;
        (std::mem::take(&mut q.ev), reset)
    };
    let stamps = gesture_stamps(&batch, reset);
    (gesture_from_batch(batch, reset), stamps)
}

/// Each gesture event's arrival, index for index with [`gesture_from_batch`].
pub(crate) fn gesture_stamps(batch: &[TouchEv], reset: bool) -> Vec<Option<std::time::Instant>> {
    let mut out = Vec::with_capacity(batch.len() + usize::from(reset));
    if reset {
        out.push(None);
    }
    out.extend(batch.iter().filter(|t| matches!(t.action, 0 | 1 | 2 | 3 | 5 | 6)).map(|t| t.at));
    out
}

/// Each platform sample, in order. Palm rejection, rollover, and pinch happen when the model
/// applies these, one at a time. A queue overflow is a cancel, then whatever the queue kept.
pub(crate) fn gesture_from_batch(batch: Vec<TouchEv>, reset: bool) -> Vec<super::thor_ui::Touch> {
    use super::thor_ui::Touch;
    let mut out = Vec::with_capacity(batch.len() + usize::from(reset));
    if reset {
        out.push(Touch::Cancel);
    }
    for t in batch {
        let pos = [t.x, t.y];
        match t.action {
            0 | 5 => out.push(Touch::Down { id: t.id, pos, tool: t.tool }),
            2 => out.push(Touch::Move { id: t.id, pos }),
            1 | 6 => out.push(Touch::Up { id: t.id, pos }),
            3 => out.push(Touch::Cancel),
            _ => {}
        }
    }
    out
}

static NOTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The game frame just appended `swkbd_out` into its input. The chip-enter token stays until the
/// next companion pass, so this frame can still match the Enter it just took.
pub(super) fn note_swkbd_drained() {
    // Desktop with the window closed: the model is idle. Android still counts every frame, as before.
    #[cfg(not(target_os = "android"))]
    if !companion_showing() {
        return;
    }
    shared().model.note_swkbd_drained();
}

/// A sent line that is a short `/` command (one argument word, or a macro target). Hardware and
/// companion Enter both come through here.
pub(super) fn note_command(line: &str) {
    #[cfg(not(target_os = "android"))]
    if !companion_showing() {
        return;
    }
    let Some(cmd) = super::thor_logic::command_chip(line) else { return };
    let mut v = NOTED.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|c| c != &cmd);
    v.insert(0, cmd);
    v.truncate(8);
}

fn drain_noted() -> Vec<String> {
    std::mem::take(&mut *NOTED.lock().unwrap_or_else(|e| e.into_inner()))
}

static WIKI_EXTERNAL: AtomicBool = AtomicBool::new(cfg!(not(target_os = "android")));

#[cfg(target_os = "android")]
static WIKI_SENT: Mutex<Option<(bool, String, [i32; 4])>> = Mutex::new(None);

#[cfg(target_os = "android")]
fn reset_wiki() {
    *WIKI_SENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *IME_SENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    IME_READY.store(false, Ordering::Relaxed);
    WIKI_EXTERNAL.store(false, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
fn push_wiki(cmd: &super::thor_ui::WikiCmd) {
    let key = (cmd.show, cmd.url.clone(), cmd.rect);
    let mut sent = WIKI_SENT.lock().unwrap_or_else(|e| e.into_inner());
    let same = sent.as_ref().is_some_and(|s| *s == key) && !cmd.back && !cmd.forward && !cmd.home;
    if same {
        return;
    }
    if set_wiki(cmd).is_ok() {
        *sent = Some(key);
    }
}

#[cfg(target_os = "android")]
fn set_wiki(cmd: &super::thor_ui::WikiCmd) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        let url = env.new_string(&cmd.url)?;
        env.call_method(
            activity,
            "setWiki",
            "(ZLjava/lang/String;ZZZIIII)V",
            &[
                jni::objects::JValue::from(cmd.show),
                jni::objects::JValue::from(&url),
                jni::objects::JValue::from(cmd.back),
                jni::objects::JValue::from(cmd.forward),
                jni::objects::JValue::from(cmd.home),
                jni::objects::JValue::from(cmd.rect[0]),
                jni::objects::JValue::from(cmd.rect[1]),
                jni::objects::JValue::from(cmd.rect[2]),
                jni::objects::JValue::from(cmd.rect[3]),
            ],
        )?;
        Ok(())
    })
}
fn prepare_map(phase: &mut Phase, view: &mut View) {
    let Phase::World(w) = phase else {
        view.overlay = None;
        view.map_rgba = None;
        view.map_key.clear();
        view.map_region = None;
        return;
    };
    let regions = w.map_regions.clone();
    let zone = w.pos_zone;
    // The companion map shows every zone's map, key item or not (owner's rule). Only for this overlay:
    // the game screen's own maps keep the retail key-item rule, and a mod's all_maps setting is put back.
    let all_maps = w.opts.all_maps;
    w.opts.all_maps = true;
    let mut overlay = match view.overlay.take() {
        Some(mut o) if o.zone == zone => {
            o.follow(w, &regions);
            o
        }
        _ => super::map::Overlay::open(w, &regions),
    };
    w.opts.all_maps = all_maps;
    let has = overlay.has_map();
    // The pixels are copied only when the image changed: `modern_image` clones the whole RGBA picture (up to
    // ~16 MB with an HD map pack), and this runs on every companion frame.
    let fresh = has && overlay.modern_image_name().is_some_and(|n| n != view.map_key);
    // Only skip when this view really holds that picture: a cleared copy (view reopened, zone left and re-entered)
    // with a stale key would otherwise stay empty ("No map for this area") for good.
    let unchanged = has
        && !fresh
        && view.map_rgba.is_some()
        && view.map_region.as_ref().is_some_and(|r| r.zone as u16 == zone)
        && overlay.modern_image_name().is_some();
    if unchanged {
        view.overlay = Some(overlay);
        return;
    }
    // `modern_image` borrows the overlay. Take the pixels, then store the overlay, then the texture.
    let img = if has { overlay.modern_image() } else { None };
    view.overlay = Some(overlay);
    if !has {
        view.map_rgba = None;
        view.map_key.clear();
        view.map_region = None;
        return;
    }
    let Some(img) = img else {
        if view.map_region.as_ref().is_some_and(|r| r.zone as u16 != zone) {
            view.map_rgba = None;
            view.map_key.clear();
        }
        return;
    };
    view.map_region = Some(img.region);
    if view.map_key != img.name {
        view.map_size = img.size;
        view.map_rgba = Some(img.rgba);
        view.map_key = img.name;
    }
}

fn refresh_set(phase: &Phase, view: &mut View) {
    let Phase::World(w) = phase else {
        view.worn_key = None;
        view.set_name = None;
        return;
    };
    let key = worn_ids(w).map(|id| id.unwrap_or(0));
    if view.worn_key == Some(key) {
        return;
    }
    view.worn_key = Some(key);
    let worn = worn_ids(w);
    view.set_name = w.equipsets.as_ref().and_then(|sets| best_set_name((0..200).filter_map(|id| sets.get(id)), &worn));
}

impl View {
    fn open(gfx: &Gfx, window: usize, width: u32, height: u32) -> Result<Self, String> {
        // The queue was cleared in `on_surface` / `drop_surface` with the old view. Clearing again here
        // drops taps that arrived after the surface callback and before this game-thread open.
        let surface = companion_surface(gfx, window, width, height)?;
        let caps = surface.get_capabilities(&gfx.gpu.adapter);
        let mut config = surface
            .get_default_config(&gfx.gpu.adapter, width.max(1), height.max(1))
            .ok_or("the companion surface is unsupported")?;
        let wanted = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];
        config.format = wanted.into_iter().find(|f| caps.formats.contains(f)).unwrap_or(caps.formats[0]);
        // Mailbox / immediate so this present does not wait on the bottom screen's vsync and stall the game.
        config.present_mode = [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox, wgpu::PresentMode::AutoVsync]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(wgpu::PresentMode::AutoVsync);
        surface.configure(&gfx.gpu.device, &config);
        log::info!("thor: companion surface {}x{} {:?}", config.width, config.height, config.format);
        Ok(Self {
            window,
            surface,
            config,
            overlay: None,
            map_key: String::new(),
            map_size: [0, 0],
            map_rgba: None,
            map_region: None,
            hash: None,
            idle: false,
            presented: None,
            span_dirty: false,
            worn_key: None,
            set_name: None,
        })
    }
}

const TOUCH_CAP: usize = 64;

fn clear_touches() {
    let mut q = touches().lock().unwrap_or_else(|e| e.into_inner());
    q.ev.clear();
    q.reset = false;
}

/// Every sample is kept, including a stylus curve and a swipe in one batch. Past the cap, MOVE events are
/// dropped from the front so a DOWN or an UP stays. If the queue is still over the cap, it is cleared and
/// the caller resets pointer state: a run of only DOWN and UP would otherwise grow without a bound, and
/// dropping those without a reset sticks a finger.
pub(super) fn note_touch(q: &mut Vec<TouchEv>, ev: TouchEv) -> bool {
    q.push(ev);
    let mut i = 0;
    while q.len() > TOUCH_CAP && i < q.len() {
        if q[i].action == 2 {
            q.remove(i);
        } else {
            i += 1;
        }
    }
    if q.len() > TOUCH_CAP {
        q.clear();
        // The finger that just went down starts the next gesture after the reset.
        if matches!(ev.action, 0 | 5) {
            q.push(ev);
        }
        return true;
    }
    false
}

fn push_touch(ev: TouchEv) {
    let mut q = touches().lock().unwrap_or_else(|e| e.into_inner());
    if note_touch(&mut q.ev, ev) {
        q.reset = true;
    }
}

#[cfg(target_os = "android")]
fn on_surface(env: &jni::JNIEnv<'_>, surface: &jni::objects::JObject<'_>, width: i32, height: i32, density: f32) {
    // SAFETY: `env` is the JNIEnv of this call and `surface` is a live Java Surface. The window is released
    // in `drop_surface` after the wgpu surface is gone.
    let window = unsafe { ANativeWindow_fromSurface(env.get_raw(), surface.as_raw()) };
    if window.is_null() {
        log::warn!("thor: ANativeWindow_fromSurface returned null");
        return;
    }
    begin_surface(window as usize, width, height, density);
}

fn on_resized(width: i32, height: i32, density: f32) {
    let mut g = shared();
    #[cfg(not(target_os = "android"))]
    if width <= 0 || height <= 0 {
        // Minimised. Drop the surface and pause. The window token stays, so a later size reopens it
        // without attaching again, and nothing here tries to present a 0×0 swapchain.
        g.width = 0;
        g.height = 0;
        g.view = None;
        if density > 0.0 {
            g.density = density;
        }
        return;
    }
    if width > 0 && height > 0 {
        let (next_w, next_h) = (width as u32, height as u32);
        // A DPI change can keep the same physical size. The idle gap would otherwise hold the old density
        // for up to 200 ms, so a new density wakes and repaints at once, the same as a new size.
        let density_changed = density > 0.0 && g.density != density;
        if g.width != next_w || g.height != next_h || density_changed {
            g.hot_until = Some(Instant::now() + Duration::from_millis(400));
            g.retry_at = None;
            if let Some(view) = g.view.as_mut() {
                view.presented = None;
            }
        }
        g.width = next_w;
        g.height = next_h;
    }
    if density > 0.0 {
        g.density = density;
    }
}

fn on_destroyed() {
    let mut g = shared();
    drop_surface(&mut g);
}

fn on_touch(action: i32, id: i32, x: f32, y: f32, tool: u8) {
    push_touch(TouchEv { action, id, x, y, tool, at: Some(Instant::now()) });
}

#[cfg(target_os = "android")]
/// One pad frame for the companion. True when B at the top level hands focus back to the game.
#[cfg(target_os = "android")]
pub(super) fn on_pad(
    phase: &mut Phase,
    cfg: &mut crate::config::Config,
    buttons: &[u8],
    axes: [f32; 6],
    entered: bool,
    dt: f32,
) -> bool {
    let mut g = shared();
    if g.width == 0 || g.height == 0 {
        return false;
    }
    g.model.note_screen(true);
    let layout = super::thor_logic::screen_for([g.width, g.height], g.density, g.model.shown());
    let stored = stored_span(phase, cfg);
    let outside = !span_in_range(stored);
    let mut span = if outside { g.span_hold.unwrap_or_else(|| companion_span(stored)) } else { companion_span(stored) };
    let before = span;
    let world = match phase {
        Phase::World(w) => Some(w.as_mut()),
        _ => None,
    };
    let release = g.model.apply_pad(buttons, axes, entered, dt, world, &layout, &mut span);
    g.pad_zoom = g.model.tab == 0 && (buttons.contains(&9u8) || buttons.contains(&12u8));
    if (span - before).abs() > 0.01 {
        if outside {
            g.span_hold = Some(span.clamp(MAP_SPAN.0, MAP_SPAN.1));
        } else {
            apply_span(phase, cfg, span, false);
            if let Some(view) = g.view.as_mut() {
                view.span_dirty = true;
            }
        }
    }
    let busy = entered
        || !buttons.is_empty()
        || axes.iter().any(|a| a.abs() > 0.2)
        || g.model.wiki_key.is_some()
        || g.model.wiki_scroll != [0, 0];
    if busy {
        g.hot_until = Some(Instant::now() + Duration::from_millis(400));
    }
    let key = g.model.wiki_key.take();
    let scroll = std::mem::take(&mut g.model.wiki_scroll);
    drop(g);
    if let Some(k) = key {
        let _ = call_activity("wikiKey", "(I)V", &[jni::objects::JValue::from(k)]);
    }
    if scroll != [0, 0] {
        let _ = call_activity(
            "wikiScroll",
            "(II)V",
            &[jni::objects::JValue::from(scroll[0]), jni::objects::JValue::from(scroll[1])],
        );
    }
    release
}

/// The game's own Enter. A swipe still waiting on the companion is dropped with the send.
/// Search and a tell name are not that send.
#[cfg(target_os = "android")]
pub(super) fn finish_game_enter(world: &mut super::World) -> bool {
    let mut g = shared();
    let _ = g.model.bare_chip_send(&world.chat_input);
    g.model.drop_swipe_for_game_enter();
    true
}

#[cfg(target_os = "android")]
fn call_activity(name: &str, sig: &str, args: &[jni::objects::JValue<'_, '_>]) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        env.call_method(activity, name, sig, args)?;
        Ok(())
    })
}

#[cfg(target_os = "android")]
fn jni_guard(f: impl FnOnce() + std::panic::UnwindSafe) {
    if std::panic::catch_unwind(f).is_err() {
        log::error!("thor: JNI callback panicked");
    }
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeSurfaceCreated(
    env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    surface: jni::objects::JObject<'_>,
    width: i32,
    height: i32,
    density: f32,
) {
    let env = std::panic::AssertUnwindSafe(env);
    let surface = std::panic::AssertUnwindSafe(surface);
    // The guard needs UnwindSafe. The JNI refs are only used on this thread for this call.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        on_surface(&*env, &*surface, width, height, density);
    }));
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeSurfaceResized(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    width: i32,
    height: i32,
    density: f32,
) {
    jni_guard(|| on_resized(width, height, density));
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeSurfaceDestroyed(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
) {
    jni_guard(|| on_destroyed());
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeTouch(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    action: i32,
    pointer_id: i32,
    x: f32,
    y: f32,
    tool: i32,
) {
    jni_guard(|| on_touch(action, pointer_id, x, y, tool as u8));
    // Touch has to wake an idle companion (5 Hz) without waiting for the next game frame.
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeWikiExternal(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    external: u8,
) {
    WIKI_EXTERNAL.store(external != 0, Ordering::Relaxed);
    super::android::wake_loop();
}

/// Lines from Android's keyboard (Config Keyboard → Android): Java's sequence number, the text, and whether
/// Enter ended it.
#[cfg(target_os = "android")]
static IME_IN: Mutex<ImeQueue> = Mutex::new(ImeQueue::new());

/// Lines from Android's keyboard waiting for the next companion frame. Each one gets exactly one answer:
/// taken or refused by that frame, refused when a frame can't run, or cancelled by Java before any frame saw
/// it. Java clears its box optimistically on Enter and keeps the line in flight; a refused or cancelled line
/// comes back into the box (later lines still queued are cancelled and come back with it, in order). If no
/// answer comes 15 s after a frame took a line, Java assumes it was sent and never re-sends it, so a line is
/// never sent twice.
#[cfg(any(test, target_os = "android"))]
struct ImeQueue {
    lines: Vec<(i32, String, bool)>,
}

#[cfg(any(test, target_os = "android"))]
impl ImeQueue {
    const MAX: usize = 32;

    const fn new() -> Self {
        Self { lines: Vec::new() }
    }

    /// False when full: Java keeps the text.
    fn push(&mut self, seq: i32, line: String, enter: bool) -> bool {
        if self.lines.len() >= Self::MAX {
            return false;
        }
        self.lines.push((seq, line, enter));
        true
    }

    fn take(&mut self) -> Vec<(i32, String, bool)> {
        std::mem::take(&mut self.lines)
    }

    /// Everything queued, answered "not taken" (and not a Tell refusal).
    fn refuse(&mut self) -> Vec<(i32, bool, bool)> {
        self.take().into_iter().map(|(seq, _, _)| (seq, false, false)).collect()
    }

    /// True: `seq` was still waiting and is gone, so no frame will take it. False: a frame already has it,
    /// and its answer is on the way.
    fn cancel(&mut self, seq: i32) -> bool {
        let before = self.lines.len();
        self.lines.retain(|l| l.0 != seq);
        self.lines.len() != before
    }
}

/// The box is up and enabled (Keyboard tab, Android mode, in the game world). Read on the UI thread, so a line
/// typed outside the world is refused at once and stays in the box.
static IME_READY: AtomicBool = AtomicBool::new(false);

/// The text box state last sent to Java, so an unchanged frame makes no JNI call.
#[cfg(target_os = "android")]
static IME_SENT: Mutex<Option<super::thor_ui::ImeCmd>> = Mutex::new(None);

#[cfg(target_os = "android")]
fn ime_pending() -> bool {
    !IME_IN.lock().unwrap_or_else(|e| e.into_inner()).lines.is_empty()
}

#[cfg(target_os = "android")]
fn take_ime_input() -> Vec<(i32, String, bool)> {
    IME_IN.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// No companion frame will run now (companion off, no surface, the surface failed): queued lines are refused,
/// so Java puts them back into the box (the box was cleared when they were sent).
#[cfg(target_os = "android")]
fn refuse_ime_input() {
    IME_READY.store(false, Ordering::Relaxed);
    let refused = IME_IN.lock().unwrap_or_else(|e| e.into_inner()).refuse();
    answer_ime(&refused);
}

/// Tells Java which lines were taken (`imeDone(seq, taken, tell)`; `tell`: refused on the Tell channel).
/// Java already cleared its box on Enter: a yes forgets the line, a no puts it back (with any later lines
/// Java can still cancel).
#[cfg(target_os = "android")]
fn answer_ime(answers: &[(i32, bool, bool)]) {
    for &(seq, taken, tell) in answers {
        let args =
            [jni::objects::JValue::from(seq), jni::objects::JValue::from(taken), jni::objects::JValue::from(tell)];
        if let Err(e) = call_activity("imeDone", "(IZZ)V", &args) {
            log::warn!("thor: imeDone: {e}");
        }
    }
}

#[cfg(target_os = "android")]
fn push_ime(cmd: super::thor_ui::ImeCmd) {
    let mut sent = IME_SENT.lock().unwrap_or_else(|e| e.into_inner());
    if sent.as_ref() == Some(&cmd) {
        return;
    }
    let r = crate::android_fs::with_activity(|env, activity| {
        let hint = env.new_string(cmd.hint)?;
        env.call_method(
            activity,
            "setImeField",
            "(ZZLjava/lang/String;IIII)V",
            &[
                jni::objects::JValue::from(cmd.show),
                jni::objects::JValue::from(cmd.enabled),
                jni::objects::JValue::from(&hint),
                jni::objects::JValue::from(cmd.rect[0]),
                jni::objects::JValue::from(cmd.rect[1]),
                jni::objects::JValue::from(cmd.rect[2]),
                jni::objects::JValue::from(cmd.rect[3]),
            ],
        )?;
        Ok(())
    });
    if r.is_ok() {
        *sent = Some(cmd);
    }
}

/// A line from Android's keyboard. Returns false when it cannot be taken now (no box, not in the game world,
/// queue full): Java puts the text straight back into the box. Otherwise it is queued (true, even if waking
/// the loop then fails: the next frame still takes it) and the answer comes later through
/// `imeDone(seq, taken, tell)`.
#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeImeText(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    seq: jni::sys::jint,
    text: jni::objects::JString<'_>,
    enter: jni::sys::jboolean,
) -> jni::sys::jboolean {
    let owned = env.get_string(&text).ok().map(|raw| raw.to_string_lossy().into_owned());
    let queued = std::panic::catch_unwind(|| {
        if !IME_READY.load(Ordering::Relaxed) {
            return false;
        }
        // One line: a pasted newline must not send part of it.
        let line = owned.unwrap_or_default().replace(['\r', '\n'], " ");
        IME_IN.lock().unwrap_or_else(|e| e.into_inner()).push(seq, line, enter != 0)
    });
    match queued {
        Ok(true) => {
            // The line is queued: answer true whatever happens here, or Java would put back a line that a
            // later frame still takes (sent twice).
            if std::panic::catch_unwind(super::android::wake_loop).is_err() {
                log::error!("thor: wake_loop panicked after an IME line was queued");
            }
            1
        }
        Ok(false) => 0,
        Err(_) => {
            log::error!("thor: JNI callback panicked");
            0
        }
    }
}

/// Java takes back line `seq` (no answer after 3 s, or a line before it was refused). True: it was still
/// queued and is now dropped, never sent; Java puts the text back. False: a frame already took or refused it,
/// and `imeDone` is on the way.
#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeImeCancel(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    seq: jni::sys::jint,
) -> jni::sys::jboolean {
    match std::panic::catch_unwind(|| IME_IN.lock().unwrap_or_else(|e| e.into_inner()).cancel(seq)) {
        Ok(c) => c as jni::sys::jboolean,
        Err(_) => {
            log::error!("thor: JNI callback panicked");
            0
        }
    }
}

/// The Thor follows Second screen. The desktop follows the companion window, including a close that lasts
/// only until the next launch.
fn host_enabled(cfg: &crate::config::Config) -> bool {
    #[cfg(target_os = "android")]
    {
        cfg.second_screen
    }
    #[cfg(not(target_os = "android"))]
    {
        cfg.companion_window_live()
    }
}

/// One surface per window: drop the previous wgpu surface before releasing its window.
/// The queue belongs to that view; a DOWN left in it would land on the new one. The UP does too,
/// so a finger that was held is not still down on the new surface.
fn begin_surface(window: usize, width: i32, height: i32, density: f32) {
    let mut g = shared();
    g.model.cancel();
    g.view = None;
    clear_touches();
    reset_wiki();
    release_window(g.window);
    g.window = window;
    g.width = width.max(0) as u32;
    g.height = height.max(0) as u32;
    if density > 0.0 {
        g.density = density;
    }
}

#[cfg(target_os = "android")]
fn companion_surface(gfx: &Gfx, window: usize, width: u32, height: u32) -> Result<wgpu::Surface<'static>, String> {
    let _ = (width, height);
    let ptr = std::ptr::NonNull::new(window as *mut std::ffi::c_void).ok_or("null window")?;
    let window_handle = wgpu::rwh::AndroidNdkWindowHandle::new(ptr);
    let display_handle = wgpu::rwh::AndroidDisplayHandle::new();
    // SAFETY: `window` is a live ANativeWindow. It is released only after this surface is dropped.
    unsafe {
        gfx.gpu.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(wgpu::rwh::RawDisplayHandle::Android(display_handle)),
            raw_window_handle: wgpu::rwh::RawWindowHandle::AndroidNdk(window_handle),
        })
    }
    .map_err(|e| e.to_string())
}

#[cfg(not(target_os = "android"))]
fn desktop_window() -> &'static Mutex<Option<std::sync::Arc<winit::window::Window>>> {
    static SLOT: Mutex<Option<std::sync::Arc<winit::window::Window>>> = Mutex::new(None);
    &SLOT
}

#[cfg(not(target_os = "android"))]
fn companion_surface(gfx: &Gfx, _window: usize, _width: u32, _height: u32) -> Result<wgpu::Surface<'static>, String> {
    let window = desktop_window().lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("no companion window")?;
    // The game's device and queue: `window` is only the target.
    gfx.gpu.instance.create_surface(window).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "android"))]
enum DeskKey {
    Text(String),
    Backspace,
    Enter,
}

#[cfg(not(target_os = "android"))]
struct DeskIn {
    back: bool,
    wheel: Vec<(f32, f32, f32)>,
    keys: Vec<DeskKey>,
}

#[cfg(not(target_os = "android"))]
fn desk_in() -> &'static Mutex<DeskIn> {
    static IN: Mutex<DeskIn> = Mutex::new(DeskIn { back: false, wheel: Vec::new(), keys: Vec::new() });
    &IN
}

/// Wheel, right click and keys waiting on the desktop companion. False on Android.
fn desk_pending() -> bool {
    #[cfg(target_os = "android")]
    {
        false
    }
    #[cfg(not(target_os = "android"))]
    {
        let q = desk_in().lock().unwrap_or_else(|e| e.into_inner());
        q.back || !q.wheel.is_empty() || !q.keys.is_empty()
    }
}

#[cfg(not(target_os = "android"))]
fn clear_desktop_input() {
    let mut q = desk_in().lock().unwrap_or_else(|e| e.into_inner());
    *q = DeskIn { back: false, wheel: Vec::new(), keys: Vec::new() };
}

/// The winit companion window is up. The token is 1; the `Window` lives beside the Android pointer slot.
#[cfg(not(target_os = "android"))]
pub(super) fn desktop_attach(window: std::sync::Arc<winit::window::Window>, width: u32, height: u32, density: f32) {
    *desktop_window().lock().unwrap_or_else(|e| e.into_inner()) = Some(window);
    begin_surface(1, width as i32, height as i32, density);
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_resize(width: u32, height: u32, density: f32) {
    on_resized(width as i32, height as i32, density);
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_destroy() {
    on_destroyed();
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_touch(action: i32, x: f32, y: f32) {
    on_touch(action, 0, x, y, 1);
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_back() {
    desk_in().lock().unwrap_or_else(|e| e.into_inner()).back = true;
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_wheel(x: f32, y: f32, notches: f32) {
    if notches != 0.0 && notches.is_finite() {
        desk_in().lock().unwrap_or_else(|e| e.into_inner()).wheel.push((x, y, notches));
    }
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_text(text: &str) {
    if !text.is_empty() {
        desk_in().lock().unwrap_or_else(|e| e.into_inner()).keys.push(DeskKey::Text(text.to_string()));
    }
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_backspace() {
    desk_in().lock().unwrap_or_else(|e| e.into_inner()).keys.push(DeskKey::Backspace);
}

#[cfg(not(target_os = "android"))]
pub(super) fn desktop_enter() {
    desk_in().lock().unwrap_or_else(|e| e.into_inner()).keys.push(DeskKey::Enter);
}

#[cfg(not(target_os = "android"))]
fn desktop_input(g: &mut Shared, phase: &mut Phase, layout: [u32; 2], screen: [u32; 2], now: Instant) {
    let (back, wheels, keys) = {
        let mut q = desk_in().lock().unwrap_or_else(|e| e.into_inner());
        let back = q.back;
        q.back = false;
        (back, std::mem::take(&mut q.wheel), std::mem::take(&mut q.keys))
    };
    if back {
        let world = match phase {
            Phase::World(w) => Some(w.as_mut()),
            _ => None,
        };
        let _ = g.model.system_back(world);
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    if !wheels.is_empty() {
        for (x, y, n) in wheels {
            g.model.wheel_scroll(x, y, n, layout, screen);
        }
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    if keys.is_empty() {
        return;
    }
    if !g.model.accepts_keys() {
        return;
    }
    let mut world = match phase {
        Phase::World(w) => Some(w.as_mut()),
        _ => None,
    };
    for key in keys {
        match key {
            DeskKey::Text(t) => g.model.desktop_type(world.as_deref_mut(), &t),
            DeskKey::Backspace => g.model.desktop_backspace(world.as_deref_mut()),
            DeskKey::Enter => g.model.desktop_enter(world.as_deref_mut()),
        }
    }
    g.hot_until = Some(now + Duration::from_millis(400));
}

#[cfg(not(target_os = "android"))]
fn push_wiki(cmd: &super::thor_ui::WikiCmd) {
    if !cmd.url.is_empty() {
        super::deskcomp::open_browser(&cmd.url);
    }
}

#[cfg(not(target_os = "android"))]
fn reset_wiki() {
    WIKI_EXTERNAL.store(true, Ordering::Relaxed);
}

#[cfg(not(target_os = "android"))]
fn ime_pending() -> bool {
    false
}

#[cfg(not(target_os = "android"))]
fn take_ime_input() -> Vec<(i32, String, bool)> {
    Vec::new()
}

#[cfg(not(target_os = "android"))]
fn refuse_ime_input() {}

#[cfg(not(target_os = "android"))]
fn answer_ime(_: &[(i32, bool, bool)]) {}

#[cfg(not(target_os = "android"))]
fn push_ime(_: super::thor_ui::ImeCmd) {}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn ime_queue_answers_each_line_once() {
        let mut q = ImeQueue::new();
        assert!(q.push(1, "hi".into(), true));
        assert!(q.push(2, "there".into(), true));
        // Java gave up on 1 before any frame: it is gone and will not be taken later.
        assert!(q.cancel(1));
        assert!(!q.cancel(1), "already gone");
        let taken = q.take();
        assert_eq!(taken.iter().map(|l| l.0).collect::<Vec<_>>(), vec![2]);
        // A frame has 2 now: cancelling it is refused, its answer comes from that frame.
        assert!(!q.cancel(2));
        // A frame that can't run refuses what is queued, once.
        assert!(q.push(3, "a".into(), true));
        assert!(q.push(4, "b".into(), false));
        assert_eq!(q.refuse(), vec![(3, false, false), (4, false, false)]);
        assert!(q.refuse().is_empty());
        assert!(q.take().is_empty());
    }

    #[test]
    fn ime_queue_is_bounded() {
        let mut q = ImeQueue::new();
        for i in 0..ImeQueue::MAX as i32 {
            assert!(q.push(i, String::new(), true));
        }
        assert!(!q.push(99, String::new(), true), "full: Java keeps the text");
        assert!(!q.cancel(99));
    }

    #[test]
    fn zoom_matches_the_minimap_wheel() {
        assert!((zoom_span(160.0, 1.0) - 128.0).abs() < 0.01);
        assert!((zoom_span(160.0, -1.0) - 200.0).abs() < 0.01);
        // 48 map pixels across is the closest (the game minimap's floor). 512 is the whole image.
        assert_eq!(zoom_span(48.0, 1.0), 48.0);
        assert_eq!(zoom_span(512.0, -1.0), 512.0);
        assert!((zoom_span(192.0, 0.0) - 192.0).abs() < 0.01);
    }

    #[test]
    fn a_dpi_change_at_the_same_size_wakes_the_companion() {
        let saved = {
            let g = shared();
            (g.width, g.height, g.density, g.hot_until)
        };
        on_resized(900, 500, 1.0);
        {
            let mut g = shared();
            g.hot_until = None;
            g.retry_at = Some(Instant::now() + Duration::from_secs(10));
        }
        on_resized(900, 500, 1.0);
        {
            let g = shared();
            assert!(g.hot_until.is_none(), "the same size and density stays idle");
            assert!(g.retry_at.is_some());
            assert!(g.view.as_ref().is_none_or(|v| v.presented.is_none()));
        }
        on_resized(900, 500, 2.0);
        {
            let g = shared();
            assert!(g.hot_until.is_some(), "a dpi change wakes at once");
            assert!(g.retry_at.is_none());
            assert_eq!((g.width, g.height), (900, 500));
            assert_eq!(g.density, 2.0);
            // No surface in this test, so presented is already absent. The wake branch clears it when a view exists.
            assert!(g.view.as_ref().is_none_or(|v| v.presented.is_none()));
        }
        on_resized(saved.0 as i32, saved.1 as i32, saved.2);
        shared().hot_until = saved.3;
    }

    #[test]
    fn a_too_close_saved_span_opens_wide() {
        assert_eq!(companion_span(40.0), 192.0);
        assert_eq!(companion_span(52.0), 52.0);
        assert_eq!(companion_span(160.0), 160.0);
        assert_eq!(companion_span(512.0), 512.0);
        assert_eq!(companion_span(900.0), 512.0);
        // Zooming the companion must not write a stand-in span back over a minimap that is outside this range.
        assert!(!span_in_range(40.0));
        assert!(span_in_range(52.0));
        assert!(span_in_range(160.0));
        assert!(span_in_range(512.0));
        assert!(!span_in_range(900.0));
    }

    /// Zone 107, server id 17215868. The catalog name is on the dot, and the label sits clear of the
    /// player arrow (about 10px from the dot) so standing on her does not hide the name.
    #[test]
    fn leaping_lizzy_zone_107_is_labelled() {
        let id = 17215868u32;
        assert_eq!(id >> 12 & 0x0fff, 107, "zone from the server id");
        let dot = dot_of(id, -293.4, -358.0, crate::client::thor_ui::Mark::Mob, true);
        assert_eq!(dot.nm, Some("Leaping Lizzy"));
        let (w, line_h) = (90.0, 13.0);
        let at = crate::client::thor_logic::place_labels(&[(0.0, 0.0, 0.0, w)], line_h);
        let (x, y) = at[0].expect("a label");
        let label = [x, y, w, line_h];
        let arrow = [-10.0, -10.0, 20.0, 20.0];
        let overlap = label[0] < arrow[0] + arrow[2]
            && arrow[0] < label[0] + label[2]
            && label[1] < arrow[1] + arrow[3]
            && arrow[1] < label[1] + label[3];
        assert!(!overlap, "label {label:?} sits on the player arrow {arrow:?}");
    }

    #[test]
    fn touch_queue_keeps_downs_and_ups() {
        let move_ev = |x| TouchEv { action: 2, id: 1, x, y: 0.0, tool: 1, at: None };
        let mut q = Vec::new();
        for i in 0..70 {
            note_touch(&mut q, move_ev(i as f32));
        }
        // Moves are kept until the cap. The oldest ones are dropped, and the latest sample stays.
        assert_eq!(q.len(), TOUCH_CAP);
        assert_eq!(q[0].x, (70 - TOUCH_CAP) as f32);
        assert_eq!(q.last().unwrap().x, 69.0);
        q.clear();
        for i in 0..70 {
            note_touch(&mut q, TouchEv { action: 2, id: i, x: 0.0, y: 0.0, tool: 1, at: None });
        }
        note_touch(&mut q, TouchEv { action: 1, id: 3, x: 1.0, y: 1.0, tool: 1, at: None });
        assert!(q.len() <= TOUCH_CAP);
        assert!(q.iter().any(|e| e.action == 1 && e.id == 3));
        // No MOVE left to drop. Past the cap the queue is cleared and the caller must reset pointers.
        let mut ups: Vec<_> =
            (0..70).map(|i| TouchEv { action: 1, id: i, x: 0.0, y: 0.0, tool: 1, at: None }).collect();
        let reset = note_touch(&mut ups, TouchEv { action: 0, id: 70, x: 0.0, y: 0.0, tool: 1, at: None });
        assert!(reset);
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0].action, 0);
        assert_eq!(ups[0].id, 70);
        let mut ups2: Vec<_> =
            (0..70).map(|i| TouchEv { action: 1, id: i, x: 0.0, y: 0.0, tool: 1, at: None }).collect();
        assert!(note_touch(&mut ups2, TouchEv { action: 1, id: 70, x: 0.0, y: 0.0, tool: 1, at: None }));
        assert!(ups2.is_empty());
    }

    #[test]
    fn cancel_and_overflow_drop_the_press() {
        use super::super::thor_ui::{Model, Touch};
        clear_touches();
        push_touch(TouchEv { action: 0, id: 1, x: 10.0, y: 10.0, tool: 1, at: None });
        push_touch(TouchEv { action: 3, id: 1, x: 10.0, y: 10.0, tool: 1, at: None });
        let ev = take_touches().0;
        // A cancel is its own event. It is not a tap, and it clears a finger that was down.
        assert!(ev.iter().any(|e| matches!(e, Touch::Cancel)));
        assert!(ev.iter().all(|e| !matches!(e, Touch::Up { .. })));
        let mut m = Model::new();
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        m.apply(None, &mut cfg, &ev[..1], [100, 100], [100, 100], &mut span);
        assert!(m.finger_down());
        m.apply(None, &mut cfg, &ev[1..], [100, 100], [100, 100], &mut span);
        assert!(!m.finger_down());

        clear_touches();
        for i in 0..(TOUCH_CAP as i32 + 8) {
            push_touch(TouchEv { action: 1, id: i, x: 0.0, y: 0.0, tool: 1, at: None });
        }
        let ev = take_touches().0;
        assert!(matches!(ev.first(), Some(Touch::Cancel)));
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [1.0, 1.0], tool: 1 }], [100, 100], [100, 100], &mut span);
        assert!(m.finger_down());
        m.apply(None, &mut cfg, &ev, [100, 100], [100, 100], &mut span);
        assert!(!m.finger_down());
        clear_touches();
    }

    #[test]
    fn a_batch_stays_in_order() {
        use super::super::thor_ui::Touch;
        let ev = gesture_from_batch(
            vec![
                TouchEv { action: 0, id: 0, x: 1.0, y: 2.0, tool: 1, at: None },
                TouchEv { action: 2, id: 0, x: 3.0, y: 4.0, tool: 1, at: None },
                TouchEv { action: 1, id: 0, x: 5.0, y: 6.0, tool: 1, at: None },
                TouchEv { action: 5, id: 1, x: 7.0, y: 8.0, tool: 2, at: None },
                TouchEv { action: 6, id: 1, x: 9.0, y: 10.0, tool: 4, at: None },
                TouchEv { action: 3, id: 1, x: 0.0, y: 0.0, tool: 1, at: None },
                TouchEv { action: 9, id: 2, x: 0.0, y: 0.0, tool: 1, at: None },
            ],
            false,
        );
        assert_eq!(
            ev,
            vec![
                Touch::Down { id: 0, pos: [1.0, 2.0], tool: 1 },
                Touch::Move { id: 0, pos: [3.0, 4.0] },
                Touch::Up { id: 0, pos: [5.0, 6.0] },
                Touch::Down { id: 1, pos: [7.0, 8.0], tool: 2 },
                Touch::Up { id: 1, pos: [9.0, 10.0] },
                Touch::Cancel,
            ]
        );
        // Overflow forgets the fingers, then the down the queue kept is a new press.
        let ev = gesture_from_batch(vec![TouchEv { action: 0, id: 4, x: 8.0, y: 9.0, tool: 1, at: None }], true);
        assert_eq!(ev, vec![Touch::Cancel, Touch::Down { id: 4, pos: [8.0, 9.0], tool: 1 }]);
    }

    /// Retail's equip grid: main/sub/range/ammo on the top row, feet at the bottom right.
    #[test]
    fn equipment_grid_is_the_retail_one() {
        let cells: Vec<(usize, usize)> = (0..16).map(grid_cell).collect();
        assert_eq!(cells[0], (0, 0)); // Main
        assert_eq!(cells[1], (1, 0)); // Sub
        assert_eq!(cells[2], (2, 0)); // Range
        assert_eq!(cells[3], (3, 0)); // Ammo
        assert_eq!(cells[4], (0, 1)); // Head
        assert_eq!(cells[9], (1, 1)); // Neck
        assert_eq!(cells[11], (2, 1)); // Ear 1
        assert_eq!(cells[12], (3, 1)); // Ear 2
        assert_eq!(cells[5], (0, 2)); // Body
        assert_eq!(cells[6], (1, 2)); // Hands
        assert_eq!(cells[13], (2, 2)); // Ring 1
        assert_eq!(cells[14], (3, 2)); // Ring 2
        assert_eq!(cells[15], (0, 3)); // Back
        assert_eq!(cells[10], (1, 3)); // Waist
        assert_eq!(cells[7], (2, 3)); // Legs
        assert_eq!(cells[8], (3, 3)); // Feet
    }

    #[test]
    fn equip_set_matches_worn_item_ids() {
        let mut set = Set::new(0);
        // State 1, item id 0x1234 in slot 0; state 2 (empty) in slot 1. The name is the default.
        set.slots[0][0] = 1;
        set.slots[0][2] = 0x34;
        set.slots[0][3] = 0x12;
        set.slots[1][0] = 2;
        let mut worn = [None; 16];
        worn[0] = Some(0x1234);
        assert_eq!(set_score(&set, &worn), Some(2));
        worn[1] = Some(5);
        assert_eq!(set_score(&set, &worn), None);
        worn[1] = None;
        worn[0] = Some(1);
        assert_eq!(set_score(&set, &worn), None);
        // A set that only says "keep" is not a match.
        assert_eq!(set_score(&Set::new(1), &[None; 16]), None);
        worn[0] = Some(0x1234);
        let name = best_set_name(std::iter::once(set), &worn).unwrap();
        assert!(name.starts_with("Set"), "{name}");
    }

    fn scan_entry(index: u16, kind: u8, dx: i16, dz: i16) -> crate::client::widescan::Entry {
        crate::client::widescan::Entry { index, level: 30, kind, dx, dz, name: String::new() }
    }

    #[test]
    fn thor_auto_scan_is_a_silent_fresh_list() {
        use crate::client::widescan::Scan;
        let mut scan = Scan::default();
        scan.start();
        scan.on_state(1);
        scan.on_entry(scan_entry(0x17C, 2, 120, -50));
        scan.on_state(2);
        scan.seen.insert(0x0100_017C);
        let generation = scan.generation;
        let now = std::time::Instant::now();
        let (id, body) = auto_scan_packet(&mut scan, (10.0, -20.0), now).expect("sent");
        // The client's own request: c2s 0x0F4 with 1, as the window's scan sends it.
        assert_eq!((id, body), (0x0F4, vec![1, 0, 0, 0]));
        assert!(scan.silent, "the list end leaves the map's scanlist alone");
        assert!(!scan.busy, "no busy strip on the top screen");
        // The server's first answer: the new list replaces the old one, placed from where it was asked, with the
        // scan-dot rules starting over.
        scan.on_state(1);
        assert_eq!(scan.origin, (10.0, -20.0));
        assert!(scan.entries.is_empty() && scan.seen.is_empty() && scan.generation != generation);
        // Any other scan (the player's window) is not silent.
        scan.on_state(2);
        assert_eq!(scan.start(), 0x0F4);
        assert!(!scan.silent);
    }

    #[test]
    fn thor_auto_scan_never_touches_a_track() {
        use crate::client::widescan::Scan;
        let mut scan = Scan::default();
        let now = std::time::Instant::now();
        scan.start();
        scan.on_state(1);
        scan.on_entry(scan_entry(0x45, 2, 5, 5));
        // A list still open: start would send 0x0F6 and end tracking. Nothing goes.
        assert_eq!(auto_scan_packet(&mut scan, (0.0, 0.0), now), None);
        assert_eq!(scan.list_state, 1);
        scan.on_state(2);
        // Asked for, then confirmed: neither is cleared.
        scan.track(0x45);
        assert_eq!(auto_scan_packet(&mut scan, (0.0, 0.0), std::time::Instant::now()), None);
        scan.on_pos(0x45, 30, [1.0, 2.0, 3.0], 1);
        // Confirmed: held however old the ask was.
        let late = std::time::Instant::now() + std::time::Duration::from_secs(60);
        assert_eq!(auto_scan_packet(&mut scan, (0.0, 0.0), late), None);
        assert_eq!(scan.tracking().map(|t| t.index), Some(0x45));
        assert_eq!(scan.entries.len(), 1, "the list the track came from stays");
        // Tracking ends: auto scans resume.
        scan.on_pos(0x45, 30, [0.0; 3], 2);
        assert!(auto_scan_packet(&mut scan, (0.0, 0.0), now).is_some());
    }

    #[test]
    fn thor_auto_scan_keeps_the_last_list_until_the_server_answers() {
        use crate::client::widescan::Scan;
        let mut scan = Scan::default();
        scan.start_at((1.0, 2.0));
        scan.on_state(1);
        scan.on_entry(scan_entry(0x17C, 2, 120, -50));
        scan.on_state(2);
        scan.seen.insert(0x0100_0100);
        let (generation, changed) = (scan.generation, scan.changed);
        // Mog House / refused: the server never answers. The old list, its origin, its dot rules and its age stay.
        for _ in 0..3 {
            assert!(auto_scan_packet(&mut scan, (50.0, 60.0), std::time::Instant::now()).is_some());
            assert_eq!(scan.entries.len(), 1);
            assert_eq!((scan.origin, scan.generation, scan.changed), ((1.0, 2.0), generation, changed));
            assert!(scan.seen.contains(&0x0100_0100) && scan.silent);
        }
        // The first entry of the answer replaces it, placed from where the scan was asked.
        scan.on_entry(scan_entry(0x200, 2, 3, 4));
        assert_eq!(scan.entries.keys().copied().collect::<Vec<_>>(), vec![0x200]);
        assert_eq!(scan.origin, (50.0, 60.0));
        assert!(scan.seen.is_empty() && scan.generation != generation && scan.held.is_none());
        // An empty answer (list state only) clears it too.
        scan.on_state(2);
        assert!(auto_scan_packet(&mut scan, (7.0, 8.0), std::time::Instant::now()).is_some());
        assert_eq!(scan.entries.len(), 1);
        scan.on_state(2);
        assert!(scan.entries.is_empty() && scan.origin == (7.0, 8.0));
        // The player's own scan clears at once, as the client's start always did.
        scan.on_entry(scan_entry(0x201, 2, 3, 4));
        scan.on_state(2);
        assert!(auto_scan_packet(&mut scan, (9.0, 9.0), std::time::Instant::now()).is_some());
        assert_eq!(scan.start_at((3.0, 3.0)), 0x0F4);
        assert!(scan.entries.is_empty() && scan.held.is_none() && scan.origin == (3.0, 3.0));
    }

    #[test]
    fn thor_auto_scan_drops_a_track_ask_the_server_never_confirmed() {
        use crate::client::widescan::Scan;
        let mut scan = Scan::default();
        scan.start();
        scan.on_state(2);
        scan.track(0x45);
        let asked = scan.asked.expect("asked");
        let at = |s: f32| asked + std::time::Duration::from_secs_f32(s);
        assert!(track_held(&scan, at(9.9)), "still waiting for the server (a slow link confirms late)");
        assert_eq!(auto_scan_packet(&mut scan, (0.0, 0.0), at(9.9)), None);
        assert!(!track_held(&scan, at(10.0)), "no confirmation in 10 s: gone");
        assert_eq!(auto_scan_packet(&mut scan, (0.0, 0.0), at(10.0)).map(|p| p.0), Some(0x0F4));
        // Confirmed later than that: held again.
        let mut scan = Scan::default();
        scan.track(0x45);
        scan.on_pos(0x45, 30, [0.0; 3], 1);
        assert!(track_held(&scan, at(30.0)));
    }

    #[test]
    fn thor_scan_origin_moves_only_with_a_new_list() {
        use crate::client::widescan::Scan;
        let mut scan = Scan::default();
        // The top-screen map's scan and `scan_request` both go through `start_at`.
        assert_eq!(scan.start_at((1.0, 2.0)), 0x0F4);
        assert_eq!(scan.origin, (1.0, 2.0));
        scan.on_state(1);
        scan.on_entry(scan_entry(0x17C, 2, 120, -50));
        // The list still open: 0x0F6 (tracking end) keeps the list, so its origin stays.
        assert_eq!(scan.start_at((30.0, 40.0)), 0x0F6);
        assert_eq!(scan.origin, (1.0, 2.0));
        assert_eq!(scan.entries.len(), 1);
    }

    #[test]
    fn scan_ttl_counts_from_the_scans_arrival_not_the_first_map_view() {
        use crate::client::widescan::Scan;
        let mut scan = Scan::default();
        assert!(!scan_fresh_at(&scan, std::time::Instant::now()), "no scan");
        scan.start();
        scan.on_entry(scan_entry(0x17C, 2, 120, -50));
        let arrived = scan.changed.expect("stamped on arrival");
        let ttl = std::time::Duration::from_secs(
            crate::client::thor_logic::SCAN_TTL_SECS + crate::client::thor_logic::SCAN_GRACE_SECS,
        );
        assert!(scan_fresh_at(&scan, arrived + std::time::Duration::from_secs(5)));
        // Review scenario: the map is first opened 5 minutes after the scan: already aged out, and checking it
        // first then does not restart the clock.
        let later = arrived + std::time::Duration::from_secs(300);
        assert!(!scan_fresh_at(&scan, later));
        assert!(!scan_fresh_at(&scan, later + std::time::Duration::from_secs(1)));
        assert!(!scan_fresh_at(&scan, arrived + ttl + std::time::Duration::from_millis(1)));
        // A new list restarts it.
        scan.on_entry(scan_entry(0x190, 2, -30, 10));
        assert!(scan.changed.unwrap() >= arrived);
        assert!(scan_fresh_at(&scan, scan.changed.unwrap() + ttl - std::time::Duration::from_secs(1)));
    }

    #[test]
    fn any_listed_nm_hides_its_scan_spot_shown_or_not() {
        // Review scenario: Leaping Lizzy is killed; its entity stays listed but hidden/untargetable
        // (radar::shown false). It still counts as live, so no hollow 'NM here' dot at the stale spot.
        let zone = 107;
        let entries = [scan_entry(0x17C, 2, 120, -50)];
        let ids = [17215868u32, 0x0001_2345 /* a PC */, 0x0200_0001];
        let live = live_npcs(ids.iter());
        assert!(live.contains(&17215868) && live.len() == 1);
        let dots = scan_nm_dots(zone, entries.iter(), (100.0, 200.0), &live, (110.0, 190.0), (400.0, 300.0));
        assert!(dots.is_empty());
    }

    #[test]
    fn a_scanned_nm_once_seen_stays_off_the_map_after_its_corpse_despawns() {
        use crate::client::widescan::Scan;
        let zone = 107;
        let lizzy = 17215868u32;
        let (origin, me, half) = ((100.0, 200.0), (110.0, 190.0), (400.0, 300.0));
        let mut scan = Scan::default();
        scan.start();
        scan.origin = origin;
        scan.on_entry(scan_entry(0x17C, 2, 120, -50));
        let dots = |scan: &Scan, ents: &[u32]| {
            let hidden = scan_hidden(ents.iter(), &scan.seen);
            scan_nm_dots(zone, scan.entries.values(), scan.origin, &hidden, me, half)
        };
        // 1. Listed, not in the entity list yet: the hollow scan dot.
        note_scan_seen(&mut scan, zone, |_| false);
        assert_eq!(dots(&scan, &[]).len(), 1);
        // 2. It comes into range (live), 3. dies (still listed, hidden): drawn from the entity, no scan dot.
        for _ in 0..2 {
            note_scan_seen(&mut scan, zone, |id| id == lizzy);
            assert!(dots(&scan, &[lizzy]).is_empty());
        }
        // 4. The corpse despawns: gone from the map, no dot back at the old scan spot.
        note_scan_seen(&mut scan, zone, |_| false);
        assert!(dots(&scan, &[]).is_empty());
        assert!(scan_fresh_at(&scan, scan.changed.unwrap()), "still inside the TTL, yet not drawn");
        // A new scan that lists it again (it has left the entity list): back.
        scan.start();
        scan.on_entry(scan_entry(0x17C, 2, 120, -50));
        note_scan_seen(&mut scan, zone, |_| false);
        assert_eq!(dots(&scan, &[]).len(), 1);
        // The zone change zeroes the store (World::scan = Default), the seen set with it.
        scan.seen.insert(lizzy);
        scan = Scan::default();
        assert!(scan.seen.is_empty());
    }

    #[test]
    fn map_hash_sees_a_scan_nm_spawn_or_despawn_anywhere() {
        let zone = 107;
        let entries = [scan_entry(0x17C, 2, 120, -50), scan_entry(0x190, 2, -30, 10), scan_entry(0x17E, 2, 5, 5)];
        let none = live_npcs([].iter());
        let lizzy = live_npcs([17215868u32].iter());
        let both = live_npcs([17215868u32, 17215888].iter());
        let h0 = scan_live_hash(zone, entries.iter(), &none);
        let h1 = scan_live_hash(zone, entries.iter(), &lizzy);
        let h2 = scan_live_hash(zone, entries.iter(), &both);
        assert!(h0 != h1 && h1 != h2 && h0 != h2);
        // Mobs that are not on the scan list (or not monsters on it) do not change it.
        let other = live_npcs([17215868u32, npc_id_of(zone, 0x200)].iter());
        assert_eq!(scan_live_hash(zone, entries.iter(), &other), h1);
    }

    fn npc_id_of(zone: u16, index: u16) -> u32 {
        crate::client::thor_logic::npc_id(zone, index)
    }

    #[test]
    fn wide_scan_nms_are_hollow_until_the_live_one_is_in_range() {
        use crate::client::thor_ui::Mark;
        let zone = 107;
        let entries = [
            scan_entry(0x17C, 2, 120, -50), // Leaping Lizzy (17215868), far out
            scan_entry(0x190, 2, -30, 10),  // the other Lizzy (17215888), live below
            scan_entry(0x17E, 2, 5, 5),     // not an NM
            scan_entry(0x17C, 1, 0, 0),     // kind 1 (an NPC): not a monster
            scan_entry(0x17C, 2, 900, 0),   // off the map window
        ];
        let origin = (100.0, 200.0);
        let me = (110.0, 190.0);
        let live: std::collections::HashSet<u32> = [17215888u32].into_iter().collect();
        let dots = scan_nm_dots(zone, entries.iter(), origin, &live, me, (400.0, 300.0));
        assert_eq!(dots.len(), 1, "only the far Lizzy comes from the scan");
        let d = dots[0];
        assert!(d.scan, "scan-only dots are drawn hollow");
        assert_eq!(d.nm, Some("Leaping Lizzy"));
        assert!(d.kind == Mark::Mob && !d.target);
        assert_eq!((d.x, d.z), (220.0, 150.0), "origin plus the scan's offset");
        // The live entity is a solid dot from the entity list.
        let live_dot = dot_of(17215888, 70.0, 210.0, Mark::Mob, false);
        assert!(!live_dot.scan && live_dot.nm == Some("Leaping Lizzy"));
        // No scan, no extra dots.
        assert!(scan_nm_dots(zone, [].iter(), origin, &live, me, (400.0, 300.0)).is_empty());
        // The distance label for the scan dot, from where we stand.
        let dist = (d.x - me.0).hypot(d.z - me.1);
        assert_eq!(crate::client::thor_logic::nm_label("Leaping Lizzy", dist), "Leaping Lizzy 117y");
    }

    #[test]
    fn touch_stamps_line_up_with_the_gesture_events() {
        let t = std::time::Instant::now();
        let at = |n: u64| Some(t + std::time::Duration::from_millis(n));
        let batch = vec![
            TouchEv { action: 0, id: 0, x: 1.0, y: 2.0, tool: 1, at: at(0) },
            TouchEv { action: 9, id: 0, x: 0.0, y: 0.0, tool: 1, at: at(1) },
            TouchEv { action: 2, id: 0, x: 3.0, y: 4.0, tool: 1, at: at(16) },
            TouchEv { action: 1, id: 0, x: 5.0, y: 6.0, tool: 1, at: at(32) },
        ];
        let stamps = gesture_stamps(&batch, true);
        let ev = gesture_from_batch(batch, true);
        assert_eq!(ev.len(), stamps.len());
        assert_eq!(stamps, vec![None, at(0), at(16), at(32)]);
    }

    fn map_region() -> super::super::map::Region {
        super::super::map::Region { zone: 100, key: 0, num: 0, flags: 0, scale: 1, ki: -1, file: 0, ox: 0, oy: 0 }
    }

    /// An NPC slot. Callers set the one flag under test; the rest stay as a live monster the radar would show.
    fn mob(id: u32) -> super::super::Entity {
        use super::super::net::EntityKind;
        let mut e = super::super::new_entity(&super::super::net::test_entity(
            0x00E,
            0x48,
            &[(4, &id.to_le_bytes()), (8, &1u16.to_le_bytes())],
            EntityKind::Npc,
        ));
        e.mob = true;
        e.flags = 1;
        e
    }

    /// Compass colour with monsters forced on, and no party. Party bits do not remove a monster or a normal NPC.
    fn colour_of(id: u32, e: &super::super::Entity) -> bool {
        let pc = id >> 24 == 0;
        let mut bits = if pc {
            1
        } else if e.mob {
            0x10
        } else {
            2
        };
        if !pc && e.marks.charm {
            bits |= 0x100;
        }
        super::super::radar::colour(bits, e.monstrosity, e.motion.status, true).is_some()
    }

    /// The gather `dots_for` uses. Each hidden kind is its own entity: a parked despawn, an event-held despawn,
    /// untargetable, radar-off, a status-0x31 NPC, and a live mob. A stale slot and a trust stay, which is what
    /// the radar does.
    #[test]
    fn dots_for_keeps_each_kind_on_its_own() {
        const ME: u32 = 0x100;
        const LIVE: u32 = 0x0100_0001;
        const PARKED: u32 = 0x0100_0002;
        const HELD: u32 = 0x0100_0003;
        const UNTARGET: u32 = 0x0100_0004;
        const RADAR_OFF: u32 = 0x0100_0005;
        const STATUS: u32 = 0x0100_0006;
        const STALE: u32 = 0x0100_0007;
        const TRUST: u32 = 0x0100_0008;
        let mut parked = mob(PARKED);
        parked.despawned = true;
        let mut held = mob(HELD);
        held.despawned = true;
        let mut untarget = mob(UNTARGET);
        untarget.untargetable = true;
        let mut radar_off = mob(RADAR_OFF);
        radar_off.radar_off = true;
        let mut status = mob(STATUS);
        status.mob = false;
        status.flags = 0;
        status.motion.status = 0x31;
        let mut stale = mob(STALE);
        stale.awaiting_full = true;
        let mut trust = mob(TRUST);
        trust.marks.trust = true;
        let entities = [
            (ME, mob(ME)),
            (LIVE, mob(LIVE)),
            (PARKED, parked),
            (HELD, held),
            (UNTARGET, untarget),
            (RADAR_OFF, radar_off),
            (STATUS, status),
            (STALE, stale),
            (TRUST, trust),
        ];
        // Function items, not closures: `kept_dots` needs a keep/mark that works for any entity borrow.
        fn keep(id: u32, e: &super::super::Entity) -> bool {
            const ME: u32 = 0x100;
            const HELD: u32 = 0x0100_0003;
            // An event holding the slot is the only thing that keeps a despawn on the radar.
            let parked = super::super::event::parked(e.despawned, id == HELD, id == ME);
            entity_kept(e, parked, colour_of(id, e))
        }
        fn mark(_id: u32, _e: &super::super::Entity) -> super::super::thor_ui::Mark {
            super::super::thor_ui::Mark::Mob
        }
        let dots = kept_dots(ME, None, entities.iter().map(|(id, e)| (id, e)), keep, mark);
        let ids: std::collections::HashSet<u32> = dots.iter().map(|d| d.id).collect();
        assert!(ids.contains(&LIVE), "a live mob is a dot");
        assert!(ids.contains(&HELD), "an event-held despawn stays, as the radar's is_parked");
        assert!(ids.contains(&STALE), "a slot waiting on a full update is still the one the game has");
        assert!(ids.contains(&TRUST), "hidetrust hides the model and leaves the radar dot");
        assert!(!ids.contains(&PARKED), "a parked despawn is not a dot");
        assert!(!ids.contains(&UNTARGET), "untargetable is its own exclusion");
        assert!(!ids.contains(&RADAR_OFF), "radar-off is its own exclusion");
        assert!(!ids.contains(&STATUS), "a status-0x31 NPC has no radar colour");
        assert!(!ids.contains(&ME), "we are not a dot");
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn an_off_screen_mob_does_not_change_the_hash() {
        let region = map_region();
        let screen = [800u32, 480];
        let half = hash_halves(48.0, region, screen, 2.0, [0.0, 0.0]).expect("a picture");
        let me = (0.0, 0.0);
        let hash = |rows: &[(u32, f32, f32)]| {
            let mut acc = 0u64;
            for &(id, x, z) in rows {
                if in_hash_box(me, (x, z), half) {
                    acc ^= mix_dot(id, x, z, 0, 0, false, 1, true);
                }
            }
            acc
        };
        let off = (half.0 + 50.0, 0.0);
        let base = hash(&[(1, 0.0, 0.0), (2, off.0, off.1)]);
        assert_eq!(base, hash(&[(1, 0.0, 0.0), (2, off.0 + 30.0, off.1)]), "off-screen movement stays quiet");
        assert_ne!(base, hash(&[(1, 1.0, 0.0), (2, off.0, off.1)]), "on-screen movement wakes the panel");
    }

    #[test]
    fn a_pan_widens_the_hash_window() {
        let region = map_region();
        let screen = [800u32, 480];
        let still = hash_halves(160.0, region, screen, 2.0, [0.0, 0.0]).unwrap();
        let panned = hash_halves(160.0, region, screen, 2.0, [80.0, 0.0]).unwrap();
        let just_out = (still.0 + 1.0, 0.0);
        assert!(!in_hash_box((0.0, 0.0), just_out, still));
        assert!(in_hash_box((0.0, 0.0), just_out, panned), "the pan reaches a mob just outside the zoom");
    }

    #[test]
    fn wide_scan_dots_follow_the_pan() {
        let region = map_region();
        let centre = super::super::thor_map::panned_centre(&region, 300.0, 160.0, [40.0, 0.0], (0.0, 0.0));
        assert!(centre.0 > 40.0, "the centre moves with the pan: {centre:?}");
        let entries = [scan_entry(0x17C, 2, centre.0.round() as i16, 0)];
        let live = std::collections::HashSet::new();
        let half = (4.0, 4.0);
        let at_player = scan_nm_dots(107, entries.iter(), (0.0, 0.0), &live, (0.0, 0.0), half);
        let at_pan = scan_nm_dots(107, entries.iter(), (0.0, 0.0), &live, centre, half);
        assert!(at_player.is_empty(), "the unpanned window misses the NM");
        assert_eq!(at_pan.len(), 1, "the panned centre includes it");
    }

    /// `map_keeps`, `mark_of` and `dots_for_world` take a World, so the host tests call the pieces they share.
    /// Naming the functions compiles the Android call sites (the id is `*id`, not `&u32`).
    #[test]
    fn host_compiles_the_map_filters() {
        let _ = hash_map
            as fn(u64, &super::super::World, f32, Option<super::super::map::Region>, [u32; 2], f32, [f32; 2]) -> u64;
        let _ = map_keeps as fn(&super::super::World, u32, &super::super::Entity) -> bool;
        let _ = mark_of as fn(&super::super::World, u32, &super::super::Entity) -> super::super::thor_ui::Mark;
        let _ = dots_for_world
            as fn(
                &super::super::World,
                super::super::map::Region,
                f32,
                [u32; 2],
                f32,
                [f32; 2],
            ) -> Vec<super::super::thor_ui::Dot>;
    }
}
