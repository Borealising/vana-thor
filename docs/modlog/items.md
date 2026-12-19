# Items, equipment and trade

Inventory, equipment, storage, shops, trade, the Delivery Box, the auction house, bazaars, auto-sort.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Inventory and equipment menus (inventor, equip, persona, money) and their item list

All of this is decompiled from FFXiMain. The menu layouts are the 0x30 chunks of file 39542, read by
the existing dat/ui.rs.

### Which class draws which window
- The menu table at 0x10366460 holds one 0x2c-byte entry per menu, matched in FUN_10158060. Each entry
  has the 16-byte name, a pointer to its handler global (+0x20), flags (+0x24) and three bytes after.
- Draw is vtable slot 4 (+0x10) of the handler.

| Menu | Handler | Draw |
|---|---|---|
| `inventor` | DAT_1061e260, list class FUN_101e9590 | FUN_101edb70, shared list base |
| `equip` | DAT_10565794 | FUN_1012ea90 |
| `persona` (status panel) | DAT_105659c4 | FUN_10141c10 |
| `money` | DAT_10565830 | FUN_1013b8b0 |
| `iteminfo` | DAT_105657ec | not traced |

- **Items menu:** FUN_101e9f10 opens `inventor` for a container source object. Its vfunc +0x54 is the
  container kind; its vfunc +4 places the window at (16,48), (200,48) or (314,48).
- **Equipment command:** FUN_1012ec60 opens persona, money, the inventory list (with the equippable
  source DAT_1056579c) and equip.

### Sprite-library names per language (FUN_101185f0 → FUN_10250e90, table 0x1037e1f0)
- Menu sprite refs name `menu frames`, `menu comwin` and `menu key1top`. The client swaps these for the
  language's library: for US that is `framesus`, `comwin` and `key1topu`.
- The language comes from `*(DAT_10444110+8)`: 0 ja, 1 us, 2 de, 3 fr.
- dat/ui.rs `UiFile::lib` now applies the swap (`lang_lib`). Before this, the inventor, equip and money
  window art was missing.

### Item list (FUN_101e9170 builds rows, FUN_101edb70 / FUN_101ebda0 draw them)
- **Rows:** one per occupied container slot except slot 0 (gil), in container order. A row is
  0x50 bytes with up to 8 cells (kind, value, colour).
- **Layout:**
  - 10 rows visible (FUN_101ed820(10)), 18 px apart (+0x26).
  - Rows start at window + (3, 4) (+0x2c / +0x2d).
- **Columns** (u16 tables): Japanese uses 0x10375edc {0, 18, 140, 165}; other languages use
  0x10375ee4 {0, 18, 140, 18}.

  | Cell | Kind | Drawn as |
  |---|---|---|
  | Icon | 0x16 | The 32x32 icon at 0.5 scale (FUN_101554c0 → FUN_10154cb0) |
  | Name | 0x19 | Game font at (x + 18, y + 2), FUN_10126240 |
  | Count | 7 | Shown only when the item's stack is above 1: "%d" in the sprite font, right-aligned at column end - 2 |

  With the US table the count column is 140..18, so the count lands right-aligned at x + 16, y + 4,
  over the icon.
- **Name colours** (FUN_101e8700, ARGB, 0x80 = 1.0):

  | Tint | Colour | When |
  |---|---|---|
  | 0x80404040 | grey | player +0x132 bit 0 is set |
  | 0x80407090 | blue | equipped weapon/armour that also passes FUN_100fbc70 (item id + extdata; meaning not traced) |
  | 0x80509050 | green | equipped, or the equipped linkshell / linkshell 2 |
  | 0x80909040 | yellow | non-equipment with item flag 0x400, or item type 8 (crystal), 0x16 or 0x17 |
  | 0x80808080 | white | everything else |

- **Cursor:** the window's kind-6 library (`anc_item`: hand plus a 174 px bar) is drawn at the cursor
  stop child, 132x16 at (3, 6 + 18k).

### Equipment window (FUN_1012ea90, FUN_1012d920)
- **Slot → child table** (0x103639d4), in slot order main, sub, range, ammo, head, body, hands, legs,
  feet, neck, waist, ear1, ear2, ring1, ring2, back:
  1, 5, 9, 13, 2, 3, 7, 12, 16, 6, 8, 10, 14, 11, 15, 4.
- **Grid:** the children are 32x32 at x 24/58/92/126 and y 11/45/79/113, so rows read
  Main Sub Range Ammo / Head Neck Ear1 Ear2 / Body Hands Ring1 Ring2 / Back Waist Legs Feet.
- **Slot labels:** the children's kind-0 refs, framesus #40..55.
- **Icons:** each equipped item at scale 1 at its child's position. Stackables get min(count, 99)
  printed as "%2d" right-aligned at (+30, +22).
- **Number fields** (table 0x103639f8, relative to the window):
  - Eight left-aligned element values at x 16/61/105/149 and y 162/175.
  - Attack at (48,148) and defence at (144,148), both 26 wide and right-aligned.
  - All clamped to -99..9999, at most 4 digits (FUN_1012d1f0).
  - They are drawn when persona +0x1f is set.

