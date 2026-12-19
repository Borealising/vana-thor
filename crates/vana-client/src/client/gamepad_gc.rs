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
    /// The controller whose engines have been lost in a row since its last play, and when another may be made.
    static LOSSES: RefCell<Option<Loss>> = const { RefCell::new(None) };
    /// The controller that has played a level in this session: the one `warm` keeps an engine ready for.
    static PLAYED: RefCell<Option<Obj>> = const { RefCell::new(None) };
    /// The window had the focus at the last frame (`focus`).
    static FOCUSED: Cell<bool> = const { Cell::new(true) };
}

/// A start whose completion has not come by then is taken for a failed one (the controller gone mid-start, the
/// haptic server hung), so the controller is not left silent for the session with nothing logged.
const START_LIMIT: Duration = Duration::from_secs(5);
/// The wait before another engine after one lost, doubled for each loss in a row up to `LOSS_MAX`: the system can
/// stop each new engine at once (the app in the background), and `Rumble::frame` repeats a held level every fifth
/// tick, so without it an engine would be made about four times a second.
const LOSS_FIRST: Duration = Duration::from_secs(1);
const LOSS_MAX: Duration = Duration::from_secs(60);
/// The loss in a row that is logged at info (the ones before are routine: a stop for the background, a reconnect).
const LOSS_TOLD: u32 = 3;

/// A controller's engines lost in a row (stopped or reset by the system, a failed or timed-out start, a failed
/// call, no haptics at all), and when another may be made for it. A level played clears it.
struct Loss {
    controller: Obj,
    streak: u32,
    until: Instant,
}

