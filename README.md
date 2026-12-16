<p align="center"><img src="assets/vana-client.png" alt="vana-client icon" width="120"></p>

# vana-thor

A fork of [vana-client](https://github.com/lenonk/vana-client) for the **AYN Thor**, the dual-screen Android
handheld. vana-client is a native FINAL FANTASY XI client, written in Rust, for
[LandSandBoat](https://github.com/LandSandBoat/server) (LSB) servers. vana-thor runs the game on the top screen as
usual and turns the bottom screen into an FFXI companion that reads the game's own state directly: no server add-on,
no extra lag.

vana-thor is built on [arusiasotto/vana-client](https://github.com/arusiasotto/vana-client), the Android port of
lenonk's client (branch `android`; rebased on vana-client 1.0.16 in vana-thor 0.4.0 and merged forward since).
Everything the client itself does (login, zones, menus, mods, controls) is documented in the upstream README, kept
here as [docs/vana-client-README.md](docs/vana-client-README.md).

It is meant for LandSandBoat servers, not for Square Enix's retail servers.

## Features

The bottom screen has these tabs:

| Tab | Shows |
|---|---|
| **Map** | The zone map from the game's files (including map packs installed through Settings → Mods), north up and centred on you, with your facing, party members, your target and every mob and NPC the game is showing in this zone, with one name per kind (eight at most; a call for help, then a claim, then the nearest). Notable monsters (NMs) are labelled by name. Pinch to zoom. A tools button in the corner opens a sheet with +/−, filters for players, NPCs, mobs and NMs, Wide Scan, names, pins and drawing. The zoom factor shows in a corner when it is not ×1. Wide Scan results are drawn too, with an optional **Auto Wide Scan** (off by default, see below). |
| **Gear** | Equipped slots as icons in the retail 4×4 grid; tap a slot for the item's description. Beside it, the status panel: jobs, HP/MP, attributes, attack, defence and elemental resistances, and the matching equipment set's name. Under the grid (when there is room below it), the jobs you have unlocked (the current main highlighted, the subjob in a second colour) and your crafting and fishing levels. On a narrow, portrait or short landscape panel without room below the grid, those levels sit below the stats. Chips on the name row switch to Upgrades: one row per equipment slot for the current main job, which bag holds the piece, and the next higher version from the item list. With `job-data.txt` the row names the next step. Tap a row for the whole path and one shopping list of what is still missing. The view sends nothing. A short panel keeps the slot, the name and one mark. |
| **Party** | Your target, and every party member's HP, MP and TP on retail gauges. Members in another zone are dimmed. |
| **Items** | Each unlocked bag (inventory, mog safe, storage, locker, satchel, sack, case, wardrobes) with used/max, a gil total and the item list; tap an item for its description. A Sort button uses the client's own sort. |
| **Keyboard** | An on-screen keyboard that types into the chat line on the top screen: say, party, linkshell, shout and tell channels, swipe typing with word guesses, quick-command chips (`/sea all`, `/pcmd leave`, …) you can edit and pin, and recent commands. It can also show a text box for Android's own keyboard (Gboard etc.). |
| **Chat** | The chat log under a channel pill (All, Say, Shout, Party, LS1, LS2, Tell, Emote, System, Battle & Loot). The pill scrolls sideways and snaps to a channel; the current one is highlighted, and unread counts are badges. Find and Reply sit under the log. On Emote, a grid of buttons sends the emote the way typing it would, and Motion only adds the game's motion argument. Battle lines and item drops stay off All unless Companion settings → **Show battle and loot in All** is on. |
| **Wiki** | [BG-Wiki](https://www.bg-wiki.com/) in a page on this screen, with the quests and missions from your log as quick links. Ads and trackers are filtered out. BG-Wiki describes retail; your server can differ. |
| **Time** | A header card: Vana'diel time and date, the day's element, the moon, this zone's weather and your local time. Under that, group chips (All, Ferries, Airships, Manaclipper) and a departures table sorted soonest first. Each row keeps the Vana'diel departure (Departs 06:00) and shows the wait in real time: one Vana'diel minute is 2.4 seconds. Airships are one row each way. Guild hours follow on All, and an open or close counts down in real time too. Those hours are a fixed timetable: the client is not sent one. The countdown updates once a second while the tab is open. Companion settings can hide it. |
| **Progress** | Quests and missions: current, by nation or expansion, and completed. A step ticks when the game can already see that it is done. Tap one for its NPCs, with distance and a guide line while you are in that zone. One pin is kept beside the config, and its next step is one line under the help text on the top screen. Warps has five groups: Home Points, Survival Guides, Outpost warps, Telepoints and Waypoints. Home Points and Survival Guides are listed by region and zone, unlocked or not, from the teleport list the client already receives, each as done out of total. A star is kept in the config folder, and starred rows are listed first. A **Go** button is offered only while you are in that group's own menu, and it sends that menu's option. Otherwise the page names the nearest unlocked point in this zone. Outpost warps lists each nation's regions that have an outpost. The client is not sent which of those you can use, so the page says so instead of guessing, and it does not offer Go. Telepoints are the crag crystals and Waypoints are the Adoulin waypoints, unlocked or not from that same list, each as done out of total, with no star and no Go button. Home Points, Survival Guides, Telepoints and Waypoints have an All / Missing filter. The same tab lists spells, trusts, key items and skills, each as done out of total, with all or missing. Those lists fill from state the client already has. Companion settings can hide the tab, and can hide the pin line. |
| **Treasure** | The treasure pool: each item's icon, name, quantity, time left (five minutes from when this client first saw the drop), the highest lot and yours, or Pass. Tap an item for the description the item window already shows. The card is solid; X, a tap outside it, or Back closes it. The bottom row still has Lot, Pass, Lot all and Pass all. They send the same packets as the game's own Treasure window, and only for items still waiting in the pool. Lot and Pass there act on the row you tapped. Each row that is still waiting also has Lot and Pass buttons, drawn as the game's command-menu bars, on its right. They send those packets for the item that row is showing, and a second tap does nothing until the row is drawn again. A row you have already lotted or passed shows that instead of the buttons. Tapping the rest of the row still opens the item card. An empty pool says "Nothing in the treasure pool." When at least three items are still waiting for you, the companion switches to this tab, and it goes back when the pool is empty, unless you picked another tab. Fewer than that leave you where you are, and the Lot and Pass card shows on that tab. It waits while you are typing or a list is open on another tab. Companion settings → **Open Treasure on new loot** turns the switch off (on by default; the Treasure tab itself has to be on). **Open Treasure at N drops** sets how many waiting items open the tab, from 1 to 10, and an older config gets 3. **Loot Rules** is one button on the Lot row. It opens the mod's switches (on, pass the rest, drop, stack) and, when Loot Tracker is installed, its saved drops. Back returns to the pool. If Loot Rules is not installed, that sheet says so and **Install loot-rules** uses the existing mod install. While an item is still waiting, a card just above the tab bar shows its icon and name, and 1/N when more than one is waiting, with Lot and Pass buttons drawn as the game's command-menu bars. Those buttons send the same packets as the ones on this tab, for the item the card is showing (the oldest one still waiting when that card was drawn), on every tab except this one. A tap on the card opens this tab. The card hides on this tab, while nothing is left to lot or pass, while a finger is down or a button is pressed somewhere else, and while any of these is open: map tools, the More sheet, the pins list, Loot Rules, an item card, a Bestiary card, a chip menu, the collapsed tab menu, a popup, a server menu, the crossbar picker, the crossbar overlay, the Keyboard tab, the software keyboard, or a text field. Holding the card's own Lot or Pass leaves the card up, so that button shows the pressed highlight. Companion settings → **Loot buttons on every tab** turns the card off (on by default). Companion settings can hide the tab. |
| **Bestiary** | Monsters this character has seen and defeated, one row per kind. A row is a dot and the name. Defeated shows xN on the right; seen and not yet defeated shows a seen mark. Unseen is a silhouette and "???", and a tap on it does nothing. Tap a seen or defeated row for a card, the same kind of solid plate as a treasure item: the name, family, zone or zones, level range, NM when it is one, how many times it was defeated, the first and last of those dates, and when it was first seen. Long lines wrap inside the card. Drops, under those lines, lists each item this character saw it drop, most frequent first, with the count out of defeats and the percent. Gil and crystals count, and a kill that dropped nothing still counts. X, a tap outside the card, or Back closes it. While it is open, a new treasure drop waits. Seen means the monster was in the entity list or on Wide Scan. Defeated means LandSandBoat's defeat line (you, your party or your pet defeats the monster) or the monster falling to the ground while it is claimed by you or your party. Your own death is not a defeat. Filters: this zone or every zone (this zone first), family, and NMs, with seen and defeated counts for the zone and overall. Families, level ranges and which monsters are NMs come from `gm-data.txt` (see Building). Without that file, seen monsters still list by name, and the page points here. The record is one file per character beside the config (`thor-bestiary/`). An older file, from before the last-defeat and first-seen dates, still loads. Companion settings can hide the tab. While a monster is targeted, a card along the bottom of the companion, above the tab bar, shows its name, level, health and recorded drops. A tap opens this card when the Bestiary tab is on (Companion settings → Target card, on by default). |
| **Crossbar** | Hotbars' gamepad sets for the job you are on: LT, RT, and both together. Each set is two diamonds, the d-pad and the face buttons, with the action's icon, name, and recast. A slot that is still counting down, short of MP, short of TP, or not usable is dimmed the same way as on the game screen. Hold that trigger, then the button, and Hotbars runs the slot. The trigger you are holding is highlighted here. Tap a slot to put a spell you know, a job ability, a weapon skill, an item you are carrying, one of the game's macros, or a Hotbars library macro on it, or to clear it. That is saved in Hotbars' own macro file for this main job and sub job. L1, R1, L3 and R3 stay in Hotbars' manager. If Hotbars is not installed or not on, the tab offers to install it and turn it on, and switches it to gamepad mode. The game-screen crossbar is off unless Companion settings turn it on. While LT, RT, or both are held, that layer is drawn over whichever companion tab is open, above the tab bar. A tap on the overlay card is ignored, and a tap outside it still reaches the page and the bar. On this tab the highlight is enough, so it is not drawn a second time. LT and RT still run the slots. |
| **Pets** | The pet and its commands, when Summoner, Beastmaster or Puppetmaster is your main job or your sub job. The header is the pet's name, HP, MP and TP, who it is attacking, and how far it is from you. With no pet out the page says so and the job list stays. Commands are the pet's own list. The job list is the two-hour, Blood Pact and Ready timers, maneuvers, beastmaster food, and the automaton's head, frame, attachments and stats. Opening the tab, scrolling it, or focusing a row sends nothing. A tap runs that one command. Companion settings → **Pet commands on tap** is on by default. Turn it off and a tap does nothing, and Apply is dimmed and the page says "Turn on Pet commands on tap". Astral Flow, Familiar, Overdrive and the other two-hour abilities need a hold either way. Attachment descriptions are grouped by element, with the maneuver count beside the element. When `job-data.txt` is present, one compact block sums each modifier across the equipped attachments at the current maneuver counts; without that file the block is absent. Companion settings can hide the tab. On Puppetmaster, the job list keeps named loadouts for this character (`thor-pup/`, beside the config). Apply follows **Pet commands on tap**. With that switch on, Apply sends the same automaton packets as the equipment window, one a second, up to 15, and waits for the server after each. Turn the switch off and Apply is dimmed and the page says "Turn on Pet commands on tap". Saving, renaming, deleting and viewing loadouts work either way. That steady rhythm is something a server operator may notice. Cancel stops the queue. A part you do not own is shown in red, and Apply asks before continuing without it. Opening the tab or the list sends nothing. |
| **Blue Magic** | The blue spell list, when Blue Mage is your main job or your sub job. The header is how many are learned, how the set fills its slots and points, and Blue Magic skill. Chips are All, Missing, Set, Seen teacher, and a family. A row is the spell, its level, its family and whether it is set, learned or missing. On a tall panel a missing spell's best teacher sits under the name. On a short panel that line is on the card only. Tap a row for the description, the set points, the family and every teacher. Opening the tab, scrolling it, or opening a card sends nothing. Companion settings → **Blue Magic tab** shows the tab (on by default). **Blue Magic notice** puts "Teaches:" on the target card when the monster teaches a spell you have not learned, and a mark before the name on the one-line strip (on by default, main Blue Mage only). A sub job shows the list and no teaching advice. When `job-data.txt` is present, a missing spell says how much skill is short of the server's learn check, and a teacher this character has not seen is marked from data. Without that file the page compares the spell level with the Blue Mage level and the header says "levels only (no job-data.txt)". Teachers this character sees are kept beside the config (`thor-blue/`). |
| **GM** | Buttons for standard LandSandBoat GM commands (`!pos`, `!goto`, `!bring`, `!zone`, `!speed`, …), sent as chat lines. The tab is off until Companion settings → GM tab is on, including on an install that already used it. Zone, Spawn and Goto id pick by name when `gm-data.txt` is in the data folder (see Building); without it they still take an id. They only work for a character with GM rights on the server. World-changing commands ask for a second tap. A server menu (`!menu`, `!quest`, `!mission`) opens on this screen while the companion is up. |
A bar along the bottom holds five tabs: Map, Chat, Party, Gear and Items. More opens the rest, including Progress
and Crossbar. The bar can fold to a corner button, and the pages are drawn like the game's own menus. Taps on the
bottom screen stay there: they never move your character or reach the game.

### Pictures

The top screen is the game; the bottom screen is the companion. These are from a Thor running 0.6.4.

<p align="center"><img src="docs/screenshots/thor/064-grid.jpg" alt="All 0.6.4 screenshots in one grid: three top-screen game shots, then every companion page" width="100%"><br><sub>Everything at a glance; each picture is below at full size</sub></p>

The **GM** tab is off until Companion settings → GM tab is turned on, including on an install that already used it.
**Camps** is not in this build. It is a development tool (see Building).

<table>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-field-commands-top.jpg" alt="Top screen: the character in Jugner Forest with the Commands menu open" width="100%"><br><sub>Top screen: the game itself, unchanged</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-treasure-top.jpg" alt="Top screen: a treasure chest beside the character after a kill" width="100%"><br><sub>A drop, also shown as a bubble below</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-field-goblin-top.jpg" alt="Top screen: the character in Jugner Forest with a Goblin Weaver nearby" width="100%"><br><sub>Out in the field</sub></td>
</tr>
</table>

<table>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-map.png" alt="Map tab: zone map of Jugner Forest with mobs labelled by name" width="100%"><br><sub><b>Map</b>: the zone map with mobs, NMs, party members and pins</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-map-tools-sheet.png" alt="Map tools sheet over the map: zoom, PC / NPC / Mob / NM filters, Wide Scan, Names, Pins, Draw, Clear" width="100%"><br><sub><b>Map tools</b>: one button opens zoom, filters, scan and pins</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-loot-bubbles.png" alt="Party tab with a Bat Wing drop shown as a bubble with Lot and Pass buttons" width="100%"><br><sub><b>Loot bubbles</b>: Lot or Pass a drop from any tab</sub></td>
</tr>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-gear.png" alt="Gear tab: equipment grid, stats, and job and craft levels below" width="100%"><br><sub><b>Gear</b>: equipment, stats, and job and craft levels</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-items.png" alt="Items tab: inventory list with bags, gil and Sort" width="100%"><br><sub><b>Items</b>: every bag, the gil total and Sort</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-party.png" alt="Party tab showing each member's HP, MP and TP" width="100%"><br><sub><b>Party</b>: your target and each member's HP, MP and TP</sub></td>
</tr>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-chat.png" alt="Chat tab, All channel: party chat with a bot, a treasure line and system messages" width="100%"><br><sub><b>Chat</b>: All, with channel badges and Find</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-chat-battle-loot.png" alt="Chat tab, Battle and Loot channel: hits, defeats, experience and drops" width="100%"><br><sub><b>Chat</b>: battle and loot lines in their own tab</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-chat-pill.png" alt="Chat tab with the bottom bar shrunk to a small Chat pill" width="100%"><br><sub><b>Bottom bar</b>: shrinks to a pill for more room</sub></td>
</tr>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-chat-emote.png" alt="Chat tab on the Emote channel: a channel pill and rows of emote buttons" width="100%"><br><sub><b>Chat</b>: channel pill, emote buttons, Battle &amp; Loot tab</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-time.png" alt="Time tab: Vana'diel date, moon and weather, and ferry and airship departures with real-time countdowns" width="100%"><br><sub><b>Time</b>: departures with real-time countdowns</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-more.png" alt="All tabs sheet listing every companion tab" width="100%"><br><sub><b>All tabs</b>: the quick bar is Map, Chat, Party, Gear and Items</sub></td>
</tr>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-bestiary-list.png" alt="Bestiary tab: seen and defeated counts and the monster list" width="100%"><br><sub><b>Bestiary</b>: what you have seen and defeated</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-bestiary-detail.png" alt="Bestiary detail card for Amanita: family, zones, level, defeats" width="100%"><br><sub><b>Bestiary</b>: tap a monster for its card</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-progress-skills.png" alt="Progress tab, Skills page: combat skill levels" width="100%"><br><sub><b>Progress</b>: quests, warps, spells, trusts, key items, skills</sub></td>
</tr>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-progress-warps-home-points.png" alt="Warps page: Home Points by region with locked and unlocked points" width="100%"><br><sub><b>Warps</b>: Home Points</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-progress-warps-survival-guides.png" alt="Warps page: Survival Guides by region" width="100%"><br><sub><b>Warps</b>: Survival Guides</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/064-progress-warps-outposts.png" alt="Warps page: Outpost warps by region" width="100%"><br><sub><b>Warps</b>: Outpost warps, Telepoints and Waypoints</sub></td>
</tr>
</table>

<table>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/thor/keyboard.png" alt="Keyboard tab: channel buttons and a text box" width="100%"><br><sub><b>Keyboard</b>: types into the chat line on the top screen (0.3.10)</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/wiki.png" alt="Wiki tab: a wiki page with back, forward, Home and Search" width="100%"><br><sub><b>Wiki</b>: the wiki on the bottom screen (0.3.10)</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/thor/gm.png" alt="GM tab: command buttons such as Pos, Goto, Bring, Zone and Weather" width="100%"><br><sub><b>GM</b>: standard LandSandBoat GM commands (0.3.10)</sub></td>
</tr>
</table>

<table>
<tr>
<td align="center" width="50%"><img src="docs/screenshots/thor/map-nm.gif" alt="Map tab: the map follows the player toward a notorious monster labelled with its name and distance" width="100%"><br><sub><b>Map</b>: follows you as you move; a notorious monster is labelled with its name and distance</sub></td>
<td align="center" width="50%"><img src="docs/screenshots/thor/items-scroll.gif" alt="Items tab: the inventory list scrolling down and back up" width="100%"><br><sub><b>Items</b>: the list scrolls with a swipe</sub></td>
</tr>
</table>

Also:

- **Controller control of the bottom screen**: Select + R3 (by default) moves a hand cursor over the companion; the
  game gets no pad input meanwhile.
- **ThorLaunch**: a launcher that opens on the bottom display (Cocoon, for example) starts the game on the top one.
- **Any second display**: the companion adapts to any second display Android exposes, not only the Thor's.
- **Switching it off**: Config → Settings → Screen (classic) or Settings → Graphics → Display, under Window (modern) → **Second screen**. The Companion settings mentioned above are on the same Screen page.
  With no second display, or with the companion off, the app behaves like vana-client.
- **Export diagnostics** on the same page writes `Download/vana-thor-diagnostics.txt` (displays, inputs and recent
  logs) or `Download/vana-thor-config.json` (the settings, with passwords, tokens, logins and server addresses
  removed).

### Auto Wide Scan

The Map tab's **Scan** control, on the tools sheet, can run Wide Scan by itself every 15 or 20 seconds while the Map tab is showing (never
during events, zoning, tracking, or with the app in the background). That sends the Wide Scan request to the server
without you pressing anything. **Some servers treat automatic scanning as botting**, so it is off for a new
install; check your server's rules before you turn it on. An existing setting is kept.

## Install on the Thor

1. Download the latest `vana-thor-<version>.apk` from this repository's **Releases** page. Check its SHA-256 against
   the release notes if you like.
2. Allow your browser (or file manager) to install apps if Android asks (Settings → Apps → your browser → Install
   unknown apps), then open the APK. Or over USB: `adb install -r vana-thor-<version>.apk`.
3. It is a separate app, **vana-thor** (`org.vanaclient.thor`), so it sits beside an existing vana-client without
   touching its settings or logins.
4. First start: grant **All files access** when asked (the game files are read from shared storage), then point it at
   the game files. You need FINAL FANTASY XI's files from **your own** Square Enix installation: the first-start
   screen can open PlayOnline's download page for Square Enix's installer, unpack an installer you downloaded, or use
   an existing install. See [android/README.md](android/README.md).
5. Connect to a LandSandBoat server you have an account on (Server Type: Private).

**Updates are installed by you.** Once a day the app asks GitHub whether a newer vana-thor release is out; when one
is, the title screen shows **Update**, and the window names the version and its title. Update there opens the
release page in your browser: the app itself downloads and installs nothing. Download the APK from that page and
install it over the old one; settings are kept. Config → Settings → Screen → **Update check** turns the check off, and **Test
builds** also offers pre-releases. Releases are signed with vana-thor's own key, so an update installs over an
earlier vana-thor release, but not over a build signed with another key.

## Privacy

vana-thor adds two features that use the network beyond the game server (the client's own network use is
described in the upstream README):

- The **update check** (on by default; Config → Settings → Screen → Update check): at most once a day, one request to GitHub's
  public API for this repository's release list (`api.github.com/repos/Cocien/vana-thor/releases`). It carries no
  account, token or device detail, only what any web request shows (your IP address and the client's user agent,
  `vana-client/<version>`). A new install first asks five minutes after the title screen has come up, so the switch
  can be turned off before anything is sent. A check that fails is tried again an hour later, a few times.
- The **Wiki** tab loads BG-Wiki live (www.bg-wiki.com and the sites its pages load from), only while the tab is
  open; the page is paused when you leave the tab or switch the second screen off.

## Building

You need:

- Rust (stable) with the `aarch64-linux-android` target, and `cargo-ndk` (`cargo install cargo-ndk`)
- JDK 17
- Gradle 8.9 or newer
- the Android SDK with NDK 27.1.12297006

Point the build at them with the standard environment variables: `ANDROID_HOME` (default `~/Android/Sdk`),
`ANDROID_NDK_HOME` (default `$ANDROID_HOME/ndk/27.1.12297006`), `JAVA_HOME`, and `GRADLE` if `gradle` is not on your
`PATH`. Then:

```
release/build-android-apk.sh                                   # debug-signed, for quick tests
VANA_ANDROID_APK_VARIANT=release VANA_ANDROID_RELEASE_TAG=thor-0.6.4 \
  release/build-android-apk.sh                                 # release build
```

The APK lands in `target/assets/vana-client-android-aarch64.apk`. `VANA_ANDROID_RELEASE_TAG` sets the version name,
and the Android `versionCode` comes from it (`thor-x.y.z` → x·10000 + y·100 + z), so an older build can't be
installed over a newer one.

A release build is signed with the keystore named in `android/local.properties` or the `VANA_ANDROID_KEYSTORE*`
environment variables (see [android/README.md](android/README.md) and `android/gen-signing-key.sh`); without one it
falls back to the debug key. A build you sign yourself installs as a different app signature from the official
releases, so uninstall the official one first (which removes its settings).

Host tests for the companion: `cargo test -p vana-client --lib --no-default-features thor`.

The Camps tab is a development tool and is left out unless the crate is built with `--features dev-tools`.
`release/build-android-apk.sh` does that only when `VANA_DEV_TOOLS=1`.

The generated data files can be rebuilt with `tools/gen_nmcat.py` and `tools/gen_swipe_words.py --lsb <checkout>`;
each needs LandSandBoat data passed on the command line (see `--help`). The GM tab's name lists are a separate
file, not committed (it is that server's data):

```
python3 tools/gen_gmdata.py /path/to/land-sandboat --out gm-data.txt
```

Put `gm-data.txt` in the client's data folder. That folder is tried first. On Android it is also read from
`Download/gm-data.txt` and `vana-thor/gm-data.txt`, which use the same All files access the game files already
need. The file is read again at most once a minute, and only when its modified time or size changed, so adding
or replacing it does not need a restart. A file over 8 MB is ignored. A malformed line is skipped. Without the
file the pickers say so and the id fields remain. The generator's last column is the monster's species, which
the Bestiary shows as its family. A file written before that column still loads; those rows have no family.
Regenerate the file to fill it in. The Bestiary's own record is not this file: it is what this character has
seen, kept beside the config, and it is not committed.

`job-data.txt` is the same kind of file for blue-magic teachers, the server's blue learn check, fishing spots, automaton attachment modifiers and the upgrade steps the scripts actually implement. LandSandBoat is GPL-3.0 and vana-thor is MIT, so the file is built from your own checkout and is never committed or shipped:

```
python3 tools/gen_jobdata.py /path/to/land-sandboat --out job-data.txt
```

Put `job-data.txt` in the client's data folder. On Android it is also read from `Download/job-data.txt` and `vana-thor/job-data.txt`. A file over 8 MB, or one that is not job data, is ignored. A malformed line is skipped. Without the file the Pets attachment totals stay off and the rest of that page is unchanged. The Blue Magic page still lists spells: it compares the spell level with the Blue Mage level and the header says "levels only (no job-data.txt)", and it does not show teachers from the file. The Upgrades view on the Gear tab uses the file's upgrade steps. Without the file, or for a piece the server does not upgrade, the row stays the item-list line and the card says so.

The Progress tab's quest list is the same kind of file. LandSandBoat is GPL-3.0, so `quest-data.txt` is built
on your machine and is not part of vana-thor: it is not committed and it is not in the APK. The step list is
the idea used by FFXI-Questlog and PhoenixQuest; none of their text or code is included.

```
python3 tools/gen_questdata.py /path/to/land-sandboat --out quest-data.txt
```

Put `quest-data.txt` in the client's data folder. On Android it is also read from `Download/quest-data.txt`
and `vana-thor/quest-data.txt`. A file over 8 MB, or one that is not quest data, is ignored and the tab says
to see this page. A quest the scripts do not describe is listed by name only.

Optional one-line walkthroughs come from a local checkout of
[jintawk/ffxi-chronicle](https://github.com/jintawk/ffxi-chronicle) (BSD-3). That text is BG-Wiki's
(CC BY-NC-SA). It is written only into your local `quest-data.txt` and is never committed or shipped:

```
python3 tools/gen_questdata.py /path/to/land-sandboat --chronicle /path/to/ffxi-chronicle --out quest-data.txt
```

Without that checkout, each step is the NPC, item or key item the script names. After a dependency change, run
`tools/gen_crate_licenses.py` to refresh the crate licence list and texts.

## Testing on the device

```
adb logcat -s VanaThor:I vana_client:I
```

At start, `VanaThor` logs every display once, then which one it picked:

```
display id=0 name=Built-in Screen size=1920x1080 ... presentation=false own=true
display id=4 name=Screen-2 size=1240x1080 ... presentation=true own=false
companion display id=4
```

On the Thor the bottom screen is display 4 (1240×1080, flagged as a presentation display). `no second display`
means Android exposed only one display to the app. Rust then logs `thor: companion surface <W>x<H> <format>` once
the bottom screen is drawing.

## Companion window on PC

On Windows and Linux the companion pages can open in a second window of the game. It is off until you turn
**Companion window** on in Settings, or start with `--companion-window`. The window is titled
"vana-client companion". It opens beside the game when the monitor has room, otherwise over it, and it remembers
where you left it. The default size is the Thor's bottom screen, 1240×1080, and it can be resized.

Left click is a touch. The wheel scrolls the list under the pointer. Right click is Back. Typing works in the
text fields (chat, find, pin names) while that window is focused. The game window's mouse and keyboard stay on
the game.

Closing the companion window hides it until the next time the game starts, as long as the setting stays on.
Closing the game closes both. The Wiki tab opens the page in your browser. Settings that exist only on the Thor,
such as moving the crossbar onto the game screen, stay as they are there; the held crossbar layer still follows
the gamepad.

## How it works

- `android/app/src/main/java/org/vanaclient/ThorScreen.java` finds the other display with `DisplayManager`, shows a
  `Presentation` holding a `SurfaceView` there, and hands the surface and touch events to Rust over JNI. The Wiki
  tab adds a `WebView` beside that surface, only while the tab is open.
- `crates/vana-client/src/client/thor.rs` turns that surface into a second wgpu surface on the game's own GPU device
  and draws the tabs with the client's menu frames and font after each game frame: 30 fps while you're touching it
  (or flinging, or holding a crossbar layer), 10 fps while the world changes on its own, and 5 fps when idle. It reuses the client's map, equipment sets, inventory and party roster.
  The pages are in `thor_ui.rs`, `thor_logic.rs`, `thor_map.rs`, `thor_chat.rs`, `thor_time.rs`, `thor_guides.rs`, `thor_lists.rs`, `thor_quests.rs`, `thor_loot.rs`, `thor_bestiary.rs`, `thor_cross.rs`, `thor_focus.rs` and `thor_page.rs`.
- The hooks into the client are small: `mod.rs` (calls after each frame), `android.rs` (wakes and surface
  lifecycle), `config.rs` (the companion's settings), the settings rows, `updater.rs` (no upstream APKs) and `thor_update.rs` (the check for a newer vana-thor release).

## Credits and licence

- [vana-client](https://github.com/lenonk/vana-client) by lenonk, and its Android port by
  [arusiasotto](https://github.com/arusiasotto/vana-client). Both are under the [MIT License](LICENSE), which this
  fork keeps unchanged; vana-thor's own changes are under the same licence.
- [LandSandBoat](https://github.com/LandSandBoat/server), the server these clients talk to. Only facts and names
  were extracted from its data: the monster, item, spell and zone names and the zone and monster ids in
  `nmcat_data.rs` and the swipe word list. No LandSandBoat code or creative text is included, and these generated
  files are distributed under vana-thor's MIT licence.
- The English swipe words come from [SCOWL](http://wordlist.aspell.net/) by Kevin Atkinson and the lists it draws
  on; its full notice is in [tools/SCOWL-COPYRIGHT](tools/SCOWL-COPYRIGHT).
- Fonts, Android libraries (AndroidX) and Rust crates keep their own licences: see
  [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Release APKs carry those notices and the full licence texts
  under `assets/licenses/`.

This is an unofficial fan project, not affiliated with, endorsed by or supported by Square Enix. FINAL FANTASY is a
registered trademark of Square Enix Holdings Co., Ltd. No game files are included: the app reads them from your own
installation. The repository does contain names from the game (NM, item, spell and zone names, as above).
