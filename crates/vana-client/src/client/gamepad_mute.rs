//! macOS (not retail): finds the pads gilrs lists but cannot read, so gamepad.rs can read them through the
//! GameController framework (gamepad_gc.rs) and leave every other pad with gilrs. gilrs reads a pad's HID elements.
//! A DualSense on Bluetooth, once something has asked for its extended mode (macOS's own controller support is the
//! likely asker; not traced), stops sending the report that holds its sticks and buttons (0x01) and sends report
//! 0x31 only, whose one element is a vendor-defined blob: gilrs has the pad and never an input from it. (Seen with a
//! DualSense Edge on macOS 27: 131 reports a second, all 0x31.)
//!
//! A second IOHIDManager on a thread of its own listens to the same game controllers gilrs matches, without seizing
//! them, and counts each one's input reports by kind: a report whose id has an input element on a standard usage page
//! is one gilrs can read, and a report with vendor-defined elements only is not. A pad is mute while it sends many of
//! the second kind and none of the first. A pad that sends nothing (idle) is not mute.

use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFRunLoop, CFString, CFType, kCFRunLoopDefaultMode,
};
use objc2_io_kit::{
    IOHIDDevice, IOHIDElement, IOHIDElementType, IOHIDManager, IOHIDReportType, IOReturn, kHIDPage_GenericDesktop,
    kHIDUsage_GD_GamePad, kHIDUsage_GD_Joystick, kHIDUsage_GD_MultiAxisController, kIOHIDDeviceUsageKey,
    kIOHIDDeviceUsagePageKey, kIOHIDOptionsTypeNone, kIOHIDProductIDKey, kIOHIDVendorIDKey, kIOReturnSuccess,
};
use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

/// The reports of one window decide; the pad's state holds until a later window says otherwise.
const WINDOW: Duration = Duration::from_secs(1);
/// Unreadable reports in a window that make a pad mute. A pad in that mode streams (the DualSense above 100 a
/// second); a readable pad's odd vendor report (a battery level) between presses stays far under this.
const MANY: u32 = 30;
/// The first vendor-defined usage page.
const VENDOR_PAGE: u32 = 0xff00;

/// One pad's reports, a window at a time.
#[derive(Default)]
struct Count {
    start: Option<Instant>,
    readable: u32,
    unreadable: u32,
    mute: bool,
}

impl Count {
    /// A report arrived: `readable` when gilrs has an element in it.
    fn report(&mut self, readable: bool, now: Instant) {
        let start = *self.start.get_or_insert(now);
        if now.duration_since(start) >= WINDOW {
            if self.readable > 0 {
                self.mute = false;
            } else if self.unreadable >= MANY {
                self.mute = true;
            }
            (self.start, self.readable, self.unreadable) = (Some(now), 0, 0);
        }
        if readable {
            // One readable report is enough: the pad plays through gilrs again at once.
            self.readable += 1;
            self.mute = false;
        } else {
            self.unreadable += 1;
        }
    }
}

struct Device {
    ids: (u16, u16),
    /// Whether a report id has a readable element, once looked up.
    readable: HashMap<u32, bool>,
    count: Count,
}

/// The pads that have sent a report, by IOHIDDevice address (the callbacks' sender).
static DEVICES: Mutex<Option<HashMap<usize, Device>>> = Mutex::new(None);
static START: Once = Once::new();

/// Starts the listener (once). Nothing is read from the pads before this.
pub fn watch() {
    START.call_once(|| {
        let spawned = std::thread::Builder::new().name("gamepad-mute".into()).spawn(|| {
            let manager = IOHIDManager::new(None, kIOHIDOptionsTypeNone);
            // gilrs's matching: the game controllers only, so no keyboard is opened (that would ask for Input
            // Monitoring).
            let matchers = CFArray::from_retained_objects(&[
                matcher(kHIDUsage_GD_Joystick),
                matcher(kHIDUsage_GD_GamePad),
                matcher(kHIDUsage_GD_MultiAxisController),
            ]);
            // SAFETY: an array of matching dictionaries, as IOHIDManagerSetDeviceMatchingMultiple takes.
            unsafe { manager.set_device_matching_multiple(Some(matchers.as_opaque())) };
            // A failure here may be one device's (one another program holds exclusively), so the listener goes on
            // and counts whatever reports the manager does deliver (not checked which those are after a failure).
            let opened = manager.open(kIOHIDOptionsTypeNone);
            if opened != kIOReturnSuccess {
                log::warn!("gamepad: the HID report listener's open returned {opened:#x}; listening to what opened");
            }
            let (Some(rl), Some(mode)) = (CFRunLoop::current(), (unsafe { kCFRunLoopDefaultMode })) else {
                return;
            };
            // SAFETY: this thread's run loop, run below; the callbacks take no context and outlive nothing.
            unsafe {
                manager.schedule_with_run_loop(&rl, mode);
                manager.register_input_report_callback(Some(report_cb), std::ptr::null_mut());
                manager.register_device_removal_callback(Some(removal_cb), std::ptr::null_mut());
            }
            CFRunLoop::run();
        });
        if let Err(e) = spawned {
            log::warn!("gamepad: the HID report listener did not start: {e}");
        }
    });
}

