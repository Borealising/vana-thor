## Gamepad: a pad gilrs lists but cannot read on macOS goes to the GameController framework (ours, 2026-12-12)

Nothing here is retail's: retail has no macOS client. It is about the device layer under `client/gamepad.rs`.

- A DualSense Edge (054C:0DF2) on Bluetooth, macOS 27: gilrs lists it ("PS5 Controller") and no button or stick
  ever reads. Checked with an IOHIDManager listener beside the running client: in 4 s the pad sent 525 input
  reports, all report 0x31 (78 bytes), and the only HID element that changed was report 0x31's one element, on
  vendor page 0xFF00 (usage 0x3B). No element of report 0x01 (the sticks, hat and buttons gilrs reads) changed.
- Inferred, not traced: what puts the pad in that mode. The DualSense sends report 0x01 on Bluetooth until its
  extended mode is asked for; macOS's own controller support is the likely asker.
- Ours: `client/gamepad_mute.rs` listens to the game controllers' input reports (the three usages gilrs matches,
  not seized) and calls a pad mute while it sends at least 30 reports a second that have vendor-defined elements
  only and none with an input element on a standard usage page. Only then is Apple's GameController framework
  asked for its pads (`client/gamepad_gc.rs`, the `extendedGamepad` profile of `GCController.current`), and its
  pad plays only while gilrs's chosen pad is mute. A pad gilrs reads, or an idle one, is read through gilrs as
  before (its rumble goes through the framework, below). `gamepad_background` sets the framework's `shouldMonitorBackgroundEvents`.
- Checked on the same pad: the listener called it mute after its second window, and the framework listed it with
  the extended profile. Seen in game on that pad (DualSense Edge, Bluetooth, macOS 27): play through the fallback
  in a 42-minute session, the fallback taking the pad again after a reconnect (2026-12-12), and buttons assigned
  in the Controller window (2026-12-16).
- The rumble on macOS (ours, 2026-12-13): gilrs's macOS backend has no force feedback (its `set_ff_state` is
  empty, and the client logged "force feedback is not supported by device"), so no pad rumbled there, read by
  gilrs or not. `gamepad_gc::rumble` now takes the motors' level for every pad on macOS: the controller's own
  Core Haptics engine (`GCController.haptics`, all actuators), one continuous event of `GCHapticDurationInfinite`
  started and stopped with the level, its intensity (the dynamic intensity control) level / 0xffff. The level
  itself is still `Rumble::frame`'s (FUN_10007ae0, unchanged). Checked on the DualSense Edge on Bluetooth outside
  the client: the engine opened, every start, level and stop call returned without an error, and the pad was felt
  buzzing (the user). Seen in game on the same pad (2026-12-13).
- Not covered: two pads at once. The rumble goes to the framework's pad that plays (the one last used), which can
  be another than gilrs's chosen one (padguid); a GCController shows no USB ids to pair the two by. The mute test
  is keyed by USB ids, so a second pad of the same model counts as mute while one of them is. Not checked: whether
  the framework's first rumble puts a DualSense that gilrs reads into its extended mode; if it does, the listener
  calls it mute and the fallback reads it from then on. Only the DualSense Edge was tried.
