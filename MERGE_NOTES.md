# 0.6.4 merge notes

`thor-0.6.4` is off `thor-lenonk` (`caad34d4`). `thor-loot2` was already merged. Each later branch is one `--no-ff` commit. Where a hunk held two features, both stayed. A later branch's behaviour was used only where the two really disagreed.

## thor-warps

`README.md`: the Progress row is the warps text (Home Points, Survival Guides, Outpost warps, Telepoints, Waypoints). The Treasure row stays the loot2 text (Lot and Pass on each waiting row, open at N drops).

`thor_focus.rs`: both sides added helpers after `push`. Kept `push_pool_row` (loot2) and `page_stop` / `clip_above` (warps).

`thor_ui.rs`, `config.rs`, `event.rs`, `thor_guides.rs`, and `thor_lists.rs` auto-merged. Added lines from both sides are still there. `wid_bits` gave `Warp` and `RowBubble` the same tag 69. That is fixed below.

## thor-bestcard

`README.md`: Progress and Treasure stay as already merged. The Bestiary row is the card text (plate, dates, unseen does nothing, X or Back closes it).

`thor_ui.rs`: the scroll match keeps `Kind::RowBubble` and `Kind::BeastRow`. `BeastRow` had also been given tag 69. Fixed below.

The bestiary card was still a flat fill and a text "x". Popup sheets from `thor-sheetlook` use `draw_ffxi_window` and the square X. `paint_beast_card` now does that too, with the same dim as an item card. The card's hits are unchanged: outside closes, the plate swallows the tap, the close control is the old plate so it stays at least that large.

## thor-timereal

`README.md`: the Time row is the real-time countdown (one Vana'diel minute is 2.4 seconds, guild open and close too). Progress, Treasure, and Bestiary stay as already merged.

`thor_ui.rs` and `thor_time.rs` auto-merged. The Time header card stays its own page card. It is not a popup sheet, so it does not use `draw_ffxi_window`.

## thor-sheetlook

No conflict markers. `thor_ui.rs`, `thor_focus.rs`, `thor_logic.rs`, `game_ui.rs`, and `render/ui.rs` auto-merged with both sides' added lines kept. Map tools, the More sheet, Loot Rules, the item card, the server menu, the held crossbar, and the loot card still call `draw_ffxi_window`.

## thor-navtabs

No conflict markers. The old "tabs wrap, or a Menu button" sentence is the five-tab bar (Map, Chat, Party, Gear, Items, then More). That is `thor-navtabs`' behaviour. Pin defaults, the migration, and the earlier tab settings are all in `config.rs`.

## thor-gearlevels

No conflict markers. The Gear row includes job and craft levels under the grid (under the stats when the grid fills the width). `Levels` had also been given tag 69. Fixed below.

## thor-chatpill

`config.rs`: the two new tests were inserted in the same place and shared one closing brace. Both are kept, each closed: open-Treasure-at-three, and battle-and-loot off All. `thor_treasure_at` and `thor_battle_in_all` were already both on the struct.

The Chat row is the channel pill, the emote grid, and battle lines staying off All. The Gear levels sentence stayed.

`Emote` is tag 69 and `EmoteMotion` is tag 70, the numbers that branch chose.

## Focus hash tags

Five controls had been given tag 69 on separate branches: row Lot/Pass (loot2), warp chips (warps), bestiary rows (bestcard), job levels (gearlevels), and emotes (chatpill). A zero index of each hashed as the same control, so a focus change among them could leave `stamp` unchanged.

Chat keeps 69 and 70. The earlier ones moved: Levels 71, Warp 72, RowBubble 73, BeastRow 74. `focus_hash_keeps_a_chat_line_apart_from_reply` checks those tags stay apart.
