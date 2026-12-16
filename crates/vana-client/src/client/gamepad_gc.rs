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
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
}

/// How long a refused controller is left alone before its haptics are asked for again (a pad just connected may
/// not have its haptics yet).
const RETRY: Duration = Duration::from_secs(10);

/// A controller's haptic engine (a CHHapticEngine) and the player of the one endless event on it, with the level
/// the player plays at (0: stopped).
struct Haptics {
    controller: Obj,
    /// Held while its player is in use.
    _engine: Obj,
    player: Obj,
    level: u16,
    /// The player has played at a level above 0: a failure after that is the engine's (made again at the next
    /// level), not the controller's.
    played: bool,
    /// Set by the engine's stoppedHandler or resetHandler (on a thread of Core Haptics'): the system stopped the
    /// engine (the app in the background, an audio interruption) or reset its server, after which its players are
    /// dead. The next `rumble` lets this one go and makes another.
    stale: Arc<AtomicBool>,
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

/// The controller's haptic engine, started, and a player of one continuous event at full intensity that lasts
/// until it is stopped.
fn open(controller: &AnyObject, stale: &Arc<AtomicBool>) -> Result<(Obj, Obj), String> {
    let haptics = get(controller, "haptics").ok_or("the controller has no haptics")?;
    let mut err: *mut AnyObject = std::ptr::null_mut();
    // SAFETY: GCDeviceHaptics and Core Haptics calls with the argument types their headers give, on the main
    // thread; each `error:` is an NSError** that is written only on failure.
    unsafe {
        let engine: Option<Obj> = msg_send![&*haptics, createEngineWithLocality: GCHapticsLocalityDefault];
        let engine = engine.ok_or("no haptic engine")?;
        // The handlers come on a thread of Core Haptics' (CHHapticEngine.h), so they only mark the engine stale.
        // The engine copies each block.
        let (s, r) = (stale.clone(), stale.clone());
        let stopped = block2::RcBlock::new(move |reason: isize| {
            log::debug!("gamepad (GameController) rumble: the engine stopped (reason {reason})");
            s.store(true, Ordering::Relaxed);
        });
        let reset = block2::RcBlock::new(move || {
            log::debug!("gamepad (GameController) rumble: the haptic server reset");
            r.store(true, Ordering::Relaxed);
        });
        let _: () = msg_send![&*engine, setStoppedHandler: &*stopped];
        let _: () = msg_send![&*engine, setResetHandler: &*reset];
        let ok: bool = msg_send![&*engine, startAndReturnError: &mut err];
        if !ok {
            return Err(error(err));
        }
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
        let player: Option<Obj> = msg_send![&*engine, createPlayerWithPattern: &*pattern, error: &mut err];
        Ok((engine, player.ok_or_else(|| error(err))?))
    }
}

/// The event lasts until its player is stopped, so a Haptics let go (another pad plays now, or a call failed after
/// the player started) stops it first: else that pad could go on buzzing with nothing left to stop it.
impl Drop for Haptics {
    fn drop(&mut self) {
        // Always, as `level` is not yet set when a call fails after the start. A stopped player's error is logged.
        let mut err: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: CHHapticPatternPlayer's stopAtTime:error:, as `set` calls it; a failure (the controller gone) is
        // only logged.
        let ok: bool = unsafe { msg_send![&*self.player, stopAtTime: 0.0f64, error: &mut err] };
        if !ok {
            log::debug!("gamepad (GameController) rumble stop: {}", error(err));
        }
    }
}

impl Haptics {
    /// The player at `level`: started from 0, stopped at 0, and its intensity set in between.
    fn set(&mut self, level: u16) -> Result<(), String> {
        let mut err: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: CHHapticPatternPlayer calls with the argument types its header gives; time 0 is "now".
        unsafe {
            if level == 0 {
                let ok: bool = msg_send![&*self.player, stopAtTime: 0.0f64, error: &mut err];
                return if ok { Ok(()) } else { Err(error(err)) };
            }
            if self.level == 0 {
                let ok: bool = msg_send![&*self.player, startAtTime: 0.0f64, error: &mut err];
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
            let ok: bool = msg_send![&*self.player, sendParameters: &*gains, atTime: 0.0f64, error: &mut err];
            if ok { Ok(()) } else { Err(error(err)) }
        }
    }
}

/// Both motors at `level` (XInputSetState's scale, 0 off), on the framework's pad that plays (`controllers`: the
/// one last used). With two pads connected that can be another than gilrs's chosen one (padguid): a GCController
/// shows no USB ids, so the two lists cannot be paired. A controller without haptics, or whose engine fails before
/// it has played, is left alone for RETRY (logged once a controller); an engine that fails after it has played (the
/// system stops one when its controller goes) is made again at the next level. An engine the system stopped or reset
/// (its handlers mark it `stale`) is let go and made again at the next call with a level above 0, a held one too.
///
/// The level holds until the next call, as an XInput pad's motors hold what XInputSetState last set (retail's
/// FUN_10007ae0 sets them every fifth tick through FUN_10008ed0): if the frames stop (a stall), the pad goes on at
/// that level until they come again. Ours, not checked against retail: whether retail stops its motors on a stall.
pub fn rumble(level: u16) {
    HAPTICS.with_borrow_mut(|h| {
        if h.as_ref().is_some_and(|h| h.stale.load(Ordering::Relaxed)) {
            // Its players are dead: let it go (the stop on drop may fail, logged) and make another below.
            *h = None;
        }
        if level == 0 && h.as_ref().is_none_or(|h| h.level == 0) {
            return;
        }
        if level != 0 {
            // Asked on every call: `Rumble::frame` repeats a held level, and the pad that plays can change under it.
            let pad = controllers().into_iter().next().map(|(c, _)| c);
            if h.as_ref().is_some_and(|h| pad.as_ref().is_none_or(|c| !same(c, &h.controller))) {
                // Another pad plays now: the old one's engine goes with it (its player stopped on drop).
                *h = None;
            }
            if h.as_ref().is_some_and(|h| h.level == level) {
                return;
            }
            let Some(c) = pad else { return };
            if h.is_none() {
                let now = Instant::now();
                if REFUSED.with_borrow(|r| r.as_ref().is_some_and(|(r, until)| same(r, &c) && now < *until)) {
                    return;
                }
                let stale = Arc::new(AtomicBool::new(false));
                match open(&c, &stale) {
                    Ok((engine, player)) => {
                        log::info!("gamepad (GameController) rumble: {}", name(&c));
                        *h = Some(Haptics { controller: c, _engine: engine, player, level: 0, played: false, stale });
                    }
                    Err(e) => return refuse(&c, &e, now),
                }
            }
        }
        let Some(s) = h else { return };
        match s.set(level) {
            Ok(()) => {
                s.level = level;
                s.played |= level != 0;
            }
            Err(e) => {
                if s.played {
                    log::debug!("gamepad (GameController) rumble: {e}");
                } else {
                    refuse(&s.controller, &e, Instant::now());
                }
                *h = None;
            }
        }
    });
}

/// The client closes (`App::exiting`): the rumble stops, and nothing of the framework's is left in this thread's
/// locals, whose destructors would otherwise call into Core Haptics from inside `exit()` (AppKit's terminate ends
/// the process there, after `exiting`).
pub fn shutdown() {
    rumble(0);
    HAPTICS.take();
    REFUSED.take();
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
