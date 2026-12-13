## Event op 0x94: the actor is not culled by the viewport either (2026-12-13)
<!-- dll-build: 30261102_0 -->

Adds to "Event op 0x94: no occlusion test for the actor".

- FUN_100cbde0 (30261102_0), the skeleton actor's draw, reads the entity's +0x12c bit 17 and +0x130 bit 0 at its
  top and calls FUN_1006c280 only with both clear. FUN_1006c280 -> FUN_1006c300 is the viewport test as well as the
  occlusion test: it clamps the box's screen rect to the viewport, returns 0 when nothing of it is left, and else
  depth-tests the rect; a 0 sets +0xb0 and +0xb2 bit 0 (not drawn).
- FUN_100c63d0 (30261102_0), the actor update, has no viewport test. It culls for no skeleton box (vt+0x3c8, the
  status box of FUN_100cfb40, not one that follows the motion), all 8 corners behind the near plane, the draw
  distance, and the fade (+0x59c at 0); none of these reads bit 17.
- So an actor with op 0x94 set is drawn with its box off the screen, and not with it behind the camera. Ours skipped
  the occlusion query for it but kept the viewport test.
- Where it shows: zone 258 (Rala Waterways) event 0, the duel in the Watergarden Coliseum. The script sets op 0x94 on
  every actor. The duel's motions carry the fighters' models 10 to 14 from where the actors stand (model 2728 with
  file 69531's `aqv`: box x -3.7..-2.6, z 9.9..14.2 at frame 150, offscreen render), and the cameras follow the
  models. Seen in game before the change: both fighters gone from the first exchange until the duel's end.
- Ours: `box_shown` (client/mod.rs). Not followed: +0x130 bit 0, which leaves the test out the same way; its writer
  was not looked for.
- Open: the scene has not been seen in game with the change.
