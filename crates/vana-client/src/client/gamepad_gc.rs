//! Apple's GameController framework as gamepad.rs's fallback on macOS (not retail), used for a pad gilrs lists but
//! cannot read (gamepad_mute.rs): a DualSense on Bluetooth in its extended mode, whose one vendor-defined report the
//! framework decodes. It fills the same `Pad` the SDL and XInput backends fill (XInput's button numbers, the sticks
//! up positive), and everything after it (padsin, retail's pad word) is unchanged. Nothing here runs until
//! gamepad.rs first asks for a pad or a rumble, so a client whose pads gilrs reads talks to the framework only
//! when one of them first rumbles.
//!
//! The framework finds the controllers and keeps their state current on the main thread's run loop, which is where
//! the client polls; a poll reads the `extendedGamepad` profile of the pad that plays, which is the one last used
//! (`GCController.current`), else the first with that profile. The Home button is the system's and is not read.
//!
//! The rumble (`rumble`) goes through the framework for every pad on macOS, read by gilrs or not: gilrs's macOS
//! backend has no force feedback. It is one endless Core Haptics event on the controller's own engine
//! (`GCController.haptics`), whose intensity is the motors' level.

use super::gamepad::Pad;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

#[link(name = "GameController", kind = "framework")]
unsafe extern "C" {
    /// The controller's default actuators: the handles on most controllers, per the framework's header (macOS 11).
    static GCHapticsLocalityDefault: &'static NSString;
    /// The duration of a haptic event that plays until its player stops (macOS 11).
    static GCHapticDurationInfinite: f32;
}

#[link(name = "CoreHaptics", kind = "framework")]
unsafe extern "C" {
    static CHHapticEventTypeHapticContinuous: &'static NSString;
    static CHHapticEventParameterIDHapticIntensity: &'static NSString;
    static CHHapticDynamicParameterIDHapticIntensityControl: &'static NSString;
}

type Obj = Retained<AnyObject>;

/// The background monitoring is turned on once (`controllers`).
static MONITOR: std::sync::Once = std::sync::Once::new();

thread_local! {
    /// The pads' names at the last poll, to log the ones that come and go.
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The rumble's engine and player, once a pad has rumbled.
    static HAPTICS: RefCell<Option<Haptics>> = const { RefCell::new(None) };
    /// The controller that has no haptics, or whose engine failed before it ever played, and when it may be asked
    /// again.
    static REFUSED: RefCell<Option<(Obj, Instant)>> = const { RefCell::new(None) };
    /// The controller whose engine was let go after the system stopped or reset it, or after it failed once it had
    /// played; when another may be made for it (`REBUILD_WAIT`); and whether the one let go had played.
    static REBUILD: RefCell<Option<(Obj, Instant, bool)>> = const { RefCell::new(None) };
    /// An engine has been made in this session: from then on one is kept ready (`warm`).
    static USED: Cell<bool> = const { Cell::new(false) };
}

/// How long after a stopped or reset engine another is made: the system can stop each new one at once (the app in
/// the background), and `Rumble::frame` repeats a held level every fifth tick.
const REBUILD_WAIT: Duration = Duration::from_secs(1);
/// A start whose completion has not come by then is taken for a failed one (the controller gone mid-start, the
/// haptic server hung), so the controller is not left silent for the session with nothing logged.
const START_LIMIT: Duration = Duration::from_secs(5);

/// How long a refused controller is left alone before its haptics are asked for again (a pad just connected may
/// not have its haptics yet).
const RETRY: Duration = Duration::from_secs(10);

/// The engine's state (`Haptics::engine`), written by its blocks on a thread of Core Haptics' (CHHapticEngine.h:
/// "callbacks arrive on a non-main thread") and read on the main thread.
const STARTING: u8 = 0;
const RUNNING: u8 = 1;
/// Its start failed.
const FAILED: u8 = 2;
/// The system stopped it (the app in the background, an audio interruption: stoppedHandler) or reset its server
/// (resetHandler), after which its players are dead.
const STALE: u8 = 3;

