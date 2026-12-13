## Actors the viewport and occlusion test leaves out: event op 0x94 and the 0x00E's bit (2026-12-13)
<!-- dll-build: 30261204_0 -->

Adds to "Event op 0x94: no occlusion test for the actor". Read in 30261102_0 first and again in 30261204_0, where
every function named here sits 0xf0 higher with the same code.

- FUN_100cbed0 (30261204_0; FUN_100cbde0 in 30261102_0), the skeleton actor's draw, reads the entity's +0x12c bit
  17 and +0x130 bit 0 at its top and calls FUN_1006c370 (FUN_1006c280) only with both clear. FUN_1006c370 ->
  FUN_1006c3f0 (FUN_1006c300) is the viewport test as well as the occlusion test: it clamps the box's screen rect
  to the viewport, returns 0 when nothing of it is left, and else depth-tests the rect; a 0 sets +0xb0 and +0xb2
  bit 0 (not drawn).
- FUN_100c64c0 (FUN_100c63d0), the actor update, has no viewport test. It culls for no skeleton box (vt+0x3c8, the
  status box of FUN_100cfc30 (FUN_100cfb40), not one that follows the motion), all 8 corners behind the near plane
  (0x100c7cc4), the draw distance, and the fade (+0x59c at 0).
- It reads +0x12c bit 17 once at its top, through vtable +0x148 (FUN_10084c90, called at 0x100c64dd; the result is
  kept on the stack). With the bit set the near-plane cull is passed over (0x100c7cdc) and so is the draw distance
  (0x100c7dd1 goes to the branch that clears +0xb2 bit 0 and sets the depth to 0.1). The decompiler shows that slot
  as a float beside the camera's +0x2dc (`fStack_248 == 0.0`), which hides it; the disassembly settles it. It does
  not read +0x130 bit 0.
- So an actor with bit 17 is drawn wherever its box is (given a box and the fade), and one with +0x130 bit 0 is
  drawn with its box off the screen but not behind the camera or past the draw distance. Ours skipped the occlusion
  query for op 0x94's bit but kept the viewport, near-plane and draw distance tests, and did not read the other bit.
- +0x12c bit 17: event op 0x94 (as before).
- +0x130 bit 0: the s2c 0x00E handler FUN_1009b640 (FUN_1009b550) writes it under update mask 0x04 from the
  packet's u32 @0x28 bit 7; the 0x00D handler FUN_10099bd0 clears it under the same mask. No other writer: among
  the 193 functions Ghidra finds using 0x130, only FUN_100cbed0 touches bit 0 (the read), and the image holds no
  `or [reg+0x130], 1` or `and [reg+0x130], ~1` in byte or dword form. Open: a computed write in a function Ghidra
  has not made (the packet handlers were such) would not show in either search.
- Where it shows: zone 258 (Rala Waterways) event 0, the duel in the Watergarden Coliseum. The script sets op 0x94 on
  every actor. The duel's motions carry the fighters' models 10 to 14 from where the actors stand (model 2728 with
  file 69531's `aqv`: box x -3.7..-2.6, z 9.9..14.2 at frame 150, offscreen render), and the cameras follow the
  models. Seen in game before the change: both fighters gone from the first exchange until the duel's end.
- Ours: `box_shown` (client/mod.rs), `Entity::no_occlusion` and `Entity::no_screen_test`.
- Seen with the change (2026-12-13): the scene replayed on a local server, both fighters drawn through the whole
  duel.
- Open: no 0x00E with @0x28 bit 7 set has been looked for in a capture, so the packet bit's half is not seen.
