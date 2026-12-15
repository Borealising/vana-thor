<p align="center"><img src="assets/vana-client.png" alt="vana-client icon" width="120"></p>

# vana-thor

A fork of [vana-client](https://github.com/lenonk/vana-client) for the **AYN Thor**, the dual-screen Android
handheld. vana-client is a native FINAL FANTASY XI client, written in Rust, for
[LandSandBoat](https://github.com/LandSandBoat/server) (LSB) servers. vana-thor runs the game on the top screen as
usual and turns the bottom screen into an FFXI companion that reads the game's own state directly: no server add-on,
no extra lag.

vana-thor is built on [arusiasotto/vana-client](https://github.com/arusiasotto/vana-client), the Android port of
lenonk's client (branch `android`; vana-thor 0.4.0 is based on vana-client 1.0.16, tag `android-v1.0.16-rc7`).
Everything the client itself does (login, zones, menus, mods, controls) is documented in the upstream README, kept
here as [docs/vana-client-README.md](docs/vana-client-README.md).

It is meant for LandSandBoat servers, not for Square Enix's retail servers.

## Features

The bottom screen has these tabs:

| Tab | Shows |
|---|---|
| **Map** | The zone map from the game's files (including map packs installed through Settings → Mods), north up and centred on you, with your facing, party members, your target and nearby mobs and NPCs. Notable monsters (NMs) are labelled by name. Pinch or +/- to zoom; filters for players, NPCs, mobs and NMs. Wide Scan results are drawn too, with an optional **Auto Wide Scan** (off by default, see below). |
| **Gear** | Equipped slots as icons in the retail 4×4 grid; tap a slot for the item's description. Beside it, the status panel: jobs, HP/MP, attributes, attack, defence and elemental resistances, and the matching equipment set's name. |
| **Party** | Your target, and every party member's HP, MP and TP on retail gauges. Members in another zone are dimmed. |
| **Items** | Each unlocked bag (inventory, mog safe, storage, locker, satchel, sack, case, wardrobes) with used/max, a gil total and the item list; tap an item for its description. A Sort button uses the client's own sort. |
| **Keyboard** | An on-screen keyboard that types into the chat line on the top screen: say, party, linkshell, shout and tell channels, swipe typing with word guesses, quick-command chips (`/sea all`, `/pcmd leave`, …) you can edit and pin, and recent commands. It can also show a text box for Android's own keyboard (Gboard etc.). |
| **Chat** | The chat log with channel tabs (All, Say, Shout, Party, Linkshells, Tell, Emote, System, Battle), unread counts, a find filter and Reply. |
| **Wiki** | [BG-Wiki](https://www.bg-wiki.com/) in a page on this screen, with the quests and missions from your log as quick links. Ads and trackers are filtered out. BG-Wiki describes retail; your server can differ. |
| **Time** | Vana'diel time and date, the day's element, the moon, this zone's weather and your local time. Below that, the next boat and airship, and whether each guild is open. Airships are one row each way. Those hours are a fixed timetable: the client is not sent one. The tab updates once a Vana'diel minute. Companion settings can hide it. |
| **Progress** | Survival guides by region and zone, unlocked or not, from the list the client already receives. A star is kept in the config folder, and starred guides are listed first. Travel is offered only while you are in a survival guide's own menu, and it sends that menu's option. Otherwise the page names the nearest unlocked guide in this zone. The same tab lists warps, spells, trusts, maps, key items and skills, each as done out of total, with all or missing. Quests and missions are there too: current, by nation or expansion, and completed. A step ticks when the game can already see that it is done. Tap one for its NPCs, with distance and a guide line while you are in that zone. One pin is kept beside the config, and its next step is one line under the help text on the top screen. Those lists fill from state the client already has. Companion settings can hide the tab, and can hide the pin line. |
| **Treasure** | The treasure pool: each item's icon, name, quantity, time left (five minutes from when this client first saw the drop), the highest lot and yours, or Pass. Tap an item for the description the item window already shows. Lot, Pass, Lot all and Pass all send the same packets as the game's own Treasure window, and only for items still waiting in the pool. An empty pool says "Nothing in the treasure pool." Below that, the catalogue mod Loot Rules: its own on, pass-the-rest, drop and stack switches, read and written through that mod's settings. If Loot Rules is not installed or is turned off, the section says so and **Install loot-rules** uses the existing mod install. When Loot Tracker is installed, recent drop lines from its saved file (or its open window) are listed; otherwise the section says it is not installed. Companion settings can hide the tab. |
| **Bestiary** | Monsters this character has seen and defeated, one row per kind. Unseen is a silhouette and "???". Seen shows the name, family, zone and level range. Defeated adds how many times and the date of the first one. Seen means the monster was in the entity list or on Wide Scan. Defeated means LandSandBoat's defeat line (you, your party or your pet defeats the monster) or the monster falling to the ground while it is claimed by you or your party. Your own death is not a defeat. Filters: this zone or every zone (this zone first), family, and NMs, with seen and defeated counts for the zone and overall. Families, level ranges and which monsters are NMs come from `gm-data.txt` (see Building). Without that file, seen monsters still list with their name and zone, and the page points here. The record is one file per character beside the config (`thor-bestiary/`). Companion settings can hide the tab. |
| **Crossbar** | Hotbars' gamepad sets for the job you are on: LT, RT, and both together. Each set is two diamonds, the d-pad and the face buttons, with the action's icon, name, and recast. A slot that is still counting down, short of MP, short of TP, or not usable is dimmed the same way as on the game screen. Hold that trigger, then the button, and Hotbars runs the slot. The trigger you are holding is highlighted here. Tap a slot to put a spell you know, a job ability, a weapon skill, an item you are carrying, one of the game's macros, or a Hotbars library macro on it, or to clear it. That is saved in Hotbars' own macro file for this main job and sub job. L1, R1, L3 and R3 stay in Hotbars' manager. If Hotbars is not installed or not on, the tab offers to install it and turn it on, and switches it to gamepad mode. Companion settings can hide the crossbar on the game screen. LT and RT still run the slots, and they are not taken by a tap on this screen. |
| **GM** | Buttons for standard LandSandBoat GM commands (`!pos`, `!goto`, `!bring`, `!zone`, `!speed`, …), sent as chat lines. The tab is off until Companion settings → GM tab is on, including on an install that already used it. Zone, Spawn and Goto id pick by name when `gm-data.txt` is in the data folder (see Building); without it they still take an id. They only work for a character with GM rights on the server. World-changing commands ask for a second tap. A server menu (`!menu`, `!quest`, `!mission`) opens on this screen while the companion is up. |
The tabs wrap to the width of the panel, or collapse to a Menu button on a narrow or portrait screen, and are drawn
like the game's own menus. Taps on the bottom screen stay there: they never move your character or reach the game.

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
- **Switching it off**: Config → Screen (classic) or Config → Display, under Window (modern) → **Second screen**.
  With no second display, or with the companion off, the app behaves like vana-client.
- **Export diagnostics** on the same page writes `Download/vana-thor-diagnostics.txt` (displays, inputs and recent
  logs) or `Download/vana-thor-config.json` (the settings, with passwords, tokens, logins and server addresses
  removed).

### Auto Wide Scan

The Map tab's **Scan** button can run Wide Scan by itself every 15 or 20 seconds while the Map tab is showing (never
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
install it over the old one; settings are kept. Config → Screen → **Update check** turns the check off, and **Test
builds** also offers pre-releases. Releases are signed with vana-thor's own key, so an update installs over an
earlier vana-thor release, but not over a build signed with another key.

## Privacy

vana-thor adds two features that use the network beyond the game server (the client's own network use is
described in the upstream README):

- The **update check** (on by default; Config → Screen → Update check): at most once a day, one request to GitHub's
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
VANA_ANDROID_APK_VARIANT=release VANA_ANDROID_RELEASE_TAG=thor-0.4.0 \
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

## How it works

- `android/app/src/main/java/org/vanaclient/ThorScreen.java` finds the other display with `DisplayManager`, shows a
  `Presentation` holding a `SurfaceView` there, and hands the surface and touch events to Rust over JNI. The Wiki
  tab adds a `WebView` beside that surface, only while the tab is open.
- `crates/vana-client/src/client/thor.rs` turns that surface into a second wgpu surface on the game's own GPU device
  and draws the tabs with the client's menu frames and font after each game frame: 30 fps while something changes
  or you're touching it, 5 fps when idle. It reuses the client's map, equipment sets, inventory and party roster.
  The pages are in `thor_ui.rs`, `thor_logic.rs`, `thor_chat.rs`, `thor_focus.rs` and `thor_page.rs`.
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