/// A pad with these USB ids sends only reports gilrs cannot read. Keyed by the ids alone (gilrs-core 0.6's macOS pad
/// shows its ids and a UUID made from them and the version, not its HID device or location), so a second pad of the
/// same model counts as mute while one of them is.
pub fn mute(vendor: u16, product: u16) -> bool {
    let devices = DEVICES.lock().unwrap_or_else(|e| e.into_inner());
    devices.as_ref().is_some_and(|d| d.values().any(|d| d.ids == (vendor, product) && d.count.mute))
}

fn matcher(usage: u32) -> CFRetained<CFDictionary<CFString, CFNumber>> {
    let key = |k: &'static CStr| CFString::from_static_str(k.to_str().unwrap_or_default());
    let (page_key, usage_key) = (key(kIOHIDDeviceUsagePageKey), key(kIOHIDDeviceUsageKey));
    let (page, usage) = (CFNumber::new_i32(kHIDPage_GenericDesktop as i32), CFNumber::new_i32(usage as i32));
    CFDictionary::from_slices(&[&*page_key, &*usage_key], &[&*page, &*usage])
}

fn number(device: &IOHIDDevice, key: &'static CStr) -> u16 {
    let key = CFString::from_static_str(key.to_str().unwrap_or_default());
    let value: Option<CFRetained<CFType>> = device.property(&key);
    value.and_then(|v| v.downcast::<CFNumber>().ok()).and_then(|n| n.as_i32()).unwrap_or(0) as u16
}

/// The report has an input element on a standard usage page: one gilrs may read.
fn readable(device: &IOHIDDevice, report: u32) -> bool {
    // SAFETY: no matching dictionary; IOHIDDeviceCopyMatchingElements returns an array of IOHIDElement.
    let Some(elements) = (unsafe { device.matching_elements(None, kIOHIDOptionsTypeNone) }) else {
        return false;
    };
    let elements = unsafe { elements.cast_unchecked::<IOHIDElement>() };
    elements.into_iter().any(|e| {
        let input = matches!(
            e.r#type(),
            IOHIDElementType::Input_Misc | IOHIDElementType::Input_Button | IOHIDElementType::Input_Axis
        );
        input && e.report_id() == report && e.usage_page() < VENDOR_PAGE
    })
}

unsafe extern "C-unwind" fn report_cb(
    _context: *mut c_void,
    _result: IOReturn,
    sender: *mut c_void,
    _kind: IOHIDReportType,
    report: u32,
    _data: NonNull<u8>,
    _len: isize,
) {
    // SAFETY: the sender of a manager's report callback is the IOHIDDevice, alive for the call.
    let Some(device) = (unsafe { sender.cast::<IOHIDDevice>().as_ref() }) else {
        return;
    };
    let mut devices = DEVICES.lock().unwrap_or_else(|e| e.into_inner());
    let d = devices.get_or_insert_default().entry(sender as usize).or_insert_with(|| Device {
        ids: (number(device, kIOHIDVendorIDKey), number(device, kIOHIDProductIDKey)),
        readable: HashMap::new(),
        count: Count::default(),
    });
    let readable = *d.readable.entry(report).or_insert_with(|| readable(device, report));
    let was = d.count.mute;
    d.count.report(readable, Instant::now());
    if d.count.mute != was {
        let (v, p) = d.ids;
        match was {
            false => log::info!("gamepad {v:04x}:{p:04x} sends only report {report:#04x}, which gilrs cannot read"),
            true => log::info!("gamepad {v:04x}:{p:04x} sends reports gilrs can read again"),
        }
    }
}

unsafe extern "C-unwind" fn removal_cb(
    _context: *mut c_void,
    _result: IOReturn,
    _sender: *mut c_void,
    device: NonNull<IOHIDDevice>,
) {
    let mut devices = DEVICES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(d) = devices.as_mut() {
        d.remove(&(device.as_ptr() as usize));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` reports spread over `secs` from `t`, then the time after them.
    fn feed(c: &mut Count, readable: bool, n: u32, t: Instant, secs: f32) -> Instant {
        for i in 0..n {
            c.report(readable, t + Duration::from_secs_f32(secs * i as f32 / n as f32));
        }
        t + Duration::from_secs_f32(secs)
    }

    /// A pad streaming unreadable reports is mute once a window of them has closed; a readable report ends it at
    /// once, and it comes back only after a whole window without one.
    #[test]
    fn streaming_unreadable_reports_is_mute() {
        let mut c = Count::default();
        let t = feed(&mut c, false, 130, Instant::now(), 1.0);
        assert!(!c.mute, "not before the first window closes");
        let t = feed(&mut c, false, 130, t, 1.0);
        assert!(c.mute);
        c.report(true, t);
        assert!(!c.mute);
        // The rest of that window has a readable report in it: still not mute when it closes.
        let t = feed(&mut c, false, 130, t, 1.0);
        let t = feed(&mut c, false, 10, t, 0.05);
        assert!(!c.mute);
        feed(&mut c, false, 260, t, 2.0);
        assert!(c.mute);
    }

    /// A pad gilrs reads never turns mute: not idle, not streaming readable reports, and not with the odd vendor
    /// report (a battery level) among them or between presses.
    #[test]
    fn readable_pads_are_never_mute() {
        let mut c = Count::default();
        let mut t = Instant::now();
        for _ in 0..5 {
            t = feed(&mut c, true, 250, t, 1.0);
            c.report(false, t);
            assert!(!c.mute);
        }
        // Idle but for a vendor report every 100 ms: under MANY in any window.
        let mut c = Count::default();
        feed(&mut c, false, 100, Instant::now(), 10.0);
        assert!(!c.mute);
    }
}