### Status panel (FUN_10141c10; HP/MP/TP and STR..CHR labels are in windowps #8)
- All positions are from the window origin.
- **Name:** clipped to width - 6 at (+4, +7), ending in fontshp #0x6c when cut (FUN_101c04c0).
- **Jobs:** "Lv%2d " (group 10 #0x59) for the main job at (+4, +0x13) and the sub job at (+4, +0x1f),
  then a job sprite at the text end + 2.
- **ILv line:**
  - "ILv" at (+4, +0x2b);
  - item level as "%3d/" or "---/", right-aligned at +0x46;
  - "Su%2d" at +0x4a.
- **HP / MP:** "%4d/" right-aligned at +0x46, then "%d" max at +0x48, at y +0x3a and +0x46.
- **TP:** "%4d" right-aligned at (+0x4b, +0x52).
- **STR..CHR:**
  - "%4d" at (+0x32, +0x60 + 13i).
  - Then " +%d" in green 0x80408040, or the negative bonus in red 0x80804040.

### Gil window (FUN_1013b8b0 → FUN_101bfbb0)
- Container slot 0's count, formatted "%d,%03d,%03d" with the separator from group 12 #0x5b (",").
- The value is clamped to 0..999,999,999 and "  G" is appended.
- It is right-aligned at (+0x67, +0x1f).

### Code
- **Model** (inventory.rs): `ItemInfo` trait, `build_rows`, `name_tint`, `ItemList`, `Equipment`
  (`SLOT_CHILD`, `EQUIP_FIELDS`), `Persona::build`, `gil_text`. It has two tests.
- **Drawing** (render/invwin.rs): `push_inventory`, `push_equipment`, `push_persona`, `push_money`.
  These only read the models.
- **Commands** (invshot.rs): `inventory-shot [--scroll N --cursor K]` and `equipment-shot [--cursor C]`.
  Without dat/items.rs they use placeholder items. With it (apply_items.py), invitems.rs implements
  `ItemInfo` for `Items`, giving real names, stack, type, flags and icons.

### Unknowns
- The scroll bar (`menu scroll` sprites 0..3) and the "used/total" slot count: I did not find what
  draws them.
- The `iteminfo` window contents.
- The job sprite after "Lv%2d " (FUN_1011c470's object is lost in the decompile). The shot draws the
  job name as text in its place.
- What FUN_100fbc70 tests (blue names).
- Whether a slot label is hidden under an equipped icon. Labels show through transparent icon pixels in
  the shot.
- The persona offsets while equipping (persona +0x1c = 2, DAT_103658f0) are not applied.

## Item info window: "menu    iteminfo" (2026-10-23)

Full spec: scratchpad iteminfo/SPEC.md of that session. CTkItemInfo DAT_10578204 (vtable 0x10333e20, registry flags
0x01400003): strings FUN_1013d790 and rows FUN_1013c500 rebuilt every frame (charge timers count live), draw
FUN_1013d760. Ours: client/iteminfo.rs (build / pages / draw), World::info_win, items::info_source.
- Openers: event 0x93 (FUN_100b9d30, item val@1, 0 closes) and 0xcc (FUN_100b9d90) subs 0 / 1 / 3 (item val@2; the
  shared buffer DAT_104886bc bytes 0..12 = val@4 / @6 / @8, the rest kept; sub 3 flags 2 = no signature) and sub 2 (a
  linkshell: zeroed, [6] = r | g << 4, [7] = b, [8] = status, [9..24] the string operand's 15 bytes). Mode 0 at (16, 240)
  stacked on the log like comyn. The item list (FUN_101f27a0) shows the slot under the cursor (mode 0); the equipment
  grid the piece in the cursor's slot and its candidate list the candidate (mode 1, (130, 240), not stacked). Enter in
  the list opens "menu    iuse", not this. Event start (menu broadcast 0x800) and end (0x1000) close what the ops opened.
- Layouts by rows 3..12 (table 0x1036fa70): iteminfo, item4inf .. item9inf, item10in .. item12in, 366 x (8 + 16 rows);
  FUN_1011a8f0 swaps the layout in place (ours: GameUi::window_swapped, one open animation under "menu    iteminfo").
- Header: icon 32 x 32 at (8, 12) with tint +0x28; the singular log name with its first letter upper-cased at (51, 4)
  (green 0x80509050 when equipped, yellow 0x80909040 in shop style); marks windowps 293 Aug / 294 Rare (flags 0x8000) /
  295 Ex (0x4000) / 296 Tmp (container 3) from (314, 4) +16 each, 842 Alt at -16 (flags 0x10 ...); line 2 at (51, 20):
  weapon skill (group 12 by FUN_1015aab0: skill 1..12 -> 0x18..0x23, 25 / 26 / 27 -> 0x24..0x26, 41 / 42 / 45 / 48 ->
  0x27..0x2a) or slot (first of 0x10 Head .. 0x100 Feet, #0xe..0x17), races (#0..0xd), "Su%d" (#0x1bc).
- Rows at y + 4 + 16 k: description lines (pre-wrapped 316 px) at x + 51; jobs "Lv.%d " (group 10 #0x53) + "All Jobs"
  (group 9 #0xe2, mask 0x7ffffe) or "WAR/MNK/..." wrapped at 309 px after " \t,/"; the extra line (charges "<11/11
  0:05/[0:05, 15:00]>" blue 0x80407090 full / orange 0x80804020 empty; fish "%d[Im]/%d[Pz]"; linkshell name; furnishing
  "%s STG:%d"), signature "[name]" (6-bit, ext +0xc) and "<Item Level:%d>" (slot 0x1c #0x3e) right-aligned at x + 360;
  with more pages the last line moves to x + 340 and "▼" (81 A5) sits at x + 360. Key function 0x18 (Num- / -) turns the
  page; past the last, back to 0.
- Linkshell tint (FUN_101cbac0 / FUN_101cbb80): ARGB 0x80RRGGBB with R = [6] low nibble, G = [6] high, B = [7] low,
  each x 13 + 0x38 (the spec's "0x80BBGGRR" was wrong; the decompile puts [6] & 0xf at bits 16..23). Name 6-bit
  MSB-first from [9] (1..0x1a 'a'..'z', 0x1b..0x34 'A'..'Z', 0x3e ' ', 0x3f end).
- s2c 0x020's Attr (24 bytes @0x11) is kept per slot (Inventory::ext).
- Not done: augment decoding (FUN_100ff140 / FUN_1013b280: the Aug lines and pages), item types 0xf / 0x11..0x15 /
  0x1a, the itemxinf / itemyinf compare windows, the de / fr layout and ja rows.
- Live (Lnxcsfix): the inventory list shows "Hume tunic", [Body] H♂, DEF:2, Lv.1 All Jobs with Rare / Ex.
- Change Map (maplist, build FUN_101fcae0, message FUN_101fcd90): region groups FUN_1020a400 (50), FUN_1020a3e0
  (zone lists, 6 u16 per 12-byte row, ended by 0; 0x103858a8 in this build) and FUN_1020a3f0 (group 0x13 name ids,
  the 50 bytes right after the pointer table). FFXiMain's code is packed in the install, so ours finds the data: the
  San d'Oria / Bastok lists as the hint, the pointer naming them, the names 0xc8 on. Rows: top = "Current Area" (group 9
  0x23, column 1 group 9 0x24 in small text; zone = ours, key -1) then each group with zones holding an owned key-item
  map (FUN_101f7340(zone, -2, 1): the zone's first record with a map number (+3), its key item held; maps needing none
  are not listed) and a place name, with the count; a group: each such zone with its area name (FUN_101cbc10, group 4),
  id -zone - 2 when two or more of its floors are owned; a zone: each owned floor with its map number. Columns (table
  0x10382188): 20 / 245 / 320 / 380; cell types (FUN_101f4bb0): 1 game font at the column, 9 "%d" right-aligned in
  the sprite font at column end - 2 (ours: game font, inf), 0x21 small text at y + 2. The cursor row's first cell is
  0x80803040. Enter descends or picks; Escape goes up (a floor list back to where it came from), closing from the top.
  The pick (FUN_101f7d80) closes the map; the close callback reopens it in mode 5 (FUN_101f79e0: fit zoom, the arrow
  only in our zone, map0 again).
- Live: Lnxcsfix's list read San d'Oria 4, Ronfaure 2, Zulkheim 3, Norvallen 1; Current Area reopened the map.
- Party positions (FUN_101f9070 / FUN_101f9110): when the Markers list opens on, or steps to, set 2 / 3, c2s 0x0D2
  {u32 zone} once per map (+0xa45); s2c 0x0A0 {id u32 @4, zone s16 @8, x / y / z f32 @0xc / 0x10 / 0x14} places that
  member (skipping ourselves; party or alliance by the group bits) when the sub-key under the position matches the
  map, replacing the actor-based position. Not seen live (needs party members out of model range).
- Op 0xd4 option entries (FUN_100b2290 subs 1 / 3 / 4 / 5, 6,445 sites; FUN_1014e070): 32 bytes for option val@2
  (< 0x20) at select window +0x13c + 0x20 i, written before the choice opens: sub 1 {u16 val@4, u16 val@6, rest
  0xff} (the map preview LAB_101f9510 reads them); sub 3 {u16 item val@4, byte 2 = 0}; 4 / 5 {u16 item val@4, byte 2 =
  1, byte 3 = 0 / 2, u32 val@6 / @8 / @10 = extdata words}. Sub 2's choice installs LAB_1013e6a0 as the window's
  +0x53c callback, called every frame with the cursor option's entry (FUN_1014e0a0: option item +0x104 - 1): item
  0xffff closes the item info window, else FUN_1013e6d0 -> FUN_1013e4b0(item, byte 2 ? entry + 4 : 0, jump = byte 3)
  opens it in mode 4 ((16, 16), stacked on region 3, taken as the choice window *(inf)*). An answer
  (FUN_100b2940 / FUN_100b2aa0) closes the item info window whoever opened it. Guild point and reward menus use it
  (Southern San d'Oria 0x2b2: sub 3 entries #3..#11 with item ids). Ours: State::option_items / item_preview,
  event::option_item; sub 5's byte 3 (flag 2, no signature) goes to the info window since 2026-10-25. Not seen live.
  Sub 1 and sub 0's map preview: "Op 0xd4 sub 0: the map preview" (events.md).
- Op 0xd8 (FUN_100bc060, 118 sites, audit R20): actor@2 event body rotation = val x 2 pi / 4096 (constants
  0x10329d2c 6.283, 0x10330250 1/4096): sub 1 x (+0x150, len 8), 2 y = the direction (+0x154, len 8), 3 z (+0x158,
  len 8), 4 all three (val@6 / @8 / @10, len 12); sub 0 copies the actor rotation +0x34..+0x40 (len 6). With no body
  it advances 6 whatever the sub. Scripts tilt NPCs up to ~94 degrees (sub 3 #-1074). Ours: Body::tilt, Pose::tilt,
  Place::tilt, tilt_matrix in the actor frame (z then x, signs and order inferred; not seen live).
- Map left-drag (FUN_10122e30 n 1 / 2 with mouse state 4: FUN_10126100 / FUN_10125fe0): the offset from the anchor
  over W x 0.047619 gives -1 / 0 / +1 per axis in place of the scroll keys; ours anchors at the press point *(inf)*
  and keeps the camera still while the map is open (context 0x26 has no camera functions). Not driven live.

## Item use menu: "menu    iuse", Use and Drop (2026-10-23)

Full spec: scratchpad iuse/SPEC.md of that session (sort windows, manual sort, the direct-use list are in it, not done).
- Enter on the item list (FUN_101f2bb0) opens "menu    iuse" ((384, 48) 112 x 42, 1 Use windowps 129 / dim 413, 2 Drop
  123 / dim 414, caption comwin 25 "Item"; title group 0xd 2 "Items", help 0xe 0x1a / 0x110) for the slot under the
  cursor, SE 0002; nothing for lock byte 0x19. It closes when the list cursor leaves that slot (FUN_101f2ec0).
- Enabled (FUN_101f2de0 / FUN_101f2ec0): Use for crystals (type 8), maze tabulae (0x16 / 0x17), non-equipment with
  record flag 0x400 (the client's test; POLUtils names 0x200 "CanUse"), equipped charged gear whose extdata (kind 1)
  has u16 @2 bit 0x4000; never as a monster (main job 0x17). Drop when the slot's lock byte (s2c 0x01F @0xc, 0x020
  @0x10: 5 equipped, 0x0F in use, 0x13 linkshell, 0x19, 0x1B mannequin) is 0. Enter on a disabled child: SE 0004.
- Use (FUN_101f33a0 case 1): the status gate (0x7f; crystals 0x77; Mog Garden items: below),
  then the target prompt with the record's targets (0x7f without one), title "Items" (0xd 2), help 0xe 4 "Select
  target to use item on."; the list and iteminfo hide meanwhile (FUN_101f2740) and come back after. The sender
  FUN_101f0260 (also /item's end): no charges and a non-monster NPC -> c2s 0x036 trade (inventory only, within 6
  yalms else message std 9); charged gear must be equipped and ready; cast bar = use time (usable items record +0xe =
  extra 0xd08, gear the cast byte) x 20 ticks; c2s 0x037 {target u32, 0, ActIndex u16, slot u8, pad, container u32}.
- Drop: "menu    sortyn" ((384, 124), Yes / No default No, caption comwin 16; help slot 1 group 0xc 0x3e "Dispose of
  item?", title slot 2 "Items"), iuse stays under it. Yes: Ex / Rare (flags 0xc000), augmented (extdata kind 2 / 3) or
  the Linkshell (0x201) ask in comyn first (group 0xa 0x30 "Really dispose of the %s?"; the Linkshell then group 9
  0x157 and 0x158); then c2s 0x028 {count = the whole stack u32, container u8, index u8} (no quantity prompt).
- s2c 0x009 (LAB_100fbd40): MesNo @0xa, parameters as "Para0 %u Para1 %u" text in Data @0xd -> the message-std
  expander (ours: SystemMessage).
- Grammar codes in FUN_100bc8a0 (English): items 0x20..0x22 take the index as the id, 0x23..0x25 the table +0xc64,
  0x26..0x28 +0xc50 (ours: both the work values *(inf)*); 0x29 / 0x2a take a count index then an item index: "a
  <item>" (vtable +4) for one, the plural (+0xc) otherwise. A count of 1 (codes 3 / 4) prints nothing and goes to
  FUN_1024fcd0(0); ours also drops the space after it *(inf)*. Message 180 now reads "You throw away a potion.".
- Live (Lnxcsfix, !additem 4112 2): iuse showed Use / Drop; Use -> prompt -> the server's "Unable to use item." (the
  potion script refuses at full HP); Drop -> sortyn -> Yes threw the stack away.
- Wide Scan and tracking (full spec: scratchpad widescan/SPEC.md of that session; corrects the map spec's 7.6):
  - map0 item 2 is enabled (FUN_101f7c00, at open) when s2c 0x119 was seen (DAT_10485824 bit 0; ours recasts_seen)
    and the map is our zone; disabled it draws keytops3 20 and Enter plays SE 0004. LSB lets every job scan
    (map.ALL_JOBS_WIDESCAN).
  - Store (session object, zeroed on every map server connect, so zoning loses results and tracking): s2c 0x0F4 {index
    u16 @4, level u8 @6, type @7 & 7 (0 PC, 1 NPC, 2 mob), dx / dz s16 @8 / @0xa from the player's world x / z at the
    scan, name[16] @0xc (PCs only)} into record[index] (< 0x900); s2c 0x0F5 {x, y, z f32 @4.., level @0x10, index u16
    @0x12, state u32 @0x14}: state 1 for the tracked index updates it, another state for it or index 0 clears tracking;
    s2c 0x0F6 {state u32 @4}: 2 = list end (scan done, results kept). Tracking counts once state 1 with a level came.
    c2s 0x0F4 {1} (but 0x0F6 while the last list is still open), 0x0F5 {ActIndex}, 0x0F6 {0}, 8-byte packets.
  - scanlist (16, 48) 112 x 248, 10 rows of 24, cursor anc_trac, title 0xd 78 "Wide Scan": one scan per map opening
    (results kept within it), origin = the player's world x / z; rows and markers rebuilt every frame in index order:
    PCs (not ourselves) with their packet name (markblue, keytops3 363, untrackable), NPCs (markgree 326) and mobs
    (markred 327) named from the zone NPC list by index & 0x3ff, empty names dropped; markers not centred, the cursor
    row's as the ring keytops3 105; names fitted like the target window's (88 px at +7, +6). Enter scrolls the map to
    the row and opens mapscan; Escape closes the list.
  - mapscan: "Track target." (c2s 0x0F5; map0, scanlist and the map close; untrackable -> SE 0004) and "Narrow down
    range ..." (scanlist hidden, cursor mode with the anc_scan cursor; mapframe Enter: centre = the map pixel under the
    cursor, radius = ftol(128 x 0.65 / zoom + 0.5), rows outside dropped; Escape: unfiltered). No packet for narrowing.
  - map0 Wide Scan while tracking: comyn group 0xe 0x45 (default No); Yes sends 0x0F6, drops the ring and opens the
    list. The tracked ring (keytops3 105) is taken at map open only.
  - Compass (FUN_102203b0): while tracking, the kaipage arrow on the rim toward the target (radius 28.8 x 0.8, 36 x 0.8
    with NIN main / sub, scale 2k, the disk's tilt), colour 0x802080f0, bottom centre on the point; the name at (cx +
    36, cy + 26). Tags: `<scan>` = the tracked name in text, the tracked actor as a command target.
  - The busy strip, the untracked pointer, `<ht>` and paging: see "Wide Scan leftovers" (hud.md).
  - Live (Lnxcsfix, Southern San d'Oria): the list filled with NPCs, Track on Ephauge closed the map, the compass
    arrow and name showed, `/echo tracking <scan>` printed "tracking Ephauge".
- Augments (full spec with every table, handler and the 23 test vectors: scratchpad augment/SPEC.md of that session;
  ours client/augment.rs, a port of its reference):
  - Gate: weapons / armour, ids not 0xffff / 0 / 0x200..0x203 / 0x108c / 0x108d / 0x1525 / 0x1526 (FUN_100fedc0),
    extdata kind 2 (FUN_100fee70) or 3 (FUN_100feef0); only ext bytes 0..11 are read. Kind 0 or anything else shows
    nothing, not even charges: the charge line needs no extdata (an event's item) or kind 1.
  - Aug mark (FUN_101cb8a0 / FUN_101cb990): not for the 50 weapons of the no-mark list (0x1037d378) nor a serialized
    item (kind 2, ext[1] & 0x10); ext[1] & 2 adds the Ex mark (LSB sets it on every standard augment).
  - Forms (FUN_100ff140), in order: item id < 0x2800 evolith stone; kind 2 with ext[1] & 0x80 evolith slots, & 0x10
    serialized ("%s No. %05d", server names group 0x16), & 0x20 mezzotint (Type / Rank / RP), & 0x08 escutcheon
    (craftsmanship), else classic (5 x {11-bit id, 5-bit value}, 4 plus a trial word with & 0x40: "[Trial %d]" until bit
    15); kind 3 with ext[1] & 0x80 bundle (file 81's "mnc2" chunk: RP curves, 1024 bundles, 1996 records).
  - Classic: FUN_100ff9c0 folds the augments into a stats record (handler table 0x10362538 for ids 0..0x7f, ranges
    above), FUN_100ff2f0 prints it in a fixed order with a packer of 5 units a line (Rng. Acc. / Rng. Atk. / Mag. Acc.
    3, specials a line each). Texts: file slot 0x1b (55692) through sprintf with the value; "{FIR}".."{DKN}" become
    EF 1F..EF 26. The block (+0x1b8, 0xbf bytes) groups bundles / mezzotints / evolith slots as "[n]"; the short line
    goes to "<...>" (0x80407090 at the top rank).
  - Rows: augment lines never on page 0 (English); page 1 shows the rest of the description, else the augment lines to
    row 10 (the rest dropped); page 2 only after a description page, with all augment lines. Pages 1 / 2 end with the
    item level line's 0x48 appended, else 0x50 on the last blank row. FUN_101ca520 / FUN_101ca570 wrap after the last
    of " \t,/" keeping it, no trimming (job lines too).
  - Data tables found by hint + MD5 in the packed install DLL (attribute / pet / element masks, prefix, evolith,
    mezzotint index and RP, no-mark ids); the nearly empty 0x280 / 0x480 tables and the shape glyphs as constants.
  - Not seen live (no augmented gear on the test characters); offscreen Kupofried's Ring with vector 5 matches.
- The direct-use list (action menu Items, FUN_1012b880 case 8 / FUN_101f0a10): the inventory list with only the rows
  FUN_101f0810 colours (crystals, maze tabulae, usable non-equipment with flag 0x400, equipped charged gear), no iuse
  and no sort window; Enter uses at once (the same per-type branches and target prompt as iuse Use), SE 0002. Ours:
  Win::Items direct; the row tints are still the main list ones (the blue / grey for gear is not done). Not seen live.

## Item sort window: "menu    itmsort2", Auto and Manual (2026-10-23)

- Item sort window ("menu    itmsort2", FUN_101f0600 / FUN_101f36d0): drawn beside the main inventory list (not the
  direct-use list); key function 0x11 (Num+) moves the focus there and back (FUN_101f3740, SE 0013). Rows: 1 Auto,
  2 Manual, 3 Recycle Bin (not done here).
  - The list has a view order per container, separate from the slot indexes (FUN_1021c210 / FUN_1021c5b0 append a
    newly filled slot, FUN_1021c680 drops an emptied one). Ours: Inventory.order, Inventory::viewed.
  - Auto (FUN_1021c7e0): sortyn "Sort items?" (group 0xc 0x3d); Yes reorders the view by the item record key at +0xc
    and then the id, or with config 0xca == 1 pulls identical ids up beside their first row; then c2s 0x03A
    {u32 container} and the server merges stacks. Seen live: Distilled Water 3 + 2 merged to 5.
  - Manual (FUN_101f0b30): help group 0xe 5 "Select item to move." / 6 with one picked. The second pick moves the
    first row to the second row's place, shifting the rows between (FUN_1021cac0, client side only; not a swap,
    although the help text says "switch"). The same row splits one off with c2s 0x029 {1, inv, inv, index, 0x52} when
    the stack holds more than one and stacks (0x52 as the target index is inferred to mean the first free slot).
    Another row of the same item takes the whole stack (c2s 0x029). Seen live (the move; the split was not tried).
- Test drives: act:numpad+ taps Num+.

## Equipment compare: "menu    itemxinf" / "menu    itemyinf" (2026-10-23)

- An equipment-menu feature (the candidate list's per-frame hook FUN_10130a80, class next to the equip window
  DAT_105781a8). With the equip window in candidate mode (+0x1c == 1), a rising edge of key function 0x76 (Ctrl held)
  or 0x89 (pad) while no compare is open: FUN_101317b0(item, turn & 1) gives the first or second set bit of the
  focused item's slot bits (+0x14, table 0x1036f734 maps bit to grid child); turn += 1 (2-bit counter, two misses clear
  it: FUN_10130be0). The grid cursor moves to that slot (FUN_10131810), and the worn piece there (FUN_10131770) goes
  to list+0x8c with +0x89 = 1. So rings and earrings alternate between their two slots on each new open.
- The list draw (FUN_101f2740 area) then opens itemxinf (DAT_10578208, a subclass of the iteminfo object) by
  FUN_1013e410 mode 5 with that item, or with item 0 / container 0x12 when the slot is empty (an empty frame,
  inferred from the code path; not seen). While it is open, both windows take the larger row count (+0x381 = max of
  FUN_1013cb60, +0x382 = 1); layouts "itemxinf", "itemx4in" .. "itemx9in", "itemx10i" .. "itemx12i" (366 wide, the
  same heights as the iteminfo set).
- Placement (FUN_1013ad50): itemyinf (366x20, keytops3 sprite 549: a yellow chevron) right above iteminfo, itemxinf
  above itemyinf, both at iteminfo's x.
- itemxinf's update (FUN_1013ac50): the next rising Ctrl edge closes it (states 1 then 2, FUN_1015e790). Its
  open (FUN_1013aba0) primes the edge with the current Ctrl state, so the opening press does not close it.
- The candidate list's messages 1..6 and 0x1b (FUN_101306f0: cursor moves, select, cancel) clear the compare.
- Ours: Pick.compare / alt / ctrl, items::compare_key and items::compare, drawn in draw_item_info. The compare shows
  its first page only *(inferred: each window keeps its page state in retail; ours does not page it)*.
- Live (Lnxcsfix, Main slot): the Onion Sword candidate with the worn Onion Sword above it and the chevron between;
  a second Ctrl closes it.
- Test drives: `act:down:1d` / `act:up:1d` hold Ctrl.

## Recycle Bin (2026-10-23; spec: scratchpad recycle/SPEC.md of that session)

- Not its window: the two-list storage view with the storage side on container 17. itmsort2 row 3 and
  `/recycle` (id 0x7a, FUN_1007e420) call FUN_101daf70(0x11): status gate 0x44 (synthesis; costume not tracked
  here), no zone or Mog House rule; "menu    bank" (FUN_101dc880 / open hook FUN_101dc700) at its layout (16, 48),
  titled group 0xd 0xc5 "Recycling Bin", rows help 0xe 0x42d; the inventory list moves to (200, 48), every row grey.
  List +0x90 means "opened from main menu Items" (itmsort2), not the bin.
- Bin row colours (FUN_101db220): grey with no free inventory slot or for a Rare item already held outside
  containers 3 / 17; orange for the row whose quantity is being set; else white.
- Enter (FUN_101db690 case 5): one item goes at once; a stack opens "menu    itemctrl" (16, 240), "%2d" / "/%2d"
  at (+0x34 / +0x3a, +0x16), Up / Down +-1, Right 1, Left all, Enter sends, Escape drops it; iteminfo moves to mode
  1 meanwhile. c2s 0x029 {n, 17, 0, slot, 0x52}. Grey rows and the inventory side: SE 0004. Right / Left switch
  the focused list (SE 0013). Escape: back to itmsort2 (FUN_101f2640), or closes the view after `/recycle`.
- LSB: drops (0x028) put the whole item in the bin, the bin holds 10 and evicts slot 1 when full, it is emptied at
  every zone-in and login; from 17 only to the inventory or the Mog Locker.
- itmsortw / itmstora belong to the storage views (bank, Mog Safe, wardrobes ...), not done.
- Live (Lnxcsfix): dropped Distilled Water x5 and a Potion; the bin listed both; 3 of 5 moved back through
  itemctrl; `/recycle` opened it; Escape returned to itmsort2.
- mapscan / map0 disabled looks (FUN_101177d0): Track for an untrackable row keytops3 300 at 0x30808080, under the
  cursor 0x40402810 at (+1, +1); map0 Wide Scan disabled under the cursor keytops3 20 at (+1, +1) in 0x80805020.
  Live: the busy strip while scanning, and scanlist paging (Right, Right, Left) in Southern San d\x27Oria.

- Item list paging (list base FUN_101f6c70 messages 3 / 4): a list pages with plain Right / Left when +0x47 is set,
  else only with key function 0xa8 (Ctrl / Alt held). +0x47 comes from the source vtable +0x1c: the main inventory
  sources FUN_1012e470 = 1, the storage view sources (bank and its inventory partner) FUN_101dc590 = 0 (there plain
  Right / Left switch lists). A page keeps the cursor row; on the last / first page the cursor goes to the last /
  first row; SE 0001 when something moved. Ours: page_keys for the main list and Manual, Ctrl / Alt in the bin
  view (egui modifiers taken as 0xa8). Live: a 10-row list (one page) moved to the last and first rows.

- Config 0xab default (FUN_10195460 call after 0xa8): FUN_100156a0(width, height) with the size from DAT_104568fc
  +0x10 / +0x12 (FUN_10015600 / FUN_10015610; taken as the desktop, inferred): the index of table 0x1034f4a0 (4:3,
  15:9, 15:10, 16:9, 16:10, 5:4 as float pairs) with the smallest |a - r| / r, -1 for a zero size. Ours:
  gamecfg::set_desktop from the window\x27s monitor at start, used as 0xab\x27s default in get / set.

- Top-bar rule in 30261006_0 (asm 0x1015feb0, in the manager update with the window loop; was FUN_10159080):
  the same timer (180 / count 20, states 3 / 2 for the 0x8000 windows) in game state 0x60. Inactive needs all of:
  titlewin text empty (FUN_10221740 on 0x1057847c + 0xa4), titlewin +0x448 == 0 (HN mode), window DAT_10578480
  not open (FUN_10150d90; class vtable 0x103365d0, draw FUN_10150da0: two strings from FUN_100f1a60 /
  FUN_100f1ac0 at its corner; not identified), helpwind text empty (0x105781f8 + 0x20, busy bits count as text).
  Ours matches for the windows we have (titlewin / helpwind text, the busy strip); HN mode and that window are not
  modelled.

## Storage views (2026-10-23; spec: scratchpad storage/SPEC.md of that session)

- Every container uses the bin's two-list view: "menu    bank" (16, 48) on the storage container, the inventory list
  at (200, 48), "menu    itmsortw" (384, 48) but for the bin. Text commands (table 0x10355408, handlers 0x10356e30,
  flags 0x51): /bank 0x6c, /locker 0x6d, /storage 0x6e -> FUN_101dae10 (containers 1, 4, 2); /satchel 0x6f, /sack,
  /case, /wardrobe 0x72, /wardrobe2..8 0x73..0x79, /recycle 0x7a -> FUN_101daf70 (5, 6, 7, 8, 10..16, 17); /bank2 0x7b
  checks Safe 2 (s2c 0x067 @0x27 bit 0) first, else group 7 0xa8 counted as success.
- FUN_101dae10: outside the Mog House a read-only list of the container (the item list at (16, 48), every row
  0x80404040, title in top-bar slot 2); the Locker without a lease (0x01C ItemNum2[4] == 0) read-only plus group 7
  0xb6; the moogle away (zone not in table 0x1035b680: 230-232, 234-236, 238-241, 243-246, 48, 50, 80, 87, 94, 256,
  257, 280) read-only plus 0x48; visiting another's Mog House 0xbc (not parsed); else the view at the moogle (bank
  +0x70). FUN_101daf70: gate 0x44; Satchel needs ItemNum[5] >= 30 (else a silent failure, the command error path);
  opens anywhere, at the moogle only in the Mog House of a residential zone.
- Row colours (FUN_101db220, first match): the bin's inventory side; destination full; bin rules; installed
  furniture in the Safe (grey on this floor, 0x80602020 on another); equipped (0, wardrobes); a wardrobe takes only
  records with level and races; no furniture into Storage; containers 1 / 2 / 4 / 9 away from the moogle; the picked
  row orange; else white. Not done: wardrobe 3..8 feature bits, mannequin-worn Storage items, the equipped linkshell
  (s2c 0x0E0).
- Enter works on both sides: from / to by side, a stack through itemctrl, c2s 0x029 {n, from, to, index, 0x52};
  the inventory side refuses lock 0x19. Right on the bank / Left on the inventory side move the focus with the
  visible row (SE 0013); Ctrl / Alt + Right / Left page. Titles by container (0xd: 3 Mog Safe, 0x25, 0x8b Locker,
  0x97, 0x9e, 0xa6, 0xa8, 0xb5, 0xb9.., 0xbf.., 0xc5), row help names the destination (0xe 0x42d..0x43c).
- itmsortw (Num+ from the focused side, SE 0013): Auto (sortyn 0xc 0x3d; c2s 0x03A {c} sent twice for a storage
  container, as retail) and Manual (FUN_101dbed0 = itmsort2's Manual with the container; equipped rows green
  0x80509050). Row 3 Switch and the Alt cycle: below.
- 0x01C ItemNum2 (u16 x 18 @0x24) is parsed now. Escape closes the view (the bin returns to itmsort2 when it came
  from there).
- Live (Lnxcsfix, Southern San d'Oria): /case moved 2 of 3 Distilled Water in through itemctrl and all back;
  /wardrobe greyed the non-gear rows; /bank read-only "Mog Safe"; /bank2 "That cannot be used right now."; /satchel
  "...A command error occurred.".
- itmstora (Switch, FUN_101f3e60): rows 1 Inventory, 2 Mog Safe, 3 Safe 2, 4 Storage, 5 Locker, 6 Satchel, 7 Sack,
  8 Case, 9 Wardrobe, 10..16 Wardrobe 2..8 (FUN_101f3f80); disabled (FUN_101f3c60, dim sprites of kind 4): both
  sides\x27 containers, 1 / 2 / 4 / 9 away from the moogle, the Locker without a lease, the Satchel under 30, Safe 2
  (not parsed), Sack and wardrobes 2..8 with size 0. Enter switches the side itmsortw serves and focuses that list;
  Escape / Num+ back to itmsortw. Alt+Right / Alt+Left (key functions 0xb5 / 0xb6) cycle the focused side through
  table 0x1037ef98 {0, 1, 9, 2, 4, 5, 6, 7, 8, 10..16} with the same skips (FUN_101dbc20); not for the bin. Ctrl and
  Alt are told apart now (Alt alone for the cycle; either for the 0xa8 page). Up / Down in itmstora skip the
  disabled rows, and it opens on the first enabled one (both inferred).
- Live: Switch from Mog Case to Mog Wardrobe, Alt+Right to M.Ward. 2 and Alt+Left back.

## Delivery Box: s2c 0x04B / c2s 0x04D, the send and receive UIs (2026-10-23; spec: scratchpad post/SPEC.md)

- c2s 0x04D (FUN_100f7bc0, 0x20 bytes): Command @4, BoxNo @5, PostWorkNo @6, ItemWorkNo @7, i32 ItemStacks @8 (-1),
  Result / ResParam1..3 @0xc (0), TargetName[16] @0x10 (first letter upper-cased). Builders FUN_100f7b70 ..
  FUN_100f7fa0: 1 Work (box, post), 2 Set (2, post, inventory index, stacks, name), 3 Send, 4 Cancel (2, post), 5
  Check (box), 6 Recv (1, post, item 1), 7 Confirm, 8 Accept / 9 Reject (1, post), 0xa Get / 0xb Clear (box, post),
  0xc Query (name), 0xd DeliOpen / 0xe PostOpen / 0xf PostClose.
- s2c 0x04B (handler FUN_100a38b0): Command @4, BoxNo @5, PostWorkNo @6, Result @0xc (1 done, 2 the first of LSB's
  pairs, negative errors), ResParam1..3 @0xd, the slot: Stat @0x10, Name[16] @0x14, OpponentPBoxNo @0x2c (AH gil:
  item | sold << 16), ItemNo @0x30 (0xffff gil), Stack @0x38, extdata @0x3c. Result -6: group 9 0x2d; -7: group 7
  0xb9. Each Command stores its slot only for the Results it takes (Work / Set / Check / Confirm / Get / Clear 1;
  Send / Cancel / Recv / Accept / Reject 1 and 2); every store sets the single latest-answer slot (S+0x2c7c8 /
  +0x2c7cc, flag 0x4000000) that the UIs take once a frame; Check fills the receive (ResParam2) or send (ResParam3)
  count. Query's ResParam1 1 = the recipient is on our account. 0xd / 0xe Result 1 open the UIs (so an NPC's
  unsolicited DeliOpen opens the send UI), 0xf Result 1 closes them.
- Text commands /mailbox, /deliverybox (id 0x7c) and /sendpost (0x7e), FUN_1007e490 / FUN_1007e560: one's Mog
  House, not visiting (group 7 0xbc), status gate 0x44, the job-change cooldown, the moogle home (0x48), then
  PostOpen / DeliOpen. /logout and /shutdown are refused while a UI is up (group 7 0x54 send / 0x55 receive).
  myroom / mogext row 2 opens "menu    mogpost" (1 Receive, 2 Send): myroom runs the commands as menu lines, a
  nomad moogle sends 0x0e / 0x0d itself; it stays open, Escape closes it.
- Receive UI (DAT_10578450, FUN_1014cb70; states as retail): open (FUN_1014ce80; refusals group 7 0x45 / 0x51) Work
  (1, -1), 1 Check, 3 / 4 Recv into each free slot while the count lasts, 5 / 6 browse; post1 (16, 48) slots drawn for
  Stat 6, 7, 0xa..0xe at 0x60808080; Enter on Stat 7 / 0xb / 0xd focuses post2 (16, 144): Take, Dispose, Return
  (disabled for "AH-" senders); Dispose / Return ask comyn (group 9 0x34 / 0x35, default No). Take = Accept + Get
  for Stat 7 (Get alone for 0xb), Dispose = Accept + Clear, Return = Reject; a failed Get prints 0x88 / 0x89.
  Escape sends PostClose. Every request times out after 300 ticks: group 7 0x85, closed.
- Send UI (DAT_10578198, FUN_1012e880): Check, Confirm for each item the recipients took, Work, then the name in
  stringdl (16, 144; 15 characters, FUN_10077c30 rules), Query, browse: an empty slot opens the inventory list at
  (200, 48) as the picker (grey: NoDelivery without CanSendAccount; CanSendAccount to another account; equipped),
  itemctrl for a stack, the gil field (child 11) moneyctr (130, 240) for gil; each placed item goes out as Set at
  once; Send sends every Stat 1 slot; Enter on a used slot takes it back (Get). Escape from the slots takes the
  unsent items back (Get for Stat 1 / 0x10) and returns to the name; Escape / Cancel in the name closes (PostClose).
  Down out of stringdl's buttons enters cancel mode (group 9 0x32): Enter on a slot, then OK in stringdl, cancels a
  sent item (Cancel) or takes a placed one back. Errors (FUN_10130290): -0x47 0x88, -0x46 0x89, -7 0xb9, -2 0x87,
  -1 0x86, then SE 0004.
- Lines: Get / Clear / Reject on a slot (FUN_1014d0b0 / FUN_1012f2a0, table 0x10371a64): 0xbe..0xc6 with {slot + 1,
  item, count} and string "delivery" (group 9 0xc1 / 0xc0); the cursor's gil line (FUN_1014ca70) 0xaa {cursor child,
  amount, string = sender} or 0xab / 0xc7 for AH sales.
- Draw: slots by FUN_1015bd70 (32x32 icon, "%2d" up to 99 right-aligned at (+30, +22) for stackable items but gil,
  the cursor cell at (-1, -1)); the gil field FUN_10140910 ("N  G" right-aligned at the child's right edge + 10,
  always); labels "Sender:" / "Recipient (...)" game font white at (+10, +6); names game font 0x80606010 at (+20,
  +30) cut at 128 / 130 px with "..."; the editing field white with '|' (19 of 30 ticks); stringdl buttons by code
  (keytops3 53 / 56 and 59); moneyctr FUN_101409f0 (value right-aligned at (+0x7f, +0x16), the step's digit
  0x80a06040, leading zeros below the step, "/" and the max at (+0x80 / +0x88, +0x24)).
- Expander (FUN_100c1650): 1c n = string slot n (0 actor, 1 target, 2 / 3 the caller's strings); 7f b4 n = work[n]
  clamped to 0..999999999 with separators (FUN_101c9440) and group 10 0x5f "%s gil". The queue entry gives work ==
  num for these lines (FUN_100a1ab0).
- Not done: the augment Ex rule and the equipped linkshell in the picker colours; the monstrosity / menu-lock
  gates; caret movement inside the name; the one-frame Recv-pair miss (we compare frames as retail).
- Live (Lnxcsfix to itself, Mog House): name, Query (same account), dagger + 1 gil Set and Sent (Stat 3), unsent
  items taken back on Escape; /mailbox: two Recv, Take x2 with "1 gil, sent to you by Lnxcsfix." and "You take the
  1 gil out of delivery slot 2.", PostClose.

## NPC shops: buy and sell (2026-10-23)

Ours in client/shop.rs; more of the trace at the end of this entry.

- s2c 0x03E (ShopListNum @4) opens "menu    shopmain" (Buy / Sell, stacked on the log) unless a 0x20000 window is
  open: then group 7 0x45 and nothing (UI LAB_10210ca0). The store zeroes the 80-slot stock table (LAB_100f8c20).
- s2c 0x03C: Flags @6 bit 0 last; 12-byte entries from @8: price u32, ItemNo u16, ShopIndex u8 (+7 pad), Skill u16,
  GuildInfo u16. The client ignores ShopItemOffsetIndex @4 and stores by ShopIndex.
- Buy: "menu    shop" with the stock, Enter -> itemctrl quantity (max = min(stack, gil / price); no free slot:
  refusal 0x80) -> "menu    shopbuy" (cursor on child 2, Cancel) -> c2s 0x083 (body 0xc: quantity @0, ShopIndex
  @6). s2c 0x03F (ShopItemIndex @4, Count @8) -> 7031 0xe6 / 0xe7.
- Sell: the same list over the inventory; unappraised rows show "? G" (0x1038213c). The first Enter on a row sends
  c2s 0x084 (body 8: quantity 1, slot) as an appraisal; s2c 0x03D Type @9 = 0 fills the price map (Price @4, slot
  @8). A second Enter: quantity (stacks), "menu    shopsell", then c2s 0x084 (slot, qty) and 0x085 ([1,0,0,0])
  in the same frame; s2c 0x03D Type != 0 -> 7031 0xe8 / 0xe9. Grey rows (equipped, NoSale 0x1000) do nothing.
- The windows close when the player is more than 6.0 from where the shop opened (shopmain +0x14..+0x1c) or the
  zone changes. Item info for the cursor row draws in mode 1 at (130, 240).
- Live (Lnxcsfix, Ashene in Southern San d'Oria): bought a bronze dagger (gil 5000 -> 4838); appraised and sold a
  Distilled Water (2 G).
- Left: the yellow can-equip tint on buy rows (Skill / job lock), guild shops (0x082..0x086), the Up wrap at the
  list's top (not checked against FUN_101f67c0).

From the research notes:
- Objects (constructor FUN_10210310, destructor FUN_10210580): DAT_10664508 the list (vtable 0x1033bba0, registry
  0x10373f08, flags 0x00030002); DAT_1066450c shopmain (vtable 0x1033bb58, registry 0x10373f34, flags 0x00021002);
  DAT_10664510 / DAT_10664514 shopbuy / shopsell (comyn's yes / no class FUN_10210da0, vtable 0x1033bc30; flags 2);
  DAT_10664518 the buy source (vtable 0x1033bb28); DAT_1066451c the sell source (vtable 0x1033bafc; the price map at
  +0x14); the stock table at G+0x464c (80 x 0x38).
- 0x03E's refusal (LAB_10210ca0) also comes when DAT_1057876c + 0x59 is set (a target-select prompt is up, inf) or
  DAT_1057876c + 0xc4 != 0 (unknown). Opening: shopmain +0x14..+0x1c = our position, +0x24 = +0x25 = 0; buy source
  +0x12 = ShopListNum (low byte); FUN_1021c7a0(0, 1) on DAT_10666e2c *(inf: the inventory view set for the sell
  list)*. 0x03C (LAB_10210c70): a second complete list without a 0x03E sets shopmain +0x25 and closes the shop the
  next frame. An entry exists while its price is non-zero (FUN_100f8a80).
- c2s 0x083 (FUN_100f8970, 0x10 bytes): u32 quantity @4, u16 ShopNo 0 @8, u16 ShopIndex @0xa, u8 0 @0xc (LSB rejects
  anything else). c2s 0x084 (FUN_100f89d0): u32 quantity @4, u16 the slot's item @8, u8 slot @0xa. c2s 0x085
  (FUN_100f8a40): u16 SellFlag 1 @4; its FUN_100fc3c0(0x85, 0, 0) key 0 puts it under the per-id send interval (the
  0x083 / 0x084 builders pass the index as key) *(inf)*.
- s2c 0x03D: u32 price @4, u8 slot @8, u8 Type @9, u32 count @0xc. The price map: 0x1e8 bytes, 81 u16 ids at +0 and 81
  i32 prices at +0xa4 (empty = id 0 / price -1), filled at the first empty entry, looked up by the first match; it
  lives until shopmain closes, so switching Buy / Sell keeps it. LSB never sends Type 1: after a sale it sends 0x009
  MsgStd::Sell (0xe8), so one item reads "You sell 1 ..." where retail prints 0xe9.
- LSB's order on talking: (an s2c 0x036 line) -> 0x03E -> 0x03C x ceil(n / 19) -> 0x052 (the talk release, no event
  started), which must not close the shop. Some NPCs open a shop from onEventFinish (the Curio Vendor Moogle).
- Layouts (39542): shopmain (16, 256) 112 x 40, framesus 20, children windowps 149 "Buy" / 150 "Sell", no help; shop
  (16, 48) 256 x 190, framesus 82 (10 icon slots at (3, 5 + 18k)), cursor anc_shop (a hand and a 248 px bar); money
  (16, 240) 112 x 56, framesus 11; shopbuy / shopsell (16, 256) 112 x 40: child 1 windowps 149 / 150 (help 0xe 0x1d0
  "Purchase this merchandise?" / 0x1d2 "Sell this merchandise?"), child 2 windowps 67 "Cancel" with help 0xe 0x1a5
  "Cancel search." (sic; 0x1d1 "Cancel purchase." is unused).
- Bars: the list's title slot 2 group 0xd 0xc "Shop"; help slot 2 0xe 0x2f "Purchase merchandise." (buy) / 0x30 "Sell
  merchandise." (sell), set at open and every frame, cleared on close. Columns DAT_10385b7c = {0, 0x12, 0xb4, [3],
  [4]}: Japanese [3] = 0xf0; other languages [3] = 0x102 and the window 18 px wider (FUN_1020f6c0): 274 in English.
- Sell tint (FUN_1020ff40): grey for ids 0x201..0x203 (linkshell items), lock flag 0x19 (a bazaar price), equipped,
  NoSale 0x1000; orange the busy row.
- Open / inferred: DAT_1057876c + 0xc4; the focus going back to shopmain; the sell list's order = the inventory view
  order (view set 1); the English width 274 (from the decompile; to check against retail shots); the meanings of the
  tint helpers FUN_1022b680 / FUN_1022b570 / FUN_10223360 / FUN_102092b0; the Escape / close sound not traced.

## Shops: the can-wear name colour and the list's paging (2026-10-23)

More from the research notes at the end of this entry.

- Buy rows of gear (record level non-zero): green when an item of that id is worn (FUN_10131fa0: containers 0, 8,
  10..16), else yellow 0x80909040 when FUN_10132050 passes: s2c 0x119 seen; slot, race, job and level fields present
  (automaton items 0x2000..0x2200 have no race field, so never yellow); the race bit (own look +0xef) and the main-job
  bit; level <= the main job's level (retail reads the unsynced level, player +0x40c42 from s2c 0x067 @0x25, which we
  don't parse; 0x061 @0x0D is its fallback); the superior level's low byte <= 0x061 @0x52; and none of the item's
  slots in the encumbrance mask (player +0x40df0 = s2c 0x01B @0x60, u32: equipment block in the low 16 bits, stat
  debilitations above).
- The base list (FUN_101f6c70) never wraps: Up / Down stop at the first / last row without a sound; plain Right / Left
  turn a page of 10 keeping the cursor row, and on the last / first page move the cursor to the last / first row (as
  items.rs page_keys).
- Live: Lnxcsfix (WAR 20) at Ashene: all seven weapons (levels 1..13) yellow; Right on the one page put the cursor on
  Bilbo, the last row.
- Still left: the scroll / dice / attachment colours (record +0x1554 kind, +0x1558 argument; spell names, 0x0AC bits,
  0x044 attachments), the requirement column (keytops3 192 + rank, windowps 212 + job; craft ranks from s2c 0x062,
  not parsed) and its grey rule, the sell list's settled flag (s2c 0x01D).

From the research notes:
- Item pointer slots (builders by id range, table 0x10372150): +0x14d0 level, +0x14d4 slots, +0x14d8 races (null for
  automaton items), +0x14dc jobs, +0x14e0 superior level (armour / weapons only; compared as a byte), +0x14b4 type,
  +0x14c8 name, +0x1554 u8 teach kind and +0x1558 u16 its argument (general / usable items only). Our `extra` offsets
  are the 2019 build's: + 0x800 = the current slot.
- Can learn (FUN_1022b7d0): when the spell's job-point mask (+0x5c) has the main job's bit: main level >= 99 and job
  points >= level[main] (u16 at DAT_10485830 + 8 + 6 x main, s2c 0x063 sub 5; inf: the spent points); else main level
  >= level[main] or sub level >= level[sub] (u16 levels at +0xe + 2 x job; 0xffff never). Spells match by name over
  all 1024 records, skipping id 0 and blue magic (record +2 == 6); the test ignores the 0x119 gate.
- Dice: FUN_10223360 tests bit arg + 0x200 of the 0x0AC bitmap (player +0x2cde8) only while +0x2cf49 (0x0AC seen) and
  +0x2cf4a are set; +0x2cf4a is set only by FUN_100e6080, from FUN_100997b0 after s2c 0x063 sub 4.
- Attachments (FUN_102092b0): index < 0x100, 0x119 seen, main PUP -> table 0, else sub PUP -> table 1;
  FUN_100fcc50(table, 0x1202, index): the s2c 0x044 copy at player +0x40c44 + 0x9c x table must have job byte 0x12;
  then bit index at copy +0x34 (0x044 @0x38 UnlockedAttachments).
- The requirement column: x = row x + 0x102 (English), width 0x69 (+8 when +0xd == 1), so the cell spans window +
  0x105 .. + 0x16e.

## Guild shops (2026-10-23)

Ours in client/shop.rs (the NPC shop's windows reused); more of the trace at the end of this entry.

- s2c 0x086 {Stat @4, Time @8}: both guild tables' counts go to 0 first (store LAB_100eae80, even when refused).
  Stat 0 opens "menu    guildsho" (shopmain's layout) unless a 0x20000 window is open (guildsho itself included):
  group 7 0x45. Stat 1: group 10 0x19 "The shop is closed.\nThis shop's hours are %d to %d." (open = the lowest set
  hour bit, close = the first clear bit after it), Stat 2: group 10 0x1a with the group 0x10 weekday; both in chat mode
  0x79, silent when bit 31 (passive) is set and no guild window is open; then everything closes.
- Buy / Sell on guildsho fetch the list once per 0x086 (c2s 0x0AB / 0x0AD, header only) when the table has no rows;
  refused (SE 0004) within 5 s of the last 0x40 packet. s2c 0x083 / 0x085: 30 x {u16 ItemNo, u8 Count, u8 Max, i32
  Price} from @4, Count @0xf4, Stat @0xf5 (0x40 resets, 0x80 completes); duplicates dropped, server order.
- Buy rows: grey past the gil or at stock 0, else the NPC shop's name colours; orange while busy. Enter: affordable, in
  stock, a known item (no free-slot check); quantity up to min(stack, gil / price, stock); c2s 0x0AA {ItemNo, 0, qty}.
- Sell: the wanted list (title group 0xd 0xd "Guild Shop", help 0xe 0x33), row 0 group 9 0x2c "Select from your
  inventory." then the sell table without price-bit-31 entries, white only when held and Count < Max. Enter opens the
  inventory (row 0: all; an item row: that item only); there grey = unsellable or not on the guild's list; quantity
  up to the slot's count; c2s 0x0AC {ItemNo, slot, qty}; Escape goes back to the wanted row.
- s2c 0x082 / 0x084 {ItemNo, Count, i8 Trade}: the entry's stock takes Count (never re-requested); ItemNo 0 refusals
  (0xa3 / 0x9a / 0x9b), Trade 0 (0x81 / 0x82), else 7031 0xa5 / 0xa6 bought, 0xa7 / 0xa8 sold, a negative Trade adds
  group 7 0x83 / 0x84.
- Log lines break at '\n' (GameUi::wrap): group 7 / 10 lines such as 0x19 and 0x80 are two lines.
- Live (Lnxcsfix): Kueh Igunahmori (Southern San d'Oria, 3..18): all four views; bought 2 Distilled Water, sold 1
  through "Select from your inventory." (gil 4840 -> 4825). Doggomehr (Northern San d'Oria, 8..23) closed: "The shop
  is closed." / "This shop's hours are 8 to 23."

From the research notes:
- Objects: DAT_106636ac guildsho (FUN_101ed450, vtable 0x10339fa0, registry 0x10373fb8, flags 0x00021002; +0x14..+0x1c
  our position at open); DAT_106636b0 the buy source (vtable 0x10339f70); DAT_106636b4 the wanted source (0x10339f44);
  DAT_106636b8 the sell inventory source (0x10339f18; +0x12 the item filter, 0 = all); the list and shopbuy / shopsell
  are the NPC shop's.
- Store: G+0x19de4, 2 tables x 0x408 (FUN_100eaeb0(k); k 0 buy, 1 sell): +0 u8 state (0 never, 3 loading, 1 complete),
  +1 u8 count, +4 entries of 8 bytes (room for 128, no bound check), +0x404 u32 the time (seconds) of the last 0x40
  packet. FUN_100eb1b0(k) count (-1 unless state 1); FUN_100eb0b0 the request (refused within 5 s); sends go out only
  while the table is in state 1 (FUN_100eb1e0).
- c2s 0x0AA / 0x0AC (FUN_100eb230 / FUN_100eb270, 8 bytes): u16 item @4, u8 slot @6 (0 for a buy), u8 quantity @7.
  0x0AB / 0x0AD: FUN_100eb100 / FUN_100eb130, header only; key 0, so the per-id send interval applies *(inf)*.
- s2c 0x086 with no hour bit set leaves the close hour an uninitialised local (a retail bug). Stat 2 prints only when
  Time & 0x7fffffff < 8 (group 0x10 0..7: Firesday .. Darksday). Any other Stat: close, no line. Talking again with
  the window open prints 0x45, but the counts are already cleared, so an open list empties and the next Buy / Sell
  asks again.
- guildsho: input FUN_101ed730, per frame FUN_101ed6d0 (the 6.0 rule; no "second list" rule, that is 0x03C's only).
  Its layout is shopmain's but for DAT head byte 13 (02 vs 00; meaning unknown).
- Cell kinds (FUN_101f4bb0): 0x15 a half-size icon by id (FUN_1015bd70); 0x16 an icon from a pointer to an id-led
  struct (FUN_1015bdb0); 0x17 FUN_101f7120; 0x19 an item name by id drawn by list vfunc 0x68 in (width - 8) *(inf:
  fitted)*.
- Functions: buy rows FUN_101ec920, tint FUN_101ec800, item info FUN_101ecb10, Enter FUN_101ecba0, quantity
  LAB_101ecc70 (DAT_106636a4), confirm LAB_101eccc0; wanted rows FUN_101ecd10, Enter FUN_101ecf60, open FUN_101ed590
  (the cursor back on the busy row), Escape FUN_101ed5b0; inventory rows FUN_101ed150, tint FUN_101ed090 (a set filter
  leaves other ids out), Enter FUN_101ed300 (max = the slot's count, not capped by Max - Count or the stack), quantity
  LAB_101ed390 (DAT_106636a8), confirm LAB_101ed3e0, Escape FUN_101ed430 (back to the wanted source; the list stays).
  Result lines: LAB_101ec660 (0x082), LAB_101ec750 (0x084).
- LSB (facts): Time = the bits open..close-1, bit 31 clear; GUILD_SHOP_HOLIDAYS is false, so Stat 2 never comes; a
  list of <= 30 items is one packet with Stat 0x80 only (no reset, no 5 s timer: harmless, 0x086 cleared the count);
  0x0AA refusals come as {0, 0, -1}, which prints 0x9b where retail would print 0x81; a partial buy never prints 0x83
  (Trade is always positive); sell refusals {0, 0, -4} print 0x9b (retail 0x82 when full); a partial sale has Trade -1
  ("You sell a/an ..." plus 0x84, whatever the count); at the close hour LSB sends Stat 1 with bit 31.
- Open / inferred: the cursor reset when the list switches source and the focus back to guildsho; whether kind 0x19
  squeezes or clips long names; retail's Trade refusal codes other than 0xfb / 0xfd; whether retail ever sends Stat 2
  or bit 31 with Stat 0 (the client ignores bit 31 there).

## Shops: the requirement column (2026-10-24)

- NPC buy rows' Skill / GuildInfo (s2c 0x03C @+8 / @+0xa) make a cell (FUN_1020f8a0): craft skill 0x30..0x3a with
  GuildInfo / 100 > 1 (LSB: (rank + 1) * 100) -> keytops3 sprite 192 + GuildInfo / 100, the rank's word (193 Amateur,
  194 Recruit, ... confirmed live: Recruit / Initiate / ... / Craftsman match LSB's woodworking stock), right edge on
  the column end, y + 2; job 0x40 + job above WAR -> the level (sprite font, right-aligned at the end, y + 4) and
  windowps 212 + job (the job's name) ending 24 px before; 0x80 -> group 0xc 0x11d + GuildInfo ("New wares!") in the
  game font ending at end - 2. The cell takes the name's tint.
- Grey (and Enter refused) when the craft rank is below GuildInfo / 100 - 1 (s2c 0x062 skill_base[skill] & 0x1f,
  copied from @0x80 + 2 * skill, only after 0x119 and never for 0x8000) or the job's level (s2c 0x01B) is below
  GuildInfo's low byte.
- Any row with a cell widens the list by 0x69 (FUN_10210880); cells end at window + 0x16e. Guild sources never have it.
- Live: Cauzeriste (`!gotoname Cauzeriste`, Northern San d'Oria) for Lnxcsfix (no woodworking): Amateur items plain,
  Recruit and above with their word and grey.

## Shops: scroll colours (2026-10-24)

- Buy rows of type 7 items with the teach kind 1 (record +0x1554, ours Item::extra 0xd54; argument +0x1558 = 0xd58, the
  spell id): the spell is found by name among the non-blue spells (FUN_1022b680 / b570: kind 6 skipped); green
  (0x80509050) when its bit is set in s2c 0x0AA, else yellow when the main or sub job can learn it (FUN_1022b7d0 =
  Actions::can_cast; the job-point input, s2c 0x063 sub 5, not parsed: 0). Then grey past the gil, as for gear.
- Not done: kind 2 (Corsair dice: green from the s2c 0x0AC bit id + 0x200, but FUN_100e6020 also needs player
  +0x2cf4a, set only by s2c 0x063 sub 4 Monstrosity data, which LSB sends only to characters with it) and kind 3 (PUP
  attachments: main / sub PUP, 0x119 seen, the s2c 0x044 UnlockedAttachments bit).
- Live: Sororo (Bastok Markets) for Lnxcsfix as WHM 20 (GM, 892 spells known): every affordable scroll green, Repose
  grey past the gil. Yellow not seen live (no character with the job but not the spell).

## Inventory settled flags (2026-10-24)

- s2c 0x01D (State u8 @4; LSB Flags u32 @8) with State 1 sets player flags (+0x3c35c) 0x800 and 0x200000
  (FUN_100ec6c0); every s2c 0x01E / 0x01F / 0x020 clears 0x800, and 0x01F / 0x020 for a storage container (1, 9, 2..7)
  set 0x200000, which nothing clears. The shop sell lists (FUN_1020ffd0, guild FUN_101ed150) have no rows while
  neither bit is set, so in practice only before the first 0x01D State 1 or storage update after login. Ours:
  World.inv_flags. Live: Ashene's sell list fills as before.

## NPC trade: the hand-over window (2026-10-24)

Ours client/trade.rs.
- "menu    handover" (FUN_10139840; the delivery layout: slots 1..8, 9 OK, 10 Cancel, 11 gil) with the inventory picker
  at x 200 and money, title group 0xd 10 "Trade". Reached from the main menu's child 7 and the action menu's command
  0x14 (shown by the Talk rule: an NPC target). A monster target: 7031 0x1c; no target: 7031 0x1d; FUN_101cc0d0(0x43);
  6.0 (3D) or 7031 9 "Target out of range." at open and every frame.
- Enter on a slot focuses the picker; a stack asks the count (itemctrl); an inventory slot already placed is taken out
  (picking it again under the cursor just removes it, FUN_10139e30). Picker grey: linkshells 0x201..0x203 and worn
  items (Ex, Rare and bazaar-priced are allowed for NPCs); placed rows orange 0x80804020. Child 11: moneyctr. Escape
  puts the cursor on Cancel first. OK sends c2s 0x036 (UniqueNo, counts u32[10] @8, inventory slots u8[10] @0x30,
  ActIndex @0x3a, ItemNum @0x3c; gil first as slot 0) and closes; nothing placed: SE 0004. An event closes it.
- Live: Lnxcsfix gave Endracion (Southern San d'Oria) a Distilled Water (1 of a stack of 2): his onTrade ran event
  1010 ("Listen, before you bring me something, you must first accept the mission!") and kept nothing.
- Not done: player-to-player trade (0x032..0x034 / 0x021..0x025, "menu    trade" + "menu    gift"), mouse in the
  hand-over, the target prompt when Trade is chosen with no target (FUN_10159440, group 0xe 0x2d).

From the research notes:
- Entry points end in FUN_1013fe70 -> FUN_1013fd30: main menu child 7 and the action menu's FUN_1012b880 cases 0x12 /
  0x13 (ours 0x13 player, 0x14 NPC). No /trade command and no key function exist.
- handover: DAT_105781f0, class FUN_10139840 (vtable 0x10333cb0), registry 0x10372c4c flags 0x00010202. On an NPC:
  FUN_101cc0d0(0x43); its bit 0x40 is the costume refusal, group 7 0xb1 (FUN_101cc040, not traced). A PC on the
  blacklist (FUN_100e0a50 *(inf)*) gets group 7 0xb3. Range FUN_10152490(e, mode): 0 = the squared 3D distance of the
  models (+0xa0 -> +0x34..+0x3c) <= 36; 1 = FUN_10084100(a, b, 36.0) *(inf: the same rule, another metric)*.
- Entries +0x14 + 4k {u16 ItemNo, u8 inventory slot, u8 count}, gil +0x3c; the cursor-child table 0x10371d60 (children
  1..8 -> slots 1..8, 11 -> 0 gil); the cursor shape FUN_101c8c30(7) on child 11, 0xb elsewhere *(inf: the numctrl vs
  slot cursor)*. Packing: gil first when > 0, then the filled slots 1..8; sent with key 0. The picker lists bag 0 only
  *(inf)*. The event hook (vfunc 16 FUN_10139a00, flags & 0x838) closes it *(inf: an event start, zoning, K.O.)*; the
  close hook closes money, the picker, itemctrl and moneyctr and clears the title.
- LSB on 0x036: blocked in an event; invisible -> s2c 0x053 172; silently dropped: ItemNum not 1..9, a wrong id /
  index, distance > 6.0, a Mog House visit, a content-disabled NPC, a mob not in Normal status, zero or excess counts,
  empty or duplicate slots, a busy item. Items the script does not confirm are released at once (no packet). LSB
  refuses neither equipped nor Ex items; the client greys equipped ones.

## Player trade (2026-10-24)

Ours client/trade.rs (P2p, World.p2p).
- Trade on a player (main menu child 7, action menu 0x13 on a player target): c2s 0x032 {UniqueNo, ActIndex} and
  group 10 0x14 "You offer to trade with %s." (mode 0x79); again within 60 s: comyn group 0xc 0x2d "Cancel trade
  transaction?" (Yes: 0x033 Cancel); after 60 s or out of reach a silent cancel; 7031 9 out of reach; nothing within
  3 s of a cancel. s2c 0x021: 7031 0x18 "{name} wishes to trade with you." and no window: choosing Trade answers
  (0x033 Start), whatever is targeted.
- s2c 0x022 Start opens "menu    trade" (the delivery layout; ours) and "menu    gift" (16, 144, theirs) with the picker
  and money, unless out of reach or a 0x20000 window is open (then 0x033 Cancel). Our offer draws from the 0x025 echo
  only; Enter on a filled slot clears it (0x034 count 0), the picker toggles an inventory slot already offered, gil
  goes in slot 0 (0x034 {n, 0xffff, 0, 0}); each 0x034 after our OK is preceded by 0x033 MakeCancell. OK = 0x033 Make
  (our name orange, keys only on OK / Cancel); the partner's Make turns their name orange; any 0x023 voids both OKs.
  Picker grey: Ex (0x4000) and worn items. Down from our bottom row goes to the gift, Up from its top row back.
- 0x022 Cancell / errors: 7031 0x1a "You cannot trade with {name} at this time."; End: 0x1e "Trade complete.";
  out of reach while trading: 7031 9 and Cancel; an event: 0x1a and Cancel.
- Not tested live (it needs a second account and window); unit tests cover the offer rule and the reset. Not done:
  the costume / blacklist checks, the Ex-by-augment and equipped-linkshell greys, mouse.

From the research notes:
- c2s (offsets with the header): 0x032 {UniqueNo u32 @4, ActIndex u16 @8}; 0x033 {Kind u32 @4, TradeCounter u16 @8 =
  the last 0x023's (S+0x19518)}: 0 Start (key 0), 1 Cancel (1), 2 Make (3), 3 MakeCancell (2); 0x034 {ItemNum u32 @4
  (0 clears), ItemNo u16 @8 (gil 0xffff), ItemIndex u8 @0xa, TradeIndex u8 @0xb}; an inventory slot already in another
  trade slot -> group 9 0x80 "Already placed in trade slot." (mode 9) and nothing sent.
- s2c: 0x021 {UniqueNo, ActIndex}; 0x022 {UniqueNo @4, Kind u32 @8, ActIndex @0xc}: 0 Start, 1 Cancell, 2 Make, 3
  MakeCancell, 4 ErrEtc, 5 ErrNoSearchYou, 6 ErrNowReq, 7 ErrYouTrade, 8 ErrLogout, 9 End (1 and the errors clear our
  list S+0x194c0); 0x023 {ItemNum u32 @4, TradeCounter @8 (LSB 0), ItemNo @0xa, ItemFreeSpaceNum @0xc (no reader),
  TradeIndex @0xd, Attr[24] @0xe the extdata}, kept at S+0x19308 + idx x 0x2c; 0x025 {ItemNum @4, ItemNo @8,
  TradeIndex @0xa, ItemIndex @0xb}. LSB's empty slot is ItemNo 0xffff with ItemNum 0 (retail's not known; the client
  draws 0 and 0xffff as empty).
- Objects: the trade object DAT_10578484 (FUN_10151040, vtable 0x10335060); "menu    trade" registry 0x10372a3c flags
  0x00030002; "menu    gift" DAT_105781e8 flags 0x00010002; the picker source DAT_10578488. State +0xc0: 0 idle, 1
  request pending, 3 trading, 4 our OK, 5 cancelled (closes next frame), 6 close; +0xc4 the partner's (4 OK); the
  partner +0x6c / +0x70 / +0x7c, the pending requester +0x74 / +0x78 / +0x9c, times +0x20 request, +0x24 prompt, +0x28
  cancel (FUN_100dc130 *(inf: seconds)*). An incoming 0x021 counts only while idle or pending; a Start is refused
  (0x033 Cancel) also while FUN_10160740(8) holds *(inf: the UI locked)*.
- Draws: our name at (+4, +5), orange 0x80804020 in state 4; the gift's gil at the top right *(inf: x + w - 14, y +
  8)*; title slot 2 group 0xd 2 (reads "Items"; to verify live). The key codes 1 / 2 / 8 and the edge flag +0x5a are
  inferred.
- Picker greys (FUN_10150e60): extdata Ex (FUN_101cb960 / FUN_101cba20 & 2, augment tables *(inf)*), equipped items,
  item flag 0x4000, the linkshell in LS slot 1 / 2; Rare is not greyed. The action menu shows 0x13 unless our +0x1d0
  bit 0x400 (FUN_101cc350(0, 0)) *(inf: a costume or a non-human form)* or the target is an NPC.
- LSB: 0x032 is refused (0x022 ErrYouTrade to us) in prison, while either side trades, or with a fresh (< 60 s)
  unanswered invite on the target; blockaid: s2c 0x053 225 to us, 226 to them, then 7; Monstrosity: ErrEtc or 0x009
  28; a repeated request is ignored. Start needs 6.0 range and the same Mog House. A failed commit (free slots, gil
  overflow, a Rare already held, range) sends 0x009 107 and Cancell to both. 0x034: a pearl without its linkshell
  equipped -> 0x009 108; Ex, a wrong id, an excess count, a Rare the partner holds, one slot staged twice -> an empty
  echo; staged items get 0x01F LockFlg NoSelect. Zoning aborts (Cancell to the partner); LSB has no distance watch.
- "menu    trddummy" (106 x 14, keytops3 0) sits in another table and neither path uses it *(not traced)*.

## Treasure pool window: loot, lootope, lnowin (2026-10-24)

- Only the action menu's Treasure row opens it (command 0xc -> FUN_1013f060; also the Monstrosity menu): no text
  command, key function or main menu row. The row is in every layout (table 0x1036f390) while the pool holds an item,
  not in Conflict (FUN_1012af30 case 0xc); its help is 0x1b in a party, else 0x1c. The action menu stays open under it.
- Slots at G+0x1951c, 0x58 bytes: state @0 (2 in the pool, 3 gone), item @4, quantity @8, our action @0x30 (0 / 1
  passed / 2 lotted), our lot @0x34 (-1 passed), the highest lot / lotter @0x36 / @0x38 / @0x40, the source @0x50,
  StartTime @0x54. 0x0D2 fills them (Entry @0x15 into @0x30, own lot only when IsLocallyLotted @0x1c); 0x0D3 sets
  ours when EntryUniqueNo is us (EntryFlg ? 2 : 1) and the highest lot always.
- loot (16, 48) 182 x 190, group 0x10: up to 10 rows, no scroll bar, oldest StartTime first; a 16 x 16 icon at x + 2,
  the name at x + 20 (white, 0x80804020 once lotted, 0x80404040 once passed), "%2d" for stackables at window x + 0x12;
  the cursor row 1 px up-left. Down / Up one row without wrap, Right / Left the last / first row, Enter lootope (a
  passed row SE 0004), Escape closes all three, Num+ the focus to lnowin (SE 0013). It closes on an empty pool,
  engaging, an event start and zoning; the item info (mode 0) follows the cursor.
- lootope at the row's right edge: Cast Lot / Pass; Cast Lot disabled once we lotted (the cursor still starts on it,
  FUN_10118870). Cast Lot refuses a Rare item held in any container (group 7 0x7e) and a full inventory (0x7d), else
  c2s 0x041 [slot, first free inventory slot, 0, 0]; Pass c2s 0x042 [slot, 0]. It closes when the cursor row changes
  under it. lnowin (384, 48) "Option / Done": Done passes every slot not acted on; hidden while lootope is up.
- Bars: help 0xe 300 / 301 / 302 / 922, title 0xd 73 "Treasure Pool" (clipped at titlewin width - 8 like any title).
- The party window shows the chest (fontshp 0x7a) on its top edge while the pool holds items (FUN_102041d0).
- No timer in retail (StartTime only sorts). LSB resolves an item 297..300 s after the drop, or at once when one
  member with room is alone in the pool.
- Draw order: the item info is drawn after the action menu: both sit on the log (flag 0x1000) and it opened later.
- Live (Lnxcsfix in a party with the bot Rokuro, `!addtreasure 4096` / `4112`): the chest, the Treasure row, the rows
  with icons and " 1" on the crystal, Cast Lot -> "Lnxcsfix's lot for the fire crystal: 210 points." and an orange
  row, Pass -> a grey row, Cast Lot greyed on the lotted row, Num+ -> Done, Escape; at the expiry "Lnxcsfix obtains
  a fire crystal." / "Rokuro obtains a potion." and the row and chest went.
- The mouse (generic window messages 9 / 5 / 6, as the other lists): hovering a loot row (up to the count) or Cast
  Lot / Pass in lootope (its frame at the row's right edge) moves the hand there, a click on the hand's child is Enter,
  a right click on the window is Escape. Built 2026-10-25, **not tried live**: the pool needs a party, and LSB drops the
  bot's party when the test character logs out between runs (two solo !addtreasure went straight to the inventory;
  removed).
- Zone pool (2026-10-26): our 0x037 Flags0 bit 9 (LSB char_status: the zone's Treasure misc flag, e.g. Dynamis;
  retail actor +0x18c, FUN_101cc330) widens loot to 0x11d (FUN_1011a5a0) and each row shows the highest lot "%d :" at
  +0xb4 and its lotter at +0xd7 in fontshp (past 8 characters cut to 7 and the ellipsis, sprite 0x6c). Ours:
  SelfPlate.zone_pool, treasure::draw. Not seen live (no Treasure-flag zone tried).
- lnowin's raid1 dodge (FUN_1013f1c0) and its mouse (the pointer over it hands it the focus as message 8, SE 0013; a
  click is Done, a right click gives the focus back) built 2026-10-26, not tried live (needs a party and a pool).

From the research notes:
- Objects (registry flags / state / layer / group): loot DAT_10578214 (0x168 bytes, ctor FUN_1013e7f0, vtable
  0x10333f28) 0x00030002 / 1 / 2 / 0x10; lnowin DAT_10578218 (vtable 0x10336388) 0x00080002 / 1 / 2 / 0; lootope
  DAT_1057821c (vtable 0x10336340) 0x00010000 / 1 / 2 / 0. loot: open FUN_1013eb20, close FUN_1013eb80, draw
  FUN_1013ee10, messages FUN_1013e880, update FUN_1013ebe0 (the rows rebuilt every frame into +0x1c, 10 x 0x20 bytes).
  lnowin: open FUN_1013f1a0, draw FUN_1013f1c0, messages FUN_1013f2e0, opened through FUN_1013f160. lootope: open
  FUN_1013f3c0, close FUN_1013f420, messages FUN_1013f460, update FUN_1013f430. The open is FUN_1013f060, the full
  close FUN_1013f090. Registry flag bit 1 (Escape does not close by itself) is set on loot and lnowin; lootope closes
  on the generic Escape.
- Layouts (DAT 39542): loot's frame `menu    frames` 6 (10 icon wells down the left), hand anc_s, header "300" / "73",
  rows (0, 5 + 18 k) 132 x 16 keytops3 50 (an invisible hit box), no wrap; lootope 112 x 40, frames 20, Cast Lot (21,
  5) windowps 239 (hover 434, help 301), Pass (21, 21) windowps 240 / 435 (help 302); lnowin (384, 48) 112 x 45, frame
  windowps 755 ("Option", "+ : Spoils Options" baked), Done (16, 22) 88 x 16 windowps 756 (help 922).
- Closing by itself: engaging (FUN_1015f3e0(0x20)) and an event start (0x800) close the windows whose registry byte
  +0x28 bit 2 is clear; zoning through 0x200 (bit 3 clear) or 8 (no flag 0x100) *(inf: which game state is the zone
  change)*. The client never clears the pool slots on zoning (only FUN_100eb2b0 at the session's start); the server
  sends all 10 again.
- The mouse (built, not tried live): message 9 with the pointer row (DAT_104e1d4c +0x52) below 1 or past the count
  puts the cursor on the last item, else SE 0001 when it moved onto another row; with lnowin open and the pointer in
  its rect, loot's update sends message 8 *(inf: while focused)*.
- The zone pool (not seen live): the flag is actor +0x18c (FUN_101cc330), from s2c 0x00D @0x20 bit 3 or 0x037 @0x28 bit
  9; the width 0x11d through FUN_1011a5a0, the height kept; the two columns in fontshp (FUN_101c9780 / FUN_101ca180),
  white. LSB fills no Loot* field in 0x0D2, but its 0x0D3 would in a Treasure-flag zone.
- lnowin's raid1 dodge (FUN_1013f1c0): with "menu    raid1" (DAT_106643ac) open, lnowin's bottom reaching raid1's top
  and its right edge reaching raid1's left - 32, it moves to x = raid1.x0 - 32 - its width - 1 (same y); back to (384,
  48) when that stops (+0x14 holds the mode).
- The chest (FUN_102041d0, partywin vtable 0x1033b078 slot 4; fontshp table +0x1e8, FUN_10204140) at (x0 + w / 2, y0
  - h / 2); its neighbours 0x7b (trade hands) at x1 - 2 w when DAT_10578484 +0x74, 0x7c (money bag) at x1 - w when
  DAT_10663490; none in partywin's +0x40 mode.
- The quantity "%2d" (0x1036f9fc) goes at window x + 0xa6 for Japanese. The cursor row's rect comes from FUN_10118900
  (1 px up-left while focused, 1 px down-right while pressed).
- Slots: count byte G+0x19890 (FUN_100ebe60), the highest lotter's act index @0x3c; 0x0D3 JudgeFlg 1..3 zero
  +0x04..+0x2f and decrement the count. 0x0D2 / 0x0D3 also write G+0x1988c (no reader found); 0x0D3's per-member lots
  (party records +0x38 + 2 slot) are never read by the window.
- Packet queue: 0x041 is allocated with key 0, so a second 0x041 within the id's minimum interval is not sent; 0x042
  uses the slot as its key (a still-queued pass for the same slot is reused) *(inf: the interval's value)*.
- LSB: ignores PropertyItemIndex; lots 1..1000 at random; ignores a second lot; refuses silently with a full inventory
  or a Rare item held; a pass after a lot sets that lot to 0; never sets EntryFlg (our lots end as +0x30 = 1; Done
  skips both). Its resend on joining a pool (zone-in, party change) has Entry = 1 and TargetUniqueNo 0, so every
  resent item counts as acted on (Done skips it) while it draws white and Cast Lot works; IsLocallyLotted / Point /
  Loot* are never filled in 0x0D2, so a resent pool forgets our lot's colour. At expiry the highest lot wins; with no
  lots a random member with room who has not passed (and, for Rare, lacks it); nobody: lost (0x0D3 JudgeFlg 2 with no
  winner).

## Item info mode 1 placement (2026-10-25)

- FUN_1013e590 places iteminfo by mode: 1 (130, 240), 2 (16, 48), 3 (130, 260), 4 (16, 16), 5 (130, 240), else
  (16, 240); then FUN_101602f0 (the UI scale only) and FUN_10119110 (absolute). The word it writes at window +0x38 (10,
  0x50, 0, 0xc) is the window's group, not an anchor (FUN_101f1fe0 writes 0x10 / 0x81 there for the item list).
- item4inf .. item6inf have the bottom anchor in their layouts (head byte 0x13 = 2; iteminfo and item7inf .. item12in
  do not), so ours, which placed mode 1 as layout + (114, 0), put the Equipment grid's and the shops' item info by the
  chat log on a screen taller than 448. Mode 1 is now (130, 240) from the top left.
- Live (Lnxcsfix): the Onion Sword's info right under the Equipment grid, as the user's retail shot.

## Equipment screen as retail: the list, both modes, mnstorag (2026-10-25)

FUN_10133130, list source vt 0x103336c0, equip vt 0x10333728;
ours client/equipwin.rs (moved out of items.rs; Win::Equip holds an EquipWin).
- Open: persona, money, the list (always, at (314, 48), unfocused) on the Inventory with every piece of gear, the grid
  focused in mode 2; c2s 0x061 {1}; the main menu is hidden and comes back (with its cursor) when the screen closes.
- Rows: the strip (framesus 185 at the row origin + (0, 2), its text "Storage Options" baked in; the wardrobe number
  right-aligned at (row x + 13, y + 4)), then the container's items whose record has a level and races and whose slots
  meet the view mask (0xffff, or 1 << slot after a grid Enter), sorted by (record resource, id) as the retail shot.
  Tints FUN_10130540: closed wardrobe (3..8 without the feature bit) grey, picked orange, worn green, wearable now white
  else grey; any lock status but 0 / 5 / 0x1b grey (not over orange).
- Mode 2: grid arrows wrap; Enter on an encumbered slot SE 0004, else the list on the container of the slot's piece,
  filtered to the slot, top row reset, cursor row kept, focused. List Enter: masks reset, the piece into the slot (the
  slot's worn piece again: c2s 0x050 index 0), the grid again; Escape resets the masks and returns to the grid. Up /
  Down do not wrap, plain Left / Right page.
- Mode 1 (Num+, SE 0013): list Enter picks (orange), the grid limited to its slots (or the slot already holding it),
  its cursor to the first allowed child of 0x1036f744; Left / Right walk them, Up / Down nothing; grid Enter equips and
  unpicks, Escape unpicks; list Escape closes everything; list Num+ with nothing picked back to mode 2.
- Equip checks (FUN_101327d0): encumbered slot; Sub with a weapon that fits Main: no NIN / THF / DNC / BLU as main or
  sub -> 7 0x8b, no main weapon -> 7 0x98, a two-handed main (FUN_1015aa70: skills 1, 4, 6, 7, 8, 10, 12) -> 7 0x99;
  can wear now (shop.rs can_wear); one of the item's slots; a closed wardrobe. c2s 0x050 carries the list's container.
- mnstorag (the strip's Enter): Inventory, Wardrobe 1..8, rows 3..9 off without a size (s2c 0x01C), cursor on the
  current container; Enter switches the list's container.
- Grid extras: an encumbered slot's keytops3 429, a wardrobe piece's number at (child + 30 right, + 2).
- Compare: mode 1 walks the item's slot bits (as before); mode 2 compares with the grid slot's piece, nothing moves.
- Bars: title slot 2 "Equipment" (0xd 0x14) always; list rows help 0xe 0x3c9 in slot 2, cleared on the strip.
- The inferred Backspace / Delete removal is gone (retail removes by Enter on the worn piece).
- esedit.rs (the slot editor's list, same base): the strip at the row origin (it was 18 px left), the wardrobe number,
  rows filtered on level / races (FUN_10135120 reads record +0x14d0 / +0x14d8, not slots / jobs), sorted by (resource,
  id).
- Live (Lnxcsfix WAR 21): the list at open with the strip and the order Dagger, Bronze Dagger, Onion Sword (green),
  Hume Tunic, M Gloves, Slacks, M Boots; Enter on Main -> the three weapons; Dagger into Main (0x050); a dagger to Sub
  -> "You need the Dual Wield ability to equip that as a sub-weapon."; Num+, Hume Slacks picked (orange), the grid to
  Legs, Enter equipped them; Storage Options focused; Escape back to the main menu.
- Not done: the unequip toggle not seen live yet. Since done: the open refusals (synthesis 7 0x4e, fishing 0x4d),
  the not-loaded refusal 0xa8, "menu    pupequip", the pointer swap ("Equipment: pupequip, the not-loaded
  refusal, the pointer focus swap").

From the research notes:
- Main menu child 2 (FUN_10140400 case 2): Monstrosity -> FUN_10141ba0 ("menu    mp_mncst"); PUP main or sub
  (DAT_10485640 / DAT_10485642 == 0x12) -> pupequip; else FUN_10133130 (2019 FUN_1012ec60); SE 0002 each. The open:
  view 2 of the nine equippable containers (objects DAT_10666e2c Inventory, e4c Wardrobe, e50..e68 Wardrobe 2..8)
  rebuilt with FUN_1021c7e0(0xffff, 2, 0x12, 0); persona +0x1c = 2, persona and money open; the list source
  DAT_105781b0 (vt 0x103336c0) on the item list DAT_10663740 (vt 0x1033a5d8) through FUN_101f23a0; "menu    equip"
  last (focused); c2s 0x061 {1} (FUN_10097fd0(0, 1)).
- Windows: persona DAT_105783e4 (16, 48) 112 x 190, windowps 8; money DAT_10578248 (16, 240) 112 x 56, framesus 11;
  inventor registry 0x30002, framesus 6, anc_item, header 0xe 3 / 0xd 2; equip DAT_105781a8 (FUN_10131940, vt
  0x10333728, base FUN_10131530 vt 0x10333670) 0x20002, (130, 48) 182 x 190, framesus 13, anc_equi, children 0xe
  0xf3..0x102; iteminfo DAT_10578204 0x1400003, group 8; mnstorag DAT_105781a0 (vt 0x10335e98) 0x20002, layer 3,
  (384, 48) 112 x 154, comwin 8, title 0xd 0xa9.
- The list's place: source +4 (FUN_10131a70) returns 2 -> FUN_101f1fe0 moves it to (314, 48) and sets window +0x38 =
  0x81 (its group); 0 -> (16, 48) with 0x10, 1 -> (200, 48). While it is open menuwind and playermo are hidden in
  state 0xe (FUN_1015e6e0); its close (FUN_101f2600) resumes them (FUN_1015e530 resumes only state 0xe), so opened by
  a hotkey with no menu up nothing comes back. The equip close hook FUN_10131e40 clears title slot 2 and puts the nine
  containers back to view 1, mask 0 (FUN_1021c7a0(0, 1)).
- Source DAT_105781b0: +4 picked, +5 the picked index, +6 compare edge primed, +7 bits 0-1 the compare slot turn, +0xc
  the picked entry, +0x10 the container; its vtable's +0x2c FUN_10130a80 (Ctrl compare), +0x30 FUN_10130540 (tint),
  +0x34 FUN_101306f0 (messages 5 / 6 / 8), +0x38 FUN_10130c00 (the strip), +0x3c FUN_10130d00 (its Enter). Equip window
  (0x44c bytes): +0x14 / +0x18 container / index of the grid slot's piece (FUN_101321d0), +0x1a open counter, +0x1c
  mode, +0x20 allowed-slot mask, +0x22[16] / +0x34[16] index / container by slot (from FUN_100e5290 every frame,
  FUN_10132c30), +0x88 the ten number fields, +0x1c8 keytops3 429, +0x1cc the slot number fields.
- View 2 is qsorted (LAB_1021d220) by item cache +0x1c (the record's +0xa), then id; the rows are rebuilt every frame
  (FUN_101f1230 from FUN_101f27a0). An item arriving while the view is built is appended unsorted (FUN_1021c5b0, which
  tests mask & cache +0x1c: a quirk) until the next rebuild *(as read)*. Status grey: 0x0f, 0x13 (a linkshell; allowed
  only for the source DAT_10663474), 0x19 (bazaar); item 0xffff grey. The count "%d" only for stacks > 1,
  right-aligned at row x + 16, y + 4.
- The strip's wardrobe number cell (kind 0x40, FUN_101f4bb0 case 0x3f) first draws framesus 188..191 (Wardrobe 1..4)
  / 204..207 (5..8) at (cell x, y + 2): tinted 16 x 16 itemslot cells with vertex alpha 0 under alpha blending, so
  they draw nothing *(as read; to check against retail footage with a wardrobe list)*; the grid's wardrobe pieces get
  the same badge (FUN_10132db0) at (child + 16, child). Sprite 185 (case 0x40) spans x 16..182: on screen window x
  19..185, y 6..22.
- mnstorag rows (windowps normal / dim, help 0xe): 1 Inventory 674 / 675, 0x323; 2 Wardrobe 672 / 673, 0x324; 3..9
  Wardrobe 2..8 (containers 10..16) 798 / 799, 800 / 801, 802 / 803, 816 / 817, 818 / 819, 820 / 821, 822 / 823, 0x3e1..
  0x3e3, 0x426..0x429; links wrap. Enter (FUN_10134d00 -> FUN_10134990) sets the list's container and closes, with no
  rebuild (the rows follow from that container's view 2 next frame); title slot 2 stays "Equipment".
- The slot of a grid child: table 0x1036f734 (FUN_10131680); its piece's container FUN_10132270 (player +0x19a58
  + 8 slot {flag, container}). Focus = the most recently raised window (FUN_1015db80 bumps +0x71).
- Sounds as read: 0001 moves; 0002 the strip's Enter, a mode-1 pick, a mode-2 equip from the list; 0004 an
  encumbered slot, a failed equip, Enter on a grey row (vt +0x5c FUN_10148f60 returns 0); 0013 Num+ both ways; a
  mode-1 grid equip that works plays nothing; Escape and the mode-2 grid Enter have no sound in these handlers (the
  window manager's not traced).
- Bars: the strip's help is 0, so slot 2 is cleared and slot 1 shows the list child's text, falling back to
  inventor's 0xe 3 "Select an item." *(inf)*; the list losing the focus (FUN_101f6940(0)) clears help slot 2.
- Compare: list messages 1..6 and 0x1b clear it (FUN_10130be0). The pointer swap (FUN_10132c30 / FUN_101f27a0; *(inf:
  FUN_10118c10 = the pointer inside that window)*): grid focused and the pointer over the list -> message 8 (mode 1,
  the list focused); list focused and the pointer over equip -> message 8 (back to mode 2 when nothing is picked).
- esedit's list (source vt 0x10333830; the strip by FUN_10135300): mcresed's grid Enter rebuilds view 2 on all 16
  containers (FUN_10134f00); at the editor's open no rebuild runs (the view the last user left) *(inf)*.
- Open: the list's cursor row after a grid Enter is kept (only the top row is reset) *(as read)*.

## Equipment: pupequip, the not-loaded refusal, the pointer focus swap (2026-10-25)

- s2c 0x01D (FUN_100ec6c0) copies u32 @8 into +0x198cc in either state: the containers whose items have all come
  (LSB: inventorySyncState's flags). Equipment (FUN_10133130) refuses with 7 0xa8 "That cannot be used right now."
  while bit 0 (the Inventory) is clear.
- Main menu Equipment with PUP as main or sub job (0x12) opens "menu    pupequip" (384, 48): "Master" (windowps 587,
  help 0xe 0x284) opens the Equipment screen, "Automaton" (588, 0xe 0x285) is FUN_10207670, the automaton
  customization: not done (logged). Title 0xd 0x14. Checked offscreen (topbar-shot --window pupequip:N); not tried
  live (a PUP sub job would unlock PUP on the test character).
- C.7: the pointer over the list while the grid has the focus, or over the grid while the list has it, sends
  message 8 as Num+ (FUN_10132c30 / FUN_101f27a0) *(inf: on any pointer move inside)*.

## /equip refusals (2026-10-25)

- FUN_1007b390 (/equip) runs both its paths through FUN_101327d0 (ours equipwin::try_equip, shared with the Equipment
  screen): its refusals print (7 0x8b no Dual Wield, 0x98 no main weapon, 0x99 a two-handed main), and any failure
  then prints 7 0x8e "You were unable to change your equipped items."; so does an item with its lock byte (+8) set.
  Already worn or not found: nothing. Live: `/equip sub "Bronze Dagger"` on WAR prints 0x8b then 0x8e;
  `/equip head "Hume Tunic"` 0x8e. Since done: FUN_100e48d0 (SAVE_CONF byte 1 bits 3..4 from s2c 0x0B4, session
  +0x2cfd8 + 1) set drops the success lines 9 0x43 / 0x44.

## Auto sort that stays on (ours, 2026-10-25)

- Retail's Auto (itmsort2 / itmsortw, FUN_1021c7e0) sorts once: the view reorder and c2s 0x03A; nothing sorts again.
  The user asked for Auto to keep the container sorted. Ours: Yes on Auto sets the container's bit in config
  `auto_sort`; a slot newly filled there (s2c 0x020 with an index not in the view yet: a pickup, a purchase; not a
  stack merge or a count change) sorts it again 0.5 s after the last one (items::auto_sort_tick, the same sort and
  0x03A). Manual (either window) clears the bit.
- Live (Lnxcsfix, Southern San d'Oria): Auto, Yes, then !additem 4112: the new Potion went in beside the other
  Potions, one 0x03A sent.

## Auction house (2026-10-26)

- Packets: s2c 0x04C / c2s 0x04E share a 0x3c-byte layout (cmd @4, slot @5, result @6, stat @7, price @8, item /
  inventory slot @0xc, @0xe, @0x10, parcel @0x14..: stat, name @0x18, item @0x28, qty, category, price, market, lot,
  time). Commands used: 2 Open, 3 Close, 4 AskCommit (the fee), 5 Info (Sales Status), 0xa WorkCheck(-1) at open,
  0xb LotIn, 0xc LotCancel, 0xd LotCheck, 0xe Bid, 0x10 (the sold / returned line's clear). Every parcel reply other
  than 2..5 goes into its slot (FUN_100dfe10), 8 slots kept across the windows.
- Search server: list type 0x15 (payload: param count, market, category, 20 {type, bits} params; @0x0e the client
  language), history 5 (single) / 6 (stack). Replies 0x95 {u16 item, i32 single, i32 stack} per item; 0x85 a
  history head and 40-byte sales. Market 4 in the AH city zones (table 0x1037ed68), else 0.
- Windows: auc1 (Bid / Sell / Sales Status) .. auc2, the category menus (aucweapo, aucammo, aucarmor, aucmagic,
  aucmater, aucfood, aucmeals, aucitem), auc3 (Price History / Bid / Sort), auc4 (Price History / Stop Sale),
  wepsort / armsort, at the right; auclist (bid: a single and a stack row per item, "[n]"; sales: the slots) and
  auchisto (10 sales, columns {0, 65, 145, 165, 250, 350}, the small sprite font, the arrow in the game font) at
  (16, 48); moneyctr for the bid and sell prices, shopsell, the comyn prompts (10 0x1e bid, 0x1c / 0x1d fee, 0x1f
  place, 9 0x3a Stop Sale). auc1 closes past 6.0 from where it opened. A bid result prints 180..299 ticks later
  (7031 0xb1 / 0xbc bought, 0xb2 / 0xbd not), at once when the windows close.
- Sorting: auc3's Sort is wepsort for categories 1..0xf and 0x30, armsort for 0x10..0x1a, else a name toggle
  whose label is windowps 151 "Reset List" with a saved sort, 537 "Sort" without (FUN_101d9200 -> FUN_1011ae50,
  another library's sprite: GameUi::lobby_window_lib_swaps). Sorts: Damage 5, Delay 6, Defense 7, Resistance 8,
  Level 2, Name 9 (2 / 5 / 7 / 8 descending, 6 / 9 ascending; param bit 1); Job 4 (needs s2c 0x119; our main job)
  and Race 3 (our race) are filters (bit 0 + value << 2), never saved. Saved sorts in USER/<content id>/AUCSORT.DAT
  (0x574 bytes: CRC-32 @0 of +8..+0x530, @4 of +0x530..+0x572; 20 bytes per category at +8, counts at +0x530),
  read at auc1's open and written at its close (Escape out of auc1 and the zone change now go through close).
- Ours: client/auction.rs, net/search.rs ah_*; tests packets_and_rows, saved_sorts, auction_payloads.
- Live (Lnxcsfix, Southern San d'Oria, `!ah`): bid 15 gil on a Fire Crystal (bought); listed a Fire Crystal at 20
  (fee 1, LotIn); Sales Status with its LotCheck, Price History, Stop Sale (LotCancel, "You have no items up for
  auction."); Daggers By Level then Job (WAR), the Crystals name toggle saved, reloaded on the next open and cleared.
- Inferred / not compared with retail: the date column's width (the sprite font's "26/10/25" fills its 65 px), the
  stack rows' name colour, the old 0x550-byte AUCSORT.DAT (cleared instead of converted).

From the research notes:
- Search payloads (0xa8 bytes at request +0x10; wire = payload + 0x10): +2 u16 param count (<= 20; history: ItemNo),
  +4 u8 market, +5 u8 (history: 0 single, 1 stack), +6 u16 category 1..0x41, +8 + 8 i {u32 type, u32 bits}. Wire type
  0x15 when +6 != 0, else 5 (+5 == 0) or 6. Param bits: bit 0 value present, bit 1 descending, bits 2..16 the value.
- 0x95 (FUN_10106cd0): @0x0e u16 total; entries from 0x18, 10 bytes, up to 20 per packet. 0x85 (FUN_10106de0): head
  @0x18 {u16 item, u32 count on auction, u16 category}; sales from 0x20, 40 bytes {u32 price, u32 unix date, seller[16],
  buyer[16]}, up to 10. Rows go to DAT_106644dc (capacity 0x284) for the list, DAT_106644e0 (14) for histories.
- Market table 0x1037ed68 ({u16 zone, u16 market}): zones 230, 231, 232, 234..236, 238..241, 243..247, 250, 252, 26,
  48, 50, 53, 256, 257, 80, 87, 94 -> 4. LSB always reports MarketNo 4 and ignores the request's market.
- s2c 0x04C (FUN_100a3ac0) first: Result -1 -> 9 0x3e and auc1 closed (every AH window); Result -0xb -> 7 0xba. Then
  by command: Open Result -10 -> 9 0x2d, other non-1 -> 9 0x3e; 3 closes auc1; AskCommit -0xd -> 7 0x6d; Info -10 -> 9
  0x2d; LotIn 1 -> 9 0x36, 2 nothing, else 9 0x37; LotCancel 0xe4 / 0xe5 -> 7 0x6f; LotCheck -10 -> SE 0004. LSB never
  sends cmd 3, 0xf, 0x10 or Result -1 / -0xb (not seen live).
- Parcel store S+0x2cc64 (0x168 bytes): +0 last cmd, +4 last Result, +0xc parcel-received bits, +0x10 non-empty slot
  count, +0x14..+0x24 the last AskCommit (ResultStatus, fee, inv slot, item, stacks), slot k at +0x28 + 0x28 k {Stat,
  3 bytes (not copied), Name[16], u16 item @0x14, qty @0x16, cat @0x17, price @0x18, market @0x1c, lot @0x20, time
  @0x24}. Nothing clears it on zoning (inferred: kept with the session; not traced).
- Parcel Stat in Sales Status (FUN_101d7e50 / FUN_101d8580), tint and help (group 14): 0, 6, 7 not listed; 3 on
  auction (green 0x80509050 on our market, else grey 0x80404040; Enter auc4); 0xa sold (yellow 0x80909040, 0x3e); 0xb
  returned (orange 0x80804020, 0x3f); 0xc / 0x15 sold, collected (yellow, 0x40); 0xd / 0x16 returned, collected
  (orange, 0x41); 0xe being returned (grey, 0x3d) and 0xf sale in progress (grey, 0x3c): Enter does nothing. Enter on
  sold: 7031 0xad / 0xba (qty > 1); on returned: 0xae / 0xbb; both send c2s 0x10(slot). The first row build that sees
  Stat 3 or 0xc..0xf sends LotCheck(slot). LSB never sends 0xa..0x16: sold or expired items vanish from the list and
  come as "AH-Jeuno" delivery box mail.
- auc4 (FUN_101d9080): Stat != 3 disables Stop Sale; a parcel on another market disables both rows, help 14 0x44.
- Bid reply (FUN_101d79e0): Result 1 bought, 2 silent, 0xe4 / 0xe5 -> 7 0x70, else 7031 0xb2 / 0xbd; delay =
  (item * price, u32) % 120 + 180 ticks.
- Sell list tint (FUN_101d9690): grey for the augment check (FUN_101cb960 / FUN_101cba20 bit 0), ids 0x201..0x203,
  bazaar lock byte 0x19, equipped, item flag 0x40 (NoAuction; Rare / Ex items carry it); orange for the slot being
  sold. Enter (FUN_101d9850): a charged item (record +0x2d, inferred) whose extdata fails FUN_100feb80 -> 7 0xb0; a
  partial stack -> 10 0x1b, then sold as a single; no free slot of 0..6 -> 7 0x6d.
- LSB: drops c2s 0x10; slots only 0..6 for LotIn / Bid / LotCancel / LotCheck (a bid whose free slot is 7 gets no
  reply and stays pending until auc1 reopens); the LotIn and Bid replies carry slot 0 with an empty parcel, so the
  client empties slot 0; WorkCheck replays its cached listings as cmd 0xc; Info within 5 s -> Result 0xf6. Fee:
  single 1 + 1 %, stack 4 + 0.5 %, at most 10,000.
- Not traced: the menus' +0x24 (FUN_101da710, resets the remembered cursor row) runs when the menu is active again
  (inferred from the bazaar); auclist's English column 2 (width -122) puts the stack size over the icon (read from
  the table, not seen); iteminfo +0x370 / +0x371 (the bid prompt's stack flag); which help shows on shopsell while
  14 0x38 sits in helpwind slot 2; retail's parcel replies (which commands carry the listings, the LotIn reply's
  slot) and other Result values.

## Trade windows: the mouse (2026-10-26)

- The focused trade window takes the mouse as the other windows do (the generic window manager's hover / click):
  the child under the pointer takes the cursor (SE 0001), a click on the cursor's child is Enter and a right click
  on the window is Escape. Hand-over: slots 1..8, OK 9, Cancel 10, gil 11; player trade: "menu    trade" 1..11
  (after our OK only OK / Cancel take the cursor, as the keys) and "menu    gift" 1..8. The picker (the inventory list
  at x 200, post::picker_row) as the item list: hover moves the row cursor, a click on it is Enter, a right click
  Escape. itemctrl / moneyctr as retail's (MODLOG "itemctrl / moneyctr: the mouse").
- Live (Lnxcsfix, the Moogle in its house, main menu Trade): hover slot 2, click (picker), hover and click Distilled
  Water (No. of Items), Enter (in slot 2), right click (cursor to Cancel), click Cancel (closed). Player trade not
  tried live (one account).
- Script note: a test's first `move` has no egui pointer delta, so it does not count as moved; move twice.

## Trade with no target: the target prompt (2026-10-26)

- The main menu's Trade (FUN_10140400 case 7 -> FUN_1013fe70): a waiting request or a current target
  that is not us goes straight to FUN_1013fd30 (as before); otherwise the target prompt FUN_10159440 with filter 0x5c
  (PCs, party, alliance, NPCs), title group 0xd 10 "Trade", help group 0xe 0x2d "Select target to trade with."; no
  candidate prints group 7 0x7f "No trade targets in range.". The pick runs FUN_1013fd30 on it after the saved
  target comes back (`SubThen::Trade`, trade::start_on). The action menu's Trade keeps its path (it needs a
  target).
- Live (Lnxcsfix in its house, nothing targeted): main menu Trade -> the prompt on the Moogle, title and help as
  above; Enter -> the hand-over.

## Delivery Box: the mouse (2026-10-26)

- post.rs `pointer` (winhits.rs): post1 / post2 (receive), delivery and stringdl (send; stringdl's buttons are drawn by
  code, so their rects come from the layout) as the generic window; the inventory list at x 200 as the item list;
  itemctrl / moneyctr as retail's (MODLOG "itemctrl / moneyctr: the mouse"); nothing while busy or while the name is typed.
- Live (Lnxcsfix, its Mog House): moogle menu Delivery Box, mogpost Send, hover Exit ("Cancel.") and OK ("Is
  recipient's name correct?"), click Exit closes the send UI. The moogle menu and mogpost sit on the log and move with
  it (a click must use where they are that frame).

## Auction house: the mouse (2026-10-26)

- auction.rs `pointer` (winhits.rs): the command menus (auc1..aucitem, auc3, auc4, the sort menus) and shopsell as the
  generic window; auclist's and auchisto's code-drawn rows (18 apart from (4, 4)) as their children; the sell list (the
  inventory list) by its row pitch; moneyctr as retail's (MODLOG "itemctrl / moneyctr: the mouse"). Scroll bars: Owner::Auction for auclist and the sell
  list (FUN_101f6c70 rows: a notch moves the top, the hand keeps its screen row).
- Live (Lnxcsfix, !ah): auc1 Bid, auc2 Crystals, auclist hover / wheel / click (auc3), right clicks back to auc2 and
  auc1, Sell (the sell list hover / wheel), right clicks out. Nothing bid or sold.

## Shops: automaton attachment colours (2026-10-26)

- FUN_1020f740 (the buy name colour) for an item of any type but 7 with teach kind 3 (record +0x1554; e.g. 2238
  "Strobe": 0xd54 = 3, 0xd58 = 1): green when FUN_102092b0(argument): argument < 0x100, s2c 0x119 seen (DAT_10485824
  bit 0), PUP (0x12) as main job (side 0) or else sub (side 1), then FUN_100fcc50(side, 0x1202, n): the side's s2c
  0x044 block (G+0x40c44 + side x 0x9c, ours World::ext_job) has job 0x12 and bit n set at +0x34 (LSB
  UnlockedAttachments[8]). Ours: shop::attachment_unlocked. The gear checks come first as before.
- Not seen live: no LSB shop sells attachments (Whitegate's Ghatsad / Tateeya run quests; Al Zahbi's Chayaya sells
  dice, kind 2, which needs Monstrosity data).

## Item use in the Mog Garden; the status gate's bits 0x40 / 0x80 (2026-10-26)

- FUN_101cc0d0(mask, quiet): after 0x10 / 0x20 / 0x01 / 0x02 / 0x04, bit 0x40 is the costume (FUN_101cc040: the
  player entity +0x120 bit 5; group 7 0xb1 "That command cannot be performed while wearing a costume."), 0x08 the Mog
  House (FUN_101cc070(0), 7 0x44 "You cannot use that command here."), 0x80 the Mog Garden (FUN_101cc1b0:
  DAT_1048098d, set on a zone-in whose myroom map is 0x2d4; 7 0x44). quiet = 1 prints nothing.
- iuse Use (FUN_101f33a0): an item whose record flags (@4, the object's +0x14bc pointer) have 0x0008 goes to the target
  prompt when gate 0x80 fails (in the Mog Garden) and gate 0x77 (no Mog House bit) passes, quietly; anything else needs
  gate 0x7f (which refuses in the Mog House and the Garden).
- Ours: textcmd::gate_line (quiet) / status_gate with bit 0x80; items.rs use_entry. The costume bit is not tracked.

## Items: Up from the sort row, the drop question follows its item (ours, 2026-10-27)

- Modern item list: Up on the sort strip (above the first row) wraps to the last item (user report); seen live.
- While iuse or the drop question is up, items::follow_held keeps the cursor on that item as the rows shift under it
  (a pickup, the kept-sorted Auto sort) and closes the question when the item leaves its slot; drop_now sends c2s
  0x028 only while the slot still holds the item's id (a merge could put another stack there). User report: a new
  item during the question moved the selection. Not seen live (a script cannot type while the window has the keys).

## Buying from a player's bazaar: View Wares (2026-10-27)

Current build; packet layouts, the store and the 2019 cross-reference at the end of this entry.
- Enter on an enabled View Wares (SE 0002, c1 cleared) opens the shop list with the bazaar source (vtable
  0x10338ea4): the wares store is cleared and c2s 0x105 {UniqueNo, ActIndex, 0} goes out; LSB answers one s2c 0x105
  per priced item. The store (G+0x3aeb0, 81 records of 0x30 by the seller's slot) keeps item, index, count, unit price,
  24 extdata bytes and the tax rate; a record counts with an item, its index, a count and a price (FUN_100e0300).
  The last tax rate with a count is kept apart (G+0x3bde6, survives clears).
- Rows every frame in slot order (no sorting, no end marker, no quantity column): icon, name, "N  G" darker
  (0x80606060) when we hold the item, "(+T  G)" in yellow with a zone tax (the window widens by its widest text + 0xf).
  Name tint: orange the row being bought, green worn equipment, yellow wearable, then grey when a unit with the tax is
  more than our gil. Tax per unit = max(1, price x rate / 10000) (FUN_100fd710 with n = 1; LSB charges
  floor(rate x price x n / 10000) + price x n; no zone of ours sets a tax).
- Enter on a row (FUN_101de4a0): refused (SE 0004) without a valid record, a known item, or the gil for a unit; no
  free-slot check. itemctrl up to min(count, gil / unit) (skipped at 1), then file 7031 line 0x5e "Purchase <n> <item>
  for <total> gil?" in the log and shopbuy with the cursor on Cancel. Buy sends c2s 0x106 {index u8 @4, qty u32 @8}
  only while the busy row still holds that record (a row before it may have sold out), else SE 0004. Nothing changes
  locally; 0x020 / 0x01D, the gil and the 0x105 for the slot do.
- s2c 0x106: State 0 group 9 0x28 "You made a purchase from %s's bazaar." (mode 0x79), else group 7 0x7c; both only
  with the system message filter (0x0B4 bits 11..12) under 2. s2c 0x107: store cleared, the list closed, View Wares
  disabled, group 9 0x29 under the filter. s2c 0x109 (another customer bought): file 7031 line 0x5d with the record's
  item unless the bazaar is ours (@0xe our ActIndex), the record's count lowered when @0xe is the bazaar we browse (LSB
  never fills it and sends the slot's 0x105 instead).
- Closing: Escape, the seller gone or beyond 50.0 (x / z), s2c 0x107, and everything that closes the inspect window
  (zoning, target dropped, engaged, an event); every close clears the store and sends c2s 0x104 (LSB refuses the next
  0x105 without it). The inspect window (and its comment window) is suspended while the list is up and takes the focus
  back after, View Wares disabled 2 s.
- Ours: bazaar.rs (Wares, on_item / on_buy / on_closed / on_sold), shop.rs View::Wares (open_wares, enter_wares,
  wares_line, send_wares_buy, leave_wares / close_wares, the reach in update), inspect.rs (View Wares, refocus, close),
  net.rs (s2c 0x105 / 0x106 / 0x107 / 0x109), modern/shop.rs ("Bazaar", no tabs, the tax cell). Test
  wares_records_and_tax. Not done: the per-id 1000 ms send refusal (FUN_100fc3c0). Not seen live: it needs a second
  player with a bazaar.

From the research notes:
- Packets (offsets with the 4-byte header). c2s 0x105 (FUN_100e0160, 0xc bytes): u32 UniqueNo @4 (inspect store
  G+0x19d20), u16 ActIndex @8 (G+0x19d1c), u16 0 @0xa; both kept at G+0x3bde0 / G+0x3bde4; the store is cleared even
  when the send is refused. c2s 0x104 (FUN_100e0110): header only, the store cleared first. c2s 0x106 (FUN_100e01d0):
  u8 index @4, u32 quantity @8.
- s2c 0x105: u32 price @4, u32 count @8, u16 tax rate @0xc (hundredths of a percent; LSB the zone tax x 100), u16 item
  @0xe, u8 the seller's slot @0x10, 24 extdata bytes @0x11. Record = G+0x3aeb0 + slot x 0x30 (no range check): +0
  item, +2 index, +4 count, +0xc price, +0x10 extdata, +0x2c tax rate. The kept tax G+0x3bde6 lies outside the cleared
  range (0x3aeb0..0x3bddf). LSB sends a sold-out slot with only its index (the row empties).
- s2c 0x106: u32 State @4 (LSB 0 OK, 1 ERR; 2 never sent), name[16] @8 (the seller). s2c 0x107: name[16] @4. s2c
  0x109: u32 buyer UniqueNo @4, u32 count @8, u16 ActIndex @0xc and u16 bazaar ActIndex @0xe (both 0 from LSB),
  name[16] @0x10, u8 slot @0x20; @0xe as the bazaar owner is inferred from its two comparisons; a count underflow
  keeps the record (as decompiled).
- Handlers: primary FUN_100e0040 (0x105 FUN_100e0370, 0x107 LAB_100e0400, 0x109 LAB_100e0430, 0x10A LAB_100e0500),
  secondary FUN_1020f530 (0x106 LAB_101dcc90, 0x107 LAB_101dcd10, 0x108 LAB_101dcd80).
- The per-id send refusal (not done): all four c2s go through FUN_100fc3c0(id, 0, 0); key 0 means a second packet of
  the same id within 1000 ms of the last is not built and silently dropped (table DAT_104dfd94 + 0x43e34, filled with
  1000). A 0x104 dropped this way leaves LSB's BazaarID set, and LSB refuses the next 0x105 until a later 0x104.
- The bazaar source DAT_10663488 (0xe4 bytes, FUN_101ddf90): +4 row count, +6 capacity 0x51, +8 rows (0x54 each, +0x48
  the record index), +0xc resized, +0xd tax column, +0xe the widest tax text, +0x10 busy, +0x11 busy record, +0x12
  busy row, +0x14 the seller's ActIndex. Vtable 0x10338ea4: +0 FUN_101ddfb0 free rows, +4 FUN_101de030 open (0x105),
  +8 FUN_100e0110 close (0x104), +0xc FUN_101de1a0 item info and reach, +0x10 FUN_101ddfe0 title 0xd 0x0e "Bazaar",
  +0x14 FUN_101de0c0 help (group 10 0x13 with tax / 100 when that is non-zero, else 0xe 0x2f), +0x18 FUN_1020f6c0
  width, +0x1c FUN_101de290 rows, +0x20 FUN_101de120 tint, +0x24 FUN_101de4a0 Enter, +0x28 FUN_101ddfd0 Escape. The
  purchase in progress: DAT_10663478 item, DAT_1066347a quantity, DAT_1066347c the unit price with tax.
- Columns (DAT_10385b7c): icon 0..0x12, name 0x12..0xb4, price 0xb4..0x102 (English; window 274); with a tax column of
  width w the window is 274 + w + 0xf and the tax cell ends at 0x102 + w + 0xf + 8 (FUN_10210880 asm
  0x1021095c..0x10210988). A record without an item record shows its icon and price, no name. Item info: the cursor
  row's item with its 24 extdata bytes (FUN_1013e200: augments, charges).
- Tax (FUN_100fd710) is worked in base-100 digits; a carry is dropped when it outlives the partial product (only rates
  with two non-zero base-100 digits, e.g. 150, can lose it). FUN_100fd820 = that + price x n. With a tax the total
  shown can be below LSB's charge. Reach: (dx^2 + dz^2) <= 2500.0 (_DAT_10338ed0).
- LSB (facts): c2s 0x105 is refused in an event and while BazaarID is set, needs the same Mog House id, and sends
  0x108 Enter to the seller; no bazaar packet has a distance check. c2s 0x106: BuyNum 1..99; ERR when buying from
  ourselves, no free slot, price 0, too few left, gil short, or a Rare item already held (0x009 ItemEx first); OK: the
  buyer gets a new slot (0x020 + 0x01D), 0x106 to the buyer, 0x10A + 0x020 + 0x01D to the seller, 0x109 and the slot's
  0x105 to every other customer, 0x107 to all when nothing priced is left. c2s 0x10B (the seller pricing) sends 0x107
  to every customer.
- 7031 0x5f "Bazaar closed due to {name}'s settings change." has no client caller *(inf: a server 0x053 line)*. Group
  9 0x29: "%s's bazaar was closed midway through your transaction.".
- Open / inferred: the flag FUN_10210880 passes to source +0xc, taken as "the list is live"; the windows hidden while
  the list is up come from the group walk (money 4 and iteminfo 8 take the comment window's bits 0x0c), not watched;
  the list's Escape sound (the generic close) not traced; "menu    shopbuy" has registry flags 0x00000002 (no 0x1000,
  unlike shopmain 0x00021002) while ours stacks the confirm on the log: to check against its layout position (16,
  256).
- 2019 build: the same logic with G = DAT_104cd388: registration FUN_100dd700 / FUN_10205d50 (0x106 LAB_101d5010,
  0x109 LAB_101d5080, 0x107 LAB_101d5090, 0x108 LAB_101d5100); the store FUN_100dda40 at G+0x350fc (the kept fields
  +0x3602c / +0x36030 / +0x36032); c2s 0x104 / 0x105 / 0x106 FUN_100dd7d0 / FUN_100dd820 / FUN_100dd890; vtable
  0x1032e2a4 (reach 0x1032e2d0); tax FUN_100fa7a0 / FUN_100fa8b0; rows 0x50 bytes, the item name at record +0xcc8.

## Auction house additions (2026-10-28, not retail)

User requests, the modern layer unless noted.
- Price counter (moneyctr), both UIs: Right on the ones place fills the top price of the item's price history (the
  history window's first row, the first of the last ten sales) for a sale and for a bid; retail clears to 0. A bid
  opened from the list's menu has no history window, so the history is asked in the background when its counter
  opens (search wire 5 / 6, the row's form); a history for another item is not used. Capped at the counter's max.
- The modern counter's buttons (-, +, x10, /10, All, 0 / OK, Cancel): Tab gives them the keys and back; Left /
  Right along a row, Up / Down between the rows, Enter presses the lit one. The digit's underline dims meanwhile.
- Search on the bid pages only (the category menus and the bid lists; not auc1, Sell or Sales Status): a field at
  the top ("Search the auction house"), reached by typing, a click, or Up off a menu's or list's top row (Down from
  the empty field gives the keys back). Hits from every bid category with their place as the note ("Weapons >
  Ammo&Misc. > Pet Items"); a pick opens the menus down to the category as Bid and its rows would, asks the list and
  puts the cursor on the item.
- The index: the search server's category lists (wire 0x15) hold every item of the category, in stock or not.
  Item records carry no AH category (LSB's item_basic.aH). All 60 categories are asked over one connection
  (net::search::ah_query_many; LSB's handler reads request after request on a socket), about a second for 10,721
  items, quietly 20 s after entering the world when no complete index exists, or at the first search ("Searching...").
  Kept in <data>/ah-index-<server>-<port>.tsv ("complete" or "partial", then item<TAB>category); category lists seen
  while browsing go in while it is partial; an item missing from the list its entry names drops the file.
- LSB's search server closes a sixth simultaneous session from one address ("More than 5 simultaneous connections",
  SearchHandler:69) and counts a finished session for some seconds after its reply (sequential queries 400 ms apart
  were still refused), with every client on the machine sharing the count. Ours now holds at most two search
  connections at once (net::search Slot), the friend list, Link List, level sync and search included.
- The list search's score (client/listsearch.rs) takes typos when nothing else matches: every query word within an
  edit (4..5 letters) or two (6+) of a name word or its start, a swap of neighbours one edit ("ghysal" finds Gysahl).

## Temporary items in the Items lists (2026-11-02)

- Main Menu > Items and the action menu's Items now list the temporary items (container 3, Abyssea / Salvage and the
  like), which they left out. FFXiMain.dll's list rebuild (FUN_101f1230, 0x101f12a8..0x101f16c8): once container 3 is
  loaded and the list's source returns a colour from its +0x20 (FUN_101f1bf0 for the main list, FUN_101f1c40 for the
  direct list: both 0x80806040), every temporary item comes first (+0x54 rows, its view's order), then the inventory.
  The temporary rows take that colour and show no quantity; the direct list takes them all, unfiltered. The storage
  view's sources return 0 there, so its inventory side stays without them.
- The list's "items/size" count leaves the temporary rows out (the row total +0x52 less +0x54).
- Use and Drop work on a temporary row: the target prompt carries container 3 to c2s 0x037, and Drop sends c2s 0x028
  with container 3 (LSB takes LOC_TEMPITEMS for both). iuse, the drop question and the item info follow the row's
  container.
- Ours: Manual Sort only moves inventory slots, so a temporary row there plays the error sound.

## Gameplay Auto-sort: sorts and stacks new items (2026-11-03)

- Config 0x9a (Gameplay > Auto-sort) was saved but never acted on, so a new item never sorted the inventory and
  partial stacks of it never merged (with either Sort Type). Retail (FFXiMain.dll, checked 2026-11-03):
  - FUN_101978e0: 0x9a != 0 sets +5 on the inventory's list record only (DAT_10666e2c); 0xca == 1 sets
    DAT_10666e74 (Sort Type 2).
  - FUN_1021c4c0, each frame in the field (FUN_1015fa00, state 0x60 / 0x70): the free slots in 1..size
    (FUN_100eb8d0) against the last count (+8). With +5, a fall (an item took a new slot) and no hold (+6) calls
    FUN_1021c7c0(0, 1, 0): the view by Sort Type (FUN_1021c7e0) and c2s 0x03A {0} (FUN_100ebf40). Any change clears
    +6; the count is kept either way.
  - +6 is set by Manual Sort's split of one off a stack (FUN_101f0b30 at 0x101f0c95; FUN_101dbed0 at 0x101dc0a0,
    inventory only), so the split's new slot doesn't sort.
  - Both Sort Types send the same 0x03A; the stacking is the server's (LSB GP_CLI_COMMAND_ITEM_STACK merges
    partial stacks of the same item). Type 2 only changes the view: copies of an item gathered beside the first.
- Ours: items::retail_auto_sort. The count starts once the inventory settles (s2c 0x01D state 1 with the
  inventory's loaded bit) after login or a zone-in, since our zone-in empties the slots and LSB resends them.
  An Auto-sort within 1 s of the last inventory 0x03A waits out the second: LSB drops a 0x03A sent sooner and logs
  the player out at the 4th dropped (map.LIGHTLUGGAGE_BLOCK). The kept-sorted Auto of the sort window (ours,
  2026-10-25) no longer also queues the inventory while config 0x9a is on.

## Item lists: blue names for charged gear ready to use (2026-11-03)

- FUN_100fbc70 (FUN_100febe0 in Steven's unpacked FFXiMain.dll, sha256 8097dbf8...; checked 2026-11-03) reads the
  extdata only, never the item id: byte 0 == 1 (the charged / enchanted item layout, use times at +4 and +8) and
  byte 3 bit 0x40 (ready to use; Windower calls it "usable"). The main item list (FUN_101e8700) draws an equipped
  weapon or armour that passes it blue 0x80407090 instead of green 0x80509050.
- Ours: `Inventory::slots_of` sets `Slot::equipped_ex` from it (`items::charged_ready`, also used by the direct
  list's FUN_101f0810 rule, which tested the same bit as u16 @2 & 0x4000). Test items::charged_tests.

## Item lists and storage: the equipped linkshell's row colour (2026-11-03)

Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03).
- FUN_100e9730(n), n = 1 / 2: linkshell n is equipped from slot = char byte +0x9808+n, bag = +0x980f+n, valid
  while that slot holds an item. Only the s2c 0x0E0 handler FUN_100ea780 writes them (@4 n, @5 slot, @6 bag).
- Item lists (FUN_101f06e0, MODLOG's FUN_101e8700), first match: dimmed grey; equipped charged gear ready blue;
  equipped green; **the equipped linkshell / linkshell 2 from this slot of this list's bag green**; usable /
  crystal yellow; white. Ours: `items::list_rows` (was never green).
- Storage (FUN_101db220) rule 7 (asm 0x101db46a..0x101db4e6): a row from bags 0 / 5 / 6 / 7 going to anything but
  a wardrobe is **grey** (it may not move) when it is the equipped linkshell / linkshell 2. Not green: the green
  rule is only in the item lists. Ours: `items::judge` (with a modern explanation line). The Manual-sort colours
  (FUN_101dbdb0) have no linkshell rule.
- Not checked on screen (no game data in the cloud).

## Delivery Box send window: busy after the close sequence (2026-11-04)

- FUN_1012ff30 (state 0x16) sets post1 +0x5d (busy) while unsent items are asked back, and clears it when it moves on:
  at once when none are queued, else FUN_10130000 (0x17) clears it when the GET answer comes or its 300-tick wait runs
  out. State 0x19 (after FUN_100f7fa0(0xf), PostClose) closes only on the server's PostClose answer (FUN_1012f1b0);
  Escape there (FUN_1012ef60) goes back to 0x18 and sends PostClose again.
- Ours kept busy set from 0x16 on, so in 0x19 every key was ignored. If the server never answered the close (LSB's
  0x04D validator drops the packet silently while the player is in an event, crafting, fishing or jailed, or outside a
  Mog House / auction / moogle zone), the window stayed up for good, and /shutdown is refused while it is up. The user
  hit this (2026-11-03, the trigger not known) and had to kill the client. Busy is now cleared as retail clears it;
  seen live: the window opens in the Mog House and Escape closes it. The stuck case itself was not reproduced.

## Item info: no one-frame jump between a long and a short item (2026-11-02)

- Ours (modern UI). A panel placed by its bottom (the item info on the action menu, anything docked on another
  panel, the bottom-placed windows, a panel risen to fit the screen) is placed by its height last frame (an egui area
  offers only that). Panels::show moves its drawn shapes by the difference its new height makes to its top, the same
  frame (egui's transform_layer_shapes on its layer), and docks what sits on it on the moved rect, so a cursor moved
  between a long and a short item description never shows it a frame at the old size. The panels placed by their
  exact height (chat, party) are unchanged.
- Test panel_tests::docked_panel_keeps_its_bottom_as_it_resizes switches a docked panel between 12, 2, 1 and 7 rows
  and checks its bottom stays on the panel under it every frame.

## itemctrl / moneyctr: the mouse (2026-11-02)

- Retail (OnKey FUN_1013a6c0 itemctrl, FUN_10140bc0 moneyctr; message table bytes 0x1013a83c / 0x10140d58, click
  tables 0x1013a85c / 0x10140d78): message 5 (a click) on a child re-sends the window's message through vtable
  +0x18: child 1 the confirm (FUN_1013a8d0 / FUN_10140df0 with the value), 2 message 4, 3 message 3, 4 message 1,
  5 message 2. Messages 1 / 2 are one step less / more (itemctrl down to 1, moneyctr to 0, both up to the max);
  3 / 4 are itemctrl's 1 / all and moneyctr's step / 10 (at 1: the value 0) and step x 10 (when that would pass the
  max: the value max). Message 0x1d (held) re-sends 1 for child 4 and 2 for child 5; message 6 cancels (-1).
- Ours (winhits::ctr): the same map onto the keys our handlers already take (Enter, Left = 4, Right = 3, Down = 1,
  Up = 2), so every module's rules hold: the Delivery Box, shops, synthesis, the auction house, hand-over and player
  trade, and the storage view's count. - / + step on the press and repeat while held, after 400 ms every 60 ms
  *(inf: the 0x1d rate is not traced)*; a right click on the window is Escape. trade.rs and the storage view now
  record the windows they draw (winhits::record) so the mouse hits them where they are.
- Not tried live.

## Mog storage gates on LSB, and the modern storage view (2026-11-09)

- Lobby 0x05 +0x24 (the feature bits, wardrobes 3..8 at bits 2..7) was read from the character phase's lobby when
  the World started. Every login path takes that lobby to run select, so World.features was always 0, and Wardrobes 3..8
  were refused in the item moves (rule 4) and the equipment lists (equipwin bag_open) since 2026-10-23. The bits now
  sit in Phase::Characters beside `expansions`; the world start logs both (LSB: 0xFC, 0xFFF).
- FUN_101dbc20's Sack and Wardrobe 2..8 checks go through FUN_100eb940(c) = byte S+0x19891 + c: the container's s2c
  0x01C ItemNum. FUN_100eb960(c) is the u16 at S+0x198a4 + 2c, ItemNum2. LSB sends ItemNum = 1 + size for every
  container (0x01c_item_max.cpp), so these checks never close on LSB. Only ItemNum2 of the Locker is 0 there (no
  lease).
- LSB's item move validator (c2s 0x029) allows Safe 2 only with char_stats.mhflag & 0x20 (the 2F) and
  ENABLE_MOG_HOUSE_2F; else "Category2 value 9 is not allowed" and nothing moves. Ours knows the 2F from s2c 0x067
  kind 2 @0x27 bit 0 (mh_floors).
- The modern storage view (ours) merged Safe and Safe 2 as one Mog Safe without checking that flag. It counted Safe 2's
  room (50 / 100) and, with the Safe full, sent moves into Safe 2. Its merged bags now use only the parts
  items::usable allows (View House: its open containers).
- c2s 0x029 is in FUN_100fc3c0's gate (dropped within 1000 ms of the last). The net thread's gate stamps its
  time, so the view can't time it from the UI side: NetCommand::PacketHeld (ours) asks the net thread to hold a gated
  packet until its gate opens instead of dropping it. The modern view's moves (and its Manual Sort's, and the item
  menu's Move) go that way. The view holds one move made while the last is still pending, for the bag it was made for
  (its tab may change meanwhile); when it goes the stack is checked again (still there, may still move) and an
  inventory stack takes the bag part with room at that point. Before this, the dropped move was reported five seconds
  later as refused by the server.
- The merged bags also leave out Wardrobes 3..8 without their feature bit (equipwin bag_open), as for Safe 2.
- The modern Moogle menu's Storage row opens the storage view on the first open row of the container list (ours,
  user 2026-11-09); the list shows only when that row will not open. Closing the view returns to the Moogle menu.

## The modern storage view's sorting, and LSB's sort limit (2026-11-10)

- LSB's c2s 0x03A handler (0x03a_item_stack.cpp) keeps the time of the last sort per container. A 0x03A for that
  container within 1 s of it is dropped and counted, and at map.LIGHTLUGGAGE_BLOCK (4 here) the player is logged out.
  The count resets only on a sort that goes through. Other containers are not affected, so sorting the eight
  wardrobes at once is fine; sending to one container repeatedly is not.
- 0x03A is also in FUN_100fc3c0's gate, one a second over every container, so sorting the eight wardrobes sent one and
  the gate dropped seven. Ours: items::send_sort sends 0x03A held (PacketHeld; a container's sort already held is not
  held twice), and a container sorted again within 1.5 s (datagrams go up to 400 ms apart, so a second on our side can
  be less at LSB) sorts once that has passed, through sort_due. Every sort goes through it: the kept-sorted re-sorts,
  the Items window, the classic sort window's Auto (retail sends 0x03A twice there and its gate drops the second; ours
  sends the one).
- The modern storage view (ours): each pane has Auto-sort / Manual Sort, as the modern Items window has. Auto-sort sorts
  the pane's containers (a merged bag's usable parts, or the inventory) and keeps them sorted (config auto_sort, the
  same bits as the classic sort window's Auto). Manual Sort clears those bits and starts storage's Manual Sort on that
  pane: a pick, then the row to put it at (FUN_101f0b30's rules), within one part. Num+ (FUN_101db690 case 8) focuses
  the pair: Left / Right between them, Enter takes one.
- The pane titles ("Mog Wardrobe  232 / 640") sit on their own line, the sort buttons on the next (2026-11-24):
  beside them the eight wardrobes' counts ran under Auto-sort.

## Auto-sort: the list order kept through a zone change (2026-11-19)

- Ours: the zone-in reset of the inventory (LSB re-sends every container after c2s 0x00C) emptied the list order too,
  so the resend refilled each list in slot order, and #21 had kept our keep-sorted path off for the inventory
  whenever Auto-sort (config 0x9a) was on.
- Retail's view (30261006_0): FUN_1021c380 syncs it with the slots each frame the inventory has settled. FUN_1021c210
  compares the row's item id (record u16 @+0x80 + slot * 0x18) with the slot's: the same id keeps its row, another
  id drops it (FUN_1021c680) and appends it (FUN_1021c5b0); an emptied slot drops its row. Append and drop both set
  the view record's +8 to 0x52 (0x1021c654 / 0x1021c764). FUN_1021c4c0 then compares the free slots (FUN_100eb8d0)
  with +8; 0x52 is above any free count, so with Auto-sort (+5) on and no Manual hold (+6) every frame whose sync
  added or dropped a row sorts (FUN_1021c7c0) and clears the hold. The login load (every slot appended) is sorted by
  retail's own Auto-sort, and so is an emptied slot (an item used up, stacks merged).
- Now the view outlives the reset: Inventory::order with the item id each row took (viewed_ids). A refilled slot with
  its item keeps its place, one with another item (LSB pushVisitedFurniture fills the Mog Safe with the host's
  furniture on a Mog House visit) and a new one go last, and at the settle (0x01D State 1) the slots the resend left
  empty in the loaded containers leave it (Inventory::prune_order). Appends and drops set Inventory::view_changed, and
  retail_auto_sort compares against 0x52 when the inventory's bit is set. A (re)appended row also counts as new for
  the keep-sorted path, which stays off for the inventory while 0x9a is on.
- Tests: items::order_tests::kept_order_survives_a_resend, changed_item_goes_last, view_change_sorts.
- Seen live (Lnxcsfix, slots pearlsack / wind crystal / cotton cloth / cipher), before the 0x52 reset: sorted at
  login, still sorted after zoning to Northern San d'Oria and back.

## s2c 0x01E carries LockFlg (2026-12-18)

- LAB_100ec4f0 (30261006_0, registered for 0x1e in FUN_100eb2b0): the entry at container @8, index @9 takes
  ItemNum (u32 @4) and LockFlg (u8 @0xa, entry +8); ItemNum 0 zeroes the whole 0x2c-byte entry. Then player flag
  0x800 is cleared. LSB's GP_SERV_COMMAND_ITEM_NUM has the same field (always 0).
- Ours read only the count, so a stack the server unlocked with 0x01E stayed locked: after a synthesis the crystal
  stack (LSB's consumeCrystal takes one with a 0x01E and sends no 0x01F) kept LockFlg 0x0F, the next Synthesize was
  refused (FUN_101e1f40) and History drew the crystal and materials as missing. Seen on retail and on LSB; fixed in
  Inventory::count.
- Live (LSB, Lnxcsfix, modern UI): Items, Fire Crystal, Use, 4 copper ore, OK, five times in a row from the same
  stacks; before the fix the second was refused.
