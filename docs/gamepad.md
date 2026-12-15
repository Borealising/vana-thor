# Gamepad

Controllers work through the game's pad path: the buttons set the pad bits the game's key functions test, and
the sticks fill its stick bytes. The button settings are retail's: at start the client reads what the retail Gamepad
Config tool (FFXiPadConfig.exe, which retail's Config > Gamepad starts) saved, `padsin000`, `padexsin000` and
`padmode000`, from the registry on Windows or from a Wine prefix's `system.reg` elsewhere (the prefix the game folder is
in, `WINEPREFIX`, `~/.wine`, or a Steam prefix with PlayOnline installed). With none saved, the default is that tool's
XInput layout:

| Button | Does |
|---|---|
| A / Cross | Confirm, the action menu |
| B / Circle | Cancel |
| X / Square | Main menu |
| Y / Triangle | Active window |
| D-pad | In a menu: the cursor. In the field and in a target prompt: up / down the party and alliance members, left / right the actors on screen (no actor that way: yourself) |
| Left stick / right stick | Move / camera (the camera's invert rows in Mouse/Cam. apply to the stick) |
| LB / L1 | Autorun; in a window with tabs (modern), the previous tab |
| RB / R1 | The software keyboard (with Config > Misc. 4 > Software Keyboard on); with the windows hidden, a screenshot; in a window with tabs (modern), the next tab |
| LT / L2, RT / R2 | In the field: open or close the Ctrl / Alt macro palette (the other trigger swaps; held, it opens by itself); in it the d-pad picks the macro and the set, A runs it, B closes. In a window: held, the d-pad pages lists; both held, left / right switch the item bag. In a Geo- spell's target prompt: held, the d-pad moves the spot it lands on |
| L3 | Rest, or lock on with a target; on the map, back to where you were when it opened |
| R3 | First / third person |
| Back / Select | Hide or show the windows |
| Start | Log out |

Typing on the pad: turn on Config > Misc. 4 > Software Keyboard, then RB brings up the game's software keyboard over
the text field (or opens the chat line with it). The d-pad moves its cursor, A types the key, B is Escape, LB
Backspace, RB a space, X switches to capitals and symbols, Y is Enter, LT / RT move the caret, Start is Tab and Back
closes it. Any key on a real keyboard closes it too. The modern UI draws it as one of its panels.

To change them in game, open Settings > Controller (in the modern interface): the Controller window is the tool's
XInput page. Pick a function and press the button for it (on a Movement, Camera or Menus direction, push a stick to give
that device the whole stick); Button Combination Settings are the buttons used while Button Combination is held. It also
has the tool's Enable Gamepad and background options, the stick dead zone, the XInput setup and Copy Assignment. What it
saves goes to config.json (`gamepad_padsin`, `gamepad_padexsin`) and wins over the registry; Use Retail Settings clears
them again. Its controller list picks the controller that plays (`padguid000`, saved as `gamepad_padguid`).

Many desktops do not count pad input as activity, so while the pad is in use the client keeps the screen awake
(Linux: the screen saver inhibit, or the desktop portal's; Windows: the display timer; macOS: IOKit power assertions).
Five minutes after the pad's last input it lets go, and the desktop's timeout applies again.

| Field | Default | Meaning |
|---|---|---|
| `gamepad` | `true` | Read a game controller (Settings > Controls > Gamepad) |
| `gamepad_deadzone` | `0.33` | Stick travel ignored around the centre, measured round so turning the stick does not snap to its axes (Settings > Controls > Stick Dead Zone) |
| `gamepad_background` | `false` | Read the pad while the window is in the background |
| `gamepad_rumble` | `true` | The pad rumbles with effects' quakes and the chat `<call>` |
| `gamepad_padsin` | empty (retail's registry value, else FFXiPadConfig's XInput default) | Button settings in `padsin000` format: 32 numbers, one per function, each an XInput button number (0 B, 1 X, 2 Y, 3 A, 4 / 5 / 6 / 7 d-pad right / left / up / down, 8 LB, 9 LT, 10 L3, 11 RB, 12 RT, 13 R3, 14 Start, 15 Back), an axis 32 + n (1 left X, 2 left Y, 4 right X, 5 right Y; negative inverts) or -1. The positions are listed in MODLOG.md, "Gamepad" |
| `gamepad_padexsin` | empty | `padexsin000`, the buttons used while the Button Combination button is held |
| `gamepad_padguid` | empty (retail's `padguid000`, else the first controller) | The controller that plays, by its DirectInput instance GUID |
| `gamepad_xinput` | unset (retail's `padmode000`, else on) | Read an XInput controller through XInput. On Windows this includes Steam Input's virtual pad (VID 28DE, PID 11FF), which retail reads through DirectInput |
| `gamepad_sliders`, `gamepad_hat` | unset (as `gamepad_xinput`) | A DirectInput controller's sliders and hat switch take axis codes 7 / 8 and 9 / 10 |