/// A controller's haptic engine (a CHHapticEngine), started without waiting (`startWithCompletionHandler:`), and
/// the player of the one endless event on it, made once the engine runs, with the level it plays at (0: stopped).
struct Haptics {
    controller: Obj,
    engine: Obj,
    /// STARTING, RUNNING, FAILED or STALE, from the engine's blocks.
    state: Arc<AtomicU8>,
    /// When the start was asked (START_LIMIT).
    asked: Instant,
    pattern: Obj,
    player: Option<Obj>,
    level: u16,
    /// The player has played at a level above 0, or this engine was made again for the same controller after one
    /// that had (REBUILD): a failure then is the engine's (made again REBUILD_WAIT later), not the controller's.
    played: bool,
    /// This engine's own player has played (not only `played` carried over from the one before).
    own: bool,
}

/// GCExtendedGamepad's buttons as padsin's virtual numbers (gamepad::VIRTUAL by position: buttonA is the bottom
/// face button, gilrs's South). Menu is Start and Options is Back. The triggers are read as values in `state`.
const BUTTONS: &[(&str, u8)] = &[
    ("buttonB", 0),
    ("buttonX", 1),
    ("buttonY", 2),
    ("buttonA", 3),
    ("leftShoulder", 8),
    ("leftThumbstickButton", 10),
    ("rightShoulder", 11),
    ("rightThumbstickButton", 13),
    ("buttonMenu", 14),
    ("buttonOptions", 15),
];
const DPAD: &[(&str, u8)] = &[("right", 4), ("left", 5), ("up", 6), ("down", 7)];

/// An object property by name (nil for one this pad or system does not have), through key-value coding.
fn get(obj: &AnyObject, name: &str) -> Option<Obj> {
    let sel = objc2::runtime::Sel::register(&std::ffi::CString::new(name).ok()?);
    // SAFETY: every name passed is a property of the receiver's class that holds an object or nil;
    // `respondsToSelector:` guards the ones newer than the oldest system this runs on, so `valueForKey:` never
    // meets an unknown key.
    unsafe {
        let has: bool = msg_send![obj, respondsToSelector: sel];
        if !has {
            return None;
        }
        msg_send![obj, valueForKey: &*NSString::from_str(name)]
    }
}

fn pressed(button: &AnyObject) -> bool {
    // SAFETY: a GCControllerButtonInput.
    unsafe { msg_send![button, isPressed] }
}

fn value(element: &AnyObject) -> f32 {
    // SAFETY: a GCControllerButtonInput or GCControllerAxisInput; both have `value`, a float.
    unsafe { msg_send![element, value] }
}

fn name(controller: &AnyObject) -> String {
    let text = |o: Option<Obj>| o.map(|s| text(&s)).filter(|s| !s.is_empty());
    text(get(controller, "vendorName"))
        .or_else(|| text(get(controller, "productCategory")))
        .unwrap_or_else(|| "Controller".into())
}

/// The connected controllers that have the extended profile (two sticks, four face buttons, shoulders, triggers),
/// the one that plays first. Every use of the framework (`state`, `rumble`) starts here, so the background
/// monitoring is turned on before the framework is first asked anything. With it on, the framework keeps the pads'
/// state (and which one plays) current while another program has the focus, as gilrs does; `poll` decides whether
/// a pad in the background plays (config gamepad_background). With the framework's default (not monitored in the
/// background) a stick or button released in the background would read as still held on coming back.
fn controllers() -> Vec<(Obj, Obj)> {
    MONITOR.call_once(|| {
        let sel = objc2::sel!(setShouldMonitorBackgroundEvents:);
        // SAFETY: a BOOL class property of GCController (macOS 11.3); older systems do not have it and are not
        // asked.
        unsafe {
            let has: bool = msg_send![class!(GCController), respondsToSelector: sel];
            if has {
                let _: () = msg_send![class!(GCController), setShouldMonitorBackgroundEvents: true];
            }
        }
    });
    // SAFETY: GameController class methods and NSArray access on the main thread.
    let (all, current): (Vec<Obj>, Option<Obj>) = unsafe {
        let list: Obj = msg_send![class!(GCController), controllers];
        let n: usize = msg_send![&*list, count];
        let all = (0..n).map(|i| msg_send![&*list, objectAtIndex: i]).collect();
        (all, msg_send![class!(GCController), current])
    };
    let mut v: Vec<(Obj, Obj)> = all.into_iter().filter_map(|c| get(&c, "extendedGamepad").map(|g| (c, g))).collect();
    if let Some(cur) = current {
        v.sort_by_key(|(c, _)| !std::ptr::eq(&**c, &*cur));
    }
    v
}

