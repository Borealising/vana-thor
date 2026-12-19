# Activities

Synthesis, fishing, Monstrosity, chocobo racing, Moblin Maze Mongers, Escha.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Synthesis (2026-10-23; spec: scratchpad synth/SPEC.md)

- Entry: iuse Use or the direct-use list on a crystal (type 8): status gate 0x77, then FUN_101e0e30(index, id, mode):
  refused silently while the cast bar is up, group 7 0x8c with no free inventory slot; the inventory list is
  re-sourced as the material picker at (200, 48) and "menu    tskill1" (16, 48) opens, cursor child 1. (Main menu
  row 10 "menu    cmbmenu", the history and favourites, /lastsynth (id 0x9d) and the cmb%d.dat files are not done.)
- tskill1 (FUN_101e12e0): the crystal icon at half size at (+0x12, +4), its element sprite keytops3 0xb9 + element
  at (+0x24, +4) (0x1000.. / 0x108e.. / 0x196a.. ranges), eight slots by FUN_1015bd70. Keys (FUN_101e1530): slots
  focus the picker; 9 Synthesize; 10 Cancel (back to the list it came from); Escape moves the cursor to Cancel.
- Picker (DAT_106634d0): help 0xe 7; grey for linkshells (0x201..0x203), equipped items and the crystal; a stack
  already in a slot orange 0x80804020. Enter: itemctrl for a stack; FUN_101e0d30 puts it in the cursor slot (the
  same stack in another slot moves; on this slot it is taken out).
