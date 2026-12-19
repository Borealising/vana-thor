# The modern UI

The modern interface: the kit, flyouts and edge windows, layouts, its windows.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Modern UI sweep fixes (2026-10-26)

- Zone-line death pose: LSB's 0x037 carries status 3 (Death) for a character leaving by a zone line (isDead() counts
  status Disappear) while HP is left; ours keeps the old status for a 2 / 3 with HP > 0 *(inf: retail never sees it)*.
- Modern text on retail windows (GameUi::shown, font::plain_char) drops plane 16 too: the in-line colour codes
  (CODE_BASE, `1e 02` .. `1e 01` round event item names) drew as tofu in the choice menus.
- Retail windows draw under every egui panel: the modern status icons hide while a retail window (the hand-over, the
  item pickers) covers them, as retail's layer-0 icons are drawn over; Timers keeps clear of the command column.
- The modern command menu hides while FUN_1015fa00's walk suspends the main menu (mcrmenu over it: World.main_off).
- Modern panels for: the area picker (arealist, every row), the search results and the person menu (scresult /
  scoption), Region Info's menu, the moogle menus (myroom / mogext, storage, mogpost, jobchang / jobcselu with the
  levels); the auto-translate list over the chat line (fep's candidates, a page of seven). Their rules and keys stay
  the retail modules'.
- The top bar follows the modern command menu's cursor (retail row help, else the category's rows).
- LSB tells no seller of an auction sale: the buyer alone gets 0x04C, a DB trigger puts the gil in the seller's
  delivery box (auctionutils.cpp). Nothing for a client to show at the time.
