## Gamepad: Steam Input's virtual pad read through XInput (ours, 2026-12-04)
<!-- dll-build: 30261102_0 -->

- Steam Input lists its virtual pad to DirectInput as "Controller (XBOX 360 For Windows)", guidProduct
  {11FF28DE-0000-0000-0000-504944564944} (VID 28DE, PID 11FF). Steam makes it inside the game process and serves it
  through its DirectInput and XInput hooks; its device path is a pipe (`\\.\pipe\HID#VID_045E&PID_028E&IG_00#...`, as
  SDL's RawInput code reads it), so no Plug and Play device has it. Checked: a reporter's `Win32_PnPEntity` query
  found no 28DE:11FF device with "IG_", and the client log showed it opened through DirectInput with Use XInput on.
- FUN_10008ab0 (30261102_0), the XInput test, matches only Plug and Play DeviceIDs and has no exception for it, so
  retail reads this pad through DirectInput. There an Xbox 360 pad's triggers are one shared lZ axis, and padsin takes
  axis codes only on the stick and d-pad slots, so LT and RT never act.
- Ours (not retail): with padmode000's [5] (Use XInput), a device whose guidProduct.Data1 is 0x11FF28DE counts as an
  XInput device in FUN_100057d0's pick, as SDL_IsXInputDevice does. It is read through XInput at the slot the pick
  counts. Open (inferred): that Steam's XInput user indices follow DirectInput's enumeration order when several
  virtual pads are present.