/// The pad that plays, as gamepad.rs reads one; none with no controller connected (the background: `controllers`).
pub fn state() -> Option<Pad> {
    let pads = controllers();
    let names: Vec<String> = pads.iter().map(|(c, _)| name(c)).collect();
    SEEN.with_borrow_mut(|seen| {
        if *seen != names {
            for n in names.iter().filter(|n| !seen.contains(n)) {
                log::info!("gamepad (GameController) connected: {n}");
            }
            for n in seen.iter().filter(|n| !names.contains(n)) {
                log::info!("gamepad (GameController) gone: {n}");
            }
            *seen = names;
        }
    });
    let (_, pad) = pads.first()?;
    let mut buttons: Vec<u8> =
        BUTTONS.iter().filter(|(p, _)| get(pad, p).is_some_and(|b| pressed(&b))).map(|(_, n)| *n).collect();
    if let Some(d) = get(pad, "dpad") {
        buttons.extend(DPAD.iter().filter(|(p, _)| get(&d, p).is_some_and(|b| pressed(&b))).map(|(_, n)| *n));
    }
    // A trigger held at any value above 0, as FUN_10005a40's XInput branch tests the trigger byte against 0.
    let trigger = |p: &str| get(pad, p).map_or(0.0, |b| value(&b)).clamp(0.0, 1.0);
    let (lt, rt) = (trigger("leftTrigger"), trigger("rightTrigger"));
    buttons.extend([(lt, 9), (rt, 12)].into_iter().filter(|(v, _)| *v > 0.0).map(|(_, n)| n));
    buttons.sort_unstable();
    // GameController's sticks are up positive, as XInput's.
    let stick = |p: &str| {
        get(pad, p)
            .map_or([0.0; 2], |s| ["xAxis", "yAxis"].map(|a| get(&s, a).map_or(0.0, |x| value(&x)).clamp(-1.0, 1.0)))
    };
    let ([lx, ly], [rx, ry]) = (stick("leftThumbstick"), stick("rightThumbstick"));
    Some(Pad { buttons, axes: [lx, ly, rx, ry, lt, rt], di: None })
}

/// An NSError's text.
fn error(e: *mut AnyObject) -> String {
    // SAFETY: nil, or the NSError a failed call just wrote.
    unsafe { e.as_ref() }.and_then(|e| get(e, "localizedDescription")).map_or_else(|| "failed".into(), |s| text(&s))
}

fn text(s: &AnyObject) -> String {
    // SAFETY: an NSString.
    let utf8: *const std::ffi::c_char = unsafe { msg_send![s, UTF8String] };
    if utf8.is_null() {
        return String::new();
    }
    // SAFETY: UTF8String is NUL-terminated and lives as long as `s`.
    unsafe { std::ffi::CStr::from_ptr(utf8) }.to_string_lossy().into_owned()
}