- Synthesize (FUN_101e08e0): gate 0x77; FUN_101e1f40 (crystal and slots up to the first empty one still held,
  unlocked, enough); FUN_101e0770: the units (more than 8: group 9 0xf; none: group 7 0x63), a free slot (0x8c), not
  healing (0x51), no request in flight (0x64). c2s 0x096 {HashNo, 0, u16 crystal, u8 index, u8 n, u16 ItemNo[8]
  sorted ascending, u8 TableNo[8], u16 0}; HashNo = ((n + 5) x (ItemNo[0] + 7) x (crystal' + 3)) % 0x7f with the
  cluster ids folded. Everything closes at once. The request waits 30 s for 0x06F, then answered 2 s.
- s2c 0x06F (a pre-hook calling LAB_101e0940): Result 0 / 0xc the result (trddummy: 300 ticks, one line a frame:
  0xa0 + Grade {item, count}, 0xa9; Result 1 group 9 0xa then one 0xa4 per lost item), 2 / 0xe group 9 0xc, 3 0x9,
  4 0xe, 6 0xd, 7 0x10, 0xd group 7 0x64, others group 9 0xb. s2c 0x070: 0xc8 + Grade / 0xcc per lost item / 0xcd
  with the name in string slot 2.
- s2c 0x030 (FUN_1009f990, @4 UniqueNo, @8 ActIndex, @0xa EffectNum, @0xc Type, @0xd Status, @0xe Timer): the
  actor's status takes Status; FUN_1009f4c0 per frame: motion scheduler res0 (rx0 / rx1), the effect file 0x1330 +
  EffectNum's frst (motion ri0), then ednn / edmm / edxx by Type, motion res2 (rx2), and for us c2s 0x059 {u32 0}.
  Status leaving 0x2c during frst: stcr, res2, 0x059 {1}. FUN_100964f0: no movement in status 0x2c.
- Expander: 7f 80 n sets the case of the next grammar block's text (FUN_100c2bf0: 1 first letter upper, 2 all upper,
  3 all lower, 4 each word's first; a block with no text keeps it); grammar kind 1 prints nothing and takes the
  space after it (FUN_1025a400(0), as a count of one). "An ash log was lost.", "<name> lost an ash log."
- Live (Lnxcsfix, Mog House): !additem Wind Crystal + Ash Log, Use on the crystal, the log placed, Synthesize:
  res0 / frst (DAT 4929) / edmm / res2, "Synthesis failed. You lost the crystal you were using." and the lost log.

## Synthesis menu, history, /lastsynth; message expander fixes (2026-10-23)

- Main menu child 10 (drawn fifth, y 70) opens "menu    cmbmenu" (384, 48): 1 Synthesize (the inventory list on
  the crystal source: crystals only, yellow 0x80909040; Enter: gate 0x77, tskill1 mode 1), 2 History (FUN_101e1000:
  cmbhwin, cmbhlst moved to (200, 48), tskill1 mode 2). Both rows disabled while a request is younger than 23 s.
- History (DAT_106634b8, newest first, ten): added on Result 0 / 1 / 0xc (FUN_101e1d70 at the head; the same crystal
  and materials replace their record, a failure does not replace a success, the favourite bit stays; a full list
  drops its oldest non-favourite). Files USER/<id>/cmb0..9.dat (cmb0 newest), container version 1, payload 0x20: u32
  state (3 dirty / 2 saved), u8 Result, s8 Grade, u16 ItemNo, u16 CrystalNo (bit 15 favourite), u16 MaterialNo[8],
  u16 0, u32 valid 1. Loaded once per login at the first zone-in (FUN_1015d860 broadcast with manager +0xaa), saved on
  every s2c 0x00B (FUN_1015d880) and at teardown; never after an add.
- cmbhlst rows (list FUN_101f6a60, columns {0, 18, 170, 200}, row step 18, origin (0, 3)): the icon at half size
  at (+3, +6), the name in the game font at (+21, +5), white; the favourite keytops3 101 at (+166, +5); the bar
  keytops3 428 at (0, +6 + 18 k) while focused. Moves refresh tskill1 (FUN_101e27d0: crystal and materials from
  the inventory; a material not held keeps its id, count 0); Enter focuses tskill1 on Synthesize (disabled unless
  everything is held, FUN_101e1200); Escape back to cmbmenu; Num+ (key 0x11, list message 8) swaps with cmbhwin
  (1 register / 2 unregister the favourite, help "%s" = the item name). tskill1 mode 2: missing marks keytops3 515
  (red cross) at 0.3 over the crystal (element dimmed 0x80585858) and 0.32 at a slot's (+0x14, +0x14); Cancel
  returns to cmbhlst; no picker.
- /lastsynth (id 0x9d): the newest record's crystal and materials from unlocked stacks, sent as tskill1 would, or
  group 9 0xe; "check": 0x10f item, 0x110 crystal, 0x111 per material with its count.
- Expander (FUN_100c1650 / FUN_100be760): grammar kinds 1 / 2 and a count of one are article tokens (FUN_1025a400(0 /
  1)): the next noun token (FUN_1025a2f0, mode 3 singular / 4 plural) takes "a" / "an", "the", or "some" in front;
  the singular form has no article (it used to: "1 an ash log."). 0a n = num[n] "%d". 7f codes: 94 / 98
  / 99 / 9a = %02d / %03d / %04d / %05d of num[n], 95 "$%x" num[n], 96 "%" + binary, 97 "$%x" work[n] (was decimal),
  9b work[n] x 0.1 "%.1f" (skill ups: "skill rises 0.1 points."); every handler 0x80..0xb7 is 3 bytes but 0x8f..0x93,
  codes past the table (fb, fc markers) 2. Zone dialogue: grammar 0x29 / 0x2a (count index then item index from num
  / work) added ("You obtain 3 wind crystals!").
- Live (Lnxcsfix, Mog House): menu Synthesize and History, /lastsynth check, /lastsynth twice, a favourite set,
  cmb0.dat written; chat lines "You obtain 3 ash logs!", "1 ash log.", "Lnxcsfix's woodworking skill rises 0.1
  points.", "You synthesized a piece of ash lumber.".

## Ours, not retail: a synthesis amount (2026-10-23, the user's design)

- Synthesize (after retail's gate 0x77 and inventory check) asks how many in itemctrl hung from tskill1's bottom edge,
  1 filled in so Enter goes on as before. Up / Down 1, Right 1, Left the most (complete sets of the crystal and every
  material at its count in unlocked stacks, 1..99), digits type the number, Backspace drops a digit, Escape back to
  tskill1. Bars: itemctrl's (0xd 0x3e, 0xe 0x10c).
- The repeats (since 2026-11-06 the bundled Synthesis Amount mod: the count step is the client option
  synth_amount, the count goes to the mods' synth_amount event, the mod sends the rest with actions.synth while
  game.synth().busy is false): each next one goes when the last is over (its 0x06F in and the retail 2 s
  request lock gone, our animation done, out of status 0x2c, no synthesis window), from fresh stacks as /lastsynth
  finds them; LSB's rule is 15 s from the last start (0x096_combine_ask.cpp), and a synthesis takes about 16 s.
  Failures go on; any other answer (interrupted, a cancel, wait longer), missing materials (group 9 0xe) or a zone
  change stop them. Sends actions by itself: the user asked for it as a standing feature (not an Extras toggle).
- Live: History -> Synthesize -> 3 typed -> three in a row, about 5 s apart (two failures, one success).
- LSB since its synthesis transactions (2026-10-19, items/transactions/synth.cpp): claimAndLock sends the crystal stack
  with LockFlg 15, consumeCrystal takes one with a 0x01E (LockFlg 0) and no 0x01F. Ours ignored 0x01E's LockFlg until
  2026-12-18, so the stack stayed locked and the next synthesis was refused (group 9 0xe). Not a server bug: MODLOG
  "s2c 0x01E carries LockFlg".

## Fishing (2026-10-26)

The 2013 mini-game: statuses 0x38..0x3e, s2c 0x115, c2s 0x110. The old PS2-era system (statuses 6 / 0x26.., 0x081 /
0x066) is not done: LSB never sends it (below).

- client/fishing.rs:
  - /fish (FUN_1007abf0, after the status gate 0x75): the water test FUN_101815d0 (Ground::water_ahead: no wall within
    4 ahead of 1 above the feet, the first face under that point from 2 above to 98 below of type 9) and zone 211, else
    group 7 0x49 "You cannot fish here."; nothing while the request latch DAT_10487e49 is set or already fishing; else
    c2s 0x01A category 0x0e and the latch. The latch clears on s2c 0x052 mode 4 (event::release; that mode does
    nothing else) and on status 1..4 / 0x38..0x3e.
  - s2c 0x037 @0x4a (u16): entering 0x38 sets the bite wait (+0x1e4) to it x 60 ticks; else 900..1500 (FUN_1008f740).
  - The controller FUN_10089100 (sub-states 0 wait, 1 fight, 2 end sent, 3 ending, 4 released) and the fight's frame
    FUN_10089850 run in retail's frames: fixed 30 Hz steps with u = 2 ticks (retail at its 30 fps), so the per-frame
    parts (the gauge's 0.15 easing, the axis edge latch, the water check every 64 frames, the early-press heal of
    trunc(u x heal x 0.5)) match it. Keys: 0x0e (Enter) and 0x0f (Escape) latched between steps, axis 4 (numpad 4 / 6,
    the compact stick) sampled per step through the edge latch DAT_10487efc; a world click (0x8b / 0x8c release) is
    an early press during the wait.
  - c2s 0x110 (FUN_10088380): mode 2 bite check, 3 end (201 early / Escape in the wait, 200 Escape or no water in the
    fight, 300 the timer, else the stamina percent left with para2 = special), 5 the warning under 7 s, 4 the release
    once fsh2..fsh6 no longer run.
  - Arrows: DAT 3727 `mai0`..`maib` on us (index (gold x 2 - dir + 1) x 3 + show / hit / clear), the clear counter of
    FUN_10089ff0; pulls fsh9 (right, dir 0) / fsh8 (left) on the model and the rod, fsh7 between; `hits` / `hitl` once
    an arrow; keen sense DAT 3705 `main`; music slot 7 = 129 / 136 on the first frame (the Goldfish Basket, look 0xc,
    keeps the zone's music: audio MusicContext::basket).
  - The "Fish" gauge (FUN_10202af0 after the party window): at (W / 2 - 58, trunc(H / 2 x 0.4)); fill windowps 97 at
    2 x pct / 100 wide from (4, 1 + 7), frame framesus 98 (0x30505050 at 0), the label "Fish" (a literal, 0x1035baec)
    in fontshp fitted to 102, ncol 0 / 9.
  - Movement (FUN_100964f0) is refused while the latch is set or our status (or last 0x037 status) is a fishing one;
    the field's Enter (target / action menu) is not taken while fishing *(inf: retail's menu is busy-gated)*.
- client/fishrod.rs: the fishing motion files (FUN_100d2a10: the riding tables DAT_1035f5ac / DAT_1035f5c0 + 1, + 2
  with the basket) in the riding slot; the status's scheduler (0x38 fsh0, 0x39 fsh7, 0x3a..0x3e fsh2..fsh6) on the
  model once those files are in, and on the rod once it is (a scheduler asked for before its file loads is dropped);
  fsh0..fsh9 stopped when the angler stops fishing. The rod is its actor (id 0x1000_0000 | angler; file
  DAT_1035f598[race] + look, Mithra willow 39477) at the angler's place (no status motion: "Fishing: the release and the holds after it") and
  scale *(inf)*; hidden with its angler; other players' rods the same (not seen live).
- Live (Lnxcsfix, East Ronfaure river 458.6 / -16.5 / -316.7, willow rod and little worms, skill 30 then 60): casts
  with no bite ("You didn't catch anything.", fsh6, then the release), a timed-out fight (the warning line, "You lost
  your catch."), a fight answered by keys from the log (7 arrows, one gold at double damage, stamina 4370 -> 0, Enter:
  mode 3 0 % with the special) that LSB broke ("Your line breaks.", its roll at skill 30), "Lnxcsfix caught a
  crayfish!" at skill 60, an early Enter ("You give up."), Escape in the fight ("You give up and reel in your
  line."), dry ground ("You cannot fish here.", nothing sent). Shots: the arrow effects left / right with the hit glow,
  the gauge, the rod in hand through the cast and the hold.
- The rod's line (FUN_100cae60, table 0x10330ef8): 0x38 `!f01` after 136 ticks, 0x3a..0x3e `!f02` after 102 / 40 /
  44 / 68 / 0, on the rod; only the rods of looks 14 / 15 (the +1 rods, MId 0x800e / 0x800f) have them *(inf: the
  others draw nothing)*. Live: Lu Sh. F. Rod +1 (19320, Mithra file 39481): `!f01` 2.3 s into the cast, a purple glow
  along the rod (fgl generators).
- A status 6 / 0x32 / 0x38 waits in held_status while the model still plays its walk or run motion (FUN_100d65b0(1)
  *(inf: walking = those motions)*), ours and others'.
- Left: FUN_10127ea0 (drops queued text after a mode-3 send *(inf)*); other anglers not seen live.
- Test tooling: `~/ffxi/lab/scratch/fishing/responder.py` answers arrows from the client log (RUST_LOG
  `vana_client::client::fishing=debug`), `cast_loop.py` casts until a bite.

From the research notes:
- The old (PS2-era) system, not done: statuses 6, 0x26..0x2b, 0x32..0x35; s2c 0x081 (handler 0x1009fbf0, globals
  DAT_10487edc / DAT_10487ee0); c2s 0x066 (FUN_10088320, the 0x110 layout); controller FUN_100883e0, tick
  FUN_10088bd0; timers +0x1dc / +0x1e0 and DAT_10487eb4. LSB takes 0x066 only as an alias of 0x110. The 2019 build's
  names for the new one: 0x115 handler LAB_1009e3d0, 0x110 builder FUN_10086ca0, tick FUN_10088150.
- /fish before the water test: silent in the Mog House (FUN_101cc070(0) && !FUN_101cc1b0()), engaged (FUN_101cbdf0(1))
  or in Conflict (FUN_101cc350(1, 1)); it needs the session (FUN_100fc510). FUN_1009fb50 frees DAT_10487edc / ee0 /
  ee4 / ee8 before the send; after it DAT_10485a70 = 0, FUN_10092c20 snaps the model to the entity's place and yaw,
  and FUN_101590a0 closes the target cursor. The water test returns true while DAT_1065ca30 is set *(inf: debug)*; the
  face type is bit 15 of the face's four u16s (+0x34148).
- s2c 0x037 sets the bite wait only with +0x120 bit 1 clear, the previous server status (+0x16c) not 0x38, @0x30 ==
  0x38 and u16 @0x4a > 0 (LSB writes a u8, pad @0x4b); the old 0x32 goes to +0x1dc. FUN_1008f740 sets +0x1e4 = rand %
  601 + 900 only while it is <= 0, +0x1e8 = 180 (the 3 s lockout before Escape or an early press counts), DAT_10487ec8
  = -1, DAT_10487ecc = 0.
- s2c 0x115 (size 0x18, handler LAB_1009fd30; ignored while DAT_10487ee4 is set: one fish a game): u16 @4 stamina ->
  G[0] max = G[1] current = G[2] shown; @6 arrow delay G[3] (0 -> 1); @8 regen, G[4] = v - 0x80 a tick; @0xa move
  frequency, G[5] = v x 20 (0 -> 1); @0xc arrow damage G[6]; @0xe arrow regen G[7]; @0x10 time, G[8] = v x 60 ticks;
  u8 @0x12 sense (bit 0 large G[10], bit 1 keen G[11]); u32 @0x14 special (I[0], the gold odds, echoed by mode 3). G =
  DAT_10487ee8 (14 ints: [9] warning sent, [12] arrow direction, [13] hit-motion timer), I = DAT_10487ee4 {special,
  gold}. Keen: effect 3705 `main` on (us, us). LSB sends the hook line, the sense line (0x02A with the fish when
  keen), 0x038 'hitl' on us, status 0x39, then 0x115.
- c2s 0x110 (FUN_10088380, size 0x14): u32 UniqueNo @4, i32 para @8, u16 ActIndex @0xc, u8 mode @0xe, 0 @0xf, u32
  para2 @0x10; mode 5's para = G[8] / 60. LSB checks mode 3 para 0..300, mode 5 para 0..10. FUN_10127ea0 after a
  mode-3 send empties two message lists on DAT_10578158 (FUN_10126a00) and sets DAT_10488208 = 2 *(inf: so the result
  line is not held behind queued text)*.
- FUN_10089100 runs for our player only (+0x1d0 bit 9) and only once the fishing model is set (+0x120 bit 10 and
  (+0x120 & 0x1800) == 0x800). Sub-state in +0x13c bits 8..10, the arrow clear counter in bits 12..17; bit 11 (a
  forced end) has no setter in this build *(inf: dead)*. Off fishing: gauge off (party window u16 +0x3a = 0xffff), I /
  G freed. Sub-state 1 waits while no 0x115 came (a miss arrives as status 0x3e); sub-state 2: 0x39 waits, another
  non-result status stops fsh7..9; sub-state 4 is not in the jump table (nothing until the status leaves fishing).
  +0x1ea = 1800 is read only by dead code.
- The tick FUN_10089850 (s DAT_10487ec8, w DAT_10487ecc, t DAT_10487ed0, good / bad DAT_10487ed4 / ed8; k = whole
  ticks, at most 4): stamina 0 -> the arrows cleared, no arrows and no regen; s -1 -> music slot 7 (DAT_10485ff2) =
  table 0x1035b578[large] (129 / 136), s 0; s 0 -> counters reset and the gold roll FUN_10089ee0 (gold when special >=
  r1 + r2, r = rand % 51 with 0 -> 1), s 1.
  - s 1: t += u; t > 30 with an axis press: G[1] += trunc(u x G[7] x 0.5). w += u x G[5]; at w >= 6000 a new arrow:
    dir = rand & 1, window w = (rand % (2 G[3]) + 2) x 10 ticks (x 0.7 gold), the pull from table 0x1035b57c (dir 0
    fsh9, 1 fsh8) on the model and the rod, s 2.
  - s 2: hits / hitl (table 0x1035b570) at the arrow's start, then every (rand % 6 + 5) x 60 ticks; the window out ->
    fsh7, s 0, cleared; the axis (+ right) counts good for dir 0, bad for dir 1; good > bad: G[1] -= G[6] (x 2 gold)
    and the hit effect; bad > good: G[1] += max(1, G[7]) (G[7] / 4 gold) and the clear effect.
  - Then G[1] += G[4] x k, clamped to [0, G[0]]; G[2] eases by 0.15 of the difference (all of it when that is <= 1);
    party window u16 +0x3a = G[2] x 100 / G[0].
- Arrows: FUN_1008a080(n < 12) starts effect 3727 `maiN`, then the clear counter = 1; n = ((gold x 2 - dir) + 1) x 3 +
  k (FUN_10089f80; k 0 show FUN_10089f50, 1 hit FUN_10089fa0, 2 clear FUN_10089fc0): mai0..2 left, mai3..5 right,
  mai6..8 gold left, mai9..b gold right; hits play SeSep 0047 (gold 0048); a wrong key only clears. FUN_10089ff0(c)
  decrements the counter; at 0 it runs all four clears and, with c, sets it to 30.
- LSB catches only at <= 4 % left (then rolls its lose / snap / break chances); 5..20 % is lack of skill (bait
  lost), 21..100 % the line breaks.
- Statuses and schedulers (FUN_1008c6c0, names indexed status x 4): 0x38 fsh0 (fh0? 136 ticks, then fh1? held), 0x39
  fsh7 (fhb?), 0x3a fsh2 (fh3? 168, fh4? 124), 0x3b fsh3, 0x3c fsh4, 0x3d fsh5, 0x3e fsh6; fsh1 is in no table *(inf:
  unused)*; hits / hitl run vib0 / ase0 and vib1 / ase1 (rod shake and sweat). Leaving a fishing status stops
  fsh0..fsh9 (vtable +0x29c); entering starts the table's on the model and the rod (vtable +0x298), +0x7d8 = four
  spaces on both. The status motion is `fh1 ` unless DAT_104568fc +9 *(inf: an event pose flag)*.
- Files: Hume M 38604 (fsh0..fsh9, hits, hitl, fh00..fhd1), skirt 38636, basket 38605 (fsh0..fsh6 only). The rod
  actor: FUN_100c59b0(pos, entity, kind = look + 5; look >= 0x55 -> 5), kinds 5..0x24 are rods; its file
  DAT_1035f598[race] + look, bases {39307, 39307, 39339, 39371, 39403, 39435, 39435, 39467, 39499}; skeleton `sao`,
  mesh `hf_s`, motions fh00..fhd0 / idl0, fsh0..fsh9, SeSep 8231..8236 / 6095 *(inf: cast / reel)*; looks 14 / 15 add
  `!f00..!f02`, fgl0..7, mfs0 / mfs7, flp0, fkla. Hume willow (look 10) 39317, basket (12) 39319 (`hum_` skeleton,
  kt00 / kt01). The line: mode 1 (`!f01`, FUN_100cf180 -> FUN_100d6060) clears model +0x840 bit 18 once it starts or
  with config 0xbe == 1; mode 2 (`!f02`, FUN_100d61f0) sets it; +0x81c mode, +0x820 delay. Leaving fishing drops the
  files and the rod *(inf: the FUN_1008a2f0 path, as for a mount)*.
- The gauge also needs FUN_10087070(3) false (no event lock DAT_10487e48, no +0x128 bit 15).
- Open: how the plain rods draw their line *(inf: a mesh in `hf_s` animated by the fh motions)*; LSB drops a blocked
  0x01A without an answer, so the latch would stick until a status change (the status gate 0x75 keeps it from being
  sent).

## Op 0xab 0x12 / 0x13: the old fishing's forced end (2026-10-26)

- +0x128 bit 24 (+0x12b bit 0) is read only by FUN_100883e0, the PS2-era fishing controller (statuses 6, 0x26..0x2b,
  0x32), and only for our player (+0x1d0 bit 9): it forces that machine's end sub-state (| 0x600000) and keeps it
  running without the fishing model. The 2013 controller FUN_10089100 never reads it (its forced end is +0x13c bit 11,
  which nothing sets). The event toggles spec's "NPC fishing" was a misreading. LSB never sends the old statuses, so
  the op has nothing to drive: ours ignores it.

## Synthesis: the mouse (2026-10-26)

- synth.rs `pointer` (winhits.rs): cmbmenu, cmbhwin and tskill1 as the generic window, cmbhlst's code-drawn rows (18
  apart from (0, 4)) as its children; the crystal list and the material picker as the item list at x 200
  (post::picker_row); itemctrl as retail's (MODLOG "itemctrl / moneyctr: the mouse"). A right click on tskill1 is its Escape (the cursor to Cancel).
- Live (Lnxcsfix): main menu Synthesis, cmbmenu hover / click Crystal Synthesis, the crystal list hover / click Wind
  Crystal, tskill1 hover / click a slot (the picker), a picker row hovered, right clicks back, Cancel, the crystal list
  and cmbmenu closed by right clicks. Nothing synthesized.

## Monstrosity, part 1: the look, the predicate, the music (2026-10-26)

client/mod.rs `look_source`, client/monstrosity.rs. More at the end of this entry.
- FUN_1009afe0 (every player look: 0x00A @0x44, 0x00D mask 0x10 @0x48, 0x051 @4): GrapIDTbl[8] == 0xFFFF makes the
  actor a single-model one (+0xee = 2), its model the whole u16 slot 0 (an 0x00E kind-0 model id), every other slot
  0, the race byte untouched. Ours: `look_source` -> Source::Npc(NpcLook::Model(t[0])); `my_race` kept on such a
  look. LSB sends it for Monipulators (and its costumes).
- FUN_10097d50 (in Monstrosity) = 0x00A u16 @0x7E != 0 or main job 23: `monstrosity::active` (World.mon_login); the
  merit / job point / alter ego spend gates use it (they read our 0x037 species word before).
- FUN_10094190: in Monstrosity the zone-in sets music slots 2 / 3 (solo / party battle) to 0x46 (`ZoneMusic::monstrosity`).
- Live (Lnxcsfix by !zone 285): a Rabbit (LSB look 0x010C, file 1568) walks and turns with its motions; the name
  plate still shows "Lnxcsfix" with the 0xab glyph (the species name is part 2). Her rows were restored from a
  snapshot afterwards (chars by UPDATE only; ~/ffxi/lab/scratch/monstrosity/restore.py).

From the research notes:
- Who: the 0x00A word is G+0x40db6 (handler 0x100fb45c; LSB IsMonstrosity = 0x1F; G = DAT_104dfd98), the main job
  DAT_10485640. An actor is a Monipulator when +0x210 != 0 (FUN_10084bc0; 0x00D u16 @0x3E at 0x1009a979, 0x037 @0x54 at
  0x1009d882). The data is in once DAT_10483158 is set (FUN_10087b20).
- LSB: the Feretory (285) zone-in (feretoryOnZoneIn) makes the job MON (23) before the 0x00A is built (look,
  IsMonstrosity, LoginState 1, MyroomMapNumber 0x2D9); after GAMEOK it sends 0x01B, 0x037, 0x044 (MON, main and sub),
  0x061, 0x062, 0x063 types 9 / 2 / 3 / 4 / 5, 0x051, 0x0AA, 0x0AC, 0x0DF, 0x119, then a full 0x00D. Starters: Rabbit
  (look 0x010C), Lizard (0x0148), Mandragora (0x012C); a new Monipulator is a level-1 Rabbit.
- FUN_1009afe0: each changed slot sets its bit in +0xf4 / +0xf5 (model rebuild). Without the marker +0xee = 0 only when
  +0x120 bit 5 is clear and +0x210 == 0, so a Monipulator keeps kind 2; every 0x00D (0x10099c29) and the zone-in reset
  +0xee under the same test. The 0x00D call (0x1009a0de) runs before the mask-0x04 part sets +0x210; 0x00E kind 1
  (0x1009c98a) passes from_npc = 1, which skips the marker test. LSB's costumes (m_Costume2) use the same marker; its
  0x00D form puts race << 8 | costume in t[0], read as a model id (an LSB quirk).
- The client has no species -> model table: the model comes only from the server. LSB's data/monstrosity.yaml has look
  0x0000 for many species (dhalmel, coeurl, opo-opo, manticore, gnole, crawler, spider, ...): model 0 is file 1300, an
  Orc (an LSB data gap). Fighting Stance: LSB changes only the displayed species (+0x210 = 0x8000 | stance species) and
  keeps the Look *(inf: retail sends the stance form's model id)*.
- Species records (items 0xf000 + code, parser FUN_1015cdb0; English file 55669 = ROM/288/67.DAT, 0x1400 records, rotr
  5): raw +0 u32 item id; +4 u16 species code (variants 0x101.., e.g. Alabaster Rabbit); +8 char[32] name; +0x28 u16
  record type 0x0d; +0x2a u16 family (FUN_10142770); +0x2c / +0x2e / +0x30 u16 unclear (Rabbit 1 / 1 / 0, Behemoth 5 / 2
  / 2, Gnole 0x18 / 0 / 1; +0x2c *(inf: icon or sort)*); +0x34 16 x {u16 move id, u8 unlock level (copied to
  DAT_10483138, never read), u8 form mask (tested against actor +0x124 >> 1 & 7)}; +0x74 the string table. No model id,
  size or motion field. Rabbit's moves 0x101 L1, 0x102 L10, 0x103 L20, 0x13a L30 (LSB foot_kick, dust_cloud,
  whirl_claws, wild_carrot).
- Size: GraphSize applies to any model through its info chunk; LSB sends the character's size, not the species'
  *(inf: retail sends the species')*. Hitbox: 0x00D u8 @0x43 x 0.1 -> +0x208 (0x1009aa40); LSB modelHitboxSize x 10,
  from the species.
- Motions: the model's; status changes on a kind-2 / 7 actor play bton / ntob (FUN_1008c6c0 cases 0 / 1); the riding
  idle 'chi ' is not set on kind 2 (0x10090b22). The state machine FUN_1008b460 skips kind 2..5 actors unless +0x210 !=
  0, so a Monipulator keeps the player states (sit, heal, events) on its monster model.
- Music: FUN_10094190 copies MusicNum[5] (0x00A @0x56) to the slots and sets slot 5 to 0x6f before the Monstrosity
  override.
- Packets: 0x00D mask 0x08 (name): FUN_10093430 writes +0x7c only while +0x210 == 0; mask 0x04: @0x3E -> +0x210, @0x40 /
  @0x41 -> +0x212 / +0x213, @0x33 bits 2..3 -> +0x13c bits 4..5 (Monstrosity rank) and bits 4..5 -> bits 2..3 (gladiator
  rank); 0x037 @0x5a bits 0..1 -> +0x13c bits 4..5. 0x01B, 0x0AA, 0x0AC and 0x0DD have no Monstrosity branch. 0x044's
  MON block (job byte 0x17): species u16 @8 (FUN_100fd480), u8 @0xA (FUN_100fd4a0; the instinct cost tier in
  FUN_100fda60, meaning unclear), 12 instincts u16 @0xC + 2 i (FUN_100fd4c0), u8 @0x24 + i the two prefix ids *(inf)*
  (FUN_100fd4f0); read only by the Feretory editors. /check on a Monipulator (0x009): the checker gets 263 "This monster
  is currently possessed by <string2>!", the target 264 (file 7031).
- Plates and the rest: glyph 0xab after POL 0x8e and link dead 0x8f; in Belligerency (+0x1ff 8 / 9) {0xc8, 0xc9,
  0xca}[+0x13c >> 4 & 3] (rank stars) in front, gladiators {0xcb..0xcd}[+0x13c >> 2 & 3]; the target window's glyph at
  (R - 24, T - 8): 0xab, 0xa9 in Belligerency. The name colour ignores +0x210; the radar draws a Monipulator as a
  monster; level-up effect 0x388 / 0x389.
- LSB mismatches (reported, not patched): look 0x0000 draws an Orc; 0x0DF's name ids truncated into a u16; 0x00D's
  Monstrosity fields only in the Model block, so a General-only update carries @0x3E = 0 and observers drop the name and
  glyph *(inf: +0xee may fall back to 0)*; @0x33's ranks never set; 0x063 t3 flags 0x0B44 for everyone (the profile
  shows race 1); prestige t3 @0x14 = 0; GraphSize from the character; 0x044 @0xA and @0x24 / @0x25 left 0
  (Customization's pending buffer starts from them).
- Unclear: whether a reused party slot clears +0x4c; job 23's icon / name in party rows and /check (group 0x12 job 0x17
  is "???"); how mp_dead closes after Enter; FUN_101cc220 for other Monipulators; whether +0xee falling to 0 after an
  LSB General-only 0x00D rebuilds the model as a PC.

## Monstrosity, part 2: the names (2026-10-26)

client/monstrosity.rs (`names`, `refresh`, `name`, `my_name`, `name_of`, `row_name`), dat/tables.rs
`mon_prefixes`.
- Prefixes: the DLL's English table at 0x10370480 (FUN_10142070; one table for both ids), 16-byte slots, id 0 empty,
  0xf9.. empty; found by signature (MD5 over 0xf9 slots).
- The words: 0x00D mask 0x04 @0x3E (+0x210, as before) and @0x40 / @0x41 (+0x212 / +0x213); ours from 0x037 @0x54 /
  @0x56 / @0x57. Species name: item 0x7000 + word (0x8000 | s -> 0xf000 + s), only species records (Kind::Monster)
  have one (0xC000 | s gives prefixes only).
- FUN_10093460 full "P1 P2 Species" (31 bytes), FUN_100935c0 short "P1[0].P2[0]. Species" (23), each part optional;
  rebuilt per frame when the word or ids change and the record reads (FUN_1008e870; retail retries until the item
  cache has it).
- The shown name (`+0x210 ? +0x214 : +0x7c`): name plates (ours too), the target window, battle lines (combat.rs
  `who`, still a PC id: no article), event speakers and zone text speakers, text code 0x08 (our name), `<t>` `<bt>`
  `<pet>` and the /check title (textcmd `name_of`), the action menu's Tell. Not: chat, `<me>`, party member codes.
- Party rows in our zone (FUN_10202530): the record's short name (0x0DF u16 @0x1c, @0x1e / @0x1f, rebuilt after each
  0x0DF by FUN_10099730) while the word is set; out of zone and alliance rows the character name.
- FUN_100e8b80 (record 0 = ours) runs from the name colours every frame in retail; ours refreshed it only on party
  packets, so a solo 0x0DF never landed. Now per frame and at the zone-in.
- Live (Lnxcsfix in the Feretory, logged in there and by !zone): plate and target window "Rabbit" (LSB ids 0 / 0),
  the solo party row "A.M. Ra..." (LSB packs the name ids into a u16 @0x1e: id1 = species & 0xff, id2 = 0x80 |
  species >> 8; an LSB bug, retail shows the same from that packet). Rows restored afterwards.

## Monstrosity, part 3: the data and the move bits (2026-10-26)

client/monstrosity.rs (`on_data`, `zone_reset`, `moves`, `ability_bits`, `is_move`), magic.rs
`ability_rows`.
- 0x063 type 3 -> G1 (212 bytes from @8), type 4 -> G2 (172) and DAT_104804ce; both cleared at every zone-in
  (FUN_10093b30 from FUN_10093720) with the 16 moves and DAT_10483158; LSB re-sends them after each GAMEOK (to every
  player). The profile keeps reading G1 +4 (ranks) and +0xc (prestige).
- FUN_100997b0 each frame, after a type 4 and with our actor: FUN_100e6080 with the cleared moves (bits 0x700..0xaff
  cleared, G+0x2cf4a set), then item 0xf000 + (G1 u16 @0 & 0x1ff) gives 16 x {u16 move, u8 unlock level, u8 form
  bits} (record +0x1548; dat/items.rs keeps all 16 now): DAT_10483118 = move + 0x600 (0 kept), their bits set; the
  record not read yet: tried again next frame.
- FUN_100e6020: the ability bitfield (0x0AC's 0xe0 bytes, then the move bits to 0xaff) only once both are in; every
  ability list waits for it (FUN_10223c90), and aix.dat merges the whole field.
- Type 0x14 (FUN_10223ec0): Monstrosity data in, the id one of the 16 moves with our form's bit (FUN_102231f0; our
  actor's +0x124 bits 1..3, set only by an 0x00D about a Monipulator, @0x2A & 7 while @0x3E != 0, 0x1009a185), and
  record +0xf <= main level. dat/actions.rs adds `tp16` (+0xc as u16, FUN_1014feb0 kind 9).
- Live (Lnxcsfix WAR 21 in 230): the trait list still fills (Defense Bonus, Resist Virus): LSB's login type 4 opens
  the gate.

From the research notes:
- The blocks (packet offset = G offset + 8). Type 3: @0x08 u16 G1+0 species (& 0x1ff); @0x0A u16 G1+2, bits 2..5 the
  race the profile shows (u32 @8 >> 0x12 & 0xf); @0x0C u8 G1+4, bits 0..1 the Monstrosity rank ("Mon" / "NM" / "HNM",
  table 0x10371594), 2..3 the gladiator rank ("Gla" / "CG" / "HCG"); @0x12 u16 G1+0xa infamy; @0x14 u32 G1+0xc prestige;
  @0x1c [64] G1+0x14 2-bit instinct counts per family (FUN_10087c30); @0x5c [128] G1+0x54 the level per species code <
  0x80 (FUN_10087b30; 0 = not owned). Type 4: @0x08 [128] G2+0 the levels of codes 0x80..0xff (LSB: only Slime 254 and
  Spriggan 255); @0x88 [12] G2+0x80 bought instincts (single bits); @0x94 [32] G2+0x8c variants owned (FUN_10087b70).
  FUN_10087bc0 counts owned species and variants.
- The move arrays: DAT_10483118 move + 0x600, DAT_10483138 unlock level, DAT_10483148 form flags; the ability bitfield
  G+0x2cde8 (0x0AC's 0xe0 bytes; G+0x2cf49 once in, G+0x2cf4a once the moves are).
- 0x0DF (0x100e9cc0): the party slot by @4 (G+0x57d8, 20 x 0x70): u16 @0x1c -> +0x4c, @0x1e / @0x1f -> +0x4e / +0x4f,
  slot +0x50 = 0 (the short name, rebuilt by FUN_10099730).

## Monstrosity, part 4: mp_pmode, the monster skill lists, the main menu (2026-10-26)

client/combat.rs (`mon`, `mon_items`, `mon_help`), magic.rs (mp_abisc / mp_mnabi rows, kind 9),
render/invwin.rs `push_tp_cost_box`, game_ui.rs `child_sprite`.
- mp_pmode replaces playermo in Monstrosity (registry flag 0x4000000; every opener and the engage broadcast). Layouts
  (FUN_10141070, table 0x103701a8): engaged 3 {Switch Target, Magic, Abilities, Disengage, Treasure, Check}, another
  target 2 {Attack, Magic, Abilities, Treasure, Check}, us 1 / none 0 {Chat, Magic, Abilities, Treasure}; Treasure only
  while the pool holds items. Frames "menu    actionm<n>" as playermo; the row labels are mp_pmode's own layout
  children (FUN_10118ad0(cmd + 1): keytops3 1 / 16 / 6 / 7 / 4 / 498 / 19 / 25). Help 0xe {0x16, 0x1f, 0x25, 0x19,
  0x2b5, 0x20, 0x1d, 0x1b}. Commands (FUN_101414b0 ..): Chat "/tell <shown name> " on any target and closes; Magic
  FUN_1022b220(0, 0, 0) (cast mode, every type, no trust exclusion); Abilities mp_abisc; Right on Chat / Magic opens
  chatctrl / magselec; no mouse-hold timer. Ours: codes 0x40 + n through the playermo path.
- mp_abisc (Monster Skills 0x14, Monster Abilities 1) and mp_mnabi (main menu row 5: Monster Traits 4, Monster
  Skills, Monster Abilities); help / titles from their layouts (0xe 0x2c0..0x2c2, 0xd 0x44); no abisortw.
- Type 0x14 rows use (FUN_10224b70 kind 9): TP below the u16 cost 7 0x5f, no 0x119 7 0x5b, level too low code 0xd
  (past table 0x10386124: no line, no sound); the status checks first (the Feretory is a Mog House zone: 7 0x44).
  subwindo kind 9 (FUN_1014feb0): "TP" at (5, 8), "%d / " our TP right-aligned at (0x47, 0x1a), the cost at (0x69,
  0x1a). Ctrl / Alt + W opens Monster Skills, + B nothing.
- Main menu in Monstrosity: row 2 "Customization" (windowps 644, help 0xe 0x2bc, title 0xd 0xa5), row 5 help 0xe
  0x2b5 and mp_mnabi, rows 6 / 10 disabled, row 12 always the Map; mgcmenu's rows open cast mode; socialme row 5 (Set
  Bazaar) disabled. Not done yet: row 1 (mp_stat) and row 2 (Customization) open nothing.
- Live (Lnxcsfix, Rabbit, in the Feretory): mp_pmode on ourselves {Chat, Magic, Abilities} with Chat's help;
  mp_abisc; Monster Skills listing Foot Kick ("Deals critical damage.", TP box "0 / 1000"); Enter: "You cannot use
  that command here." (the Feretory); the main menu with Customization and Party / Synthesis greyed; Ctrl+W. Rows
  restored afterwards.

## Monstrosity, part 5: mp_stat and mp_dead (2026-10-26)

client/status.rs (MP_STAT), render/invwin.rs `push_mon_stat`, client/mod.rs (`mon_dead_pick`,
ko_step), net.rs `NetCommand::HomePoint(status)`.
- Main menu Status in Monstrosity (FUN_10144d10(0)): "menu    mp_stat" (windowps 641, labels baked) at (16, 16) where
  persona would be, with level and statcom2. Contents (FUN_10144830) only with party record 0, the 0x119 and the
  Monstrosity data in: the short name clipped at (4, 7); "Lv%2d " (10 0x59, no job sprite; blue on 0x063 t2 bit 14)
  at (4, 0x18); {Mon, NM, HNM}[G1 +4 & 3] right-aligned at (0x67, 0x2a); infamy (G1 +0xa) at (0x67, 0x3a); HP / MP
  "%4d/" right-aligned at (0x46, 0x4b / 0x57) and the max at (0x48, ..) (red, keytops3 430 at (0x17, ..) when
  encumbered); TP at (0x4b, 99); STR..CHR "%4d" at (0x32, 0x74 + 13 i) with the bonus after. The level window sits
  0x14 lower (its +0x1c = 1: FUN_10147620 adds DAT_103716a4; 0x34 in Customization's mode 2). statcom2's Combat /
  Magic Skills are never enabled (FUN_10148be0).
- K.O. in Monstrosity (FUN_10096c90 -> FUN_10141a60): "menu    mp_dead" instead of the dead window: Retry (help 0xe
  0x2b7) / Cancel (0x2b6), title 0xd 0x39, "%d:%02d" to the deadline at (+0x4b, +6) (FUN_10141920). Enter (or a
  click) picks at once, no prompt: child 1 sends c2s 0x01A 0x0B StatusId 2 (Retry), child 2 StatusId 1 (Cancel)
  (ActionBuf @0xC, LSB HOMEPOINTMENU); the deadline passing is Cancel (FUN_10141a20). Outside Monstrosity StatusId 0.
- Live (Lnxcsfix, Rabbit, Feretory): mp_stat "Rabbit / Lv 1 / Mon.Rank Mon / Infamy 0 / HP 72/72 ..."; `!hp 0`:
  "Rabbit falls to the ground.", mp_dead with "Time Limit: 59:51", Down to Cancel ("End this bout of
  Monstrosity?"), Up, Enter on Retry: LSB zoned her back into the Feretory alive. The level window overlapped mp_stat's
  last row in that run; the 0x14 offset was traced and added after it (not seen live). Rows restored afterwards.

## Monstrosity, part 6: the refusals (2026-10-26)

Each read in the decompile.
- Text commands (FUN_10081230 -> FUN_10080d20, table 0x10357bb8): in Monstrosity /pcmd /acmd /join /decline /invite
  /autogroup /help /pet /item /heal /sit /sitchair /jump /fish /lastsynth /prcmd (ids 0x56..0x59, 0x5d, 0x5e, 0x21,
  0x2c, 0x22, 0x32..0x36, 0x9d, 0x61) are dropped without a line; /heal still runs while healing (status 0x21 / 7).
  Then FUN_10080d90 (the second list, 0x56..0x59 / 0x5d / 0x5e): with only us and trusts, group 7 0x9e (was only in
  /pcmd and /acmd).
- iuse's Use is off by FUN_10097d50 (ours tested main job 23 only). Equip sets, /lockstyle, /lockstyleset do nothing
  (FUN_101a7af0 / 7df0 / 8030 return 0). mcrmenu's Edit Equip. Set (child 2, FUN_101a6490) and mcresmn's Set appearance
  (child 8, FUN_101a72e0) are off. Config Misc. 3's style lock rows 3 / 4 are off (FUN_1019b8c0 / FUN_1019b900;
  ConfigUi.mon). mix.dat is not written on leaving the field (FUN_101ab7d0). Ctrl / Alt + B does nothing (part 4).
- Not tried live.

## Monstrosity, part 7: the dice colours (2026-10-26)

- FUN_1020f740 / FUN_101ec800 for a type-7 item with teach kind 2 (record +0x1554 = 2, the Corsair dice): green
  0x80509050 when FUN_10223360(+0x1558) holds, bit n + 0x200 of FUN_100e6020 (0x0AC plus the Monstrosity moves, so
  only after a 0x063 type 4); never yellow. shop.rs `ability_known`. Not seen live (no LSB dice shop).

## Monstrosity, part 8: the engaged camera and Ctrl+F8 (2026-10-26)

- FUN_1001ee60 (all.c 23040..23077), the locked branch: in Monstrosity the camera actor of model kind 2 / 7 adds its
  box (vtable +0x3c8 (1), skeleton box 1) wider side x 1.5 (_DAT_1032a3ac) to the 0.125 x distance term of near /
  far, and the cone angle is x 3.0 (_DAT_10329d38). target.rs `mon_extent`, step_camera. Outside it the lock mode 2
  terms (_DAT_10456dac) stay unmodelled.
- FUN_10083f20 kind 2 (Ctrl+F8, FUN_10083f00): both on Belligerency sides 8 / 9: another side (FUN_1008e8d0); else a
  Monipulator never, the rest by FUN_101cc220 (ours used the monster flag). Kinds 0 / 1 (F9 / F10) were already PCs /
  non-PCs. Not modelled: two disguised actors (+0x1d0 bit 10) on one team.
- The 0x00D hitbox (@0x43 x 0.1 -> +0x208): nothing of ours reads a hitbox yet, so not parsed.
- Not seen live (no Monipulator fight).

## Monstrosity, part 9: /monsterskill (2026-10-26)

- Command id 0x27 (/monsterskill, /ms; flags 0x101) -> FUN_1007bad0: gate 0x7f (FUN_101cc0d0), the name among our 16
  moves (FUN_10223240 over DAT_10483118), the target (FUN_1007a1c0), an id in 0x700..0xaff: c2s 0x01A action 0x19 with
  u32 @0xc = id - 0x600 (0 stays 0); the level and TP are not checked here (the list checks them). The dry run
  (DAT_1047d498, the target arrow) is not modelled. textcmd.rs `monster_skill`; the Monster Skills list runs it.

## Synthesis: the 23 s rule (2026-10-26)

- FUN_101e15e0 stamps tskill1 +0x74 (FUN_100dc130, seconds) when FUN_101e0770 sends a request; FUN_101e15c0 is "less than
  0x17 s since". While it holds, cmbmenu's rows 1 / 2 (FUN_101e28d0) and the main menu's Synthesis (FUN_10140090 /
  FUN_10140270: state 5, else 0xb) are off, answered or not. Ours tested the request state, which ends with the answer;
  now synth::menu_off reads the send time (kept over zones), and menu_disabled adds row 10.

## Monstrosity, part 10: Customization (2026-10-27)

client/moncustom.rs; status.rs `draw_mon_custom`; mod.rs (main menu row 2, keys, mouse, Num+, bars, prompts); items'
info window mode 3; scrollbar Owner::MonCustom.
- Main menu row 2 in Monstrosity (FUN_10141ba0): the pending buffer from 0x044, mp_stat mode 1 at its layout place
  (16, 48) with titlewin kept ("Customization"), level mode 2 (+0x34: (16, 260)), mp_cstm, mp_mncst on top with its
  remembered cursor. Only mp_mncst's Escape closes them all; the main menu resumes.
- Species: the list (Refine by Type, then file 81's `mon_` order, owned only, the Lv column), the record's text in the
  help line, the current species green; another family asks 0xe 0x2c5 (default No); the same or an unknown base
  refuses (0004). mp_mntp2 sets both lists' type filter (rows 3..5, 7..11, 16..18 disabled).
- Faculties: mp_cstm's grid (slot i <-> child {1, 4, 7, 10, 2, 5, 8, 11, 3, 6, 9, 12}, wrapping links), the species
  icon on child 13, the ten 0x061 fields at the equipment window's places + 4; the cost panel (bluehelp 112 x 88 in
  level's place: 9 0x102 "Cost", used / cap from 0x044); the instinct list (Type, Refine by Cost, 9 0xe3 "(Remove
  All)", the catalogues 0xeff8..0xeffe owned, greyed when the points left cannot pay); slot then instinct or instinct
  then slot equips (FUN_10141cc0: the same one on its slot removes, set elsewhere or over the cap 0004); Remove All
  asks 9 0x101; mp_kncst edits min / max (arrows +-1 / +-10, Keep, Cancel, Reset 1..50); iteminfo mode 3 at
  (130, 260) with the id alone; Num+ between the grid and the list. mp_cstm draws no cursor while unfocused (+0x63 =
  0); a slot picked first stays marked.
- Naming: mp_mnnm's two rows, the 249 prefixes (the empty one first), descriptors 1 / 2 into the packet.
- Commit: c2s 0x102 (flags 1 species, 4 instincts, 8 / 0x10 descriptors) at most once a second *(inf: retail's 30
  frames)*, only in the Feretory (elsewhere the change is dropped); a species commit plays 'star' (file 70589) on us
  and greys mp_mncst until it ends.
- A changed look waits while its actor is held (FUN_10095dd0 runs only when FUN_10095850 says free: busy +0x11c = 0,
  set by ops 0x1f / 0x20 / 0x59 and the loads) and then makes the actor anew (FUN_10092900 deletes the model,
  FUN_1008f740 builds one at colour 0x80808080). The star holds us 130 ticks (op 0x1f) and fades the old model to
  0x00808080 (op 0x29, 35 ticks): ours applied the look at once, so the new model took the fade and stayed invisible.
  Now held looks wait (World.held_looks) and a rebuilt actor's colour starts over. *(Not modelled: FUN_10095850's
  status / flag conditions besides the busy count.)*
- Live (Lnxcsfix, Feretory, `!addallmonstrosity`, rows restored after): the windows at their places, species list
  order and Lv 99, Rabbit -> Lapinion (same family, no prompt): star, the Rabbit fades, Lapinion appears at the hold's
  end; Rabbit Ins. II equipped (cost 0 / 11 -> 4 / 11, DEX +5 from 0x061, iteminfo "HP+3% DEX+5 Evasion+15 Cost:4");
  the names list; Escape back to the main menu.
- The title "Customization" shows clipped: any title is cut at titlewin's width - 8 (as "Treasure Pool").
- LSB (report only): 0x044's rank and descriptors stay 0 (the cap reads level + 10 for every rank); its 0x102 handler
  takes only the first of species / instincts / descriptors (else-if), so two changes inside one commit window lose
  the later ones.

From the research notes:
- Registry (flags 0x00020002 for the Customization windows: their handler closes them): mp_stat (16, 48) 112x210,
  group 0x10; mp_cstm (130, 48) 182x210; mp_mncst (384, 48) 112x58 and mp_invnt (314, 48) 182x210, group 0x81 (with
  menuwind: the list suspends mp_mncst and the main menu); mp_mnnm, mp_mntp2, mp_kncst at (384, 48); level mode 2 at
  +0x34; bluehelp resized to level's rect. mp_stwin, mp_cost and mp_help have no registry row (dead layouts).
- Help (group 0xe) / titles (0xd): mp_mncst rows 0x2bd / 0x2be / 0x2bf, title 0xa5 "Customization" (mp_invnt, mp_cstm
  and mp_mnnm too); mp_mntp2 0x2c3, title 0x69 "Refine by Type"; mp_kncst rows 1..3 0x328, row 4 0x17b, title 0x69
  (sic); main menu row 2 0x2bc.
- 0x044 MON block (valid when @4 == 0x17): @8 species, @0xA rank (the cost cap tier), @0xC 12 x u16 instincts (item
  0x7400 + n), @0x24 / @0x25 descriptors. Cap FUN_100fda60 = level + 10 / 30 / 50 for rank 0 / 1 / 2 (any other:
  level); used = the 0x044 slots' costs (0 and 0xffff cost 0).
- Owned instinct n (FUN_100fdad0): n < 0x300 when the 2-bit count of species n / 3 (0x063 t3 @0x1c, dword[s >> 4] >>
  (s & 15) x 2) > n % 3; 0x300..0x35f the bought bit (t4 @0x88); else not. A species is owned when its level (t3 @0x5c
  / t4 @8) is non-zero; variants (>= 0x100) by the t4 @0x94 bit.
- Records: species 0xf000 + code: +8 the name ("Rabbit" for every variant), +0x2a the base species, the first string
  the help line ("Lapinion (Rabbit)"); instincts 0x7400 + n: +0x1c cost (0xff when the record is not in); catalogues
  0xeff8..0xeffe {u16 count, u16 0, count x {u16 item, u16 cost}} (cost 255 unused) give the list's order. Species
  types 1..19: DLL 0x10370280, 0x200 bytes just before the prefix table 0x10370480.
- Equip FUN_10141cc0: the same instinct on its slot -> 0xffff (remove); one already in any 0x044 or pending slot
  fails; then the effective set must cost <= the cap, else the pending slots are restored. Remove All: 0xffff where
  the 0x044 slot is set.
- mp_kncst while a field is edited: Down -1, Up +1, Right -10, Left +10 (sic); min 1.., max ..50; silent.
- LSB validates slots 3..799; retail lists bought instincts up to 0x35f (863): an n >= 800 fails the whole packet.
- Unclear: the list's +0x5c tag (5 / 9 / 7, never read); whether per-frame hooks run for a suspended window; the texts
  on the sprite labels; iteminfo's rows for instinct records (item type 0x1e); whether other servers fill 0x044 @0xA
  and @0x24 / @0x25.

## Chocobo racing (2026-10-28)

Addresses and LSB's flows below. Supersedes "0xf..0x12 chocobo race windows:
host effects only so far" under op 0xb4.

- Op 0xb4 0xf (FUN_10209430): the toteboard "menu    chocobor" for attendant colour (u8) val@2, betting closing in
  val@4 seconds (+0x24 = s x 60 ticks), grade -1, refresh countdown 0; 0x10 closes it. Op 0xb4 0x11 (FUN_10209890):
  the race card "menu    racecard" (colour val@2; val@4 unread); 0x12 closes it. Both windows take no input.
- c2s 0x09B {i32 colour (sign-extended), u32 kind}: kind 1 from the toteboard's per-frame (FUN_102095b0), kind 2 once
  at the race card's init. FUN_100fc3c0 refuses an id sent within 1000 ms.
- Toteboard refresh (FUN_102095b0): both countdowns go down by the frame's ticks; when the refresh one is below 0 it
  re-arms from s = left / 60: s < 0 0x8700 as i16 (negative: every frame, cut to 1 / s by the throttle), s < 60 600,
  s < 180 900, else 1800; then asks.
- s2c 0x073 (LAB_100ec140 -> FUN_10209530): 28 u16 odds @0x10 (pairs 1-2 .. 7-8), tiers by < 200 / 1000 / 3000 /
  6000 -> 0 / 1 / 2 / 3 (colours 0x80509050 / 0x80808080 / 0x80909040 / 0x80804020), Ident @8 = race no. (bits 0..17)
  and grade (18..31). Language slot 0x1c names the grade ("C3 Chocobo Race"). LSB sends 50000 for a pair with no bet.
- s2c 0x074 (LAB_100ec190): byte @0x10 mode: 1 zero the store, 2 0x60 bytes of params at 12 x byte @0x11, 3 0xa0
  bytes of {u32 flags, char name[16]} at 20 x byte @0x11, 4 done (the card draws from then on).
- Toteboard draw (FUN_10209660): title group 10 0x66 "%s (Race No. %d)" at (x0 + 0x10, y0 + 0x18); the countdown
  right-aligned at (x1 - 0x10, y0 + 0x2c): 11 0xbb closed, 11 0xba under 60 ticks, else 10 0x65 "Betting ends in (%s)";
  the odds in fontshp right-aligned, columns (102, 83) (182, 83) (262, 83) (342, 83) (342, 179) (262, 195) (182, 211),
  16 px a row; while open 10 0x64 "Toteboard updated in (%s)" at (x1 - 4, y1 - 0x14) in 0x80404040.
- Race card draw (FUN_10209920 x 8, 30 px apart): name (x + 0x20, y + 5); keytops3 455 + rank (stat >> 5) for STR /
  END / DSC / RCP at x + 0x3a / 0x68 / 0x99 / 0xcb, y + 0x12; crest 434 + (flags & 3) when not 0 at (x + 0xe0, y + 8);
  colour ball 439 + (DNA >> 25 & 7) and gender 444 + bit 24 at (x + 0xf0, y + 8); weather 462 + (DNA >> 20 & 0xf) for
  1..8 at (x + 0x100, y + 8); abilities 448 + (DNA >> 9 & 0xf) / (>> 13) when not 0 at (x + 0x114, y + 7 / 0x11);
  orders 446 + (byte 0 & 0xf) at (x + 0x14d, y + 8).
- s2c 0x069 (LAB_100f9ba0): byte @4 mode 1 race params (2 x u32 @8), 2 chocobos (12 bytes each), 3 sections (32 x
  12), 4 the result (8 place nibbles), each clearing the download flag at S+0x3bde8; 5 sets it. Op 0xbf (FUN_100bbd80,
  val@2 unread, no frame end) reads it: sub 0 race param val@4 -> set@6, 0x20 chocobo val@4 dword val@6 -> set@8, 0x40
  section, 0x60 the result; 0 until the flag is set or out of range.
- Ours: client/racing.rs (store, list, board, card, request, step, draw), op 0xbf in event_vm.rs (Host::race_value),
  the windows drawn in both UIs (classic art; no modern panel yet *(our choice)*).
- Live (Lnxcsfix, Chocobo Circuit, classic): Jadamo's toteboard "C3 Chocobo Race (Race No. 144185)", "Betting ends in
  (3:23)", 28 odds of 50000 in orange, "Toteboard updated in (0:23)" counting down; the race card's 8 rows match the
  paddock (Gelber red, rainy days, Auto-Regen). Event 210 (the broadcast at hh:05:59 / :20:59 / :35:59 / :50:59 UTC)
  runs to its end with the chocobos dressed from op 0xbf 0x20 (colours as the card). Modern UI (the classic windows,
  as every retail window without a modern counterpart): the toteboard "C2 Chocobo Race (Race No. 144190)", "Betting
  ends in (12:32)", and the card; the 22:50:59 broadcast with the framed race cameras and the entrants' names (below).

From the research notes:
- Handlers: DAT_1066443c (toteboard, 0x88 bytes) and DAT_10664440 (race card, 0x28), both made by FUN_10209300.
  Toteboard vtable 0x1033b340 (base 0x10333360): +0 FUN_102093a0 dtor (deletes the card's too), +4 FUN_10209510 init
  (the rect, FUN_10118f70), +0x10 FUN_10209660 draw, +0x28 FUN_102095b0 per frame (every live handler, suspended or
  not); input and close slots are the base no-ops. Fields: +0x14..+0x1b rect, +0x1c colour (i8), +0x1e refresh (i16
  ticks), +0x20 race no., +0x24 betting (i32 ticks), +0x28 grade (-1 unknown), +0x2c odds u16[28], +0x64 tiers
  u8[28], +0x80 name string, +0x84 name loader. Race card vtable 0x1033b2f8: +4 FUN_102098f0 init (+0x20 = +0x24 = 0,
  sends kind 2), +0x10 FUN_10209b40 draw; no per-frame: one request per open, no refresh.
- 0xf (FUN_10209430) also sets +0x80 = 0 and makes the name loader (FUN_101c8260: a 10-entry cache over language slot
  0x1c, English file 55688). The race no. and odds are not reset: the last board shows until the first 0x073 *(inf:
  zero on the session's first open)*. 0x10 (FUN_102094d0) closes and frees the loader; 0x12 is FUN_102098b0. Events
  210 and 355 begin with `b4 10`, `b4 12`.
- Race names (slot 0x1c, entry = grade): 0 "CS Event Race", 1..10 "Race Type NN", 0xb "Altana Cup II", 0xc "C1
  Crystal Stakes", 0xd..0xf "C2".."C4 Chocobo Race", the rest "."; loaded asynchronously by the per-frame
  (FUN_101c8450(grade)) once the grade is known. Countdown (FUN_101c93c0): "%d:%02d", from 3600 s "%d:%02d:%02d"; 11
  0xbb "Bet placement closed", 11 0xba "Bet placement ending momentarily".
- Throttle: per packet id, DAT_104dfd94 +0x43e34 + id x 4 = 1000 ms for every id (FUN_100f9940); both windows share
  0x9b. A refused request still re-arms the refresh countdown; when the race card asked less than 1 s before the
  board opened, the board's first request is dropped and it keeps stale or zero odds up to 30 s (retail quirk).
  Callbacks: kind 1 S+0x3c130 = LAB_10209520, kind 2 S+0x3c138 = LAB_102098d0, never cleared (a late answer updates a
  closed window's handler).
- Store (S = DAT_104dfd98): +0x3bde8 download flag, +0x3bdec race params [2], +0x3bdf4 chocobos 8 x 12, +0x3be54
  sections 32 x 12, +0x3bfd4 result, +0x3bfd8 the 0x073 copy (0x11 dwords from p+4: SlotIndex unread, Ident, padding,
  odds), +0x3c01c the 0x074 store (0x114 bytes). FUN_100f9940 (session start) zeroes it *(inf: so per zone)*.
- 0x074: mode 1 also stores u32 @0x14 / @0x18 at R+0xc / R+0x10 (unread); mode 4 copies @4 / @8 / u16 @0xc to R+0 /
  +4 / +8 and sets R+0xa bit 4 (unread), then the callback (handler +0x24 = names, +0x20 = params). The card draws
  straight from the store, so a later mode 1 blanks it. LSB writes Mode as u16, so the index byte @0x11 is 0; it sends
  modes 1..4 per request, only 1 and 4 before the race is posted (8 empty rows: no names, rank-0 letters, yellow male
  balls).
- 0x069: byte @5 ParamIndex (a record index), byte @6 ParamSize, data at @8; retail never bounds-checks (ours
  clamps). Op 0xbf: sub 0 len 8 (index 0..1), 0x20 len 10 (chocobo < 8, dword 0..2), 0x40 len 10 (section < 32, dword
  0..2), 0x60 len 8 (val@4 0); signed compares, so a negative index reads before the array in retail (ours clamps); a
  failed check writes 0 (debug print); any other sub neither writes nor advances (never seen). Accessors FUN_100f97c0 /
  FUN_100f97f0 / FUN_100f9820 / FUN_100f9850 give NULL (0) until the flag.
- Records (as LSB builds them; the scripts and the card agree): chocobo byte 0 orders (low nibble 0 Sprint, 1 Keep
  Pace, 2 Final Spurt) | item << 4; bytes 4..7 STR, END, DSC (bit 0 trait, 1..4 RP, 5..7 rank), RCP (0..4 RP, 5..7
  rank); u32 @8 DNA: bits 0..8 DNA1..3, 9..12 ability 1, 13..16 ability 2, 17..19 temperament, 20..23 weather, 24
  gender, 25..27 colour, 28..30 jockey size. Section: From u8[4] (8 nibbles, track position, chocobo 0 low), To u8[4],
  {User mask, Targets mask, Param, Type: 0 straining, 1..9 items, 0x20 start, 0x21 accident}. Result: 8 place nibbles
  (0 first). Race param 0: bits 0..4 entrants, 5..8 weather; zone 70 never reads param 1.
- Registry rows 162 / 163: flags 0x00030000, layer 2, group 0x5c (gaugewin, buff, query and fulllog step back
  through the group walk); flag 0x20000 closes every 0x40000 window (mcr1pall, mcr2pall, mcr1long, mcr2long, cnttime).
  Layouts (file 39542): (16, 48) 366 x 248, one element, no cursor stops; chocobor windowps 600 (the board art, its text
  baked in), racecard "menu    frames" 152 (framesus 152 in English).
- keytops3 sprites, named from the art only *(inf)*: 435..437 San d'Oria / Bastok / Windurst crests (name u32 @0 & 3
  = affiliation; LSB sends 0, so not seen live; 434 never drawn, 438 Jeuno out of reach); 439..443 balls yellow,
  black, blue, red, green (LSB colours 0..4); 444 / 445 male / female; 446..448 orders Sprint / Keep Pace / Final
  Spurt; 449..454 abilities Gallop, Canter, Burrow, Bore, Auto-Regen, Treasure Finder; 455..462 ranks F, E, D, C, B,
  A, S, SS; 463..470 weathers 1..8 (fire .. dark).
- Op 0xb4 0xf..0x12 and op 0xbf occur in zone 70 only (104 and 133 sites over zones 0..299). Not seen live: events
  100, 115, 116, 427, 458, 469, 479, 488, 497 (the player-chocobo races, which read the 0x069 store; LSB never starts
  them) and zone-actor events 355 / 406.
- LSB: a race every 900 s; bets close 47 s into the slot, the race runs 359..555 s; colour = race no. % 4, grade C4
  C3 C3 C2 C4 C3 C2 C1 by race no. % 8 (Ident grade 11..15); odds min(75 x all quills / pair quills, 49999), 50000 no
  bet. Event 210 polls update option 5 up to 30 times (Z9 -4 one more try, -5 / -6 stop); LSB answers only after the
  race has run *(inf: else the update never returns)*. Options 274 / 530 name entries 1..4 / 5..8 (s2c 0x05D), 17 the
  payout.

## MonStat idles: dft / df1, ark, hsr (2026-10-28)

Supersedes "Not done: the idle variants +0x1a8 / +0x1ac" under "Motion name bases".

- 0x00E (asm 0x1009be45..): with Flags1 bit 0 (byte @0x20, the monster flag) and Flags3 bit 26 (u32 @0x28) both
  clear, byte @0x2a bits 0..1 (LSB Flags3.MonStat) go to actor +0x124 bits 13..14; otherwise @0x2a is the
  sub-animation. FUN_10087dc0 reads them (or +0x12c bits 20..21 while +0x12c bit 19 is set: FUN_10087d80 /
  FUN_10087db0, an event-side override; not modelled).
- FUN_1008a1a0 with MonStat 2: idle +0x1a4 and +0x1a8 'dft ', the variant +0x1ac 'df1 ', walk +0x1b0 'ark ', run +0x1b4
  'hsr ', ignoring the bases. Otherwise all three idles take the base (+0x190, or +0x194 / +0x1a0 by state) and
  +0x1ac = +0x190 for statuses 2 / 7 on SubKind 0 models 0x3c0..0x3c9, 0x979..0x97d, 0x9bf..0x9c3.
- FUN_1008da00 per frame, for an NPC (UniqueNo high byte) not in statuses 3..5 (also +0x120 bits 7 / 13 clear and
  +0x170 = 0, and not those models in 2 / 7): +0x1ba -= the frame's ticks; below 0 it re-arms at 600 + rand % 600 and
  the idle becomes +0x1a8 or +0x1ac by rand & 1. Only MonStat 2 makes the two differ.
- Ours: net::EntityUpdate::mon_stat, Entity::mon_stat / idle_swap; a change marks the actor for a rebase, which takes
  the four names (and drops them again when MonStat leaves 2); actmotion::idle_swap. LSB never sets MonStat. A race
  model (Elvaan F) has no dft / df1 / ark (npc-shot: bind pose), so the motions belong to particular NPC models *(inf:
  not found yet)*.

## Moblin Maze Mongers: the Maze Tabula editor (2026-10-28)

FFXiMain 30261006_0. Corrections: "s2c 0x0AD and 0x0B5" (net.md) says the
maze window "only opens from the MMM NPC's event" and that ours does not keep 0x0AD: the window is the Maze Tabula
editor, opened by using a tabula (no packet) and by event op 0x71 0x20 (view only); both done now. The op 0x71 line
in "Event VM" listing 0x20 / 0x21 as not done: done.
- dat/maze.rs: the shapes (table 0x103850a8: w, h, four 4 x 4 rotation masks, rotation 1 a quarter turn clockwise),
  cell masks (FUN_101fda30), the clamp (FUN_101fdb40), the extdata bit stream (voucher index + 1 in bits 0..6, the
  anchor mask in 7..31 = the first cell of each rune in row-major order, rune k's index + 1 in 32 + 9 k and rotation in
  140 + 2 k; FUN_101fd290 decodes, FUN_101fd600 encodes), the rune count and d5's (%d). Tested on the vector below.
- K7000 records keep their 64-byte block (Item::maze): a tabula's 25 cells (-1 empty, < -1 blocked, 0..7 an
  element), a voucher's allowed-rune bits (byte n >> 3, bit n & 7: FUN_101fe4d0), a rune's element (0xff none) and
  shape. File 92 (prvdungp, prvdunsi, the prvdunge library, tex4) loads with the UI (FUN_101cc620(0x5c)).
- client/maze.rs: s2c 0x0AD's store (vouchers 8 bytes, runes 64), cleared at zone change. iuse Use / the direct list
  on type 0x16 opens the editor, 0x17 views (FUN_101fcf60); the event op opens a view with no slot and 0x21 closes it.
  bluinven at (16, 48) (group 0x10) fed by the maze list: the vouchers (green the current), the Type row and the
  learned runes (grey not allowed by the voucher, green placed, orange held), or the placed runes in view mode;
  bluehelp at (16, 240) (group 8) with the voucher's description or the rune's text for the voucher (language slot
  0x26, entry rune index x 64 + voucher index); prvdunsi's 11 shape buttons filter the runes. Keys: Escape
  silent (runes -> vouchers, else close), Enter on another voucher asks group 9 0xf6 (default No), a rune is carried
  to the grid (its last place, rotation 0; a placed one is picked up), arrows move it clamped (SE 0001), key
  function 0x18 (Num-) turns it (SE 0015), Enter places it unless a cell is taken (SE 0004), Escape drops it (SE 0003;
  a picked-up rune is gone). The list's cursor on a placed rune pulses it on the grid (hover). View mode's Enter goes
  on to the event's message.
- Drawing (FUN_101fe0b0, classic): the voucher's icon at (8, 16) and name at (44, 24) in green; the placed runes;
  sprite 1 on blocked cells and the element gaiji at (5, 5) at quarter alpha; the placed runes again faded
  (0x50808080), or with the glint on a cell of their element; the held rune lifted at the pulse's alpha, carried with
  a shadow at (3, 3). Sprite prvdunge 3 + 11 element + shape (element 8 none), turned by quarter turns through the
  2 x 2 matrix about its origin and moved by (h, 0) / (w, h) / (0, w). Pulse 0x60..0xa0 by 8, glint 0x30..0x7f by
  2, stepped 30 times a second *(inf)*. The item list (inventor) is not drawn while the editor is up *(inf: retail's
  bluinven covers it exactly)*; prvdungp's 0x20000 flag joins the windows that stop Num+'s log focus.
- c2s 0x0D8 when an edited tabula closes and its encoding changed: {ActIndex, tabula, slot, UniqueNo, the 24
  bytes}, dropped within a second of the last. The event start closes the windows and keeps the state; the event end
  saves it (retail's late 0x0D8) and closes any open view.
- iteminfo: "<Maze Voucher 01 [3]>" for an M tabula, "[3](0)" for an R one, from the extdata.
- Modern (modern/maze.rs): the list (or the 11 shapes, each with its mask drawn) beside a 5 x 5 grid of 44 px cells
  (blocked crossed, element cells faint with the initial, placed runes in their element's colour, gold-edged on a
  cell of their element, the held one teal / red by whether it fits), the rune or voucher text under it. Mouse:
  rows hover and click; while carrying, a cell moves the rune there, a click places, a right click drops, the wheel
  or a middle click turns.
- Live (Lnxcsfix, both UIs; the unlocks written to char_unlocks before login, restored after): M01 opened with the
  two learned vouchers, 021 / 106 / 109 listed, 021 carried, moved, turned and placed, 106 refused over a taken and a
  blocked cell, the voucher prompt (No kept the runes), the T filter left 106; closing sent 0x0D8 and LSB's map
  server logged "GP_CLI_COMMAND_DUNGEON_PARAM: Not implemented. ActIndex: 1026, Param1: 28672, Param2: 6" (LSB does
  not store it: the tabula reopens empty). R01 with the test vector in its extdata: iteminfo "Maze Voucher 01
  [3](0)", the view listed the three runes, the hover pulse and texts. The event op: event-run 245 0x4e21 gives item
  28704 and dwords 0x90008001, 0x01b4d415, 0, 0, 0x00011000, 0 (the same vector); LSB never starts these events.
- Live, classic, M02: the mouse (a click on the voucher row and on rune 021, Num-, a cell hovered, a click placed it)
  and the glint on Fire's cell (cell 6) under the placed Fire rune; M02's Lightning / Wind / Light marks and blocked
  cells 4, 12, 20 drawn.

From the research notes:
- Paths: iuse Use (FUN_101f33a0) on type 0x16 -> FUN_101fcf60(0, slot), 0x17 -> (1, slot), then iuse closes (no status
  gate, no prompt, no packet); the direct list (FUN_101f0a10) the same, with SE 0002. FUN_101fcf60 reads the slot's
  extdata (FUN_101cb7a0) and id (FUN_101cb830) -> FUN_101fcec0(mode, item, six dwords, slot). Op 0x71 0x20 (len 16,
  FUN_100b93e0): seven values, item = val@2, the dwords val@4..@0xe, mode 1, slot -1, ends the frame; 0x21 (len 2,
  FUN_100b9470) -> FUN_101fcfb0.
- Items: 0x16 Maze Tabula M01..M03 (0x7000..0x7002), 0x17 R01..R03 (0x7020..0x7022), 0x18 vouchers 01..09
  (0x7040..0x7048), 0x19 runes (100 named in 0x7080..0x70f6, "001".."119"). Grids: M01 / R01 blocked 6, 18; M02 / R02
  blocked 4, 12, 20, Fire @6, Lightning @8, Wind @16, Light @18; M03 / R03 blocked 10, 12, 14, Ice @3, Dark @6, Water
  @18, Earth @21. Runes each voucher allows: 01 48, 02 48, 03 45, 04 32, 05 30, 06 46, 07 62, 08 17, 09 37.
- The event sites (zone 245 only, 46: 23 opens and 23 closes, each open, message, wait, close): Chatnachoq 0x4e3e (a
  preview with empty extdata), the Maze Mongers Shopfront 0x4e21 (Z2 bits 0..15 the tabula, Z3..Z8 its extdata: an
  order), Duplidoc 0x4e28 (a copy) / 0x4e29 (register), and the Duplidoc copies. LSB scripts none of them.
- Handler DAT_10663aac (0x118 bytes, ctor FUN_101fd000, vtable 0x1033aab0: +4 init FUN_101fd150, +8 close hook
  FUN_101fd1d0 (closes bluinven and bluehelp), +0x10 draw FUN_101fe0b0, +0x18 messages FUN_101fe290, +0x28 per frame
  FUN_101fdfe0): +0x14 mode, +0x15 grid set up, +0x16 decoded, +0x17 slot, +0x18 tabula, +0x1a glint, +0x1c pulse,
  +0x1e held draw mode (1 hover, 2 carried), +0x1f pulse step, +0x24 rect, +0x2c / +0x2e grid origin (rect + 0x28,
  0x38), +0x30 voucher, +0x32 held rune, +0x34 / +0x35 col / row, +0x36 rotation, +0x38 shape pointer, +0x3c..+0x53
  the extdata, +0x54 occupied mask (bit 24 - c), +0x58 + 16 k (k < 12) placed runes {cell mask, rune (0xffff empty),
  shape pointer, col, row, rotation}. The init opens bluinven at (16, 48) group 0x10 (source mode 0 edit, 2 view) and
  needs the prvdunge library (FUN_101c8c30(0x11)); FUN_101fcec0 then opens bluehelp at (16, 240) group 8
  (FUN_101ec220) and focuses the list.
- Per frame: the grid (FUN_101fd980: blocked cells into +0x54; waits for the record), then the decode (retried while a
  rune has no shape), then one rune's shape byte cached a frame (DAT_10663aa8 counts, DAT_106638a8 = element (0xff ->
  8) | shape << 4), never reset: retail draws a tabula using rune 119 only about 119 frames after the session's first
  open.
- The list source DAT_10663ab4 (vtable 0x1033aaf8; columns DAT_1038509c {0, 0x12, 0xa0}; open FUN_101fe9a0: titlewin
  slot 2 0xd 0x96 "Tabula", bluinven +0x40 = 0xc 0x54 " ", filter -1, a 10-entry d_msg loader of slot 0x26; close
  FUN_101fea40; update FUN_101feab0; rows FUN_101fe930; messages FUN_101febf0): +0x10 mode, +0x11 filter, +0x12 cursor
  reset. prvdunsi DAT_10663ab0 (vtable 0x1033aa68): help override 0xe 0x2a4; Enter sets the filter to child - 1 and
  closes.
- Registry: bluinven row 152 (flags 0x2, group set to 0x10), bluehelp 153 (0x3, group 8), prvdungp 160 (0x00420002,
  group 0xc1; its flag 0x20000 closes the 0x40000 windows mcr1pall, mcr2pall, mcr1long, mcr2long, cnttime), prvdunsi
  161. Layouts (file 92): prvdungp (200, 48) 182 x 190, cells 24 x 24 at (40 + 24 c, 56 + 24 r) (child 1 + 5 r + c,
  prvdunge 2 at alpha 0, no cursor sprite); prvdunsi (440, 48) 56 x 188, children 1..11 = prvdunge 102..112; bluinven
  (16, 48) 182 x 190, 10 rows 18 apart; bluehelp (16, 240) 366 x 56, growing down.
- Cell mask (FUN_101fda30): base = the sum over r = 0..3 of ((m >> (12 - 4 r)) & 0xf) << (21 - 5 r); cells = base >>
  (5 row + col). Decode, per anchor: col = c % 5, row = c / 5; with the rotated mask, bit 15 clear -> col - 1, bits 15
  and 14 clear -> col - 2 (the anchor is the top row's first cell); a refused placement is skipped. Encode: 0 without
  a voucher; d0 = (voucher - 0x3f) & 0x7f; cells 0..24, each taking the first unused placed rune covering it (list
  order); d5 bits 4.. stay 0. Bits 164..170 (d5 >> 4 & 0x7f) are the R iteminfo's "(%d)" *(inferred: server-set)*;
  171..191 unread.
- Test vector (voucher 01; rune 21, the Fire corner, at (0, 0) rotation 1; 106, T, at (3, 0) rotation 0; 109, S, at
  (0, 3) rotation 1; anchors 0, 3, 16): `01 80 00 90 15 d4 b4 01 00 00 00 00 00 00 00 00 00 10 01 00 00 00 00 00` =
  {0x90008001, 0x01b4d415, 0, 0, 0x00011000, 0}.
- Keys: message 7 = key function 0x18 (Num-, or - with Ctrl / Alt; a middle-button release *(inferred)*), 9 the
  pointer onto another child. The list takes only 5 / 6 (the rest is bluinven's base: 10 rows, no wrap, Left / Right a
  page). Enter in view mode forwards message 5 to rem4line / rem4li2 when open; the Type row (value 0) opens prvdunsi
  (filter -1, SE 0002); a grey row SE 0004; a voucher: none yet or the same -> FUN_101fd1f0(v, 1 / 0) (1 clears the
  runes), rune mode, SE 0002; another -> comyn 9 0xf6 (default No; Yes clears and resets the filter); a rune:
  FUN_101fd220(r, 2) and the grid focused, SE 0002 (shape not cached: SE 0004). Pointer message 9 moves the held
  rune's top-left to cell c - 1.
- Help (FUN_101feab0): below 0x7040 cleared; a voucher its description; a rune (not mode 0) entry (v - 0x7080) x 64 +
  (voucher - 0x7040) of slot 0x26 (file 55691 en, 32768 entries), empty until loaded. Then, focused and +0x32 != v: a
  placed rune pulses (FUN_101fd220(v, 1)), else nothing held.
- c2s 0x0D8 (FUN_100ec3f0, 0x28 bytes): @4 our ActIndex, @6 the tabula id, @8 the slot, @9..@0xb unwritten *(inferred:
  0)*, @0xc our UniqueNo, @0x10..@0x27 the extdata; FUN_100fc3c0(0xd8, 0, 0) drops it within 1000 ms of the last (the
  edit is lost). The client keeps its copy of the extdata as it was.
- The event end FUN_100ae3f0 (0x100ae931) calls FUN_101fcfb0 whether or not the window is open; the event start's
  broadcast 0x800 closes prvdungp without saving *(inferred: not re-traced)*, so the event end sends the edit late (a
  retail quirk). Retail's handler is operator_new'd and FUN_101fd000 sets no +0x14..+0x17 *(inferred)*: an event end
  before any tabula was opened reads garbage.
- Drawing: list rows (FUN_101fe580) a half-size icon at the row's x, the name at x + 0x12 (y + 2); mode 0 green
  0x80509050 the current voucher (its row is the cursor target), else 0x80808080, help 0xe 0x2a5; mode 1 the Type row
  (framesus 159 "Type ▶", help 0xe 0x2a4), runes grey 0x80404040 when not allowed (0xe 0x2a7), green placed, orange
  0x80804020 held, else white (0xe 0x2a6); mode 2 the placed runes, green. Without 0x0AD mode 0 is empty, mode 1 only
  Type. bluehelp: description lines at (x0 + 4, y0 + 4 + 16 k), a rune text wrapped to (x1 - x0) - 8; height lines x
  16 + 8, at least 56. Draw modes: 1 hover P + (-2, -2) at the pulse alpha; 2 carried a shadow P + (3, 3) 0x40303030,
  then P + (-4, -4) at the pulse alpha; 3 P at 0x50808080; 4 glint: from 0x60, t = (glint - 0x60) x 0.03125, a copy at
  P - (o, o), o = trunc(5 t + 0.5), alpha trunc(80 (1 - t)), and one at P, alpha trunc(80 t). Pulse 0x58..0xa8 by 8 (a
  20-frame cycle), glint 0x30..0x7e by 2 (40 frames), starting at 0x60.
- iteminfo (FUN_1013d790 cases 0x16 / 0x17): when the voucher bits are nonzero and its record is cached, n =
  popcount(d0 >> 7); "%s [%d](%d)" (0x1036fe8c) for 0x17 with d5 >> 4 & 0x7f, "%s [%d]" (0x1036fe84) for 0x16.
- s2c 0x0AD (LAB_100e6150, registered by FUN_100e5f70 with 0x0AB / 0x0AC): 0x20 dwords from p+4 to S+0x3c2b8 (S =
  DAT_104dfd98), S+0x3c2b4 |= 1, no size check; p+4 8 bytes of vouchers (bit n = 0x7040 + n), p+0xc 64 bytes of runes
  (bit n = 0x7080 + n), p+0x4c 56 bytes unread. Read only by FUN_100e6050 (the list's modes 0 / 1); cleared only by
  the session block's zeroing (FUN_100f9940 from FUN_100f9a30 at each map connection). LSB sends it at every zone-in
  and saves newly learned bits without resending (the list catches up at the next zone).
- Open: what d5 bits 4..10 mean; message 7's middle-button source; whether to keep the late 0x0D8 at the event end
  (ours does); helpwind's line while the grid has the focus; the pulse / glint timing assumes 30 fps.

## Escha - Zi'Tah: Affi and the Register of Deeds (2026-10-30; read for the LSB session)
- User report: talking to Affi (17957449) or the Register of Deeds (17957450) in zone 288 did nothing, on the retail
  client too. LSB defines both in data/zones/escha_zitah/npcs.yaml but has no scripts for them, so the talk gets a
  bare release. Not ours: reported to the LSB session with the events below.
- Their events (event DAT 85023): Affi 9700 (first talk), 9701 (later talks), 9702..9704 (pick a key item); the
  Register 9708. The full read (start params, every server_update and the reply fields it reads, finish options,
  the key item shop with its fixed prices, the temporary item table) is below.
- VM facts confirmed on the way (event_vm.rs already does them): message `{num1..7}` are Z3..Z9 and `{num8}` up are
  G0 up (Affi's code table 0x27ba lists them); `table` sub 5 writes through such a table of register ids.
- Silt / bead lines in the zone dialogs (LSB ids = installed ids, msgshift delta 0): kill-style "You receive {num0}
  pinch[/es] of escha silt[ for a total of {num1}]." 288 7712 / 7713, 289 7831 / 7832, 291 7858 / 7859 (beads the next
  two); chest 7632 / 7751 / 7681 and Domain Invasion 7644-7645 / 7763-7764 / 7693-7694 ("You obtain", colour 0x79).
  No "can't hold more silt" line exists in any of them *(inf: retail caps silently)*.

From the research notes:
- The VM side: start num0..num7 land in Z2..Z9; each server_update (op 0x43: c2s 0x05B mode 1, option Z1) waits for a
  0x05C whose num0..num7 overwrite Z2..Z9 (an unanswered update hangs the event). Options pack command bits 0..7, sub
  8..15, count 16..31; a menu cancel finishes with 0x40000000. A menu hide mask's bit k hides option k. What starts
  9702..9704 is not in the script: the server picks the csid *(inf: a trade)*.
- Affi 9700 / 9701 start: num0 = the Domain Invasion word (bits 0..2 the DI state; the 9701 greeting reads it before
  any update); num1 silt; num2 bits 0..15 the key item shop's hide mask (bit k-1 hides option k), 16..23 the area (0
  Zi'Tah, 1 Ru'Aun, 2 Reisenjima), 24..31 flags; num3 unused; num4..num7 vorseals held (4 bits per kind, kind k in
  word k/8 at bits 4(k%8), 19 kinds).
- Flags: bit 1 registered. Clear: the main menu shows only "Nothing in particular" and "Hear various explanations"
  (mask 1022), which asks for 10 silt (msgs 7478 / 7537): with enough, update 2, whose reply gives num1 silt and the
  flags with bit 1 set; short, msg 7483 and the end (0x40000000). Bits 2 / 3 pick G27, the DI rows hidden (0 none; 1
  elvorseal, teleport, blessings and the "unusual monster" explanation; 2 the same but the blessings): 9700 G27 = bit
  2 ? 0 : 1; 9701 with bit 3: G27 = bit 1 ? 2 : 1; bit 3 clear, bit 1 set: bit 2 -> 0, else with the DI state active
  msgs 7577..7579, update 13 and 0, else 1; bits 3 and 1 clear: bit 2 ? 0 : 1. *(inf: bit 3 = DI not open to this
  player, bit 2 = the DI introduction given.)* Without DI: bits 2 / 3 clear and DI state 0 everywhere (G27 1).
- Updates on the way in: 9700 14, the intro (msgs 7470..7476), 1, 8; 9701 14, 8, then the greeting (msg 7477 or the DI
  notice). The main menu (msg 7560) loops, update 9 before every showing once registered; it ends only by option 0, a
  cancel, the fee refusal or the elvorseal / teleport endings. Options: 0 end; 1 Receive / Return elvorseal (update
  9's num0 bit 31 picks; 9, then 10); 2 Teleport (11); 3 blessings (9); 4 key items (3, buys 4); 5 trinket notes; 6
  Receive vorseals (5); 7 Return vorseals (6); 8 vorseal effects; 9 temporary items (7, then 14); 10 explanations.
  Rows 1 / 2 show only while the DI state is active.
- Updates (reply fields read): 1 none; 2 num1, num2 flags; 3 num0 = tribulens purchases; 4 | n<<8 (shop item n =
  option - 1) num1, num2 bits 0..15 the new mask; 5 | kind<<8 | total<<16 num1, num4..7; 6 | kind<<8 num1, num4..7; 7
  | i<<8 (temporary item i) num1; 8 num1..num6 vorseal sources (185 bits), num7 the trinket notes known; 9 num0 (bit
  31 elvorseal held, bits 0..2 the DI state, bits 10..20 blessings); 10 num6 result, num7 abort; 11 num0 bit 31 go,
  num7 abort; 13 num1, num2 flags; 14 num0 / num1 temporary items hidden (47 bits).
- DI active: ((num0 & 7) + 4) % 5 < 2 (state 1 "supposed to show up", 2 "shown up"). Elvorseal: update 10 with num7 !=
  0 ends with option 10; num6 > 0 received (msgs 7580, 7561, 7037, 7581; num6 == 1 adds 7582..7585), then 7586 and the
  teleport prompt; num6 == 0 returned (7583, 7561). Teleport: update 11 ends with option 11 unless num0 bit 31 == 1
  and num7 == 0; then the 'main' scheduler, a fade, the move, c2s 0x05C with the position and option 12, and the
  finish with 12. Spots (x 0.001: x, z, height, direction): area 0 (-2000, 59500, 0, 1024), 1 (0, -238000, -43600,
  3072), 2 (640000, -921000, -372000, 1536).
- Key item shop (prices are in the script, not sent; option: key item, silt): 1 2894 tribulens (1000 while c <= 2,
  else 1000 + (1000 << c) / 20, c = update 3's num0 *(inf: c decays over time)*), 2 2839 50, 3 / 4 / 5 2307 / 2308 /
  2309 (the three maps) 50, 6 2920 2000, 7 2921 10000, 8 2922 50000, 9 2986 0 (no buy branch: always hide it), 10 3031
  10000, 11 3032 500. The client checks silt first (msg 7483), then update 4; after the reply msg 6398 and the list
  again (update 3). Option 0 returns to the main menu.
- Blessings (update 9 num0 bits 10..20): Temperance, Fortitude, Piety, Justice, Hope, Wisdom, Compassion, Dignity,
  Loyalty, Mercy, Courage; none: only "None of them. Go back.". Trinket notes: update 8 num7 bit k = key items
  2895..2906, then 2911..2919. Explanations: no updates; the "unusual monster" one hides while G27 > 0.
- Vorseals: caps from update 8's 185 source bits (bit j adds 1 to the cap of the kind in the script's table at
  0x22aa); price (base[total] - base[held]) x mult[kind], base 0, 100, .., 1500, mult 12, 6 (kinds 1..6), 8 (7..9),
  100 (10..12), 500, 10, 10, 15, 15, 15. Receive lists kinds with a cap above 0 (counts held+1..cap), Return the kinds
  held. Without vorseals: update 8 and num4..7 zero.
- Temporary items: 47 in the script with fixed silt; update 14's set bits hide them (all zero shows every item; all
  ones 0xFFFFFFFF / 0x7FFF offers none); the client checks silt, sends 7 | i<<8, then 14 again. Index, item, silt,
  bit: 0 4182 30 b4, 1 4202 150 b26, 2 4206 60 b14, 3 4254 180 b12, 4 5385 90 b21, 5 5386 90 b6, 6 5387 90 b22, 7 5388
  90 b5, 8 5389 90 b8, 9 5390 240 b15, 10 5391 90 b17, 11 5392 90 b9, 12 5393 90 b20, 13 5394 90 b7, 14 5395 900 b30,
  15 5397 90 b16, 16 5824 30 b0, 17 5825 180 b10, 18 5826 270 b23, 19 5827 30 b1, 20 5828 180 b11, 21 5829 270 b24, 22
  5830 270 b25, 23 5834 150 b13, 24 5835 90 b2, 25 5836 180 b18, 26 5837 90 b3, 27 5838 180 b19, 28 6399 600 b27, 29
  6400 600 b28, 30 6401 600 b29, 31 6402 600 b31; from 32 the bit is the index: 32 5322 90, 33 4255 90, 34 4208 120,
  35 6474 600, 36 5832 360, 37 5833 360, 38 5439 300, 39 5831 360, 40 5436 150, 41 5853 11000000, 42 6475 1000, 43
  6473 3000, 44 6476 600, 45 6477 600, 46 6478 600.
- 9702 / 9703 / 9704: no updates; a pick finishes with option k << 8 (row k from 1) after msg 7479, "None." or a
  cancel with 0x40000000. 9702 rows 1..12 = key items 2895..2906, start num2 bits 0..11 hide them; 9703 rows 2911,
  2913, 2915; 9704 rows 2912, 2914, 2916; for 9703 / 9704 start num1 is the whole hide mask (bit 0 clear, bits 4..18
  set for the unused rows).
- Register 9708: no updates, finish 0x40000000; menu msg 7682 (NMs 7683, page 2 7684; tallies 7685). num0 bits 16..31
  the NMs defeated; num1 bit k stars a row: 0 Wepwawet, 1 Lustful Lydia, 2 Aglaophotis, 3 Tangata Manu, 4 Vidala, 5
  Gestalt, 6 Angrboda, 7 Cunnast, 8 Revetaur, 9 Ferrodon, 10 Gulltop, 11 Vyala, 12 Blazewing, 13 Bucca, 14 Puca, 15
  Alpluachra, 16 Pazuzu, 17 Wrathare, 18 Ionos, 19 Sensual Sandy, 20 Nosoi, 21 Brittlis, 22 Kamohoalii, 23 Umdhlebi,
  24 Fleetstalker, 25 Shockmaw, 26 Urmahlullu (Bucca / Puca / Alpluachra share one row, starred with all three bits;
  page 2 only with any of bits 12..17); num2 monsters defeated; num3 Azi Dahaka defeats, 10 bits per area chosen by
  num4; num5 bits 0..9 Mireu. All zero is a valid empty register.

## Fishing: the release and the holds after it (2026-11-11)

- FUN_10089100 moves on only when FUN_10088380 is admitted by FUN_100fc3c0's 1 s gate (0x110 is gated with force 0).
  A refused send leaves the sub-state as it was, and the controller tries again next frame: the bite check (sub 0
  then goes on to the early press / Escape checks), the ends (sub 0 / 1), the timeout warning (G[9] set only when
  admitted) and the release (sub 3). FUN_10127ea0 runs only after an admitted end in sub 1 (0x1008936e /
  0x100894a1), not after sub 0's 201.
- Ours had dropped a refused 0x110. An Escape in the wait sends mode 3, and mode 4 came 35 ms later: refused,
  dropped, so LSB never left NewFishingStop (62). The player could not move or log out (LSB refuses 0x0E7 while
  fishing), and the rod stayed in her hand. Now 0x110 is gated at the caller (`call_gate`, as chat and tells), so
  the release goes once the gate opens and the put-away (`fsh6`) has finished.
- Ops 0x20 / 0x1f / 0x56 / 0x59 / 0x07 / 0x08 make hold sub-tasks, children of their scheduler task. Deleting the
  task (op 0x5f, vtable +0x29c, its end) deletes them, and their dtors lower +0x80 / the busy counter. Ours kept them
  as free timers. `fsh0` (the cast, 2700 ticks) opens with op 0x07 for 2700 ticks, so the hold outlived the
  scheduler that `fsh6`'s op 0x5f kills: for up to 45 s the status motion was not re-picked, and the player glided
  in the put-away pose. An attack's swing hold replaced it and ended it. The holds now live in fx with their task's
  uid (`task_holds`, `held`), like op 0xb5's blink holds.
- Mithra fishing file 39084: `fsh6` (length 164): op 0x1f 164 (actor1's status changes wait), 0x5f `fsh1` and
  `fsh0`, op 0x07 164, `fh9?` 40 (blend 8), `fh4?` 124 (blend 0, u16 @0x1c 8). `fsh4` / `fsh2`: the same pattern for
  248 / 292 ticks (`fh6?` / `fh3?`, then `fh4?`). The rod (39477) has the same motions and the line sounds (op 0x0a
  8231..8234, 6095), and no holds.
- The rod: FUN_1008f740 makes it (+0xa4) while FUN_100956c0 (any fishing status) holds. FUN_10092870 deletes it,
  drops the fishing motion files (FUN_100d44b0(7 / 8 / 9)) and clears +0x7d8 once that is false. The rod's +0x70 is
  the angler's entity (FUN_100c59b0), but FUN_100c63d0 never runs the status motion (FUN_100c83c0) for actor kinds
  5..0x24 (vt +0x360, FUN_10082820), with or without +0x80. So the rod plays only what its schedulers start, and a
  counted motion's end freezes it on its last frame (FUN_10019ab0: rate 0, the frame kept). After a put-away it stays
  stowed (`fh4`'s last frame) until it is deleted. This corrects "The rod ... with the angler's status (its fh1 ->
  fh10) *(inf)*" above: ours gave the rod `fh1`, so it came back into her hand for the 0.7 s between the end of `fh4`
  and the server's status 0.
- The angler too goes from the put-away straight to the stand in retail (user, 2026-11-11, seen in retail): no `fh1`
  between the end of `fh2`..`fh6` and the server's status 0. Not found in the decompile: by the traced paths
  (FUN_100c63d0's gates, FUN_100c83c0, the count end setting +0x79c in FUN_1001a8e0, the 0x07 hold dying with its
  task, the release only once `fsh6` is over) `fh1` would start again. Ours: after a result's put-away, with the status
  still 0x3a..0x3e, the angler keeps the last pose until the status leaves fishing (fishrod::put_away) *(inf)*.
