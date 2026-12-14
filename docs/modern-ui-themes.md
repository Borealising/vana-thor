# Modern UI themes

The modern UI's look is a theme: a TOML file naming colours, fonts, sizes and how the chrome is drawn. No Lua mod is
needed. Pick one in Settings > Interface > Theme (config `modern_theme`).

Ten themes are built in (`crates/vana-client/assets/modern/themes`):

- **Bronze**: the production pack's bronze frames, charcoal and gold. Every other theme starts from it.
- **Neon** (the default): deep navy glass, cyan and violet edges, glowing gauges, open animations.
- **Retro 1 Blue .. Retro 8 Teal**: the game's windows, one theme per game window style (1 Blue, 2 Steel, 3 Dusk,
  4 Slate, 5 Smoke, 6 Navy, 7 Sand, 8 Teal): its background and frame, the menu hand on the cursor's row, buttons and
  fields as small game frames. The classic UI's window setting (Config) never changes them, and they never change it.

Every window the modern UI shows follows the theme, from the first-run window and the login screen on: the lobby's
windows, pop-ups, and the game-drawn windows the modern UI still shows (their frame is the theme's: its drawn style, or
the Retro themes' window style).

## Making a theme

Themes on disk live in the `themes` folder of vana-client's data (`~/.local/share/vana-client/themes` on Linux;
`VANA_THEMES_DIR` points elsewhere). A theme is either a folder holding `theme.toml` and the fonts and PNGs it uses,
or a single `NAME.toml`. Its name is the folder's or file's name; a folder and a file by one name are the folder's theme.

A theme names only what it changes. `base` picks the theme it starts from (Bronze when left out; a base that leads
back to the theme is reported and Bronze is used there):

```toml
base = "Neon"

[palette]
accent = "#ff8a3d"
accent2 = "#ff3d8a"
glow = "#ff8a3d"
```

Saved edits apply while the game runs: the file is checked every second.

## Sections

### `[palette]`

Colours as `"#rrggbb"` or `"#rrggbbaa"`.

| Name | Used for |
|---|---|
| `charcoal`, `surface` | Dark backgrounds: tracks, fields, tab faces |
| `panel_top`, `panel_bottom` | A drawn window's background, top to bottom (Panel Opacity applies) |
| `bronze` | Lines and borders |
| `gold` | Titles, highlighted labels, the open tab |
| `text`, `muted` | Body text, quiet text |
| `focus` | The keyboard cursor, the window with the keys |
| `accent`, `accent2`, `glow` | The drawn styles' edges, gradients and glows |
| `alert` | Alert windows |
| `valid`, `invalid` | Drop targets |
| `hp`, `mp`, `tp`, `cast`, `experience`, `experience_capped` | Gauges |
| `badge_text`, `phrase` | The unread badge's text, auto-translate phrases in the chat line |
| `timer_long`, `timer_mid`, `timer_short`, `timer_end` | Timers by time left (30 s, 20 s, 10 s, less) |
| `scan_player`, `scan_npc`, `scan_monster` | Wide Scan's kinds |
| `minimap_self`, `minimap_target` | The minimap's arrow for the player and its target ring |
| `cursor_box`, `net_good`, `net_fair`, `pointer_far` | Status icon cursor, network meter, target arrow out of range |

Game colours (chat lines, the game's text colours, mods' colours) are not theme colours.

### `[fonts]`

Roles `body`, `title`, `label` (bar labels, party names), `name` (names out of the zone) and `mono` (logs). A value is
a bundled face (`FiraSans-Regular`, `FiraSans-SemiBold`, `Inter-SemiBold`, `Inter-BoldItalic`,
`JetBrainsMono-Regular`) or a `.ttf` / `.otf` file in the theme's folder. A system Japanese font stays the last fallback.

### `[sizes]`

Text sizes in points: `ui` (body), `title`, `small`.

### `[style]`

| Key | Values |
|---|---|
| `frame` | Window frames: `pack`, `hairline`, `gilt`, `corners`, `shadow`, `neon`, `retail` |
| `rows` | Menu rows: `framed`, `hairline`, `soft`, `gilt`, `bevel`, `neon`, `retail` |
| `controls` | Buttons, fields, item slots, tabs: `pack`, `neon` or `retail` |
| `gauges` | HP / MP / TP and the other bars: `pack` or `neon` |
| `radius` | Corner radius of the drawn styles (0 .. 24) |
| `glow` | Glow strength (0 .. 2) |
| `border` | Border width (0 .. 4) |
| `anim` | Open animations and the neon light: 0 off, 1 normal, 2 twice as fast |
| `window` | The game window style the `retail` chrome draws: 1 .. 8 |

### `[sprites]`

Any pack sprite by its manifest id, replaced by a PNG in the theme's folder. It keeps the pack's size and insets, and
is drawn as that sprite in every style:

```toml
[sprites]
"icons/warning" = "warning.png"
"controls/button_normal" = "button.png"
```

The pack's window frames are not sprites: a theme changes them through `style.frame` and the palette.

## Lua mods

A mod's `ui.skin` changes (sprites, colours, frames) go over the theme, so they still apply whichever theme is picked.
