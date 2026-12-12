//! Apple's GameController framework as gamepad.rs's fallback on macOS (not retail), used for a pad gilrs lists but
//! cannot read (gamepad_mute.rs): a DualSense on Bluetooth in its extended mode, whose one vendor-defined report the
//! framework decodes. It fills the same `Pad` the SDL and XInput backends fill (XInput's button numbers, the sticks
//! up positive), and everything after it (padsin, retail's pad word) is unchanged. Nothing here runs until
//! gamepad.rs first asks for a pad, so a client whose pads gilrs reads never talks to the framework.
//!
//! The framework finds the controllers and keeps their state current on the main thread's run loop, which is where
//! the client polls; a poll reads the `extendedGamepad` profile of the pad that plays, which is the one last used
//! (`GCController.current`), else the first with that profile. The Home button is the system's and is not read.
//! Rumble is not wired.

use super::gamepad::Pad;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::cell::RefCell;

#[link(name = "GameController", kind = "framework")]
unsafe extern "C" {}

type Obj = Retained<AnyObject>;

thread_local! {
    /// The pads' names at the last poll, to log the ones that come and go.
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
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
    let text = |o: Option<Obj>| {
        o.map(|s| {
            // SAFETY: an NSString.
            let utf8: *const std::ffi::c_char = unsafe { msg_send![&*s, UTF8String] };
            if utf8.is_null() {
                String::new()
            } else {
                // SAFETY: UTF8String is NUL-terminated and lives as long as `s`.
                unsafe { std::ffi::CStr::from_ptr(utf8) }.to_string_lossy().into_owned()
            }
        })
        .filter(|s| !s.is_empty())
    };
    text(get(controller, "vendorName"))
        .or_else(|| text(get(controller, "productCategory")))
        .unwrap_or_else(|| "Controller".into())
}

/// The connected controllers that have the extended profile (two sticks, four face buttons, shoulders, triggers),
/// the one that plays first.
fn controllers() -> Vec<(Obj, Obj)> {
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

/// The pad that plays, as gamepad.rs reads one; none with no controller connected. `background`: the pads are
/// read while another program has the focus too (config gamepad_background); the framework's default is not to.
pub fn state(background: bool) -> Option<Pad> {
    let sel = objc2::sel!(setShouldMonitorBackgroundEvents:);
    // SAFETY: a BOOL class property of GCController (macOS 11.3); older systems do not have it and are not asked.
    unsafe {
        let has: bool = msg_send![class!(GCController), respondsToSelector: sel];
        if has {
            let _: () = msg_send![class!(GCController), setShouldMonitorBackgroundEvents: background];
        }
    }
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