/// The controller's haptic engine, asked to start (the start completes on Core Haptics' thread; the frame does not
/// wait for it), and the pattern of one continuous event at full intensity that lasts until its player stops.
fn open(controller: Obj, played: bool) -> Result<Haptics, String> {
    let haptics = get(&controller, "haptics").ok_or("the controller has no haptics")?;
    let mut err: *mut AnyObject = std::ptr::null_mut();
    let state = Arc::new(AtomicU8::new(STARTING));
    // SAFETY: GCDeviceHaptics and Core Haptics calls with the argument types their headers give, on the main
    // thread; each `error:` is an NSError** that is written only on failure. The engine copies each block; the
    // blocks only store to `state` (and log), as they run on another thread.
    unsafe {
        let engine: Option<Obj> = msg_send![&*haptics, createEngineWithLocality: GCHapticsLocalityDefault];
        let engine = engine.ok_or("no haptic engine")?;
        let (s, r) = (state.clone(), state.clone());
        // Only from STARTING or RUNNING: a failed start stays FAILED (RETRY), not taken for a stop.
        let to_stale = |a: &AtomicU8| {
            let cas = |from| a.compare_exchange(from, STALE, Ordering::AcqRel, Ordering::Acquire);
            let _ = cas(STARTING).or_else(|_| cas(RUNNING));
        };
        let stopped = block2::RcBlock::new(move |reason: isize| {
            log::debug!("gamepad (GameController) rumble: the engine stopped (reason {reason})");
            to_stale(&s);
        });
        let reset = block2::RcBlock::new(move || {
            log::debug!("gamepad (GameController) rumble: the haptic server reset");
            to_stale(&r);
        });
        let _: () = msg_send![&*engine, setStoppedHandler: &*stopped];
        let _: () = msg_send![&*engine, setResetHandler: &*reset];
        let st = state.clone();
        // Only from STARTING: a stop or reset that came first stays.
        let started = block2::RcBlock::new(move |e: *mut AnyObject| {
            let to = if e.is_null() { RUNNING } else { FAILED };
            if to == FAILED {
                log::debug!("gamepad (GameController) rumble: the engine did not start ({})", error(e));
            }
            let _ = st.compare_exchange(STARTING, to, Ordering::AcqRel, Ordering::Acquire);
        });
        let _: () = msg_send![&*engine, startWithCompletionHandler: &*started];
        let alloc: objc2::rc::Allocated<AnyObject> = msg_send![class!(CHHapticEventParameter), alloc];
        let full: Obj = msg_send![alloc, initWithParameterID: CHHapticEventParameterIDHapticIntensity, value: 1.0f32];
        let params: Obj = msg_send![class!(NSArray), arrayWithObject: &*full];
        let alloc: objc2::rc::Allocated<AnyObject> = msg_send![class!(CHHapticEvent), alloc];
        let event: Obj = msg_send![
            alloc,
            initWithEventType: CHHapticEventTypeHapticContinuous,
            parameters: &*params,
            relativeTime: 0.0f64,
            duration: GCHapticDurationInfinite as f64,
        ];
        let events: Obj = msg_send![class!(NSArray), arrayWithObject: &*event];
        let none: Obj = msg_send![class!(NSArray), array];
        let alloc: objc2::rc::Allocated<AnyObject> = msg_send![class!(CHHapticPattern), alloc];
        let pattern: Option<Obj> = msg_send![alloc, initWithEvents: &*events, parameters: &*none, error: &mut err];
        let pattern = pattern.ok_or_else(|| error(err))?;
        Ok(Haptics {
            controller,
            engine,
            state,
            asked: Instant::now(),
            pattern,
            player: None,
            level: 0,
            played,
            own: false,
        })
    }
}

/// The event lasts until its player is stopped, so a Haptics let go (another pad plays now, a call failed after the
/// player started, a stopped or timed-out engine) stops it first: else that pad could go on buzzing with nothing
/// left to stop it. The engine is stopped too, rather than only released (its stoppedHandler is not called for a
/// stop the client asks for, CHHapticEngine.h).
impl Drop for Haptics {
    fn drop(&mut self) {
        // The player always when there is one, as `level` is not yet set when a call fails after the start. A
        // stopped player's error is logged.
        if let Some(player) = &self.player {
            let mut err: *mut AnyObject = std::ptr::null_mut();
            // SAFETY: CHHapticPatternPlayer's stopAtTime:error:, as `set` calls it; a failure (the controller gone)
            // is only logged.
            let ok: bool = unsafe { msg_send![&**player, stopAtTime: 0.0f64, error: &mut err] };
            if !ok {
                log::debug!("gamepad (GameController) rumble stop: {}", error(err));
            }
        }
        let none: Option<&block2::Block<dyn Fn(*mut AnyObject)>> = None;
        // SAFETY: CHHapticEngine's stopWithCompletionHandler:, whose handler is nullable (CHHapticEngine.h:269).
        let _: () = unsafe { msg_send![&*self.engine, stopWithCompletionHandler: none] };
    }
}

