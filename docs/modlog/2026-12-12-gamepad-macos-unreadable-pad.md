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
  before (its rumble goes through the framework, below). The framework's `shouldMonitorBackgroundEvents` is
  turned on before the framework is first asked anything (for a pad or a rumble), so its pads' state stays
  current in the background as gilrs's does, and `poll` applies `gamepad_background` to both. (With it off while
  `gamepad_background` was off, a stick released in the background could read as held on coming back: found in
  review, 2026-12-16; not seen in game.)
- Checked on the same pad: the listener called it mute after its second window, and the framework listed it with
  the extended profile. Seen in game on that pad (DualSense Edge, Bluetooth, macOS 27): play through the fallback
  in a 42-minute session, the fallback taking the pad again after a reconnect (2026-12-12), and buttons assigned
  in the Controller window (2026-12-16).
- The rumble on macOS (ours, 2026-12-13): gilrs's macOS backend has no force feedback (its `set_ff_state` is
  empty, and the client logged "force feedback is not supported by device"), so no pad rumbled there, read by
  gilrs or not. `gamepad_gc::rumble` now takes the motors' level for every pad on macOS: the controller's own
  Core Haptics engine (`GCController.haptics`, its default locality: the handles on most controllers), one
  continuous event of `GCHapticDurationInfinite` started and stopped with the level, its intensity (the dynamic
  intensity control) level / 0xffff. The level itself is still `Rumble::frame`'s (FUN_10007ae0, unchanged).
  Checked on the DualSense Edge on Bluetooth outside the client: the engine opened, every start, level and stop
  call returned without an error, and the pad was felt buzzing (the user). Seen in game on the same pad (2026-12-13).
- The engine starts without the frame waiting (`startWithCompletionHandler:`): until Core Haptics reports it running, a
  level is not applied, and the next call applies it (a held level repeats every fifth tick); the player is made then.
  Once an engine has been made in the session, one is kept ready for the pad that plays while the rumble is on and the
  window has the focus (at the level-0 repeats; not in the background, where the system may stop every engine), so a
  short pulse after a stop, a new pad or a refusal does not wait for a start; before the session's first rumble the
  framework is not asked, so that first pulse can be shorter than the start and go unfelt (not covered). A controller
  without haptics, or whose engine fails to start (or has not finished starting after 5 s) or fails before it has
  played, is asked again after 10 s (logged once for that controller); an engine that fails after it has played is let
  go and made again a second later, as a stopped one is. The engine's `stoppedHandler` and `resetHandler` (called by
  Core Haptics when the system stops the engine, as for the app going into the background or an audio interruption, or
  resets its server, after which the players are dead) mark it stale; it is let go, and another is made a second later
  at a call with a level above 0, a held level too (the system may stop each new engine at once while the app is in the
  background). A failed start stays failed (the handlers mark only a starting or running engine), an engine made again
  after a stop keeps the stopped one's standing for that controller only (if the old one had played, a failure of the
  new one gets one more try a second later before the 10 s refusal), and an engine let go is stopped, not only released.
  (Before the reviews of 2026-12-16: the engine started on the frame, blocking it; a failed start after a stop refused
  the controller for the session; a stopped engine was not found.) Not seen in game: the first rumble since the change,
  the handlers firing, a failed start.
- The rumble holds its level until the next call, as an XInput pad's motors hold what XInputSetState last set
  (retail's FUN_10007ae0 sets them through FUN_10008ed0, the `XInputSetState` that FUN_10008e10 loads): if the
  frames stop (a stall), the pad goes on at that level until they come again. Not checked: what retail's motors
  do in a stall beyond that.
- The event lasts until its player is stopped, so a player let go (another pad plays now, or a call failed after
  its start) is stopped first, and the client closing mid-rumble stops it in `App::exiting`, which winit calls
  both when the window closes and on AppKit's terminate (Cmd+Q, the Dock's Quit, logout; the process then exits
  without dropping `App`). `exiting` also empties the module's thread-locals, so their destructors, which run
  inside `exit()` on that path, make no Core Haptics call. Not covered: a crash in the middle of a rumble (whether
  the system stops the event when the process ends was not checked). Not seen in game: none of these cases has been met.
- A mute pad when the framework lists no pad with the extended profile still reads gilrs's state, as before: the
  last input gilrs read stays held. Releasing it there would also let go of a held stick on a pad that sends its
  standard report only on a change while it streams a vendor report (review, 2026-12-16).
- Not covered: two pads at once. The rumble goes to the framework's pad that plays (the one last used), which can
  be another than gilrs's chosen one (padguid); a GCController shows no USB ids to pair the two by. The mute test
  is keyed by USB ids, so a second pad of the same model counts as mute while one of them is. Not checked: whether
  the framework's first rumble puts a DualSense that gilrs reads into its extended mode; if it does, the pad keeps
  the input gilrs read last (a stick held then reads as still held) until the listener's next one-second window
  closes with no readable report (one to two seconds), and the fallback reads it from then on. The same gap comes
  whenever a pad goes mute. The pad seen in that mode was in it before the client used the framework
  (2026-12-12, before the rumble commit). Only the DualSense Edge was tried.