- Modern panels also for: Settings / Extras (Settings::view: tabs in rows of six, buttons, sliders, the option's
  help on hover, the heading's while the cursor holds it), Help Desk's pages (helpdesk / faqmain), the Link List (one
  people list with the search results) and the Log Out / Shut Down prompt (modern::confirm).
- Config: the gamma Red / Green / Blue headings (nine in all); a list page shows its window's help.
- The full log's Numpad + (key function 0x11) cycles its tabs in modern too.
- Captions read from the menu sprites (render/ui.rs caption_runs): the apostrophe is the comma raised 4 px ("San
  d'Oria"); no gap counts around an apostrophe, after "(" or before ")"; a word's first capital leaves a wider gap
  before its small letters ("Beastmaster", "Rune Fencer"). The caption sets draw I and l alike: an I inside a small
  word is l ("Select Character"), a word's l before a consonant I ("Invisible", "Inventors'"). Checked over every
  caption of every menu, old against new: only those changed.
- Modern text (font::plain_char): the game's apostrophe and curly quotes as Unicode, full-width forms FF01..FF5E as
  ASCII (Kupipi's "pre～sent"), U+3000 as a space; the chat panel's lines and the area names go through it too.
  GameUi's modern runs take the in-line codes kept as one character (CODE_BASE) as colours, so event item names in
  the choice menus keep their colour (seen live: Arvilauge's "VCS registration cards.").
- /map (FUN_1007d2c0) and the Map row (FUN_101f7810(0)) have no Mog House check: there they open ZoneNo's map, the
  city's, and LSB answers Wide Scan with the zone's entities. The minimap and the Wide Scan list show the city in the
  Mog House as retail would.
- The Wide Scan flyout's filter (ours): kind toggles (config modern_scan_kinds) and a name field. No players toggle
  (2026-11-03): LSB's CZoneEntities::WideScan (zone_entities.cpp) walks only the zone's NPC and mob lists, so no
  player (nor pet or trust) is ever listed, and its 0x0F4 leaves the name empty; a player row a server sends still
  shows.
- The receive Delivery Box shows the look-only inventory list (equipped items grey) beside post1 / post2
  (FUN_1014ce80); seen live in modern with the moogle panel stepped right of it.
- Rest ticks (ours, user 2026-10-27; client/resttick.rs): LSB's /heal (c2s 0x0E8) adds the Healing effect with a 10 s
  tick (map.HEALING_TICK_DELAY); healing.lua heals from the second tick, so the first heal is 20 s in. Effects are only
  looked at every 3 s (zone_entities.cpp charTick, m_EffectCheckTime + 3s; TickEffects runs the ticks whose time has
  passed), so a tick lands on the first look after its time: gaps of 9, 9, 12 s. No packet says when: the client
  learns it from the rises in HP or MP while resting (live on LSB: 22.1 s, 10 s, 3.0 s) and the party window's strip
  under its title counts to the next tick, each on the first look at or after its time, the looks placed by any rise
  seen in the zone. Seen live (Lnxcsfix): the countdown reached 0 as HP rose 310 -> 346, then 12 s.
- Reworked 2026-11-06 (issue #75: other servers' ticks quicken the longer one rests, down to a floor, and the timer
  never caught up when off). The model is per server (config rest_models, by search address "ip-port"; the old
  global rest_tick is dropped) and keeps learning on every rest: the first heal and each interval after it, by its
  place in the rest (the 24th and later are the floor, the last), each a mean over up to 6 rests. Intervals whose
  spread is the looks' doing (within a period and a half, or a fifth of their mean) are one interval, their mean, as
  LSB's; a look period is taken only from a rest's steady gaps (a quickening server's even gaps are no look grid).
  A rest's rises learn only while they follow one on another: a gap the model can't place (a tick with HP and MP
  full, a stray rise) stops it for that rest. A stat's ticks (Regen, Refresh: from spells, gear, food or songs;
  issue #111, Refresh +1 from gear shows no icon) neither learn nor anchor. They are told by their repeats, not by the
  icons 42 / 43: LSB applies them at every 3 s look, so the same amount rises again a look or two later (2-7 s; less
  when it fills the bar), while rest heals grow each tick. Each rise is held 4.5 s for such a twin before it counts;
  a twin drops the amount it matches, and a rest heal on the same look (added to it) or a second rise of the stat in
  the hold (own tick, then heal) still counts. A rise held as the rest ends keeps waiting and counts for that rest.
  The server's start this rest is bounded by its rises, each at the tick it is nearest; a rise outside every bound
  anchors alone, so the countdown recovers at the next tick. Shown from the second heal of the first rest.
- Captions read by the letters' ink (render/ui.rs ink: the light pixels; "font    font" letters sit in fully opaque
  dark cells, menu2fon's in alpha-0x44 glows) and by both gaps (ink and cell; each misses gaps the other shows). Retail
  spaces its captions unevenly ("Set tings" and "Set as" have the same gaps), so a doubtful gap (1..3 px over the
  line's usual) is settled by the game's English words (menu help, titles, lobby, area names, item formats,
  augments: about 3200): the fewest spaces leaving every part a known word of three letters or more, or a common
  short one; none such, the gap rule. Never a space before ":" "." "," "!" "?" or after "/"; always after ":" and ","
  and around "&"; a digit after a letter or "." is spaced ("Rank 1", "Misc. 2"). Letters overlap up to 3 px past the
  line's usual (cmbmenu's "Crystal Synthesis" read "Cry stal Synthe sis"). Checked over every caption of every menu:
  fixed "Settings", "Server", "Thumbs Up", "Copy to Clipboard", "Price History", "By Resistance", "Battle Content",
  "Mode Switch", "Display Name Only", "Missions & Quests", "Crystal Synthesis", the colons; colorank's colon (aligned
  in its column) is its run. Left: ptc1prog's "Whole patchprogress" (that window is never shown).
- Modern Synthesis and trade (modern/craft.rs over synth.rs / trade.rs, which keep every rule and key; their retail
  draws and mouse are left out in modern): cmbmenu as the menu column and the crystal list in its yellow; tskill1 as
  the crystal tile with its element, eight material tiles (a red cross on one not held in mode 2) and the window's
  OK / Cancel; the history with the favourites starred (retail's keytops3 101) and cmbhwin's two rows as buttons; the
  hand-over (our name, eight tiles, the gil, OK / Cancel) and player trade with the partner's side, their OK lighting
  their name; the inventory as one list of every row in the modules' colours. A click on an item puts it in the
  cursor's slot, the first empty one when the cursor is on OK or Cancel (set_row, then the module's Enter). The count
  asked (itemctrl's "-", "+", "1", "All") and the gil (moneyctr: "-" / "+" by the step, x10 / /10 the step, All and
  0 set outright, the step's digit underlined) sit in the panel. Seen live (Lnxcsfix, 2026-10-27): the crystal list,
  logs placed and taken back by mouse, Arrowwood Lumber made by clicking OK, the history and Favorite / Unfavorite,
  the hand-over to Arvilauge with 10 gil (no onTrade: nothing taken). Player trade not tried live (no second player).
- Modern macro windows (modern/macros.rs over macroedit.rs, esmenu.rs and esedit.rs, which keep every rule and key;
  their retail draws and mouse are left out in modern): mcrmenu as the menu column; the forty books in one list (the
  active one starred, mcr_page and the row set from the book) with mcrselop beside it and the name field in its row;
  the palettes as two rows of ten keycaps (digit, title) with the sets as tabs (Macros::switch) and mcrbedit's rows
  as buttons on the cursor's macro; the editor with Prev / Next, the title and six lines (a click edits, the
  module's text input types), mcrledit's rows as buttons on the cursor's line. Edit Equip. Set: the page as tabs and
  its twenty sets with mcresmn beside them; the slot editor as the grid of sixteen tiles (an item's icon, Remove's
  cross, Keep the slot's name), mcrmogc's sixteen containers as tabs and one list (Remove / Keep, then the items in
  the module's colours). The palette shown while Ctrl or Alt is held: its ten keys over the chat window (the screen's
  bottom while the chat window has faded), the cursor's lit. Seen live (Lnxcsfix, 2026-10-27): every page above, a
  line typed and kept over a relog then deleted, Bronze Sword put in Set001's Main through c2s 0x052 / s2c 0x116 and
  set back to Keep, the Ctrl palette.
- A faded chat window's rect lies at the screen's bottom edge: what stands on the chat window (the modern prompt,
  the held palette) stands on the screen's bottom then.
- LSB loses an NM's drops (seen 2026-10-27, Porphyrion in Upper Delkfutt's Tower, six Delkfutt Keys "always"): the
  player switched to another Gigas, LSB dropped Porphyrion's claim 3 s later (mob_controller.cpp DoCombatTick: an
  owner whose PClaimedMob is another mob abandons it), and Valaineral's weapon skill killed it; TakeWeaponskillDamage
  claims only for player attackers, so it died unowned and DistributeRewards gave no drops or EXP. Trust melee does
  reclaim for the master (battle_entity.cpp ClaimMob for any attacker). Server side; not changed (no LSB patches).

## Modern UI: unusable actions greyed (2026-10-27; ours, not retail)

- User request: actions that can't be used now show disabled in the modern UI (retail greys only list rows).
- magic.rs: spell_ready / ability_ready (magic_check / ability_check plus effects we carry: sleep, petrification,
  stun, charm, terror, lullaby stop everything; silence / mute magic; amnesia abilities, not ranged attacks or
  items), cat_ready (a category with any usable row; traits never grey; Mounts by mount_check), command_ready (the
  action menu's Abilities / Magic / Trust / Items by their categories), action_ready (a macro line's spell learned, a
  job ability in s2c 0x0AC's bits).
- modern/lists.rs: list rows, suggestions, search hits and category rows grey by those; modern/combat.rs: the action
  menu rows grey (they still open, as retail's). textcmd::line_action resolves /ma /ws /ja /pet lines by name (cached
  per line on Modern); the held Ctrl / Alt palette greys a macro whose action lines none can be used (a macro without
  any never greys).
- Live (Lnxcsfix WAR 21, San d'Oria): Magic and Items greyed, Abilities and Trust live; under Amnesia Job Abilities,
  Weapon Skills, Pet Commands grey, Mounts live. The palette not seen live (no macros on the test character).

## Modern UI: tab strips, Extras and Settings in Config, tooltips (ours, 2026-10-27)

- Tabs (modern/tabs.rs, user: "something that actually looks like tabs instead of buttons"): a strip of tabs on a
  bronze baseline, the open one taller in the panel's colour with a gold edge, covering the baseline; the others
  darker and 4 points lower; the keyboard cursor a focus line under its label; rows wrap when the strip is too wide.
  Used by the chat tabs (their unread badges kept), the journal (Missions / Quests / Records of Eminence / Key Items),
  the storage views, the macro palettes' sets and the equipment-set pages, the shop's Buy / Sell, the Linkshell
  Concierge filters, Job Points / Gifts, the Config list pages' categories and our Settings / Extras pages.
- Extras and Settings (user: "should not open a new window; they should work like everything else under config"):
  the modern Config draws our page (settings.rs's view) in its right pane as the other entries; the state follows the
  list's entry (created while it is chosen, so it previews; dropped when another is chosen or Config closes, once
  stored); it takes the keys only while the page is open (Enter or a click), and its Escape goes back to the list.
  The standalone Settings panel is gone from the modern UI.
- Tooltips (user: "we need tooltips in the modern UI for all sorts of things when hovered"): Modern::tip / tip_at, the
  pack's window_tooltip frame by the pointer once it rests 0.35 s, gold title over the body, only when the hovered
  panel is the top layer there. On: status icons (ours and party members': the status name from the battle text, its
  description, the time left), party rows' jobs (WAR 22 / NIN 11, the leader marks), the location panel (the day and
  Vana'diel time with the day's strong element, the map grid, the compass, the weather's name and element), the target
  lock, the network meter (S / R as bytes a second), minimap dots (the entity's name), the chat settings button, the
  equipment slots and the currency rows (these three were egui's plain tooltips). Seen live on Lnxcsfix (status icon,
  the location panel's four, the network meter).

## Modern UI polish: the lobby, the title Config, keys that follow the drawn layout (2026-10-30; ours, not retail)
- The title and login text: title button labels at 0.38 of the button's height (was 0.5), login field text at 0.46 (was
  0.62), the help bar and popups at the form's text size (was 1.2..1.5x).
- The select screen as retail's: the list at the bottom right, the cursor's details at the bottom left, the counts at
  the top right; rows 54 tall with the name larger. The lobby screens never saved their panel rects (only the in-game
  draw did), so a panel placed by its bottom had no height: select_screen and config_screen now store `this`.
- The title's Config (lobycwin) in the modern style: one Config panel, centred, with the list Title Screen / Settings
  (our SettingsUi in place, made while that entry is chosen). lobycwin's settings in retail's screen order (title music
  first; page order has it last); the icon options named Newest (child 5) and Random (child 6); the aspect slider
  (0xab, and in game 0x43) shows the ratio's name as retail's text under it. The title buttons draw on the Background
  layer so panels open over them. modern/config.rs shares texts / native_rows / native_key / help_line between the
  in-game page and this one.
- Config text: a setting shows its heading and controls; what it does shows once, in the help line under the page
  (the option under the pointer, else the setting, else the focused one). Our Settings' help drops the Config tool's
  value numbers ("0034: ") and "(not retail)" on the modern page.
- Keys as drawn (modern only): the AH's "Put ... up for ... G?" takes Left / Right as well; the trade windows and
  synthesis move as their modern layout (trade::modern_link: slots 4 x 2, gil under them, OK / Cancel side by side;
  their slots right of ours in player trade).
- The Wide Scan name filter and the full log's find count as a text field (text_field_open), so the input layer's
  typing flag turns off the W / A / S / D stick while they take letters.

## Modern UI: flyouts anywhere (2026-10-30; ours, not retail; client/modern/fly.rs)
- User request: flyouts pulled off their edge stand free in the middle; sliding one along its edge shows no ghost (only
  a drag well off it does); any window can be a flyout on a screen edge; any window can dock onto another's side as a
  flyout, the two frames joined (no border where they meet, the docked one's band curving into the other's).
- Holds (fly::Attach): Free, Edge (screen left / right, its top a fraction of the screen), Side (another panel's left
  or right, `along` points below its top). Saved in ModernPlace: `fly` (to "" = the screen) and `float` (an edge
  window let go free); the edge windows keep their old x / y encoding while on the edge.
- Dragging: a held window slides along its hold within PULL (64 pt) of it, the window itself (no ghost); pulled further,
  its ghost follows the pointer, or sits where it would be held, and it lands there when let go (a screen edge within
  10 pt, a panel's side within 28, else free). A free window moves live; near a hold its ghost shows the held place. The
  grab is taken at the press origin, so the window does not trail the pointer by egui's drag threshold.
- A panel's side takes a flyout only where it fits clear of its corners (flyout height + 2 x (24 + fillet 8) <= its
  height); the flyout's top is clamped there. What it rides not shown, it stands where it last stood.
- Frames (pack style; borders::fly, paint::window_cut / joint): a screen-edge flyout is the frame drawn 24 pt (the corner)
  past the edge, its band running into it. A joined pair: the panel's side band is left out over the joint (Cut.gaps),
  the flyout's frame is drawn 24 pt into the panel and clipped at the fillets (Cut.clip), both interiors on the panel's
  gradient span (Cut.grad), and a patch of that gradient fills between them; the fillets are quarter circles (r 8) from
  the panel's band middle (3 pt in: the band is 0.5 clear, dark 1.5, mid 0.5, bright 1, mid 0.5, dark 1.5) to the
  flyout's, stroked dark 5 / mid 2 / bright 1 in the frame's band colours (read from the frame image). The interior
  gradient now interpolates between the image's rows.
- Generic panels (Panels::show) held: fixed where the hold puts them, a background drag; on a screen edge a round knob
  on the inner side folds them into a tab (cfg.modern_folded "fly <id>"), the tab's click opens it. The edge windows
  (extras.rs) use the same holds, tabs and drags, now in the pack frame with the jewel on an edge.
- Live (Lnxcsfix, 2026-10-30): Wide Scan slid down its edge with no ghost; pulled into the middle (ghost), let go free;
  the Items window docked onto its right side joined, followed it, pulled to the screen's right edge (snap ghost),
  folded to a tab and back; Wide Scan back onto the left edge; the chat nudged stays free, the location panel on it.
  Not done: top / bottom joints.
- The frames differ only in their band (normal gold, focused blue, alert red; the interiors are the same rows), so the
  fillets run from the band the target was drawn in (Modern.frames, Open::Side.band) to the flyout's, blended by the
  angle round the arc (PathStroke::new_uv); a frameless target ("none": the status icons) takes no joint.

## Modern UI: flyouts, part 2: the chat and party windows held (2026-10-30; ours)
- The chat and party windows grow from their bottom (BOTTOM), so their hold keeps the bottom: a screen edge's y and a
  side's `along` measure it (fly::by_bottom / anchor). Panels::resolve gives a held panel its hold's place, which the
  chat's layout reads (its lines' floor, the full log's bottom, its rect while gone). A held panel folds into its
  bottom edge as a free one does (Show.fold), and a resizable one keeps its grip, on the bottom corner away from the
  hold (mirrored on the left; a resize there moves the free side only).
- Fixed on the way (since the chat's docking, 27ee5ac): a bottom-placed panel being dragged saved its bottom as the drawn
  rect's, then stood that bottom minus its placed height; a drawn rect a pixel taller crept it down every frame until
  the screen's edge. It is now its top plus the placed height.
- Live (Lnxcsfix, 2026-10-30): the chat dragged sideways stays level (top 1297.7 px through the drag); held on the
  right edge it folds into its bottom, the location panel riding on it, and fades out as retail after idling; its left
  grip narrowed it 300 pt with the right side held; pulled 480 pt off, it landed free where its ghost was.

## Modern UI: flyouts anywhere taken out again; edge windows float; the skillchain helper reworked (2026-10-30)
- User: "I hate the new interface. Put it back the way it was" (making any window a flyout and joining windows'
  frames, "Modern UI: flyouts anywhere" and its two follow-ups). The modern UI files are back as they were at e6aa722;
  that code stays at tag `modern-ui-flyouts-anywhere`. Kept from the same request, as the user quoted only from its
  third point: edge windows (Timers, the map, Wide Scan, the training regime, the skillchain helper) slide along their
  edge with no ghost while within 64 pt of it, pulled further their ghost follows the pointer, and let go away from
  the edges they stand free (ModernPlace.float) with their whole frame; a free one moves with the pointer and lands
  on a screen edge it is let go within 10 pt of (or pushed past). Wide Scan under a free map stands free under it.
  Kept fixes: a bottom-placed panel (chat, party) dragged no longer creeps down (its bottom from its top plus its
  placed height); the drag is held where it was pressed.
- The skillchain helper (user: "half the information is cut off, and it's fairly useless"): skillchain::view builds
  what it shows (the open resonance on the focus monster with every closer, and every chain the party makes with all
  its ways); modern/extras.rs draws it 360 pt wide with every line wrapped (no ellipses), the closers as a column of
  chain and element icons beside who closes with what, each party chain with its two best ways (ours first, then
  those whose opener has the TP) and a click on its row for the rest; it scrolls instead of dropping lines when it
  runs into the next panel on its edge. `modern-shot --borders pack` draws a sample. Seen live with Naji and Ayame in
  South Gustaberg (nine chains, each way whole); the resonance part only in the sample (no chain made in that run).

## Modern chat: mouse selection, right-click copy, Ctrl+V into a closed line (ours, 2026-10-30)
- User: "Text in the chat window or chat input needs to be selecting and copyable via ctrl+c or right click. Ctrl + v
  should paste into chat input." Not retail (its log and line have no mouse selection; "Chat line: selection", chat.md).
- modern/chatsel.rs. The lines: a drag selects from the press, each end a line's log index and a char of its text as
  drawn (timestamp included), so lines sliding in keep it; a wash behind the chars (galley rows); a click clears it.
  Ctrl+C: client/mod.rs's Copy takes the chat line's selection first, then the lines' (World::log_selection, set each
  frame), else it is /check as before. A right click on the lines opens Copy / Copy Line (the line under the pointer).
- The chat line: a press puts the caret at the nearest char boundary (a phrase is one unit), a drag selects
  (fep's chat_caret / chat_anchor, set after the frame); the selection now shows in the modern line too; a right click
  opens Cut / Copy / Paste / Select All. Paste reads the clipboard after the frame (egui_winit State::clipboard_text)
  and hands it back as a Paste event.
- Ctrl+V (egui-winit's Paste) with the line closed opens it with the text; with another text field taking typing
  (input_open) it goes there as before.
- The chat window holds (logwin rule `stacked`) while the pointer is over it or its menu is open: it folded away
  under the pointer while a line was aimed at (the drag then moved the window).
- The menu: the pack's window frame by the pointer, rows lit under it; a pick or a press elsewhere closes it.
- Script steps `copy` / `paste:TEXT` send egui-winit's Copy / Paste events; `rclick` now holds the button 50 ms (a
  press and release in one frame is no click to egui). The client logs "clipboard: copied N chars".
- Live (Lnxcsfix): a drag over three lines selected and Copy took 117 chars; Copy Line 62; in the line, a drag
  selected "orld", a paste replaced it, Select All and Copy took 11, the menu's Paste put the clipboard's "from the
  menu" in; Ctrl+V with the line closed opened it with the text. A driven window cannot set the Wayland clipboard
  (no real input serial), so the copies were checked by the log, the menu's paste by a clipboard set with wl-copy.
- Also: the skillchain helper's height no longer follows the room down to the panel under it (it grew and shrank as
  it slid); it scrolls past 60% of the screen's height. Edge windows are kept whole on the screen by their height.
  Seen live: four heights along the right edge, the same window each time.

## The modern UI's widget kit and one key model (ours, 2026-10-30)
- User: "explain to me why we're not creating reusable widgets in the UI so that similar elements are guaranteed to
  behave the same way?", then "build the widget kit". The pages each drew and keyed their rows, sliders, lists and
  frames, so like controls behaved differently (sliders needing Enter on one page only, lists not following the
  cursor, hover moving the cursor on some pages, four button copies, eight yes / no copies).
- modern/kit.rs. A page lists its stops top to bottom: Tabs (Left / Right turn them, Tab / Shift+Tab from anywhere on
  the page), Value (options as buttons, a toggle or a slider: Left / Right change it at once, Enter steps an option;
  options off are passed over), Buttons (Left / Right along the row, Enter presses, one off refuses with 0004), List
  (Up / Down walk it and leave at its ends, Left / Right or Page Up / Down a page, Home / End). Up / Down go round the
  stops; a list's last row's Down goes to the stop after it; a row of buttons keeps its column only from another row
  of buttons. `kit::key(stops, &mut at, key, shift)` returns Moved / Set / Press / Refused / Back.
- The widgets: button (one look: lit, off, the cursor's ring), setting (heading over its control, ringed and kept in
  view when the cursor comes to it), line (label left, control right), choice, buttons, slider (click or drag),
  tab_strip (tabs.rs's look with the cursor), list (scroll area, row faces, follow), scroll (the bar shown whenever
  the content is longer), yes_no, chevrons (stacked up / down), colour_picker (sRGB hue / saturation / value square
  and strip), field / caret_text, frame / inset.
- The mouse everywhere in the modern layer: hovering only lights a control (41 places moved the cursor on hover; all
  gone, the command and battle menus, the lobby rows, the prompts, the lists, the 2FA window's buttons too); a click
  puts the cursor there and takes it (the magic, ability, item and equipment lists took two clicks once hover no longer
  pre-selected).
- egui's scroll bars are solid (8 px, the pack's bronze on charcoal): its default floating bars were hidden until
  hovered, so long lists looked like they had none.
- On the kit: the Config pages (native pages, Chat Filters / Effects, Font Colors, Extras, Settings, Mods; the title's
  Config too), the magic and ability lists' sort strip (a row of buttons above the rows: Up from the first row, retail
  reaches it only by Num+), the macro palettes (the sets a tab strip, Tab turns them; Copy / Paste / Delete a row under
  the keys) and editor (Prev / Next, title and lines, then Copy / Paste / Delete Line: Tab, as retail's Num+, or Down
  from the last line), the comyn prompt, the "Sort them now?" question.
- Config: the key assignment pages (k1assign / k2assign) and Misc. 2's "Reset keyboard assignment to default?" are the
  page's now (a list with each function's key, a key pressed assigns; the kit's yes / no), not retail's windows
  over it. Font Colors: a colour row opens a picker with Hue / Saturation / Brightness sliders; the picker shows the
  colours as they show on screen (a config channel of 0x80 is full: shown = 2 x value, capped).
- Settings > Mods: each pack ON / OFF, up / down chevrons, Uninstall (asks; deletes the pack's folder under the mods
  folder off the UI thread), Install from File at the top (a folder and archive picker from Downloads; zip, 7z, rar;
  read and unpacked off the UI thread), the archives found in Downloads under it as before.
- Character select (ours): the Settings button is a stop under the list (Down from the last character, Up from the
  first) and stays shown while its options are open; Escape on the select prompts is No in the modern layer (retail's
  ptc6yesn ignores it); the log-in prompt is the kit's, larger.
- The retail windows still drawn in the modern layer (the conquest, Besieged and Colonization maps' windows ...) get
  the modern frame at the panels' size (its corner 24 egui points in UI pixels: GameUi::modern_scale), standing out
  past the window by its border and a margin (render/ui.rs push_modern_frame); the map's info windows keep that far
  in from the screen's edges.
- The command menu in the Mog House: retail's row 12 is Mog House there (FUN_1013ff90); it is a separate row, and the
  map's category keeps Region Info and Current Time.
- Also: the 2FA recovery code has a Copy button (and Ctrl+C); the weather icon is centred in the whole location panel;
  the compass's tracked target is larger and pulses; macro keys are plain (no corner ornaments) with their number in
  white at the top right.

## Modern UI: the K.O. window and the raise prompt (2026-10-31)

- User report: the buttons on the raise and Home Point popups were old style in the modern UI. The K.O. window
  ("menu    dead", mp_dead in Monstrosity) and the raise prompt ("menu    resynus") were drawn from the classic sprites
  in both UIs; the "Return to Home Point?" question (comyn) already used the modern confirm.
- Now modern::ko draws both in the kit's buttons with retail's captions (child captions; the title from focus_text:
  "K.O.", "Revival"): the K.O. window above the screen's middle with "Time left m:ss" and Back to Home Point (or
  Retry / Cancel), lit while it has the focus; the raise prompt on the log as comyn, Yes / No side by side. Clicks
  do what the classic ones do (Confirm::HomePoint, answer_raise, mon_dead_pick); the keys stay the client's, with
  Left / Right added for the side-by-side buttons in the modern UI only (retail's Up / Down kept). The help bar keeps
  retail's texts. Seen live (Lnxcsfix made mortal with !immortal, K.O. by `!exec player:takeDamage(9999)`, then
  !raise 3).

## The action registry (ours, 2026-11-02)

- client/registry.rs (`spell` / `ability` -> Info): valid targets from the DAT bits (spell +6, ability +0xa) named by
  the kinds target::SUB_FLAGS (table 0x103720c0) maps them to; spell range from +0x45 through table 0x103644a8 (255
  = none shown); the current target's flat distance when target::takes says the action may pick it; and the reason
  from magic_check / ability_check's group 7 line (FUN_1022cf30 / FUN_10224b70), else the effect magic::blocked
  dims by. Abilities carry no range in the DAT. The modern lists show it under the cost box. Not retail: retail only
  prints the refusal on Enter.

## Modern command palette (ours, 2026-11-02)

- Not retail: Ctrl+Space in the field (modern; alive, nothing open, no prompt, not typing, not in Monstrosity) opens
  the command palette (listsearch.rs, World.command_palette; drawn by modern/lists.rs). It is the list search over
  everything the action menu reaches: the magselec spells, the abiselec abilities (job abilities, weapon skills, pet
  commands), the direct-use items (one per item, the total as the note) and the commands Attack, Disengage, Switch
  Target, Check, Call for Help and Heal. An empty field shows the recent picks (they rank first as in the lists).
- A pick goes through the menus as a suggestion's does (listsearch::pick_root): a spell or ability opens its window
  with the cursor on it and presses Enter (checks and the target prompt as ever); an item opens the direct-use list
  and is used from there; a command runs combat::choose (/heal through textcmd). Backspace on the empty field or
  Escape closes it. Ctrl+Space has no retail use we know of (Space alone opens the chat line).

## Long target names in title rows (ours, 2026-11-02)

- Retail's action menu (playermo, draw at 0x1012b3c0 in FFXiMain 30261006_0) draws only its label sprites:
  no title and no target name. The name is the target window's (targetwi draw 0x101501a0), which breaks a long one with
  FUN_101c9fa0: one line when it fits and has no ':'; else after the first ':' before the fit, else after the last
  ' ', '-', '@', ''' or ':' from fit + 1 down to fit / 4, else at the fit; the rest one line down, cut with an ellipsis
  (FUN_101c9d50) when it does not fit.
- The modern Commands / Battle window shows the target's name as its title row's note (`Title::name`). The note
  keeps to the room the title leaves (modern/mod.rs `title_row_in`); a name note breaks in two as FUN_101c9fa0 does
  (`name_lines`), by measured width in chars and with the search from the fit (not fit + 1), and the row grows to
  hold the two lines. Other notes (gil, counts, clocks) are cut with an ellipsis, never broken at a ':'. A title too
  long for its row (the target panel's name) is cut with an ellipsis and leaves the note at least 40% of the row.
- `modern-shot --titles`: the Commands window on long names, one with a ':', and a target with a long name.

## Right-click menus (ours, 2026-11-02)

- Retail has no context menus; its right click on the world cancels a sub-target prompt, clears an unlocked target or
  stops autorun (target::click, FUN_101585f0 result 0x17). With the modern UI on, a right click that did not drag and
  lands on an actor (Self::under_pointer, the left click's pick) opens the modern layer's menu for it instead;
  anywhere else, or with a prompt up, retail's right click is unchanged.
- The menus only reach existing paths: the item list's keys (iuse Use / Drop, itmsort2 Auto-sort, with their
  questions), the storage view's 0x029 move and its rules (items::usable / tint, away from the moogle), the text
  commands (/check, /attack and /pcmd add take a server id in Internal mode, FUN_1007a1c0), /focustarget <pN>, the
  chat line's "/tell name " (charlnk's Tell) and trade::start_on.

## Modern layouts per display (ours, 2026-11-02)

- Config `modern_places` keys: the character's name (its latest layout, the template) and "<name> @<w>x<h> <scale>%"
  per display (modern::display_key). Read: the display's, else the template; a change writes both. A display shown
  the template for 2 s keeps a copy as its layout, so arranging another display doesn't move its panels; sizes passed
  through while resizing store nothing. Reset removes every key of the character (modern::layout_of).

## Modern UI: event HUD parity with retail (2026-11-02)

- Retail check (FFXiMain.dll, 30261006_0, Ghidra): an event does not hide the whole interface. The party window class
  (vtable 0x1033b078) has no event check in its draw (FUN_102041d0) or update (FUN_10203c80); FUN_10203c80 takes
  only raid1 / raid2 down while FUN_10087070(1) holds. The target window goes unless EventPara2 bit 1 keeps it, and
  the compass closes (both already in our vanilla HUD). The log, party window, status icons and top bar stay. This
  holds for the new character opening (0x1f7) as for any event.
- The modern layer now matches: the target panel and the focus / last-target panel follow `event::keeps_target`, and
  the location panel (the compass's stand-in) is hidden while an event runs. Chat, party, status icons and the top
  bar stay, as in retail; the alliance panels, minimap, timers and favourites strip were already hidden.

## Favourites (ours, 2026-11-02)

- Retail has no favourites. The strip runs a favourite through textcmd::run in Macro mode with the line a macro would
  hold (/ma, /ja, /ws, /pet, /item "name" tag), so FUN_10080dc0's gates, the sub-target prompt and the server's
  refusals apply as for a macro key. The tag is <me> when the action's valid-target bits (spell +6, ability +0xa,
  item targets) are exactly 1 (self), else <st>.

## Modern focus and last target (ours, 2026-11-02)

- Not retail: World.last_target is the target before the current one, set in target::set (the sub-target prompt's
  stand-ins don't count; us neither). target::last_target gives it while it is here and targetable.
- Modern only (the classic UI keeps retail's tags): `<lt>` names the last target in text and resolves to it in
  target commands; `<ft>` is `<focust>`.
- The modern focus panel (hud.rs others_panel, place "focus" on the target panel): a row for the focus target
  (retail's /focustarget, a member of our six) and one for the last target, each with its HP; a click targets it.
  Hidden when neither is set.
- 2026-11-07: the panel is the bundled mod Focus and Last Target (assets/mods/focus-target, the user: a mod, not a
  built-in): a window with `panel = "focus"` (stands in for the panel: its place on the target panel, /uimodes,
  hiding; skipped while an event takes the target window down, and in the classic UI) holding a `targets` element,
  whose rows the client draws as others_panel drew them (hud.rs other_rows / other_views) and whose click is
  target::pick. `<lt>` and `<ft>` stay the client's; `game.player()` has focus_target and last_target. Compared
  with master live (Last: Aurelie): the same panel.

## modern-shot: the alliance windows, and the texture limit (ours, 2026-11-02)

- `modern-shot --alliance`: alliance1 / alliance2 with sample rows (mpf None, marks bit 1 the alliance leader's, an
  away member, a trust's row without TP) through hud::party_panel, as the live path does.
- The shot ran no frame before Modern::new loaded the atlases, so egui still assumed a 2048 texture side and the
  2184 x 1776 status atlas panicked. A first empty frame now carries the device's max_texture_dimension_2d (the live
  client passes it to egui_winit already); its texture deltas go with the rest.

## Pending actions (ours, 2026-11-02)

- Retail shows nothing between sending an action and the server's answer. Ours keeps the last 0x01A (magic 3, weapon
  skill 7, job ability 9) or 0x037 sent; a 0x028 with our id as actor of its kind confirms it (magic 8 / 4, weapon
  skills 7 / 3 and monster skills 11, job abilities 6 / 14 / 15, items 9 / 5; a melee round does not), a 0x029 with
  our id as actor before that and within 2 s of the ask is taken as the refusal (but experience, limit and capacity
  points, defeats: 6, 8, 105, 253, 371, 372, 718, 735). *inf:* the heuristic leans on LSB answering a refused action
  at once with a 0x029 and an accepted one with a 0x028 first.
- 2026-11-07: the chip is the bundled mod Pending Actions (assets/mods/pending-actions; the user: a mod, not a
  built-in): the asks from c2s 0x01A (categories 3 / 7 / 9) and 0x037 seen by packets.on_out, the confirmation by the
  `action` event, the refusal by `battle_message` with its line from res.message (the game's text whatever other
  mods filter); a window with `panel = "pending"` holding a `chip` element the client draws as the chip was
  (modern/pending.rs chip). pending.rs and World.asked are gone. Compared with master live (Provoke on Fulchia:
  refused, "You cannot attack that target.", gone after 4 s): the same chip.
- 2026-11-08: answers matched to the ask, not just its kind. A melee round (category 1) no longer answers a waiting
  spell, nor another action's start or finish: a 0x028 of ours confirms only with the asked id where it names one (a
  finish's param; a "ca.." start's first record value; abilities by their 0x01A param, the name-table id - 0x200;
  an interrupt's "sp.." names none). Items and monster skills (11, a mob skill id) keep the category alone. A
  battle message of ours is the refusal only if it is one of the request path's refusals for the kind (LSB's
  controllers and action states): a spell's 34, 35, 40, 47, 49, 71, 78, 155, 313 with its id, its recast's 18 and an
  interrupt's 16 with none; weapon skills 71, 89, 190, 191, 192, 216, 217 with none; job abilities 4, 5, 78, 87, 88,
  94 with none or the param; items 56 with none, 62 / 445 with none or the item id. Melee-side lines ("out of range"
  while a spell waits) and experience, wear-offs and the rest are no kind's refusal. Unit test
  pending_actions_match_the_ask.
- 2026-11-08: the game scripts' refusals clear the ask too. Using a spell scroll below its level printed "You
  cannot learn..." at once but the chip waited and then said the server had not answered: LSB's item, spell and
  ability checks (onItemCheck, onMagicCastingCheck, onAbilityCheck) answer with message ids that were
  on no kind's list. Every id those checks return (followed through the helpers they call, xi.job_utils and the rest)
  is now listed, with the target check every kind goes through (12 already claimed, 155, 446, no id). Spells add 48,
  72, 235, 315, 316, 569, 581, 661, 700, 717 with the spell id, and 12, 155, 446 with none; weapon skills 12, 155,
  446; abilities 71, 72, 154, 155, 192, 199, 215, 216, 235, 307, 315, 316, 328, 336, 337, 347, 356, 428, 429, 446,
  523-525, 561, 574, 662, 666, 745 (a script's carries the ability as both values); items 12, 55, 78, 92, 111, 155,
  215, 246, 247, 308, 316, 356, 410, 443, 444, 446, 514, 517, 518, 523, 580, 759 with none or the item id, a scroll's
  95 / 96 (cannot learn, already known) whatever their value (the spell it teaches, which the item tables do not
  give), and the 0 a stopping status (stun, sleep) sends with the item id. The target check's "Target is currently
  blocking" comes as system message 225 (0x053), not a battle message: it refuses a spell, ability or item too,
  with no text (the mod API expands battle messages only). Unit test pending_actions_match_the_ask extended.

## Remaining retail windows (ours, 2026-11-02)

- link11 (naming a new linkshell, linkshell.rs Naming) takes the modern window (modern/social.rs naming): the
  Linkshell icon (item 0x201) tinted by linkshell::tint, the name as a kit field (a click is the name row's Enter:
  typing, linkshell::text_events as before), Red / Green / Blue as 16-stop sliders (linkshell::naming_channel sets
  and keeps the channel, ending a different one's edit), OK off while the name is empty and Cancel through
  naming_pick (retail's Enter on child 5 / any other). Retail's keys and help bar still apply. Under Modern,
  linkshell::draw and pointer no longer run at all, so the retail link6 header stops drawing over the modern link12.
- Play Time (statcom2 child 9) shows on the modern Status page live: textcmd::played / playtime_text split out of
  /playtime (FUN_1007cab0, group 10 0x2e / 0x2f), Enter or the button still prints the line.
- Region Info's map windows (region.rs draw_windows: conquer1, conq6sta, beseige1 / 2, coloresu, colorank, the
  legend) are one modern panel (modern/regioninfo.rs) at the screen's edge away from the cursor, from
  region::info_view: retail's label sprites named by their captions (framesus nations 73..95, keytops3 levels 77..81,
  Al Zahbi 370+, armies 367+, strongholds 374+, orders 377+, alliance 119) with English fallbacks; the gauges as
  bars. Coalition names in colorank are ours (*inf:* the Coalition list's order); retail draws them as one sprite.
  The map image, its markers and the cursor stay retail's draw.

## Modern storage: drag and drop, split, refusals explained (ours, 2026-11-02)

- Not retail (retail's storage view is keys and itemctrl only): modern/storage.rs. A row dragged onto the other pane
  moves its stack (c2s 0x029 as Enter does); the pane under the pointer is outlined with the pack's
  controls/drag_outline_drop_valid (teal) or _invalid (red) by the same rules as the row colours. Shift on the drop,
  Shift-click or Shift+Enter opens the modern count row (craft.rs count_row, as the shop and synthesis ones) on half
  the stack (retail's itemctrl opens on 1), with itemctrl's keys: - / + and Up / Down by one, Right 1, Left all, OK /
  Enter, Cancel / Escape. Click and Ctrl-click send a stack to the paired pane, right click one. A drag carries its
  row's part, slot and item: if the lists changed under it, the drop moves that stack where it is now, or says it
  changed.
- Refused rows say why, on hover and under the lists after a refused click, drop or key (items.rs judge: tint's rules
  with a reason each). Inventory rows in the bazaar (lock 0x19) are now refused in modern too, as retail's Enter does.
- Nothing moves before the server: a sent move shows as "Moving ..." until its slot changes; unchanged after 5 s the
  view says the server refused it (the reason is in the log).

## UI modes (ours, 2026-11-02)

- Retail has no modes. The modern layer reads engaged from our motion status (1) and Management from the panel that
  has the keys (focus_panel: the command window, the main menu and its submenu, the lists, /check, the treasure pool).
  The location panel's hiding while engaged moved from hud.rs into the Combat preset's defaults.

## Spell and ability list icons: the standard and HD sets (2026-11-07)

From `action-icon-dump` (30261006_0; every named spell and ability record, its icons as the magic
lists pick them, "Icons" in "Magic and ability menus" in combat.md):
- The standard icon (spell +0x40, ability +3, "menu    magiconw") is school x 8 + element (fire, ice, wind, earth,
  lightning, water, light, dark): 0..7 plain orbs (white magic, support, Geomancy), 8..15 orbs with an eye (black
  magic), 16..23 crystal shards (summoning, Blood Pacts; light also every Trust), 24..31 scrolls (ninjutsu), 32..39
  notes (songs), 40..47 "Abi" tiles (weapon skills, job abilities, pet commands, Monstrosity; light is most of them),
  48..55 cards (Quick Draw), 56..63 monster faces (blue magic); 64 (physical blue magic, element 15) is an empty image,
  65 the gold die (Phantom Roll). 30 and 31 hold the same picture. 65 distinct images in all.
- The HD icon (+0x42 / +4, the default set) is a picture per spell or ability: 688 distinct for the 2383 named
  records (the tier numeral and the area star are drawn into it, but some tiers share one: Curing Waltz I..V; weapon
  skills by weapon and element, Trusts by weapon). 55 of them are standard images (songs, ninjutsu, blue magic,
  Geomancy, the generic ability tiles: 1206 records).
- Ours (modern UI): one icon per distinct picture, keyed by the record's HD value (+0x42 / +4; the standard icon when
  0xffff): assets/modern/action_map.tsv, magiconw N as N, magico2w N as 1000 + N; the standard images keep one icon
  per school and element. Drawn whichever set config 0x99 picks; the classic UI keeps the game's.

## HUD portraits and speech bubbles (2026-11-07)

Ours, not retail (retail has neither). client/portrait.rs, render/portrait.rs, ZoneRenderer::render_portrait,
lua/hud.rs (Kind::Portrait, Kind::Bubble, bubble_tris).
- `hud.portrait`: an actor posed this frame drawn again, alone, after the scene pass: the skinned pipeline with separate
  uniforms (frame_uniforms: this frame's lighting, fog and areas from the portrait camera) and globals bind group per
  slot, into a target twice the shown size (steps of 16; bilinear down to the shown size smooths it), cleared to the
  element's backing (premultiplied). Then render/portrait.rs cuts it to the inscribed oval (blend ZERO / SRCALPHA) and
  draws the frame ring (premultiplied over, a first-order distance to the ellipse, lit from above). The target is the
  scene's format (gamma-encoded), so the game UI binds it as an image (UiRenderer::insert_view) and egui as a native
  texture without conversion. At most 4 slots; a slot keeps its actor while wanted; only actors drawn this frame
  (drawn_map) are posed, so none is shown otherwise.
- Its camera: level, from straight in front (Place.forward), centred between the model's top (pos.y + a.top) and
  attach point 3. Point 3 (the point others look at, the head bone's) sits at about the neck, not the face: the span
  top..point 3 is about the head and neck. Square: half height 0.66 span; oval 0.72 span, centre 0.55 span below the
  top. Seen right on an Elvaan (Fulchia), and on a Mithra, Tarutaru and Galka (render.look race).
- `hud.bubble`: one outline (rounded rect, corner arcs, the tail let into the side facing its point: base clamped clear
  of the corners, tip at most tail_len out, leaning at most 60 degrees off the side's normal), filled by a fan from the
  centre plus the tail triangle, a mitred outline strip centred on it and a pixel of feathering outside; the same
  triangles go to the game UI (GameUi::quad) and to an egui mesh.
- Entities in Lua have `height` (-a.top, the rest pose's top, scaled).

## Modern UI on macOS: Hiragino Sans before Hiragino Sans GB (2026-12-01)

- User report (macOS): a line ending in a music note (zone 261 message 8317, "...hope to die!" then U+266A) drew
  a missing-glyph box in the modern chat.
- Ours, not retail's: the modern interface's faces (Fira Sans and egui's own) have no U+266A, and the only macOS
  entry of modern/theme.rs `CJK` was `Hiragino Sans GB.ttc`, a Chinese face without it. `ヒラギノ角ゴシック W3.ttc`
  (Hiragino Sans, the Japanese face macOS ships beside it) has the symbol and the kana and kanji, and is now tried
  first; GB stays after it.
- Checked with CoreText (the face's character set) and seen in game: the line ends in the note.

## Modern UI: a JIS symbols face behind Fira (ours, 2026-12-18)

- The game's JIS symbols decode to the right code points (`81 F4` U+266A, `81 A2`..`81 A5` △ ▲ ▽ ▼; modern menus also
  write ▶), but Fira Sans has none of them and JetBrains Mono lacks ♪ ★ ※. egui's own fonts lack them too, so without
  a system Japanese face (`CJK`; none on a bare Linux or on Android) the log and menus drew a missing-glyph box.
- assets/fonts/NotoSansCJKjp-Symbols.otf (8 KB, OFL): Noto Sans CJK JP cut with pyftsubset to the 89 characters of
  JIS rows 1..8 (Shift-JIS `81 40`..`84 BE`) at U+2000 and up that Fira lacks, kana and full-width forms left out, plus
  ▶ ◀. Inter SemiBold was tried first: its ♪ is heavier than the text and has no side bearing, so it sat on the comma;
  the CJK face's full-width glyphs match the weight and keep their space (what a system CJK face drew before).
- modern/theme.rs: the face (`SYMBOLS`) stands second in every family, right behind its first face, so egui takes from
  it only what that face lacks. render/mtext.rs (game-window text in the modern face): a character whose Fira glyph is
  `.notdef` is drawn from it; kerning only between glyphs of one font.
- Live (LSB, Lnxcsfix, modern UI): Sweepstox's song in Lower Jeuno ends each line in ♪, and a server line of `81 F4`,
  `81 A2`..`81 A5`, `81 9A`, `81 A6` draws ♪ △ ▲ ▽ ▼ ★ ※.
