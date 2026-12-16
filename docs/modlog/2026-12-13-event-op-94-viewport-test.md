## Actors the viewport and occlusion test leaves out: event op 0x94 and the 0x00E's bit (2026-12-13)
<!-- dll-build: 30261204_0 -->

Adds to "Event op 0x94: no occlusion test for the actor". Read in 30261102_0 first and again in 30261204_0, where
each function named here sits 0xf0 higher (the older address is in brackets).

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
- The missing box does not cull an actor with bit 17 either. With no box (vt+0x3c8 gives null) FUN_100c64c0 sets
  +0xb0 and +0xb2 bit 0 and goes on at 0x100c7d04, which skips the corner tests and comes to the same branch at
  0x100c7dd1; with bit 17 that branch clears +0xb2 bit 0 (+0xb0 stays 1). FUN_100c64c0 then tests +0xb2 and only
  with it 0 hands the draw its callback, the stub at 0x100cbe80, which tests +0xb2 again and goes on to
  FUN_100cbed0; that, with bit 17, does not call FUN_1006c370.
- +0xb0 does not gate the draw: the one byte read of `[reg+0xb0]` in the image's code is at 0x100cb7d9
  (`mov al,[ebp+0xb0]; test al,al; je`, then `cmp word [ebp+0xb2],0`), not in either function above. Found by
  searching .text for the plain forms (mov, test, cmp, movzx, movsx of a byte at disp32 0xb0 off a register); a
  read through an index register or a computed offset would not show.
- The branch at 0x100c7dd9 is taken two ways: bit 17 set, or vt+0x304 giving true with DAT_10489130 set
  (0x100c7dbe..0x100c7dcf), bit 17 or not. Not read: what vt+0x304 and DAT_10489130 are. Ours has no such case.
- Not every cull goes with bit 17, only the box's: the stub at 0x100cbe80 also returns when the float at +0x8c
  compares below a constant (not read further), FUN_100cbed0 returns without a model (FUN_1002b5a0), and
  FUN_100c64c0 drops the callback when FUN_1006cb10 refuses it. Ours keeps its own (hidden, vanished, a mod's
  hide, alpha 0).
- The bit outlives the event in ours: only op 0x94 writes it. In retail the op's handler is FUN_100b9da0
  (FUN_100b9cb0 in 30261102_0: bit 17 = the script's u8 @1). The event's unbind in the 30261102_0 decompile
  clears +0x12c bits 26, 3 and 11 and not 17. Not read: the entity's reset, and whether zone 258 event 0 sends
  op 0x94 with 0 before it ends. So an actor a script leaves marked stays free of the box's culls (the draw
  distance among them) until its entity is made again, in ours as, by what was read, in retail.
- So the box does not cull an actor with bit 17, wherever it is and when there is none, and one with +0x130 bit 0
  is drawn with its box off the screen but not behind the camera or past the draw distance. Ours skipped the occlusion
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
- Ours, not retail's: a faded actor's two passes are kept to its box's screen rect (render `faded_rect`; the
  comment on render `faded_one` has retail's side, not read again for this). An actor with either bit gets the
  whole viewport (`fade_screen`), since its model need not be at its box: with the rect, a fighter of the duel
  would be cut to the box's rect for as long as it was faded.
- Seen with the change (2026-12-13): the scene replayed on a local server, both fighters drawn through the whole
  duel. Seen again with the fade change (2026-12-14, the same scene on a local server): both fighters drawn
  through the duel, and a translucent fighter drawn whole, not cut to a rectangle. Not seen: an actor with op
  0x94 and no skeleton box, as none is known.
- Open: no 0x00E with @0x28 bit 7 set has been looked for in a capture, so the packet bit's half is not seen.