impl Haptics {
    /// The player at `level`, made first if the engine has none yet: started from 0, stopped at 0, and its
    /// intensity set in between. Called only while the engine runs.
    fn set(&mut self, level: u16) -> Result<(), String> {
        let mut err: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: CHHapticEngine and CHHapticPatternPlayer calls with the argument types their headers give; time 0
        // is "now".
        unsafe {
            if self.player.is_none() {
                let p: Option<Obj> = msg_send![&*self.engine, createPlayerWithPattern: &*self.pattern, error: &mut err];
                self.player = Some(p.ok_or_else(|| error(err))?);
            }
            let player = self.player.as_deref().unwrap_or_else(|| unreachable!());
            if level == 0 {
                let ok: bool = msg_send![player, stopAtTime: 0.0f64, error: &mut err];
                return if ok { Ok(()) } else { Err(error(err)) };
            }
            if self.level == 0 {
                let ok: bool = msg_send![player, startAtTime: 0.0f64, error: &mut err];
                if !ok {
                    return Err(error(err));
                }
            }
            let alloc: objc2::rc::Allocated<AnyObject> = msg_send![class!(CHHapticDynamicParameter), alloc];
            let gain: Obj = msg_send![
                alloc,
                initWithParameterID: CHHapticDynamicParameterIDHapticIntensityControl,
                value: level as f32 / u16::MAX as f32,
                relativeTime: 0.0f64,
            ];
            let gains: Obj = msg_send![class!(NSArray), arrayWithObject: &*gain];
            let ok: bool = msg_send![player, sendParameters: &*gains, atTime: 0.0f64, error: &mut err];
            if ok { Ok(()) } else { Err(error(err)) }
        }
    }
}

/// Both motors at `level` (XInputSetState's scale, 0 off), on the framework's pad that plays (`controllers`: the
/// one last used). With two pads connected that can be another than gilrs's chosen one (padguid): a GCController
/// shows no USB ids, so the two lists cannot be paired.
///
/// The engine starts without the frame waiting for it; until it runs a level is not applied, and the next call (a
/// held level repeats every fifth tick) applies it. So that a short pulse is not lost to a start, `warm` keeps an
/// engine ready once one has been made in the session; the session's first pulse can still be shorter than the
/// start and go unfelt. A controller without haptics, or whose engine fails to start or fails before it has played,
/// or whose start has not completed within START_LIMIT, is left alone for RETRY (logged once a controller). An
/// engine the system stopped or reset (STALE), or that fails after it has played, is let go and made again for that
/// controller REBUILD_WAIT later; the new one keeps the old one's `played`.
///
/// The level holds until the next call, as an XInput pad's motors hold what XInputSetState last set (retail's
/// FUN_10007ae0 sets them every fifth tick through FUN_10008ed0): if the frames stop (a stall), the pad goes on at
/// that level until they come again. Ours, not checked against retail: whether retail stops its motors on a stall.
pub fn rumble(level: u16) {
    HAPTICS.with_borrow_mut(|h| {
        let now = Instant::now();
        settle(h, now);
        if level == 0 && h.as_ref().is_none_or(|h| h.level == 0) {
            return;
        }
        // Asked on every call with a level: `Rumble::frame` repeats a held level, and the pad that plays can change
        // under it.
        if level != 0 && (!ready(h, now) || h.as_ref().is_some_and(|h| h.level == level)) {
            return;
        }
        let Some(s) = h else { return };
        if s.state.load(Ordering::Acquire) != RUNNING {
            // Still starting: the next call applies the level.
            return;
        }
        match s.set(level) {
            Ok(()) => {
                s.level = level;
                s.played |= level != 0;
                s.own |= level != 0;
            }
            Err(e) => {
                if s.played {
                    // Most likely stopped by the system before its stoppedHandler marked it: the same wait as STALE.
                    // The standing goes on only if this engine itself played, so failures in a row end in RETRY.
                    log::debug!("gamepad (GameController) rumble: {e}");
                    REBUILD.set(Some((s.controller.clone(), now + REBUILD_WAIT, s.own)));
                } else {
                    refuse(&s.controller, &e, now);
                }
                *h = None;
            }
        }
    });
}

/// The rumble is on, the window has the focus, and nothing plays (gamepad.rs, at each of `Rumble::frame`'s level-0
/// calls; not in the background, where the system may stop every engine and one would be made each second): once
/// an engine has been made in this session, one is kept ready for the pad that plays, so that a pulse after a stop
/// (the app back from the background), a new pad, or a refusal's RETRY does not wait for a start. Before the
/// session's first rumble the framework is not asked anything here.
pub fn warm() {
    if !USED.get() {
        return;
    }
    HAPTICS.with_borrow_mut(|h| {
        let now = Instant::now();
        settle(h, now);
        ready(h, now);
    });
}

