## Odyssey Sheol: Gaol event files (ours, 2026-12-09)

- Instanced sub-areas (Moblin Maze Mongers, Meeble Burrows, Odyssey) have their own event, NPC list and dialogue
  files: event file ids 67611 + n, NPC lists 67911 + n, Japanese dialogue 68211 + n, English 68511 + n. These are
  `event::file_id` / `dialog::file_id` of zone 2000 + n, which `file_zone` picks for a current zone of 1000 + n.
  Checked against FTABLE / VTABLE of the installed client.
- Odyssey is n = 19..26. Sheol: Gaol is 1025 / 1026: event files 67636 / 67637 (ROM/364/108, 109), English
  dialogue 68536 / 68537 (ROM/364/114, 115).
- File 2025: the conflux (actor 0x1401064) has event 0x3e9: choice #7254 "Head for which?" (the seventeen bosses),
  then #7255 "Set to which?" (Vengeance +25..+0), 0x05C updates, the warp and `server_pos`. The player's 0x3e8
  reads Z2 as an index into a position table and warps (params 1, 2, 5, 17, 18 seen).
- Zone 298's own event file (85033) holds only the zone-in / zone-out schedulers and the 0xfffe wildcard `end`.
- An LSB-based server zones the player in to Gaol as zone 298 (0x00A @0x30) and sends events with EventNum2 298,
  while its NPC ids carry 1025 (0x01000000 | 1025 << 12 | index). Its monsters in the battle area carry 298.
- Ours: `event::event_zone` takes the most common sub-area (1000..=0x513) among the NPC ids present as the current
  zone, and keeps it for the zone's visit. Checked live: every Gaol event, the battle area's warp back included,
  ran from file 2025.
- Open: how retail sets its current zone in Gaol (the 0x00A zone, map number @0x42 or sub-map @0x60) is not traced.