/// The wait after the `streak`-th loss in a row: LOSS_FIRST, doubled each time, at most LOSS_MAX.
fn loss_wait(streak: u32) -> Duration {
    LOSS_FIRST.saturating_mul(1 << streak.saturating_sub(1).min(16)).min(LOSS_MAX)
}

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
    /// A level above 0 is held on this engine or waiting for its start (asked since the last level 0): a system
    /// stop of it is a loss, not the idle engine's pause.
    wanted: bool,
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
fn open(controller: Obj) -> Result<Haptics, String> {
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
        // Only from STARTING or RUNNING: a failed start stays FAILED, not taken for a stop.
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
        Ok(Haptics { controller, engine, state, asked: Instant::now(), pattern, player: None, level: 0, wanted: false })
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
/// held level repeats every fifth tick) applies it. `warm` keeps an engine ready for a controller that has played,
/// so a short pulse after a stop or a reconnect does not wait for a start; a controller's first pulse in the session
/// can be shorter than the start and go unfelt. Every engine lost (`lose`) makes the controller wait before the next
/// one, longer for each loss in a row (`loss_wait`), until a level plays.
///
/// The level holds until the next call, as an XInput pad's motors hold what XInputSetState last set (retail's
/// FUN_10007ae0 sets them every fifth tick through FUN_10008ed0): if the frames stop (a stall), the pad goes on at
/// that level until they come again. Ours, not checked against retail: whether retail stops its motors on a stall.
pub fn rumble(level: u16) {
    HAPTICS.with_borrow_mut(|h| {
        let now = Instant::now();
        settle(h, now);
        if level == 0
            && let Some(s) = h.as_mut()
        {
            // Nothing is held or waiting from here: a system stop of this engine is the idle one's again.
            s.wanted = false;
        }
        if level == 0 && h.as_ref().is_none_or(|h| h.level == 0) {
            return;
        }
        if level != 0 {
            // Asked on every call with a level: `Rumble::frame` repeats a held level, and the pad that plays can
            // change under it.
            let pad = controllers().into_iter().next().map(|(c, _)| c);
            if !ready(h, pad, now) || h.as_ref().is_some_and(|h| h.level == level) {
                return;
            }
        }
        let Some(s) = h else { return };
        s.wanted |= level != 0;
        if s.state.load(Ordering::Acquire) != RUNNING {
            // Still starting: the next call applies the level.
            return;
        }
        match s.set(level) {
            Ok(()) => {
                s.level = level;
                if level != 0 {
                    LOSSES.with_borrow_mut(|l| {
                        if l.as_ref().is_some_and(|l| same(&l.controller, &s.controller)) {
                            *l = None;
                        }
                    });
                    PLAYED.set(Some(s.controller.clone()));
                }
            }
            Err(e) => {
                lose(&s.controller, &e, now);
                *h = None;
            }
        }
    });
}

/// The rumble is on, the window has the focus, and nothing plays (gamepad.rs, at each of `Rumble::frame`'s level-0
/// calls; not in the background, where the system may stop every engine): an engine is kept ready for the pad that
/// plays if it is the controller that has played a level in this session, so that its pulse after a stop (the app
/// back from the background) or a reconnect does not wait for a start. No other controller is asked anything here:
/// a pad that has not rumbled gets no engine before it does.
pub fn warm() {
    // Nothing has played: the framework is not asked anything (not even for its controllers).
    if PLAYED.with_borrow(Option::is_none) {
        return;
    }
    HAPTICS.with_borrow_mut(|h| {
        let now = Instant::now();
        settle(h, now);
        let list = controllers();
        let pad = list.first().map(|(c, _)| c.clone());
        let warm = PLAYED.with_borrow_mut(|p| {
            let Some(played) = p.as_ref() else { return false };
            if pad.as_ref().is_some_and(|c| same(played, c)) {
                return true;
            }
            // The controller that played is gone from the framework's list (a reconnect makes a new GCController):
            // the pad that plays now takes its place if it bears the same name, so that another pad that has not
            // rumbled is not given an engine (two pads of one model are not told apart: the MODLOG's two pads).
            if !list.iter().any(|(c, _)| same(played, c))
                && let Some(c) = &pad
                && name(played) == name(c)
            {
                *p = Some(c.clone());
                return true;
            }
            false
        });
        if warm {
            ready(h, pad, now);
        }
    });
}

/// Lets go of an engine the system stopped or reset, or whose start failed or has not completed within START_LIMIT:
/// each a loss for its controller, but for a stop of an engine no level was asked of (the routine one, as the app
/// goes into the background), which only waits LOSS_FIRST and does not add to the losses in a row.
fn settle(h: &mut Option<Haptics>, now: Instant) {
    let why = h.as_ref().and_then(|h| match h.state.load(Ordering::Acquire) {
        STARTING if now.duration_since(h.asked) >= START_LIMIT => Some("the engine's start did not complete"),
        FAILED => Some("the engine did not start"),
        STALE => Some("the engine was stopped or reset by the system"),
        _ => None,
    });
    if let Some(why) = why
        && let Some(old) = h.take()
    {
        // Stopped on drop (a failure there is logged).
        if !old.wanted && old.state.load(Ordering::Acquire) == STALE {
            pause(&old.controller, why, now);
        } else {
            lose(&old.controller, why, now);
        }
    }
}

/// An engine for `pad`, the pad that plays: the one there, else one made now (it starts without waiting), unless
/// the controller is waiting after a loss. False with no pad, or none to be made yet.
fn ready(h: &mut Option<Haptics>, pad: Option<Obj>, now: Instant) -> bool {
    if h.as_ref().is_some_and(|h| pad.as_ref().is_none_or(|c| !same(c, &h.controller))) {
        // Another pad plays now: the old one's engine goes with it (its player stopped on drop).
        *h = None;
    }
    let Some(c) = pad else { return false };
    if h.is_some() {
        return true;
    }
    if LOSSES.with_borrow(|l| l.as_ref().is_some_and(|l| same(&l.controller, &c) && now < l.until)) {
        return false;
    }
    match open(c.clone()) {
        Ok(made) => {
            log::debug!("gamepad (GameController) rumble: an engine for {}", name(&c));
            *h = Some(made);
            true
        }
        Err(e) => {
            lose(&c, &e, now);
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
    LOSSES.take();
    PLAYED.take();
}

/// The window's focus at each frame (gamepad.rs, macOS): when it comes back, the losses in a row are forgotten, so
/// the engines the system stopped in the background (gamepad_background on) do not make the rumble wait once the
/// player is back. No framework call.
pub fn focus(focused: bool) {
    if !FOCUSED.replace(focused) && focused {
        LOSSES.take();
    }
}

fn same(a: &AnyObject, b: &AnyObject) -> bool {
    std::ptr::eq(a, b)
}

/// An idle engine of `c`'s was stopped by the system: the next waits LOSS_FIRST, so that a system stopping every
/// engine at once still gets at most one a second, and the losses in a row stay as they were.
fn pause(c: &Obj, why: &str, now: Instant) {
    log::debug!("gamepad (GameController) {}: idle rumble engine let go ({why})", name(c));
    LOSSES.with_borrow_mut(|l| {
        let streak = l.as_ref().filter(|l| same(&l.controller, c)).map_or(0, |l| l.streak);
        *l = Some(Loss { controller: c.clone(), streak, until: now + LOSS_FIRST });
    });
}

/// An engine of `c`'s was lost (or none could be made): the next waits `loss_wait` of the losses in a row, the
/// count going on for the same controller until a level plays. Logged at debug, and at info at the LOSS_TOLD-th in a
/// row. The controller is held, so another cannot take its address while the record stands.
fn lose(c: &Obj, why: &str, now: Instant) {
    LOSSES.with_borrow_mut(|l| {
        let streak = l.as_ref().filter(|l| same(&l.controller, c)).map_or(1, |l| l.streak.saturating_add(1));
        let wait = loss_wait(streak);
        if streak == LOSS_TOLD {
            log::info!(
                "gamepad (GameController) {}: no rumble ({why}), {streak} times in a row; trying again after up to {}s",
                name(c),
                LOSS_MAX.as_secs()
            );
        } else {
            log::debug!("gamepad (GameController) {}: rumble lost ({why}); again in {}s", name(c), wait.as_secs());
        }
        *l = Some(Loss { controller: c.clone(), streak, until: now + wait });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The wait after a loss doubles with each in a row from one second, and stays at the cap.
    #[test]
    fn loss_waits_double_to_the_cap() {
        let secs: Vec<u64> = (1..=9).map(|n| loss_wait(n).as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(loss_wait(0), LOSS_FIRST);
        assert_eq!(loss_wait(u32::MAX), LOSS_MAX);
    }
}