/// Lets go of an engine the system stopped or reset (its controller to be made another REBUILD_WAIT later), or
/// whose start failed or has not completed within START_LIMIT (its controller refused for RETRY, or REBUILD_WAIT
/// for an engine made again after one that had played).
fn settle(h: &mut Option<Haptics>, now: Instant) {
    let state = h.as_ref().map(|h| match h.state.load(Ordering::Acquire) {
        STARTING if now.duration_since(h.asked) >= START_LIMIT => FAILED,
        st => st,
    });
    match state {
        Some(STALE) => {
            // Its players are dead: let it go (stopped on drop; a failure there is logged) and make another later.
            if let Some(old) = h.take() {
                REBUILD.set(Some((old.controller.clone(), now + REBUILD_WAIT, old.played)));
            }
        }
        Some(FAILED) => {
            if let Some(old) = h.take() {
                let why = match old.state.load(Ordering::Acquire) {
                    STARTING => "the engine's start did not complete",
                    _ => "the engine did not start",
                };
                if old.played {
                    // Made again for a controller whose engine had played: one more try REBUILD_WAIT later, as
                    // after a stop, without that standing, so a start that keeps failing is refused next time.
                    log::debug!("gamepad (GameController) rumble: {why}");
                    REBUILD.set(Some((old.controller.clone(), now + REBUILD_WAIT, false)));
                } else {
                    refuse(&old.controller, why, now);
                }
            }
        }
        _ => {}
    }
}

/// An engine for the pad that plays: the one there, else one made now (it starts without waiting), unless the
/// controller is refused or waiting after a stop. False with no pad, or none to be made yet.
fn ready(h: &mut Option<Haptics>, now: Instant) -> bool {
    let pad = controllers().into_iter().next().map(|(c, _)| c);
    if h.as_ref().is_some_and(|h| pad.as_ref().is_none_or(|c| !same(c, &h.controller))) {
        // Another pad plays now: the old one's engine goes with it (its player stopped on drop).
        *h = None;
    }
    let Some(c) = pad else { return false };
    if h.is_some() {
        return true;
    }
    if REFUSED.with_borrow(|r| r.as_ref().is_some_and(|(r, until)| same(r, &c) && now < *until)) {
        return false;
    }
    // A wait after a stop is that controller's; for another the record goes.
    let rebuilt = REBUILD.with_borrow_mut(|r| match r {
        Some((rc, until, _)) if same(rc, &c) && now < *until => None,
        Some((rc, _, played)) if same(rc, &c) => {
            let played = *played;
            *r = None;
            Some(Some(played))
        }
        _ => {
            *r = None;
            Some(None)
        }
    });
    let Some(again) = rebuilt else { return false };
    match open(c.clone(), again.unwrap_or(false)) {
        Ok(made) => {
            USED.set(true);
            if again.is_some() {
                log::debug!("gamepad (GameController) rumble: {} (engine made again)", name(&c));
            } else {
                log::info!("gamepad (GameController) rumble: {}", name(&c));
            }
            *h = Some(made);
            true
        }
        Err(e) => {
            refuse(&c, &e, now);
            false
        }
    }
}

/// The client closes (`App::exiting`): the rumble stops, and nothing of the framework's is left in this thread's
/// locals, whose destructors would otherwise call into Core Haptics from inside `exit()` (AppKit's terminate ends
/// the process there, after `exiting`).
pub fn shutdown() {
    rumble(0);
    HAPTICS.take();
    REFUSED.take();
    REBUILD.take();
    USED.set(false);
}

fn same(a: &AnyObject, b: &AnyObject) -> bool {
    std::ptr::eq(a, b)
}

/// `c` gave no rumble: left alone for RETRY, logged the first time for this controller. The controller is held,
/// so another cannot take its address while it is refused.
fn refuse(c: &Obj, e: &str, now: Instant) {
    REFUSED.with_borrow_mut(|r| {
        if r.as_ref().is_some_and(|(r, _)| same(r, c)) {
            log::debug!("gamepad (GameController) {}: no rumble ({e})", name(c));
        } else {
            log::info!("gamepad (GameController) {}: no rumble ({e}); asked again every {}s", name(c), RETRY.as_secs());
        }
        *r = Some((c.clone(), now + RETRY));
    });
}
