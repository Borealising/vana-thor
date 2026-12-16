//! Gamepad focus for the companion. Pure: layouts in, a direction out. The game's pad word is decided
//! here too, so a test can show the game receives nothing while the companion has the pad.
//!
//! Select+R3 is the default chord. Retail binds those buttons on their own (Select hides windows, R3 is
//! first person) and neither the retail map nor this client uses them together. Holding Select is the
//! other choice (`Config::thor_focus_combo`).

use super::gamepad;
use super::thor_logic::{self, ScreenLayout};

/// Select (virtual 15) and R3 (virtual 13) on an XInput, SDL or Android pad.
pub const SELECT: u8 = 15;
pub const R3: u8 = 13;
/// Slots those buttons take on the default maps (R3 first person, Select hide windows).
const SLOT_R3: u8 = 14;
const SLOT_SELECT: u8 = 16;

const REPEAT_DELAY: u32 = 280;
const REPEAT_EVERY: u32 = 140;
const STICK_MOVE: f32 = 0.55;
/// How long Select is held back so Select+R3 can still form. A shorter press is replayed.
const CHORD_WINDOW: u32 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combo {
    /// Select held and R3 pressed.
    SelectR3,
    /// Select held for about 600 ms.
    LongSelect,
}

impl Combo {
    pub fn from_config(v: u8) -> Self {
        if v == 1 { Self::LongSelect } else { Self::SelectR3 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wid {
    Tab(u8),
    Menu,
    /// The floating bar's More button.
    NavMore,
    /// Shrink, or the corner button that expands the bar.
    NavShrink,
    /// The More sheet's close button.
    NavClose,
    Zoom(u8),
    Filter(u8),
    /// The Map tab's Auto Wide Scan button.
    AutoScan,
    /// The Map tab's names button, beside the filters.
    MapNames,
    /// The pins list, freehand drawing, and clearing those lines.
    MapPins,
    MapDraw,
    MapClear,
    /// Opens the map tools sheet.
    MapTools,
    /// Closes that sheet.
    MapToolsClose,
    Map,
    Gear(u8),
    Status,
    /// Job levels and crafts, under the grid or under the stats.
    Levels,
    Bag(u8),
    Sort,
    /// The game's sort of the open bag (c2s 0x03A).
    Pack,
    Item(u16),
    List,
    Party(u8),
    Channel(u8),
    Key(u16),
    Chip(u8),
    Search,
    Wiki(u8),
    Quest(u8),
    Web,
    Close,
    Page(u8),
    /// A swipe suggestion on the preview line.
    Swipe(u8),
    /// A channel tab on the chat log.
    ChatTab(u8),
    /// One wrapped row of the chat log. The index is the row in the filtered list.
    ChatLine(u16),
    ChatReply,
    ChatJump,
    /// One emote button. The index is into `thor_chat::EMOTES`.
    Emote(u8),
    /// The motion-only chip on the Emote channel.
    EmoteMotion,
    /// One GM command button. The id matches `thor_page::press_gm`.
    Gm(u8),
    /// One Camps header button.
    Camp(u8),
    /// One spot action. `sub` is on/off, radius down, radius up, or remove.
    Spot(u8, u8),
    /// A recent name on the GM page.
    Pick(u8),
    /// One row of a GM picker. The index is into the list that was drawn.
    GmRow(u16),
    /// The monster picker's zone button.
    GmZone,
    /// Leave the picker, or return from the zone list to the monsters.
    GmBack,
    /// "Type an id" or "Type a name" under a picker.
    GmFallback,
    /// One row of a server menu (`!menu`, `!quest`, `!mission`) drawn over the companion.
    Prompt(u8),
    /// That menu's Back, which cancels.
    PromptBack,
    /// A Home Point or survival-guide row. `sub` is 0 for the star and 1 for travel.
    Guide(u16, u8),
    /// A Warps group chip. 0 home points, 1 survival guides, 2 outpost warps, 3 telepoints, 4 waypoints.
    Warp(u8),
    /// A Progress section, its filter, or a quest-bar button.
    /// Sections are 1..4 and 6..7. 0 was Guides and 5 was Maps; both open Warps.
    /// 8 all, 9 missing, 10 current, 11 missions, 12 completed, 13 back, 14 pin, 15 fold.
    Prog(u8),
    /// A Time tab departure filter. 0 all, 1 ferries, 2 airships, 3 manaclipper.
    Time(u8),
    /// One quest row. `sub` 0 opens it, 1 is its Guide button.
    QuestStep(u16, u8),
    /// One treasure-pool row. The index is the pool slot.
    Pool(u8),
    /// Lot (0) or Pass (1) on one treasure row. The first value is the pool slot.
    RowBubble(u8, u8),
    /// Lot, Pass, Lot all, Pass all.
    Loot(u8),
    /// Floating Lot (0) or Pass (1) above the bar.
    Bubble(u8),
    /// A Loot Rules switch, or 4 for Install loot-rules.
    Rule(u8),
    /// Opens the Loot Rules sheet.
    LootRules,
    /// Back from that sheet to the pool.
    RulesBack,
    /// Bestiary filters: 0 zone, 1 family, 2 NMs.
    Beast(u8),
    /// One Bestiary row. The index is into the list that was drawn.
    BeastRow(u16),
    /// One crossbar slot. The index is the layer times 8 plus the button.
    Cross(u8),
    /// A Crossbar setup, category, or Back button.
    CrossBar(u8),
    /// One row of the Crossbar picker.
    CrossRow(u16),
    /// Commands or Job on the short Pets page.
    JobChip(u8),
    /// One Pets row. The index is into the lines last drawn.
    JobRow(u16),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widget {
    pub id: Wid,
    pub rect: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// What the companion should do with one pad edge. Scrolling is the right stick, still in -1 ..= 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Move(Dir),
    Activate,
    Back,
    Tab(i8),
    Zoom(i8),
    Backspace,
    Space,
    Send,
    Web(Dir),
    WebOpen,
    Scroll(f32, f32),
    /// L1 / R1 on a chat channel. All's L1 and Battle's R1 are `Tab`, so the shoulders can leave Chat.
    Channel(i8),
    /// R3, while Select is not held. Folds or opens the floating bar.
    Fold,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hold {
    dir: Option<Dir>,
    dir_ms: u32,
    zoom: i8,
    zoom_ms: u32,
    /// R3 is down. Fold waits for the release.
    r3_down: bool,
    /// Select was down at some point during this R3 press, or R3 was already held when focus arrived.
    r3_tainted: bool,
}

impl Hold {
    pub const fn fresh() -> Self {
        Self { dir: None, dir_ms: 0, zoom: 0, zoom_ms: 0, r3_down: false, r3_tainted: false }
    }
}

/// One companion page, as the layout functions already describe it.
#[derive(Clone, Copy, Debug)]
pub struct FocusIn {
    pub tab: u8,
    pub menu_open: bool,
    pub help: bool,
    pub help_rows: usize,
    /// More than one page shows the < and > buttons. The row count only sizes the card.
    pub help_pages: usize,
    pub search: bool,
    /// Config Keyboard -> Android: the Keyboard tab shows the Android page (channels and Java's box), not keys.
    pub android: bool,
    pub sym: bool,
    pub external: bool,
    pub bags: usize,
    pub party: usize,
    pub items: usize,
    pub chips: usize,
    /// Recent names drawn on the GM page, at most 6.
    pub names: usize,
    pub quests: usize,
    /// Swipe suggestions drawn on the preview line.
    pub swipes: usize,
    pub menu_scroll: f32,
    pub gear_scroll: f32,
    pub bag_scroll: f32,
    pub key_scroll: f32,
    pub party_scroll: f32,
    pub list_scroll: f32,
    /// Wrapped rows the chat log is showing, and the index of the first.
    pub chat_lines: u16,
    pub chat_line0: u16,
    pub chat_reply: bool,
    pub chat_jump: bool,
    pub chat_find: bool,
    pub chat_tab_scroll: f32,
    /// The open channel. Emote is the one with the button grid.
    pub chat_channel: u8,
    pub chat_emote_scroll: f32,
    /// Rows the log is shifted down so the oldest line clears the pill.
    pub chat_clear: u16,
    /// The Camps page's lsb-bots note has a row of its own (it did not fit beside the level band).
    pub camp_note_row: bool,
    /// The GM tab is in the row. Tests that build a page with `..default()` keep it on.
    pub gm_tab: bool,
    /// The Time tab is in the row. Tests that build a page with `..default()` keep it on.
    pub time_tab: bool,
    /// The Progress tab is in the row. Tests that build a page with `..default()` keep it on.
    pub progress_tab: bool,
    /// The Treasure tab is in the row. Tests that build a page with `..default()` keep it on.
    pub treasure_tab: bool,
    /// The Loot Rules sheet covers the pool.
    pub rules_open: bool,
    /// The Bestiary tab is in the row. Tests that build a page with `..default()` keep it on.
    pub bestiary_tab: bool,
    /// The Pets tab is in the row. Off in `default()`, so a test page does not grow a job tab.
    pub pets_tab: bool,
    /// Saved for a later build. The tab stays hidden this stage even when this is on.
    pub blue_tab: bool,
    /// Saved for a later build. The tab stays hidden this stage even when this is on.
    pub fishing_tab: bool,
    /// 0 commands, 1 job.
    pub pets_chip: u8,
    /// 2 when the short page draws Commands | Job.
    pub job_chips: usize,
    /// Command rows the Pets page is showing.
    pub job_cmd: usize,
    /// Job rows the Pets page is showing.
    pub job_rows: usize,
    /// The Bestiary detail card is open. Focus stays on Close.
    pub beast_card: bool,
    /// Wrapped lines in that card. Sizes the plate the same way the paint does.
    pub beast_lines: usize,
    /// A blue spell card is open. Focus stays on Close, the same way the Bestiary card does.
    pub blue_card: bool,
    /// Lines in that card.
    pub blue_lines: usize,
    /// 0 equipped, 1 upgrades. The Gear tab's chips.
    pub gear_view: u8,
    /// The upgrade path card is open. Focus stays on Close.
    pub upgrade_card: bool,
    /// Lines in that card. Sizes the plate the same way the paint does.
    pub upgrade_lines: usize,
    /// Scroll of the upgrade list, in layout px.
    pub upgrade_list: f32,
    /// Top of the drawn target strip, in layout px. Negative when the strip is not drawn.
    pub gear_stop: f32,
    /// Data rows on the Bestiary list.
    pub beast_n: usize,
    /// The gm-data note has a row under the header.
    pub beast_note: bool,
    /// A GM picker is using the keyboard page: keys sit under the list.
    pub picker: bool,
    /// The monster picker shows a zone button above the list.
    pub picker_zone: bool,
    /// Rows in the picker list. The pad steps the ones on screen.
    pub picker_rows: usize,
    /// Options in the server menu covering this page. Zero means the page's own controls.
    pub prompt: usize,
    /// Scroll of that menu, in layout px.
    pub prompt_scroll: f32,
    /// Pinned tabs on the floating bar, and how many of `nav_pins` count.
    /// The bar draws five. The extra slots keep a hidden job pin.
    pub nav_pins: [u8; thor_logic::NAV_PIN_SAVED],
    pub nav_n: u8,
    pub nav_shrunk: bool,
    /// The More sheet covers the page.
    pub nav_sheet: bool,
    /// The map tools sheet covers the map.
    pub map_tools: bool,
    /// Freehand drawing is on, so the tools spot is the Done plate.
    pub draw_on: bool,
    /// The loot slot is held above the bar, including while a press hides the drawing.
    pub loot_card: bool,
    /// Lot and Pass take a hit. False while a press hides the card.
    pub loot_drawn: bool,
    /// Extra bottom inset while the target strip is drawn, on top of the bar and the loot card.
    pub target_pad: f32,
    /// Chat's log and emote grid end at this y when it is zero or more. Negative means they are not lifted.
    pub chat_stop: f32,
}

impl Default for FocusIn {
    fn default() -> Self {
        Self {
            tab: 0,
            menu_open: false,
            help: false,
            help_rows: 4,
            help_pages: 1,
            search: false,
            android: false,
            sym: false,
            external: false,
            bags: 6,
            party: 6,
            items: 8,
            chips: 4,
            names: 0,
            quests: 3,
            swipes: 0,
            menu_scroll: 0.0,
            gear_scroll: 0.0,
            bag_scroll: 0.0,
            key_scroll: 0.0,
            party_scroll: 0.0,
            list_scroll: 0.0,
            chat_lines: 3,
            chat_line0: 0,
            chat_reply: false,
            chat_jump: false,
            chat_find: false,
            chat_tab_scroll: 0.0,
            chat_channel: 0,
            chat_emote_scroll: 0.0,
            chat_clear: 0,
            camp_note_row: false,
            gm_tab: true,
            time_tab: true,
            progress_tab: true,
            treasure_tab: true,
            rules_open: false,
            bestiary_tab: true,
            pets_tab: false,
            blue_tab: false,
            fishing_tab: false,
            pets_chip: 0,
            job_chips: 0,
            job_cmd: 0,
            job_rows: 0,
            beast_card: false,
            beast_lines: 1,
            blue_card: false,
            blue_lines: 1,
            gear_view: 0,
            upgrade_card: false,
            upgrade_lines: 1,
            upgrade_list: 0.0,
            gear_stop: -1.0,
            beast_n: 0,
            beast_note: false,
            picker: false,
            picker_zone: false,
            picker_rows: 0,
            prompt: 0,
            prompt_scroll: 0.0,
            nav_pins: thor_logic::pin_slots(&thor_logic::DEFAULT_NAV_PINS),
            nav_n: 5,
            nav_shrunk: false,
            nav_sheet: false,
            map_tools: false,
            draw_on: false,
            loot_card: false,
            loot_drawn: true,
            target_pad: 0.0,
            chat_stop: -1.0,
        }
    }
}

/// The pad the game is allowed to see this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    pub pad: u64,
    pub stick: [f32; 4],
    pub drop_events: bool,
    pub focused: bool,
    /// Focus moved to the companion on this frame. Held buttons are not presses.
    pub entered: bool,
    /// Focus left the companion on this frame. Buttons still held are not new presses for mods.
    pub exited: bool,
}

#[derive(Clone, Debug)]
pub struct Gate {
    companion: bool,
    select_ms: u32,
    /// The chord is down. It toggles once per hold.
    latched: bool,
    /// B just left the companion. Cancel stays out of the game until B is released.
    mute_b: bool,
    /// Select is held in the long-press combo. Its slot stays out of the game until that hold ends.
    armed: bool,
    /// This Select hold already toggled focus, so releasing it must not also hide windows.
    fired: bool,
    /// This Select hold was given to the game: R3 did not join within the chord window.
    yielded: bool,
    /// One frame of Select after a hold that never became the chord.
    replay: u64,
    /// Virtual buttons held across leaving the companion. Hidden from mods until each is released.
    mod_hold: Vec<u8>,
    /// Sticks and triggers held across leaving. A stick pair stays zero until `hypot(x, y)` is inside
    /// the round dead zone (at least 0.05). A trigger stays zero until it is inside that same floor.
    mod_axes: [bool; 6],
}

impl Gate {
    pub const fn new() -> Self {
        Self {
            companion: false,
            select_ms: 0,
            latched: false,
            mute_b: false,
            armed: false,
            fired: false,
            yielded: false,
            replay: 0,
            mod_hold: Vec::new(),
            mod_axes: [false; 6],
        }
    }

    /// B at the top of the companion. The game does not also see that B as cancel.
    pub fn give_back(&mut self) {
        self.companion = false;
        self.mute_b = true;
    }

    pub fn focused(&self) -> bool {
        self.companion
    }

    /// `screen_up`: the companion has a window. `capture`: the Controller window is waiting for a button,
    /// and it keeps the pad. `chord_slots`: the pad-word bits Select and R3 currently own.
    pub fn step(
        &mut self,
        buttons: &[u8],
        di: bool,
        pad: u64,
        stick: [f32; 4],
        chord_slots: u64,
        select_slots: u64,
        combo: Combo,
        dt_ms: u32,
        screen_up: bool,
        capture: bool,
    ) -> Route {
        if !screen_up {
            let exited = self.companion;
            let mod_hold = std::mem::take(&mut self.mod_hold);
            let mod_axes = self.mod_axes;
            *self = Self::new();
            self.mod_hold = mod_hold;
            self.mod_axes = mod_axes;
            let mut out = pass(pad, stick, false);
            out.exited = exited;
            return out;
        }
        if capture {
            return pass(pad, stick, self.companion);
        }
        let both = chord_down(buttons, di, pad);
        let select = select_down(buttons, di, pad);
        let was_in = self.companion;
        let mut entered = false;
        let mut toggled = false;
        match combo {
            Combo::SelectR3 => {
                if self.companion {
                    // Already on the companion: the chord toggles at once. Select is not the game's.
                    self.armed = false;
                    self.select_ms = 0;
                    self.yielded = false;
                    if both && !self.latched {
                        self.companion = false;
                        self.latched = true;
                        toggled = true;
                    }
                    if !both {
                        self.latched = false;
                    }
                    if !select {
                        self.fired = false;
                    }
                } else if select {
                    // Hold Select back while R3 can still join. After the window, it hides windows.
                    if !self.armed && !self.fired && !self.yielded {
                        self.armed = true;
                        self.select_ms = 0;
                    }
                    if self.armed {
                        self.select_ms = self.select_ms.saturating_add(dt_ms);
                        if both && !self.latched {
                            self.companion = true;
                            self.latched = true;
                            entered = true;
                            toggled = true;
                            self.armed = false;
                        } else if self.select_ms >= CHORD_WINDOW {
                            self.armed = false;
                            self.yielded = true;
                        }
                    }
                    if !both {
                        self.latched = false;
                    }
                } else {
                    if self.armed && !self.fired && select_slots != 0 {
                        self.replay = select_slots;
                    }
                    self.select_ms = 0;
                    self.latched = false;
                    self.armed = false;
                    self.fired = false;
                    self.yielded = false;
                }
            }
            Combo::LongSelect => {
                if select {
                    self.select_ms = self.select_ms.saturating_add(dt_ms);
                    self.armed = true;
                    if self.select_ms >= 600 && !self.latched {
                        self.companion = !self.companion;
                        self.latched = true;
                        entered = self.companion;
                        toggled = true;
                    }
                } else {
                    self.select_ms = 0;
                    self.latched = false;
                    if self.armed {
                        if !self.fired && !self.companion && select_slots != 0 {
                            self.replay = select_slots;
                        }
                        self.armed = false;
                        self.fired = false;
                    }
                }
            }
        }
        if toggled {
            self.fired = true;
        }
        let exited = was_in && !self.companion;
        if self.companion {
            return Route { pad: 0, stick: [0.0; 4], drop_events: true, focused: true, entered, exited: false };
        }
        let b_held = if di { pad & gamepad::bit(gamepad::slot::CANCEL) != 0 } else { buttons.contains(&0) };
        if self.mute_b && !b_held {
            self.mute_b = false;
        }
        // Select is held back while the chord can still form, and after a chord until that press ends,
        // so releasing R3 first does not hide windows. A short Select that never became the chord is
        // replayed for one frame. A long Select is held back the whole time.
        let hold_select = match combo {
            Combo::SelectR3 => self.armed || self.fired,
            Combo::LongSelect => self.latched || self.armed,
        };
        let mut strip = if hold_select { chord_slots | gamepad::bit(SLOT_R3) | gamepad::bit(SLOT_SELECT) } else { 0 };
        if self.mute_b {
            strip |= gamepad::bit(gamepad::slot::CANCEL);
        }
        let mut pad = pad & !strip;
        if self.replay != 0 {
            pad |= self.replay;
            self.replay = 0;
        }
        Route { pad, stick, drop_events: self.mute_b, focused: false, entered: false, exited }
    }

    /// Buttons and axes held while leaving the companion. Mods must not see them as a fresh press.
    /// `dead` is `gamepad_deadzone`: an axis inside it is already neutral to the game.
    pub fn note_exit_holds(&mut self, buttons: &[u8], axes: [f32; 6], dead: f32) {
        for &b in buttons {
            if !self.mod_hold.contains(&b) {
                self.mod_hold.push(b);
            }
        }
        for (i, j) in [(0, 1), (2, 3)] {
            if !pair_neutral(axes[i], axes[j], dead) {
                self.mod_axes[i] = true;
                self.mod_axes[j] = true;
            }
        }
        for i in 4..6 {
            if !trigger_neutral(axes[i], dead) {
                self.mod_axes[i] = true;
            }
        }
    }

    /// Buttons Lua should see. `on` false means the pad was not read, so a held button is not treated as released.
    pub fn mods_see(&mut self, buttons: &[u8], on: bool) -> Vec<u8> {
        if !on {
            return buttons.to_vec();
        }
        self.mod_hold.retain(|b| buttons.contains(b));
        buttons.iter().copied().filter(|b| !self.mod_hold.contains(b)).collect()
    }

    /// Axes Lua should see. A stick pair that was outside the round dead zone on the way out stays zero
    /// until both axes are back inside it. A trigger stays zero until it is below the same floor.
    pub fn mods_axes(&mut self, axes: [f32; 6], on: bool, dead: f32) -> [f32; 6] {
        if !on {
            return axes;
        }
        let mut out = axes;
        for (i, j) in [(0, 1), (2, 3)] {
            if self.mod_axes[i] || self.mod_axes[j] {
                if pair_neutral(out[i], out[j], dead) {
                    self.mod_axes[i] = false;
                    self.mod_axes[j] = false;
                } else {
                    out[i] = 0.0;
                    out[j] = 0.0;
                }
            }
        }
        for i in 4..6 {
            if self.mod_axes[i] {
                if trigger_neutral(out[i], dead) {
                    self.mod_axes[i] = false;
                } else {
                    out[i] = 0.0;
                }
            }
        }
        out
    }
}

impl Gate {
    /// What mods read through `input.pad` (the sticks as the button settings map them: movement X / Y, camera X / Y;
    /// and the buttons on the confirm, cancel and menu slots). While the companion has the pad they read as with no
    /// pad at all: centred sticks and no slots. A stick still held from the companion (the latch `mods_axes`
    /// clears once it is let go) keeps all four centred, since the settings decide which stick moves and which
    /// turns the camera.
    pub fn mods_mapped(&self, mapped: [f32; 4], slots: [Option<u8>; 3]) -> ([f32; 4], [Option<u8>; 3]) {
        if self.focused() {
            ([0.0; 4], [None; 3])
        } else if self.mod_axes[..4].iter().any(|&held| held) {
            ([0.0; 4], slots)
        } else {
            (mapped, slots)
        }
    }
}

/// Round stick dead zone, the same shape as `gamepad`. The band is at least 0.05 so a stick that
/// rests a hair off centre still counts as released when the configured zone is 0.
fn pair_neutral(x: f32, y: f32, dead: f32) -> bool {
    x.hypot(y) < dead.max(0.05)
}

/// Triggers use the stick's floor: the configured dead zone, and at least 0.05.
/// A pad that rests at 0.004 never reads exactly 0, and must not stay latched.
fn trigger_neutral(v: f32, dead: f32) -> bool {
    v.abs() < dead.max(0.05)
}

fn pass(pad: u64, stick: [f32; 4], focused: bool) -> Route {
    Route { pad, stick, drop_events: focused, focused, entered: false, exited: false }
}

fn chord_down(buttons: &[u8], di: bool, pad: u64) -> bool {
    if di {
        pad & gamepad::bit(SLOT_R3) != 0 && pad & gamepad::bit(SLOT_SELECT) != 0
    } else {
        buttons.contains(&R3) && buttons.contains(&SELECT)
    }
}

fn select_down(buttons: &[u8], di: bool, pad: u64) -> bool {
    if di { pad & gamepad::bit(SLOT_SELECT) != 0 } else { buttons.contains(&SELECT) }
}

/// The process-wide gate. The game thread is the only caller.
fn gate() -> std::sync::MutexGuard<'static, Gate> {
    static GATE: std::sync::Mutex<Gate> = std::sync::Mutex::new(Gate::new());
    GATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn focused() -> bool {
    gate().focused()
}

pub fn give_back() {
    gate().give_back();
}

pub fn note_exit_holds(buttons: &[u8], axes: [f32; 6], dead: f32) {
    gate().note_exit_holds(buttons, axes, dead);
}

pub fn mods_see(buttons: &[u8], on: bool) -> Vec<u8> {
    gate().mods_see(buttons, on)
}

pub fn mods_axes(axes: [f32; 6], on: bool, dead: f32) -> [f32; 6] {
    gate().mods_axes(axes, on, dead)
}

pub fn mods_mapped(mapped: [f32; 4], slots: [Option<u8>; 3]) -> ([f32; 4], [Option<u8>; 3]) {
    gate().mods_mapped(mapped, slots)
}

pub fn route(
    buttons: &[u8],
    di: bool,
    pad: u64,
    stick: [f32; 4],
    chord_slots: u64,
    select_slots: u64,
    combo: u8,
    dt: f32,
    screen_up: bool,
    capture: bool,
) -> Route {
    let dt_ms = (dt * 1000.0).clamp(0.0, 500.0) as u32;
    gate().step(
        buttons,
        di,
        pad,
        stick,
        chord_slots,
        select_slots,
        Combo::from_config(combo),
        dt_ms,
        screen_up,
        capture,
    )
}

/// Buttons and sticks into companion commands. `prev` is last frame's buttons. `web` is page focus.
pub fn commands(
    buttons: &[u8],
    prev: &[u8],
    axes: [f32; 6],
    hold: &mut Hold,
    tab: u8,
    channel: u8,
    web: bool,
    dt_ms: u32,
) -> Vec<Cmd> {
    let down = |b: u8| buttons.contains(&b);
    let was = |b: u8| prev.contains(&b);
    let edge = |b: u8| down(b) && !was(b);
    let mut out = Vec::new();
    if web {
        if edge(3) {
            out.push(Cmd::WebOpen);
        }
        if edge(0) {
            out.push(Cmd::Back);
        }
        let dir = if down(6) {
            Some(Dir::Up)
        } else if down(7) {
            Some(Dir::Down)
        } else if down(5) {
            Some(Dir::Left)
        } else if down(4) {
            Some(Dir::Right)
        } else {
            None
        };
        match dir {
            Some(d) if hold.dir == Some(d) => {
                hold.dir_ms = hold.dir_ms.saturating_add(dt_ms);
                if hold.dir_ms >= REPEAT_DELAY {
                    out.push(Cmd::Web(d));
                    hold.dir_ms = REPEAT_DELAY.saturating_sub(REPEAT_EVERY);
                }
            }
            Some(d) => {
                hold.dir = Some(d);
                hold.dir_ms = 0;
                out.push(Cmd::Web(d));
            }
            None => {
                hold.dir = None;
                hold.dir_ms = 0;
            }
        }
        push_scroll(&mut out, axes);
        return out;
    }
    let chat = tab == thor_logic::CHAT_TAB;
    let last = super::thor_chat::N as u8 - 1;
    if edge(8) {
        // L1 on the first channel leaves Chat. Any later channel steps backward.
        out.push(if chat && channel > 0 { Cmd::Channel(-1) } else { Cmd::Tab(-1) });
    }
    if edge(11) {
        // R1 on the last channel leaves Chat. Any earlier channel steps forward.
        out.push(if chat && channel < last { Cmd::Channel(1) } else { Cmd::Tab(1) });
    }
    if edge(0) {
        out.push(Cmd::Back);
    }
    if edge(3) {
        out.push(Cmd::Activate);
    }
    // R3 folds the bar on release, and only when Select was never down during that press.
    // Select+R3, in either order, stays the chord that leaves the companion.
    let r3 = down(13);
    if r3 && !hold.r3_down {
        hold.r3_down = true;
        hold.r3_tainted = down(15) || was(13);
    } else if r3 && down(15) {
        hold.r3_tainted = true;
    } else if !r3 && hold.r3_down {
        if !hold.r3_tainted {
            out.push(Cmd::Fold);
        }
        hold.r3_down = false;
        hold.r3_tainted = false;
    }
    if tab == 4 {
        if edge(1) {
            out.push(Cmd::Backspace);
        }
        if edge(2) {
            out.push(Cmd::Space);
        }
        if edge(14) {
            out.push(Cmd::Send);
        }
    }
    let dir = if down(6) {
        Some(Dir::Up)
    } else if down(7) {
        Some(Dir::Down)
    } else if down(5) {
        Some(Dir::Left)
    } else if down(4) {
        Some(Dir::Right)
    } else {
        stick_dir(axes[0], axes[1])
    };
    match dir {
        Some(d) if hold.dir == Some(d) => {
            hold.dir_ms = hold.dir_ms.saturating_add(dt_ms);
            if hold.dir_ms >= REPEAT_DELAY {
                out.push(Cmd::Move(d));
                hold.dir_ms = REPEAT_DELAY.saturating_sub(REPEAT_EVERY);
            }
        }
        Some(d) => {
            hold.dir = Some(d);
            hold.dir_ms = 0;
            out.push(Cmd::Move(d));
        }
        None => {
            hold.dir = None;
            hold.dir_ms = 0;
        }
    }
    let zoom = if down(9) {
        -1
    } else if down(12) {
        1
    } else {
        0
    };
    if tab == 0 || tab == thor_logic::CHAT_TAB {
        match zoom {
            z if z != 0 && hold.zoom == z => {
                hold.zoom_ms = hold.zoom_ms.saturating_add(dt_ms);
                if hold.zoom_ms >= REPEAT_DELAY {
                    out.push(Cmd::Zoom(z));
                    hold.zoom_ms = REPEAT_DELAY.saturating_sub(REPEAT_EVERY);
                }
            }
            z if z != 0 => {
                hold.zoom = z;
                hold.zoom_ms = 0;
                out.push(Cmd::Zoom(z));
            }
            _ => {
                hold.zoom = 0;
                hold.zoom_ms = 0;
            }
        }
    }
    push_scroll(&mut out, axes);
    out
}

fn push_scroll(out: &mut Vec<Cmd>, axes: [f32; 6]) {
    let (rx, ry) = (axes[2], axes[3]);
    if rx.abs() > 0.2 || ry.abs() > 0.2 {
        out.push(Cmd::Scroll(rx, ry));
    }
}

fn stick_dir(x: f32, y: f32) -> Option<Dir> {
    if x.abs().max(y.abs()) < STICK_MOVE {
        return None;
    }
    if x.abs() > y.abs() {
        Some(if x > 0.0 { Dir::Right } else { Dir::Left })
    } else {
        Some(if y > 0.0 { Dir::Up } else { Dir::Down })
    }
}

/// Nearest widget in `dir`. Android's focus finder: a widget in the beam beats one outside it.
pub fn step(widgets: &[Widget], from: usize, dir: Dir) -> Option<usize> {
    let src = widgets.get(from)?.rect;
    let mut best: Option<usize> = None;
    for (i, w) in widgets.iter().enumerate() {
        if i == from || w.rect[2] < 1.0 || w.rect[3] < 1.0 || !is_candidate(src, w.rect, dir) {
            continue;
        }
        if best.is_none_or(|b| better(dir, src, w.rect, widgets[b].rect)) {
            best = Some(i);
        }
    }
    best
}

fn center(r: [f32; 4]) -> [f32; 2] {
    [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]
}

fn is_candidate(src: [f32; 4], dst: [f32; 4], dir: Dir) -> bool {
    let (sl, st, sr, sb) = (src[0], src[1], src[0] + src[2], src[1] + src[3]);
    let (dl, dt, dr, db) = (dst[0], dst[1], dst[0] + dst[2], dst[1] + dst[3]);
    match dir {
        Dir::Left => (sr > dr || sl >= dr) && sl > dl,
        Dir::Right => (sl < dl || sr <= dl) && sr < dr,
        Dir::Up => (sb > db || st >= db) && st > dt,
        Dir::Down => (st < dt || sb <= dt) && sb < db,
    }
}

fn beams(dir: Dir, src: [f32; 4], dst: [f32; 4]) -> bool {
    match dir {
        Dir::Left | Dir::Right => src[1] < dst[1] + dst[3] && dst[1] < src[1] + src[3],
        Dir::Up | Dir::Down => src[0] < dst[0] + dst[2] && dst[0] < src[0] + src[2],
    }
}

fn major(dir: Dir, src: [f32; 4], dst: [f32; 4]) -> f32 {
    match dir {
        Dir::Left => src[0] - (dst[0] + dst[2]),
        Dir::Right => dst[0] - (src[0] + src[2]),
        Dir::Up => src[1] - (dst[1] + dst[3]),
        Dir::Down => dst[1] - (src[1] + src[3]),
    }
    .max(0.0)
}

fn minor(dir: Dir, src: [f32; 4], dst: [f32; 4]) -> f32 {
    let (s, d) = (center(src), center(dst));
    match dir {
        Dir::Left | Dir::Right => (s[1] - d[1]).abs(),
        Dir::Up | Dir::Down => (s[0] - d[0]).abs(),
    }
}

fn weighted(dir: Dir, src: [f32; 4], dst: [f32; 4]) -> f32 {
    let (a, b) = (major(dir, src, dst), minor(dir, src, dst));
    13.0 * a * a + b * b
}

fn to_direction(dir: Dir, src: [f32; 4], dst: [f32; 4]) -> bool {
    match dir {
        Dir::Left => dst[0] + dst[2] <= src[0] + 0.5,
        Dir::Right => dst[0] >= src[0] + src[2] - 0.5,
        Dir::Up => dst[1] + dst[3] <= src[1] + 0.5,
        Dir::Down => dst[1] >= src[1] + src[3] - 0.5,
    }
}

fn far(dir: Dir, src: [f32; 4], dst: [f32; 4]) -> f32 {
    match dir {
        Dir::Left => src[0] - dst[0],
        Dir::Right => (dst[0] + dst[2]) - (src[0] + src[2]),
        Dir::Up => src[1] - dst[1],
        Dir::Down => (dst[1] + dst[3]) - (src[1] + src[3]),
    }
    .max(0.0)
}

/// True when `a` is a better next focus than `b`.
fn better(dir: Dir, src: [f32; 4], a: [f32; 4], b: [f32; 4]) -> bool {
    if beam_beats(dir, src, a, b) {
        return true;
    }
    if beam_beats(dir, src, b, a) {
        return false;
    }
    // Both in the beam: the nearer edge wins. A short full-width strip between two aligned
    // rows (the wiki page on a short panel, under four bottom tabs) was scored by its centre
    // and skipped, so the stick could not land on it.
    if beams(dir, src, a) && beams(dir, src, b) {
        let (am, bm) = (major(dir, src, a), major(dir, src, b));
        if (am - bm).abs() > 0.5 {
            return am < bm;
        }
    }
    weighted(dir, src, a) < weighted(dir, src, b)
}

fn beam_beats(dir: Dir, src: [f32; 4], a: [f32; 4], b: [f32; 4]) -> bool {
    let a_beam = beams(dir, src, a);
    let b_beam = beams(dir, src, b);
    if b_beam || !a_beam {
        return false;
    }
    if !to_direction(dir, src, b) {
        return true;
    }
    if matches!(dir, Dir::Left | Dir::Right) {
        return true;
    }
    major(dir, src, a) < far(dir, src, b)
}

fn inside(r: [f32; 4], clip: [f32; 4]) -> bool {
    r[2] > 1.0
        && r[3] > 1.0
        && r[1] >= clip[1] - 0.4
        && r[1] + r[3] <= clip[1] + clip[3] + 0.4
        && r[0] >= clip[0] - 0.4
        && r[0] + r[2] <= clip[0] + clip[2] + 0.4
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = (a[0] + a[2]).min(b[0] + b[2]);
    let y1 = (a[1] + a[3]).min(b[1] + b[3]);
    (x1 - x0 > 1.0 && y1 - y0 > 1.0).then_some([x0, y0, x1 - x0, y1 - y0])
}

fn push(out: &mut Vec<Widget>, id: Wid, rect: [f32; 4]) {
    if rect[2] > 1.0 && rect[3] > 1.0 {
        out.push(Widget { id, rect });
    }
}

/// One painted treasure row. Lot and Pass rects are zero when that row already shows its state.
pub fn push_pool_row(out: &mut Vec<Widget>, slot: u8, body: [f32; 4], lot: [f32; 4], pass: [f32; 4]) {
    push(out, Wid::Pool(slot), body);
    push(out, Wid::RowBubble(slot, 0), lot);
    push(out, Wid::RowBubble(slot, 1), pass);
}

/// Where the page stops for the pad: the loot card's top while that slot is held, otherwise the nav pill,
/// raised by `target_pad` so a row under the target strip is not a stop.
/// A button drawn under this line is clipped so it cannot sit inside the bar or the strip.
pub(super) fn page_stop(layout: &ScreenLayout, page: &FocusIn) -> f32 {
    let shown = thor_logic::Shown {
        gm: page.gm_tab,
        time: page.time_tab,
        progress: page.progress_tab,
        treasure: page.treasure_tab,
        bestiary: page.bestiary_tab,
        pets: page.pets_tab,
        blue: page.blue_tab,
        fishing: page.fishing_tab,
    };
    let (pins, pin_n) = thor_logic::visible_pins(&page.nav_pins, page.nav_n, shown);
    let bar = thor_logic::nav_geom(layout, &pins, pin_n, page.nav_shrunk, page.tab);
    let loot =
        (page.loot_card && page.tab != thor_logic::TREASURE_TAB).then(|| thor_logic::loot_card(layout, bar.pill));
    let base = loot.map(|c| c.card[1]).unwrap_or(bar.pill[1]);
    (base - page.target_pad.max(0.0)).max(layout.body[1])
}

/// Shorten `rect` so its bottom stays on or above `stop`. A rect that starts at the stop loses its height.
pub(super) fn clip_above(rect: [f32; 4], stop: f32) -> [f32; 4] {
    if rect[1] >= stop {
        return [rect[0], rect[1], rect[2], 0.0];
    }
    let bottom = rect[1] + rect[3];
    if bottom > stop { [rect[0], rect[1], rect[2], stop - rect[1]] } else { rect }
}

/// Focusable widgets for one page. Only what is on screen: a scrolled-away key is reached by the stick.
#[cfg(test)]
pub fn widgets(layout: &ScreenLayout, page: &FocusIn) -> Vec<Widget> {
    widgets_at(layout, page, &[])
}

/// `spots` carries each camp button's stable slot. An empty slice draws the header only.
pub fn widgets_at(layout: &ScreenLayout, page: &FocusIn, spots: &[super::thor_page::SpotHit]) -> Vec<Widget> {
    let mut out = Vec::new();
    // The server menu covers the page. The pad stays on its rows and Back, not on the tab underneath.
    if page.prompt > 0 {
        let split = thor_logic::menu_split(layout.body, layout.target, layout.gap, page.prompt);
        for (i, r) in split.rows.iter().enumerate() {
            let Some(id) = u8::try_from(i).ok() else { continue };
            push(&mut out, Wid::Prompt(id), [r[0], r[1] - page.prompt_scroll, r[2], r[3]]);
        }
        push(&mut out, Wid::PromptBack, split.back);
        return out;
    }
    let shown = thor_logic::Shown {
        gm: page.gm_tab,
        time: page.time_tab,
        progress: page.progress_tab,
        treasure: page.treasure_tab,
        bestiary: page.bestiary_tab,
        pets: page.pets_tab,
        blue: page.blue_tab,
        fishing: page.fishing_tab,
    };
    if page.nav_sheet {
        let (ids, n) = thor_logic::sheet_ids(shown, &page.nav_pins, page.nav_n);
        let sheet = thor_logic::nav_sheet(layout, &ids, n);
        for (id, r) in sheet.cells.iter().take(sheet.n as usize) {
            push(&mut out, Wid::Tab(*id), *r);
        }
        push(&mut out, Wid::NavClose, sheet.close);
        return out;
    }
    let (pins, pin_n) = thor_logic::visible_pins(&page.nav_pins, page.nav_n, shown);
    let bar = thor_logic::nav_geom(layout, &pins, pin_n, page.nav_shrunk, page.tab);
    if page.help {
        let help_layout = thor_logic::help_page(layout, bar.occlude);
        let card = thor_logic::help_frame(help_layout.body, help_layout.target, page.help_rows.max(1));
        let close = thor_logic::help_close(card, layout.target);
        let (bw, close_h) = (close[2], close[3]);
        let bh = layout.target.min(card[3]).max(1.0);
        push(&mut out, Wid::Close, close);
        if page.help_pages > 1 {
            let by = (card[1] + card[3] - bh).max(card[1]);
            push(&mut out, Wid::Page(0), [card[0] + 4.0, by, bw, close_h]);
            let next_x = card[0] + bw + 8.0;
            if next_x + bw <= card[0] + card[2] + 0.4 {
                push(&mut out, Wid::Page(1), [next_x, by, bw, close_h]);
            }
        }
        push_nav(&mut out, &help_layout, page, &pins, pin_n);
        return out;
    }
    if page.beast_card && page.tab == thor_logic::BESTIARY_TAB {
        let help_layout = thor_logic::help_page(layout, bar.occlude);
        let plate = super::thor_bestiary::card_plate(help_layout.body, help_layout.target, page.beast_lines.max(1));
        // Same square as `close_at` and a fresh hit on the X.
        push(&mut out, Wid::Close, super::thor_bestiary::close_at(plate, help_layout.target));
        push_nav(&mut out, &help_layout, page, &pins, pin_n);
        return out;
    }
    if page.blue_card && page.tab == thor_logic::BLUE_TAB {
        let help_layout = thor_logic::help_page(layout, bar.occlude);
        let plate = super::thor_bestiary::card_plate(help_layout.body, help_layout.target, page.blue_lines.max(1));
        push(&mut out, Wid::Close, super::thor_bestiary::close_at(plate, help_layout.target));
        push_nav(&mut out, &help_layout, page, &pins, pin_n);
        return out;
    }
    if page.upgrade_card && page.tab == 1 {
        let help_layout = thor_logic::help_page(layout, bar.occlude);
        let plate = super::thor_bestiary::card_plate(help_layout.body, help_layout.target, page.upgrade_lines.max(1));
        push(&mut out, Wid::Close, super::thor_bestiary::close_at(plate, help_layout.target));
        push_nav(&mut out, &help_layout, page, &pins, pin_n);
        return out;
    }
    // The same rectangle `draw` uses. While the loot slot is held the page stops at the card,
    // not at the pill, so a fixed footer is not a focus stop under the card. A press keeps the slot.
    let loot =
        (page.loot_card && page.tab != thor_logic::TREASURE_TAB).then(|| thor_logic::loot_card(layout, bar.pill));
    let page_layout =
        thor_logic::page_for(layout, page.tab, bar.occlude + loot.map(|c| c.inset).unwrap_or(0.0) + page.target_pad);
    if page.tab == 0 && page.map_tools {
        map_tool_widgets(&mut out, layout);
        return out;
    }
    match page.tab {
        0 => map_widgets(&mut out, &page_layout, page.draw_on),
        1 => gear_widgets(&mut out, &page_layout, page),
        2 => party_widgets(&mut out, &page_layout, page),
        3 => item_widgets(&mut out, &page_layout, page),
        4 => key_widgets(&mut out, &page_layout, page),
        5 => wiki_widgets(&mut out, &page_layout, page),
        thor_logic::CHAT_TAB => chat_widgets(&mut out, &page_layout, page),
        thor_logic::GM_TAB => gm_widgets(&mut out, &page_layout, page),
        thor_logic::CAMPS_TAB => camp_widgets(&mut out, &page_layout, page, spots),
        thor_logic::TIME_TAB => {
            // The departure table, not the whole page. The header card and the group chips sit above
            // this rect, so the pad can step onto a chip. `full` is the in-world card; without a clock
            // the chips are higher still and stay outside it.
            let chips = super::thor_time::group_chips();
            let labels: Vec<&str> = chips.iter().map(|(_, label)| *label).collect();
            let geom = super::thor_time::time_geom(page_layout.body, page_layout.target, &labels, true);
            push(&mut out, Wid::List, geom.list);
        }
        thor_logic::PROGRESS_TAB => push(&mut out, Wid::List, page_layout.body),
        thor_logic::TREASURE_TAB => {
            if page.rules_open {
                let (list, back) = super::thor_loot::rules_sheet(page_layout.body, page_layout.target, page_layout.gap);
                push(&mut out, Wid::List, list);
                push(&mut out, Wid::RulesBack, back);
            } else {
                let chrome = super::thor_loot::pool_chrome(page_layout.body, page_layout.target, page_layout.gap);
                push(&mut out, Wid::List, chrome.list);
                for (i, r) in chrome.lots.iter().enumerate() {
                    push(&mut out, Wid::Loot(i as u8), *r);
                }
                push(&mut out, Wid::LootRules, chrome.rules);
            }
        }
        thor_logic::BESTIARY_TAB => {
            let (list, buttons) = super::thor_bestiary::bar(page_layout.body, page_layout.target, page_layout.gap);
            if page.beast_n == 0 {
                push(&mut out, Wid::List, list);
            }
            for (i, r) in buttons.iter().enumerate() {
                push(&mut out, Wid::Beast(i as u8), *r);
            }
            let row_h = super::thor_bestiary::row_height(page_layout.target);
            let note = usize::from(page.beast_note);
            for i in 0..page.beast_n {
                let Some(id) = u16::try_from(i).ok() else { continue };
                if let Some(r) = super::thor_bestiary::row_rect(list, row_h, page.list_scroll, 1 + note + i) {
                    push(&mut out, Wid::BeastRow(id), r);
                }
            }
        }
        thor_logic::BLUE_TAB => {
            let loot_inset = loot.map(|c| c.inset).unwrap_or(0.0);
            let pad = thor_logic::scroll_pad(page.tab, bar.occlude + loot_inset + page.target_pad);
            let geom = super::thor_blue::layout(
                page_layout.body,
                page_layout.target,
                page_layout.gap,
                page_layout.size,
                page.job_rows,
                page.list_scroll,
                pad,
            );
            for (i, r) in geom.chips.iter().enumerate().take(geom.chip_n as usize) {
                let Some(id) = u8::try_from(i).ok() else { continue };
                push(&mut out, Wid::JobChip(id), *r);
            }
            for placed in &geom.rows {
                let Some(id) = u16::try_from(placed.index).ok() else { continue };
                push(&mut out, Wid::JobRow(id), placed.rect);
            }
        }
        thor_logic::PETS_TAB => {
            let _chips = page.job_chips;
            let loot_inset = loot.map(|c| c.inset).unwrap_or(0.0);
            let pad = thor_logic::scroll_pad(page.tab, bar.occlude + loot_inset + page.target_pad);
            let geom = super::thor_pets::layout(
                page_layout.body,
                page_layout.target,
                page_layout.gap,
                page_layout.size,
                page.job_cmd,
                page.job_rows,
                page.pets_chip,
                page.list_scroll,
                pad,
            );
            for (i, r) in geom.chips.iter().enumerate().take(geom.chip_n as usize) {
                let Some(id) = u8::try_from(i).ok() else { continue };
                push(&mut out, Wid::JobChip(id), *r);
            }
            for placed in geom.commands.iter().chain(geom.job.iter()) {
                let Some(id) = u16::try_from(placed.index).ok() else { continue };
                push(&mut out, Wid::JobRow(id), placed.rect);
            }
        }
        thor_logic::CROSSBAR_TAB => push(&mut out, Wid::List, page_layout.body),
        _ => {}
    }
    let stop = page_stop(layout, page);
    for w in &mut out {
        let bottom = w.rect[1] + w.rect[3];
        if w.rect[1] >= stop {
            w.rect[3] = 0.0;
        } else if bottom > stop {
            w.rect[3] = stop - w.rect[1];
        }
    }
    out.retain(|w| w.rect[2] > 1.0 && w.rect[3] > 1.0);
    // Above the clip, so the line that stops page rows at the card does not eat the bubbles.
    // A press keeps the slot and hides the drawing, so Lot and Pass are not stops then.
    // Treasure keeps its own Lot and Pass row.
    if page.loot_drawn
        && let Some(card) = loot
    {
        push(&mut out, Wid::Bubble(0), card.lot);
        push(&mut out, Wid::Bubble(1), card.pass);
    }
    push_nav(&mut out, &page_layout, page, &pins, pin_n);
    out
}

fn push_nav(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn, pins: &[u8], pin_n: u8) {
    // The bar is placed on the full panel. `layout` here may already be the shortened page.
    let full = ScreenLayout { body: [0.0, 0.0, layout.size[0] as f32, layout.size[1] as f32], ..*layout };
    let bar = thor_logic::nav_geom(&full, pins, pin_n, page.nav_shrunk, page.tab);
    if bar.shrunk {
        push(out, Wid::NavShrink, bar.pill);
        return;
    }
    for (id, r) in bar.pins.iter().take(bar.pin_n as usize) {
        push(out, Wid::Tab(*id), *r);
    }
    push(out, Wid::NavMore, bar.more);
    push(out, Wid::NavShrink, bar.shrink);
}

fn gm_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn) {
    let (picks, buttons) =
        super::thor_page::gm_buttons(layout.body, layout.target, layout.gap, page.list_scroll, page.names);
    for b in picks {
        push(out, Wid::Pick(b.id), b.rect);
    }
    for b in buttons {
        push(out, Wid::Gm(b.id), b.rect);
    }
}

fn camp_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn, spots: &[super::thor_page::SpotHit]) {
    let (header, actions) = super::thor_page::camp_buttons(
        layout.body,
        layout.target,
        layout.gap,
        page.list_scroll,
        spots,
        page.camp_note_row,
    );
    for b in header {
        push(out, Wid::Camp(b.id), b.rect);
    }
    for b in actions {
        push(out, Wid::Spot(b.id, b.sub), b.rect);
    }
}

fn map_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, draw_on: bool) {
    // Plates are placed on the full panel. `layout` may already stop at the bar.
    let full = ScreenLayout { body: [0.0, 0.0, layout.size[0] as f32, layout.size[1] as f32], ..*layout };
    let m = thor_logic::map_layout(&full);
    if draw_on {
        push(out, Wid::MapDraw, m.done);
    } else {
        push(out, Wid::MapTools, m.tools);
    }
}

fn map_tool_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout) {
    let s = thor_logic::map_tools(layout);
    push(out, Wid::Zoom(0), s.zoom[0]);
    push(out, Wid::Zoom(1), s.zoom[1]);
    for (i, r) in s.filters.iter().enumerate() {
        push(out, Wid::Filter(i as u8), *r);
    }
    push(out, Wid::AutoScan, s.scan);
    push(out, Wid::MapNames, s.names);
    push(out, Wid::MapPins, s.pins);
    push(out, Wid::MapDraw, s.draw);
    push(out, Wid::MapClear, s.clear);
    push(out, Wid::MapToolsClose, s.close);
}

fn gear_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn) {
    let g = thor_logic::gear_layout(layout);
    let (chips, _) = super::thor_upgrades::chip_band(g.name);
    for (i, r) in chips.iter().enumerate() {
        push(out, Wid::JobChip(i as u8), *r);
    }
    if page.gear_view == super::thor_upgrades::VIEW_UPGRADES {
        let stop = (page.gear_stop >= 0.0).then_some(page.gear_stop);
        let area = super::thor_upgrades::list_area(layout.body, g.name, stop);
        let geom = super::thor_upgrades::list_layout(area, layout.target, 16, page.upgrade_list, 0.0);
        let floor = geom.list[1] + geom.list[3];
        for placed in geom.rows {
            let rect = clip_above(placed.rect, floor);
            if rect[3] <= 1.0 {
                continue;
            }
            if let Ok(id) = u16::try_from(placed.index) {
                push(out, Wid::JobRow(id), rect);
            }
        }
        return;
    }
    for (slot, r) in g.visible(page.gear_scroll) {
        push(out, Wid::Gear(slot as u8), r);
    }
    push(out, Wid::Status, g.status);
    if g.levels[3] >= thor_logic::STATUS_LINE {
        push(out, Wid::Levels, g.levels);
    }
}

fn party_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn) {
    let body = layout.body;
    let clip = thor_logic::party_rows_clip(body);
    let step = thor_logic::party_step(body[2]);
    if page.party == 0 {
        push(out, Wid::List, clip);
        return;
    }
    for i in 0..page.party.min(6) {
        let y = thor_logic::party_member_y(body, i, page.party_scroll);
        if let Some(r) = overlap([body[0], y, body[2], step], clip) {
            push(out, Wid::Party(i as u8), r);
        }
    }
}

fn item_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn) {
    let items = thor_logic::items_layout(layout, page.bags.max(1));
    push(out, Wid::Sort, items.sort);
    push(out, Wid::Pack, items.pack);
    for (i, r) in items.visible_bags(page.bag_scroll) {
        push(out, Wid::Bag(i as u8), r);
    }
    let row_h = layout.target;
    if page.items == 0 || items.list[3] < row_h * 0.5 {
        push(out, Wid::List, items.list);
        return;
    }
    // The list scrolls in pixels: a row cut by the top or bottom edge is still there, clipped to the list.
    let scroll = page.list_scroll.max(0.0);
    let mut y = items.list[1] - scroll.fract() * row_h;
    let bottom = items.list[1] + items.list[3];
    for i in scroll.floor() as usize..page.items {
        if y >= bottom {
            break;
        }
        let top = y.max(items.list[1]);
        let h = (y + row_h - 1.0).min(bottom) - top;
        // As thor_ui's item_list: a row with 1 px or less on screen is not a hit, so not a focus stop either.
        if h > 1.0 {
            push(out, Wid::Item(i as u16), [items.list[0], top, items.list[2], h]);
        }
        y += row_h;
    }
}

fn key_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn) {
    let area = if page.picker {
        let split = thor_logic::picker_split(layout.body, layout.target, layout.gap, page.picker_zone);
        if split.zone[3] > 1.0 {
            push(out, Wid::GmZone, split.zone);
        }
        let row_h = layout.target.max(1.0);
        let scroll = page.list_scroll.max(0.0);
        let mut y = split.list[1] - (scroll % row_h);
        let bottom = split.list[1] + split.list[3];
        for i in (scroll / row_h).floor() as usize..page.picker_rows {
            if y >= bottom {
                break;
            }
            let top = y.max(split.list[1]);
            let h = (y + row_h - 1.0).min(bottom) - top;
            if h > 1.0
                && let Ok(id) = u16::try_from(i)
            {
                push(out, Wid::GmRow(id), [split.list[0], top, split.list[2], h]);
            }
            y += row_h;
        }
        push(out, Wid::GmBack, split.back);
        push(out, Wid::GmFallback, split.fallback);
        split.keys
    } else {
        layout.body
    };
    if page.android {
        // The Android page: its channel buttons only. The box is Java's `EditText`; the companion keys and
        // chips are not drawn, so neither the pad nor a tap may reach them.
        for (i, r) in thor_logic::ime_page(layout, area).channels.iter().enumerate() {
            push(out, Wid::Channel(i as u8), *r);
        }
        return;
    }
    let placed = thor_logic::keys_layout(layout, area, page.picker, page.sym, if page.picker { 0 } else { page.chips });
    let scroll = page.key_scroll;
    for (i, r) in placed.visible_channels(scroll) {
        push(out, Wid::Channel(i as u8), r);
    }
    for (i, (_, home)) in placed.keys.iter().enumerate() {
        let rect = [home[0], home[1] - scroll, home[2], home[3]];
        if inside(rect, placed.clip) {
            push(out, Wid::Key(i as u16), rect);
        }
    }
    for (i, r) in placed.visible_chips(scroll) {
        push(out, Wid::Chip(i as u8), r);
    }
    for (i, r) in thor_logic::swipe_chip_rects(placed.preview, page.swipes).into_iter().enumerate() {
        push(out, Wid::Swipe(i as u8), r);
    }
}

fn chat_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn) {
    let area = if page.chat_find {
        let band = super::thor_chat::find_keys(layout.body, layout.target);
        [layout.body[0], layout.body[1], layout.body[2], (band[1] - layout.body[1]).max(1.0)]
    } else {
        layout.body
    };
    let emotes = page.chat_channel == super::thor_chat::EMOTE;
    let mut chrome = super::thor_chat::chat_layout(layout, area, page.chat_reply, page.chat_jump, emotes);
    if page.chat_stop >= 0.0 {
        super::thor_chat::lift_chrome(&mut chrome, page.chat_stop);
    }
    // The log starts under the pill, the same way the Time list starts under its chips.
    // Channel tabs are pushed after the log so a stale hit on the pill is a tab, not a line.
    let clear_top = chrome.log[1] + chrome.under;
    let log_bottom = chrome.log[1] + chrome.log[3];
    if chrome.motion[3] > 1.0 {
        push(out, Wid::EmoteMotion, chrome.motion);
    }
    for (id, r) in super::thor_chat::visible_emotes(&chrome, page.chat_emote_scroll) {
        push(out, Wid::Emote(id), r);
    }
    let vis = super::thor_chat::visible_rows(chrome.log[3]);
    let n = (page.chat_lines as usize).min(vis);
    if n == 0 || chrome.log[3] < super::thor_chat::LINE {
        push(out, Wid::List, [chrome.log[0], clear_top, chrome.log[2], (log_bottom - clear_top).max(0.0)]);
    } else {
        let shift = page.chat_clear as f32 * super::thor_chat::LINE;
        let mut y = chrome.log[1] + chrome.log[3] - n as f32 * super::thor_chat::LINE + shift;
        if y < chrome.log[1] {
            y = chrome.log[1];
        }
        for i in 0..n {
            let idx = page.chat_line0 as usize + i;
            let Some(id) = u16::try_from(idx).ok() else { continue };
            let mut top = y;
            let mut h = (super::thor_chat::LINE - 1.0).min(chrome.log[3]).max(1.0);
            if top < clear_top {
                h -= clear_top - top;
                top = clear_top;
            }
            if top + h > log_bottom {
                h = log_bottom - top;
            }
            if h > 1.0 && top + 1.0 < log_bottom {
                push(out, Wid::ChatLine(id), [chrome.log[0], top, chrome.log[2], h]);
            }
            y += super::thor_chat::LINE;
        }
    }
    for (id, r) in super::thor_chat::visible_tabs(&chrome, page.chat_tab_scroll) {
        push(out, Wid::ChatTab(id), r);
    }
    if chrome.find[3] > 1.0 {
        push(out, Wid::Search, chrome.find);
    }
    if chrome.jump[3] > 1.0 {
        push(out, Wid::ChatJump, chrome.jump);
    }
    if chrome.reply[3] > 1.0 {
        push(out, Wid::ChatReply, chrome.reply);
    }
    if page.chat_find {
        let band = super::thor_chat::find_keys(layout.body, layout.target);
        let placed = thor_logic::keys_layout(layout, band, true, page.sym, 0);
        for (i, (_, home)) in placed.keys.iter().enumerate() {
            let rect = [home[0], home[1] - page.key_scroll, home[2], home[3]];
            if inside(rect, placed.clip) {
                push(out, Wid::Key(i as u16), rect);
            }
        }
    }
}

fn wiki_widgets(out: &mut Vec<Widget>, layout: &ScreenLayout, page: &FocusIn) {
    let w = thor_logic::wiki_layout(layout, page.quests, page.search, page.external);
    if w.search[3] >= 1.0 {
        push(out, Wid::Search, w.search);
    }
    if w.back[3] >= 1.0 {
        push(out, Wid::Wiki(0), w.back);
        push(out, Wid::Wiki(1), w.forward);
        push(out, Wid::Wiki(2), w.home);
        push(out, Wid::Wiki(3), w.go);
    }
    for (i, r) in w.links.iter().enumerate().take(page.quests) {
        push(out, Wid::Quest(i as u8), *r);
    }
    // A leftover strip under the wiki controls is shorter than a thumb target. The d-pad steps
    // from the nav row to the frame bar and never lands on it.
    if w.web[3] + 0.6 >= layout.target {
        push(out, Wid::Web, w.web);
    }
    if let Some(band) = w.keys {
        let placed = thor_logic::keys_layout(layout, band, true, page.sym, 0);
        for (i, (_, home)) in placed.keys.iter().enumerate() {
            let rect = [home[0], home[1] - page.key_scroll, home[2], home[3]];
            if inside(rect, placed.clip) {
                push(out, Wid::Key(i as u16), rect);
            }
        }
        for (i, r) in thor_logic::swipe_chip_rects(placed.preview, page.swipes).into_iter().enumerate() {
            push(out, Wid::Swipe(i as u8), r);
        }
    }
}

/// Every widget can be reached from the first by the four directions.
pub fn connected(widgets: &[Widget]) -> bool {
    if widgets.is_empty() {
        return true;
    }
    let mut seen = vec![false; widgets.len()];
    let mut q = vec![0usize];
    seen[0] = true;
    while let Some(i) = q.pop() {
        for d in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
            if let Some(n) = step(widgets, i, d)
                && !seen[n]
            {
                seen[n] = true;
                q.push(n);
            }
        }
    }
    seen.into_iter().all(|s| s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> [[u32; 2]; 6] {
        [[1240, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]]
    }

    #[test]
    fn item_focus_skips_rows_scrolled_off_like_the_touch_hits() {
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes() {
                let layout = thor_logic::screen_layout(px, density);
                // The list stops at the bar, the same body `widgets` gives the item page.
                let mut laid = layout;
                let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, 0);
                laid.body[3] = (bar.pill[1] - laid.body[1]).max(layout.target).min(laid.body[3]);
                let list = thor_logic::items_layout(&laid, 1).list;
                let row_h = layout.target;
                if list[3] < row_h * 0.5 {
                    continue;
                }
                let bottom = list[1] + list[3];
                for scroll in [0.0_f32, 0.5, 3.0, 3.5, 3.97, 3.99, 3.999, 4.0, 10.25] {
                    let page = FocusIn { tab: 3, items: 40, list_scroll: scroll, ..FocusIn::default() };
                    let items: Vec<_> = widgets(&layout, &page)
                        .into_iter()
                        .filter_map(|w| if let Wid::Item(i) = w.id { Some((i, w.rect)) } else { None })
                        .collect();
                    // thor_ui::item_list's hits, the same rows.
                    let mut hits = Vec::new();
                    let mut y = list[1] - scroll.fract() * row_h;
                    for i in scroll.floor() as usize..40 {
                        if y >= bottom {
                            break;
                        }
                        let top = y.max(list[1]);
                        if (y + row_h - 1.0).min(bottom) - top > 1.0 {
                            hits.push(i as u16);
                        }
                        y += row_h;
                    }
                    let ids: Vec<u16> = items.iter().map(|(i, _)| *i).collect();
                    assert_eq!(ids, hits, "scroll {scroll} {px:?} d={density}");
                    for (i, r) in &items {
                        assert!(r[3] > 1.0 && r[1] >= list[1] && r[1] + r[3] <= bottom + 1e-3, "row {i} {r:?}");
                    }
                    if row_h < 100.0 && (scroll - 3.99).abs() < 1e-6 {
                        assert!(!ids.contains(&3), "the row cut to {}px is not a stop", 0.01 * row_h - 1.0);
                    }
                }
            }
        }
    }

    #[test]
    fn spatial_nav_reaches_every_control_on_each_tab() {
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes() {
                let layout = thor_logic::screen_layout(px, density);
                for tab in 0..thor_logic::TAB_COUNT as u8 {
                    let mut page = FocusIn { tab, ..FocusIn::default() };
                    let ws = widgets(&layout, &page);
                    assert!(!ws.is_empty(), "no widgets tab {tab} {px:?} d={density}");
                    assert!(connected(&ws), "focus graph tab {tab} {px:?} d={density} n={}", ws.len());
                    assert_moves_forward(&ws, &format!("tab {tab} {px:?} d={density}"));
                    if tab == 4 {
                        // Config Keyboard -> Android: the Android page's channels only.
                        let android = FocusIn { tab, android: true, ..FocusIn::default() };
                        let ws = widgets(&layout, &android);
                        assert!(!ws.iter().any(|w| matches!(w.id, Wid::Key(_) | Wid::Chip(_) | Wid::Swipe(_))));
                        assert_eq!(ws.iter().filter(|w| matches!(w.id, Wid::Channel(_))).count(), 6);
                        assert!(connected(&ws), "android graph {px:?} d={density}");
                        assert_moves_forward(&ws, &format!("android {px:?} d={density}"));
                    }
                    if tab == thor_logic::CHAT_TAB {
                        page.chat_reply = true;
                        page.chat_jump = true;
                        page.chat_find = true;
                        let ws = widgets(&layout, &page);
                        assert!(connected(&ws), "chat graph {px:?} d={density}");
                        assert_moves_forward(&ws, &format!("chat {px:?} d={density}"));
                    }
                }
                let sheet = FocusIn { nav_sheet: true, ..FocusIn::default() };
                let ws = widgets(&layout, &sheet);
                assert!(ws.len() > 1, "sheet cells {px:?} d={density}");
                assert!(connected(&ws), "sheet graph {px:?} d={density}");
                assert!(ws.iter().any(|w| w.id == Wid::NavClose));
            }
        }
    }

    #[test]
    fn the_map_tools_button_and_the_open_sheet_are_focusable() {
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let page = FocusIn::default();
            let ws = widgets(&layout, &page);
            assert!(ws.iter().any(|w| w.id == Wid::MapTools), "tools button {px:?}");
            assert!(connected(&ws), "map graph {px:?}");
            let open = FocusIn { map_tools: true, ..FocusIn::default() };
            let sheet = widgets(&layout, &open);
            assert!(sheet.iter().any(|w| w.id == Wid::MapToolsClose));
            assert!(sheet.iter().any(|w| matches!(w.id, Wid::Zoom(_))));
            assert!(sheet.iter().any(|w| w.id == Wid::Filter(0)));
            assert!(sheet.iter().any(|w| w.id == Wid::AutoScan));
            assert!(sheet.iter().any(|w| w.id == Wid::MapNames));
            assert!(sheet.iter().any(|w| w.id == Wid::MapPins));
            assert!(sheet.iter().any(|w| w.id == Wid::MapDraw));
            assert!(sheet.iter().any(|w| w.id == Wid::MapClear));
            assert!(!sheet.iter().any(|w| w.id == Wid::MapTools), "the button is the sheet");
            assert!(connected(&sheet), "sheet graph {px:?}");
            let drawing = FocusIn { draw_on: true, ..FocusIn::default() };
            let done = widgets(&layout, &drawing);
            assert!(done.iter().any(|w| w.id == Wid::MapDraw), "Done plate {px:?}");
            assert!(!done.iter().any(|w| w.id == Wid::MapTools));
        }
    }

    #[test]
    fn the_loot_card_bubbles_take_pad_focus() {
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let page = FocusIn { loot_card: true, tab: 0, ..FocusIn::default() };
            let ws = widgets(&layout, &page);
            let lot = ws.iter().position(|w| w.id == Wid::Bubble(0)).expect("Lot");
            let pass = ws.iter().position(|w| w.id == Wid::Bubble(1)).expect("Pass");
            assert_eq!(step(&ws, lot, Dir::Right), Some(pass), "{px:?}");
            assert_eq!(step(&ws, pass, Dir::Left), Some(lot), "{px:?}");
            assert!(connected(&ws), "loot card graph {px:?}");
            assert_moves_forward(&ws, &format!("loot card {px:?}"));
            let treasure = FocusIn { loot_card: true, tab: thor_logic::TREASURE_TAB, ..FocusIn::default() };
            let pool = widgets(&layout, &treasure);
            assert!(pool.iter().all(|w| !matches!(w.id, Wid::Bubble(_))), "Treasure keeps its own buttons");
        }
    }

    /// The list rect contains the rows, so it is dropped once a row is painted. Right reaches Lot, then Pass.
    #[test]
    fn a_treasure_row_lot_and_pass_take_pad_focus() {
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let page = FocusIn { tab: thor_logic::TREASURE_TAB, ..FocusIn::default() };
            let mut ws = widgets(&layout, &page);
            ws.retain(|w| w.id != Wid::List);
            let shown = thor_logic::Shown {
                gm: page.gm_tab,
                time: page.time_tab,
                progress: page.progress_tab,
                treasure: page.treasure_tab,
                bestiary: page.bestiary_tab,
                pets: page.pets_tab,
                blue: page.blue_tab,
                fishing: page.fishing_tab,
            };
            let (pins, n) = thor_logic::visible_pins(&page.nav_pins, page.nav_n, shown);
            let bar = thor_logic::nav_geom(&layout, &pins, n, false, page.tab);
            let page_layout = thor_logic::page_for(&layout, page.tab, bar.occlude);
            let chrome = crate::client::thor_loot::pool_chrome(page_layout.body, page_layout.target, page_layout.gap);
            let list = chrome.list;
            // The height treasure_page draws, so the pad steps land on those rows.
            let row_h = (page_layout.target * 1.15).max(28.0).min(list[3].max(1.0));
            let icon = (row_h * 0.72).min(page_layout.target);
            let row_at = |i: f32| {
                let y = list[1] + 4.0 + i * (row_h + 2.0);
                crate::client::thor_loot::pool_row(
                    [list[0] + 2.0, y, (list[2] - 4.0).max(1.0), row_h],
                    page_layout.target,
                    page_layout.gap,
                    icon + 8.0,
                    true,
                )
            };
            let top = row_at(0.0);
            let next = row_at(1.0);
            push_pool_row(&mut ws, 0, top.body, top.lot, top.pass);
            push_pool_row(&mut ws, 1, next.body, next.lot, next.pass);
            let at = |id: Wid| ws.iter().position(|w| w.id == id).unwrap_or_else(|| panic!("missing {id:?} on {px:?}"));
            let body = at(Wid::Pool(0));
            let lot = at(Wid::RowBubble(0, 0));
            let pass = at(Wid::RowBubble(0, 1));
            assert_eq!(step(&ws, body, Dir::Right), Some(lot), "{px:?}");
            assert_eq!(step(&ws, lot, Dir::Right), Some(pass), "{px:?}");
            assert_eq!(step(&ws, pass, Dir::Left), Some(lot), "{px:?}");
            assert_eq!(step(&ws, pass, Dir::Down), Some(at(Wid::RowBubble(1, 1))), "{px:?}");
            assert!(connected(&ws), "treasure rows {px:?}");
            assert_moves_forward(&ws, &format!("treasure rows {px:?}"));
        }
    }

    #[test]
    fn the_loot_card_lifts_a_fixed_footer_to_the_painted_edge() {
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let page = FocusIn { loot_card: true, tab: 1, ..FocusIn::default() };
            let shown = thor_logic::Shown {
                gm: page.gm_tab,
                time: page.time_tab,
                progress: page.progress_tab,
                treasure: page.treasure_tab,
                bestiary: page.bestiary_tab,
                pets: page.pets_tab,
                blue: page.blue_tab,
                fishing: page.fishing_tab,
            };
            let (pins, n) = thor_logic::visible_pins(&page.nav_pins, page.nav_n, shown);
            let bar = thor_logic::nav_geom(&layout, &pins, n, false, page.tab);
            let card = thor_logic::loot_card(&layout, bar.pill);
            let painted = thor_logic::page_for(&layout, 1, bar.occlude + card.inset);
            let gear = thor_logic::gear_layout(&painted);
            let ws = widgets(&layout, &page);
            let status = ws.iter().find(|w| w.id == Wid::Status).expect("status").rect;
            assert_eq!(status, gear.status, "focus matches the painted status {px:?}");
            assert!(status[1] + status[3] <= card.card[1] + 0.6, "status stays above the card {status:?}");
            for (slot, rect) in gear.visible(0.0) {
                let got = ws.iter().find(|w| w.id == Wid::Gear(slot as u8)).expect("cell").rect;
                assert_eq!(got, rect, "slot {slot} on {px:?}");
                assert!(got[1] + got[3] <= card.card[1] + 0.6, "slot {slot} sits under the card");
            }
            let bare = thor_logic::gear_layout(&thor_logic::page_for(&layout, 1, bar.occlude));
            let foot = status[1] + status[3];
            let bare_foot = bare.status[1] + bare.status[3];
            assert!(foot + 1.0 < bare_foot, "the card lifts the footer {status:?} vs {:?}", bare.status);
        }
    }

    /// Items, Time, Progress, and Crossbar stop the pad at the strip, not on a row hidden behind it.
    #[test]
    fn page_stop_honours_the_target_pad() {
        for (px, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            for tab in [3, thor_logic::TIME_TAB, thor_logic::PROGRESS_TAB, thor_logic::CROSSBAR_TAB] {
                let open = FocusIn { tab, items: 40, ..FocusIn::default() };
                let base = page_stop(&layout, &open);
                let mut page = open;
                page.target_pad = 70.0;
                let stop = page_stop(&layout, &page);
                assert!((stop - (base - 70.0)).abs() < 0.5, "the pad lifts the stop {px:?} tab {tab}");
                let bare = widgets(&layout, &open);
                let covered = bare.iter().any(|w| !nav_wid(w.id) && w.rect[1] + w.rect[3] > stop + 0.6);
                assert!(covered, "a row sat under the strip before the pad {px:?} tab {tab}");
                for w in widgets(&layout, &page) {
                    if nav_wid(w.id) {
                        continue;
                    }
                    let bottom = w.rect[1] + w.rect[3];
                    assert!(bottom <= stop + 0.6, "focus {w:?} is behind the strip {px:?} tab {tab}");
                }
            }
        }
    }

    fn nav_wid(id: Wid) -> bool {
        matches!(id, Wid::Tab(_) | Wid::NavMore | Wid::NavShrink | Wid::NavClose)
    }

    #[test]
    fn the_channel_pill_is_reachable_from_the_log_and_the_bar() {
        let cases = [
            (0u16, super::super::thor_chat::ALL, "empty"),
            (40, super::super::thor_chat::ALL, "full"),
            (3, super::super::thor_chat::EMOTE, "emote"),
        ];
        for (lines, channel, name) in cases {
            for density in [2.0_f32, 3.0] {
                for px in sizes() {
                    let layout = thor_logic::screen_layout(px, density);
                    let page = FocusIn {
                        tab: thor_logic::CHAT_TAB,
                        chat_lines: lines,
                        chat_line0: 0,
                        chat_clear: 0,
                        chat_channel: channel,
                        ..FocusIn::default()
                    };
                    let ws = widgets(&layout, &page);
                    assert!(
                        reaches(&ws, 0, |id| matches!(id, Wid::ChatTab(_))),
                        "{name} from the first widget {px:?} d={density}"
                    );
                    let nav = ws.iter().position(|w| matches!(w.id, Wid::Tab(_))).expect("nav bar");
                    assert!(
                        reaches(&ws, nav, |id| matches!(id, Wid::ChatTab(_))),
                        "{name} from the bar {px:?} d={density}"
                    );
                }
            }
        }
    }

    fn reaches(ws: &[Widget], from: usize, pred: impl Fn(Wid) -> bool) -> bool {
        if ws.is_empty() {
            return false;
        }
        let mut seen = vec![false; ws.len()];
        let mut q = vec![from];
        seen[from] = true;
        while let Some(i) = q.pop() {
            if pred(ws[i].id) {
                return true;
            }
            for d in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
                if let Some(n) = step(ws, i, d)
                    && !seen[n]
                {
                    seen[n] = true;
                    q.push(n);
                }
            }
        }
        false
    }

    fn assert_moves_forward(ws: &[Widget], label: &str) {
        for i in 0..ws.len() {
            for d in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
                let Some(n) = step(ws, i, d) else { continue };
                assert_ne!(n, i, "{label}");
                let (s, t) = (center(ws[i].rect), center(ws[n].rect));
                let ok = match d {
                    Dir::Right => t[0] + 1.0 >= s[0],
                    Dir::Left => t[0] <= s[0] + 1.0,
                    Dir::Down => t[1] + 1.0 >= s[1],
                    Dir::Up => t[1] <= s[1] + 1.0,
                };
                assert!(ok, "{label} {d:?} {:?} -> {:?}", ws[i].id, ws[n].id);
            }
        }
    }

    #[test]
    fn chat_shoulders_leave_from_the_end_channels() {
        let axes = [0.0; 6];
        let mut hold = Hold::fresh();
        let l1 = commands(&[8], &[], axes, &mut hold, thor_logic::CHAT_TAB, 0, false, 16);
        assert!(l1.contains(&Cmd::Tab(-1)), "{l1:?}");
        assert!(!l1.iter().any(|c| matches!(c, Cmd::Channel(_))));
        let mut hold = Hold::fresh();
        let r1 =
            commands(&[11], &[], axes, &mut hold, thor_logic::CHAT_TAB, crate::client::thor_chat::BATTLE, false, 16);
        assert!(r1.contains(&Cmd::Tab(1)), "{r1:?}");
        assert!(!r1.iter().any(|c| matches!(c, Cmd::Channel(_))));
        let mut hold = Hold::fresh();
        let mid = commands(&[11], &[], axes, &mut hold, thor_logic::CHAT_TAB, crate::client::thor_chat::SAY, false, 16);
        assert!(mid.contains(&Cmd::Channel(1)), "{mid:?}");
        let mut hold = Hold::fresh();
        let back = commands(&[8], &[], axes, &mut hold, thor_logic::CHAT_TAB, crate::client::thor_chat::SAY, false, 16);
        assert!(back.contains(&Cmd::Channel(-1)), "{back:?}");
        let mut hold = Hold::fresh();
        let other = commands(&[11], &[], axes, &mut hold, 4, 0, false, 16);
        assert!(other.contains(&Cmd::Tab(1)), "{other:?}");
    }

    #[test]
    fn a_server_menu_takes_the_pad_from_the_page() {
        let layout = thor_logic::screen_layout([1920, 1080], 3.0);
        let page = FocusIn { prompt: 8, ..FocusIn::default() };
        let ws = widgets(&layout, &page);
        assert!(ws.iter().any(|w| w.id == Wid::Prompt(7)), "the eighth choice is focusable");
        assert!(ws.iter().any(|w| w.id == Wid::PromptBack));
        assert!(ws.iter().all(|w| matches!(w.id, Wid::Prompt(_) | Wid::PromptBack)));
        let at = |id| ws.iter().position(|w| w.id == id).unwrap();
        assert_eq!(ws[step(&ws, at(Wid::Prompt(0)), Dir::Down).unwrap()].id, Wid::Prompt(1));
    }

    #[test]
    fn a_picker_row_zone_back_and_fallback_take_the_pad() {
        let layout = thor_logic::screen_layout([1920, 1080], 2.5);
        let page = FocusIn { tab: 4, picker: true, picker_zone: true, picker_rows: 6, ..FocusIn::default() };
        let ws = widgets(&layout, &page);
        assert!(ws.iter().any(|w| w.id == Wid::GmZone));
        assert!(ws.iter().any(|w| w.id == Wid::GmRow(0)));
        assert!(ws.iter().any(|w| w.id == Wid::GmBack));
        assert!(ws.iter().any(|w| w.id == Wid::GmFallback));
        assert!(connected(&ws), "picker graph");
        let at = |id| ws.iter().position(|w| w.id == id).unwrap();
        assert_eq!(ws[step(&ws, at(Wid::GmRow(0)), Dir::Down).unwrap()].id, Wid::GmRow(1));
    }

    #[test]
    fn tabs_move_along_the_bar() {
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        assert!(!layout.menu);
        let ws = widgets(&layout, &FocusIn::default());
        let at = |id: Wid| ws.iter().position(|w| w.id == id).unwrap();
        // Default pins: Map, Chat, Party, Gear, Items, then More and shrink.
        assert_eq!(ws[step(&ws, at(Wid::Tab(0)), Dir::Right).unwrap()].id, Wid::Tab(thor_logic::CHAT_TAB));
        assert_eq!(ws[step(&ws, at(Wid::Tab(thor_logic::CHAT_TAB)), Dir::Right).unwrap()].id, Wid::Tab(2));
        assert_eq!(ws[step(&ws, at(Wid::Tab(2)), Dir::Right).unwrap()].id, Wid::Tab(1));
        assert_eq!(ws[step(&ws, at(Wid::Tab(1)), Dir::Right).unwrap()].id, Wid::Tab(3));
        assert_eq!(ws[step(&ws, at(Wid::Tab(3)), Dir::Right).unwrap()].id, Wid::NavMore);
        assert_eq!(ws[step(&ws, at(Wid::NavMore), Dir::Right).unwrap()].id, Wid::NavShrink);
        assert_eq!(ws[step(&ws, at(Wid::NavShrink), Dir::Left).unwrap()].id, Wid::NavMore);
        let l1 = commands(&[8], &[], [0.0; 6], &mut Hold::fresh(), 0, 0, false, 16);
        assert!(l1.iter().any(|c| *c == Cmd::Tab(-1)), "L1 still steps tabs, pinned or not");
        let mut hold = Hold::fresh();
        let down = commands(&[13], &[], [0.0; 6], &mut hold, 0, 0, false, 16);
        assert!(!down.iter().any(|c| *c == Cmd::Fold), "R3 waits for the release");
        let fold = commands(&[], &[13], [0.0; 6], &mut hold, 0, 0, false, 16);
        assert!(fold.iter().any(|c| *c == Cmd::Fold), "R3 folds the bar on release");
        let mut early = Hold::fresh();
        let _ = commands(&[13], &[], [0.0; 6], &mut early, 0, 0, false, 16);
        let _ = commands(&[13, 15], &[13], [0.0; 6], &mut early, 0, 0, false, 16);
        let leaked = commands(&[], &[13, 15], [0.0; 6], &mut early, 0, 0, false, 16);
        assert!(!leaked.iter().any(|c| *c == Cmd::Fold), "Select during the press is not a fold");
        let mut late = Hold::fresh();
        let _ = commands(&[15], &[], [0.0; 6], &mut late, 0, 0, false, 16);
        let chord = commands(&[13, 15], &[15], [0.0; 6], &mut late, 0, 0, false, 16);
        assert!(!chord.iter().any(|c| *c == Cmd::Fold), "Select+R3 stays the focus chord");
        let up = commands(&[], &[13, 15], [0.0; 6], &mut late, 0, 0, false, 16);
        assert!(!up.iter().any(|c| *c == Cmd::Fold), "releasing the chord does not fold");
    }

    #[test]
    fn companion_focus_gives_the_game_no_pad() {
        let mut g = Gate::new();
        let slots = gamepad::bit(SLOT_R3) | gamepad::bit(SLOT_SELECT);
        let stick = [0.8, -0.4, 0.2, 0.1];
        let pad = slots | gamepad::bit(0);
        let chord = [SELECT, R3];
        let on = g.step(&chord, false, pad, stick, slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        assert!(on.focused && on.entered && on.drop_events);
        assert_eq!(on.pad, 0);
        assert_eq!(on.stick, [0.0; 4]);
        // Still held, and a face button the player presses next, still never reach the game.
        let held =
            g.step(&chord, false, pad, stick, slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        assert!(held.focused && !held.entered);
        assert_eq!((held.pad, held.stick), (0, [0.0; 4]));
        let press = g.step(
            &[3, 6],
            false,
            gamepad::bit(0) | gamepad::bit(6),
            [1.0, 0.2, 0.0, 0.0],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::SelectR3,
            16,
            true,
            false,
        );
        assert!(press.focused);
        assert_eq!(press.pad, 0);
        assert_eq!(press.stick, [0.0; 4]);
        assert!(press.drop_events);
        // The chord again returns focus. Those two buttons are stripped so the game does not hide
        // windows and enter first person on the way back. The stick is the game's again.
        let back =
            g.step(&chord, false, slots, stick, slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        assert!(!back.focused && !back.drop_events);
        assert_eq!(back.pad & slots, 0);
        assert_eq!(back.stick, stick);
        // Once the chord is released, a normal press is the game's.
        let up = g.step(&[], false, 0, [0.0; 4], slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        assert!(!up.focused);
        let a = g.step(
            &[3],
            false,
            gamepad::bit(0),
            [0.3, 0.0, 0.0, 0.0],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::SelectR3,
            16,
            true,
            false,
        );
        assert!(!a.focused && !a.drop_events);
        assert_eq!(a.pad, gamepad::bit(0));
        assert_eq!(a.stick[0], 0.3);
    }

    /// Mods' `input.pad` gets no sticks and no slot buttons while the companion has the pad, and a stick held on the
    /// way back stays centred until it is let go.
    #[test]
    fn companion_focus_gives_mods_no_mapped_pad() {
        let mut g = Gate::new();
        let slots = gamepad::bit(SLOT_R3) | gamepad::bit(SLOT_SELECT);
        let (mapped, map) = ([0.8, -0.4, 0.2, 0.1], [Some(3), Some(0), Some(2)]);
        let dead = 0.33;
        // The game has the pad: mods read it.
        assert_eq!(g.mods_mapped(mapped, map), (mapped, map));
        let chord = [SELECT, R3];
        let on =
            g.step(&chord, false, slots, mapped, slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        assert!(on.focused && on.entered);
        // From the frame the focus moves, and while it stays: centred, no slots (what a mod held is cleared).
        assert_eq!(g.mods_mapped(mapped, map), ([0.0; 4], [None; 3]));
        let held = g.step(&[], false, 0, mapped, slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        assert!(held.focused);
        assert_eq!(g.mods_mapped(mapped, map), ([0.0; 4], [None; 3]));
        // Back to the game with the left stick still pushed: the slots are the settings again, the sticks stay
        // centred for mods until the stick is let go.
        let back =
            g.step(&chord, false, slots, mapped, slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        assert!(!back.focused && back.exited);
        let axes = [0.8, -0.4, 0.0, 0.0, 0.0, 0.0];
        g.note_exit_holds(&chord, axes, dead);
        assert_eq!(g.mods_mapped(mapped, map), ([0.0; 4], map));
        assert_eq!(g.mods_axes(axes, true, dead), [0.0; 6]);
        assert_eq!(g.mods_mapped(mapped, map), ([0.0; 4], map));
        // Let go: the next push is the mods' again.
        assert_eq!(g.mods_axes([0.0; 6], true, dead), [0.0; 6]);
        assert_eq!(g.mods_mapped(mapped, map), (mapped, map));
        // A trigger held on the way out does not centre the sticks.
        let mut g = Gate::new();
        g.note_exit_holds(&[], [0.0, 0.0, 0.0, 0.0, 0.9, 0.0], dead);
        assert_eq!(g.mods_mapped(mapped, map), (mapped, map));
    }

    #[test]
    fn no_companion_window_never_takes_the_pad() {
        let mut g = Gate::new();
        let slots = gamepad::bit(SLOT_R3) | gamepad::bit(SLOT_SELECT);
        let r = g.step(
            &[SELECT, R3],
            false,
            slots,
            [0.5, 0.0, 0.0, 0.0],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::SelectR3,
            16,
            false,
            false,
        );
        assert!(!r.focused && !r.drop_events);
        assert_eq!(r.pad, slots);
    }

    #[test]
    fn long_select_is_the_other_combo() {
        let mut g = Gate::new();
        let slots = gamepad::bit(SLOT_SELECT);
        let early = g.step(
            &[SELECT],
            false,
            slots,
            [0.0; 4],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::LongSelect,
            200,
            true,
            false,
        );
        assert!(!early.focused);
        // Select is not hide-windows while it might still be the chord.
        assert_eq!(early.pad, 0);
        let on = g.step(
            &[SELECT],
            false,
            slots,
            [0.2, 0.0, 0.0, 0.0],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::LongSelect,
            450,
            true,
            false,
        );
        assert!(on.focused);
        assert_eq!(on.pad, 0);
        assert_eq!(on.stick, [0.0; 4]);
    }

    #[test]
    fn select_is_held_back_until_the_chord_window_passes() {
        let mut g = Gate::new();
        let select = gamepad::bit(SLOT_SELECT);
        let both = select | gamepad::bit(SLOT_R3);
        let down = g.step(&[SELECT], false, select, [0.0; 4], both, select, Combo::SelectR3, 16, true, false);
        assert!(!down.focused);
        assert_eq!(down.pad & select, 0, "Select waits to see if R3 joins");
        let still = g.step(&[SELECT], false, select, [0.0; 4], both, select, Combo::SelectR3, 100, true, false);
        assert_eq!(still.pad & select, 0);
        let open = g.step(&[SELECT], false, select, [0.0; 4], both, select, Combo::SelectR3, 40, true, false);
        assert_eq!(open.pad & select, select, "after the window Select hides windows");
        let up = g.step(&[], false, 0, [0.0; 4], both, select, Combo::SelectR3, 16, true, false);
        assert_eq!(up.pad & select, 0, "a Select that already reached the game is not replayed");
    }

    #[test]
    fn select_then_r3_does_not_hide_windows() {
        let mut g = Gate::new();
        let select = gamepad::bit(SLOT_SELECT);
        let both = select | gamepad::bit(SLOT_R3);
        let down = g.step(&[SELECT], false, select, [0.0; 4], both, select, Combo::SelectR3, 16, true, false);
        assert_eq!(down.pad & select, 0);
        let chord =
            g.step(&[SELECT, R3], false, both, [0.2, 0.0, 0.0, 0.0], both, select, Combo::SelectR3, 16, true, false);
        assert!(chord.focused && chord.entered);
        assert_eq!(chord.pad, 0);
        // Leave, then let R3 up while Select is still held. That Select must not hide windows.
        let _ = g.step(&[], false, 0, [0.0; 4], both, select, Combo::SelectR3, 16, true, false);
        let back = g.step(&[SELECT, R3], false, both, [0.0; 4], both, select, Combo::SelectR3, 16, true, false);
        assert!(!back.focused && back.exited);
        assert_eq!(back.pad & both, 0);
        let r3_up = g.step(&[SELECT], false, select, [0.0; 4], both, select, Combo::SelectR3, 16, true, false);
        assert_eq!(r3_up.pad & select, 0, "Select stays out until this press ends");
        let done = g.step(&[], false, 0, [0.0; 4], both, select, Combo::SelectR3, 16, true, false);
        assert_eq!(done.pad, 0);
    }

    #[test]
    fn a_short_select_is_replayed_when_the_chord_does_not_fire() {
        let mut g = Gate::new();
        let slots = gamepad::bit(SLOT_SELECT);
        let down = g.step(&[SELECT], false, slots, [0.0; 4], slots, slots, Combo::SelectR3, 16, true, false);
        assert_eq!(down.pad & slots, 0);
        let up = g.step(&[], false, 0, [0.0; 4], slots, slots, Combo::SelectR3, 16, true, false);
        assert_eq!(up.pad & slots, slots, "Select is replayed on release");
        let next = g.step(&[], false, 0, [0.0; 4], slots, slots, Combo::SelectR3, 16, true, false);
        assert_eq!(next.pad & slots, 0);

        let mut g = Gate::new();
        let down = g.step(&[SELECT], false, slots, [0.0; 4], slots, slots, Combo::LongSelect, 16, true, false);
        assert_eq!(down.pad, 0);
        let up = g.step(&[], false, 0, [0.0; 4], slots, slots, Combo::LongSelect, 16, true, false);
        assert_eq!(up.pad, slots);
    }

    #[test]
    fn held_buttons_stay_hidden_from_mods_until_released() {
        let mut g = Gate::new();
        let slots = gamepad::bit(SLOT_R3) | gamepad::bit(SLOT_SELECT);
        let on = g.step(
            &[SELECT, R3],
            false,
            slots,
            [0.0; 4],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::SelectR3,
            16,
            true,
            false,
        );
        assert!(on.entered && !on.exited);
        // The chord toggles once per hold, so it has to come up before it can leave.
        let _ = g.step(&[], false, 0, [0.0; 4], slots, gamepad::bit(SLOT_SELECT), Combo::SelectR3, 16, true, false);
        let back = g.step(
            &[SELECT, R3],
            false,
            slots,
            [0.0; 4],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::SelectR3,
            16,
            true,
            false,
        );
        assert!(back.exited && !back.focused);
        g.note_exit_holds(&[SELECT, R3], [0.0; 6], 0.33);
        assert_eq!(g.mods_see(&[SELECT, R3, 3], true), vec![3]);
        assert_eq!(g.mods_see(&[R3, 3], true), vec![3]);
        // A frame that did not read the pad must not treat the hold as a release.
        assert_eq!(g.mods_see(&[], false), Vec::<u8>::new());
        assert_eq!(g.mods_see(&[R3, 3], true), vec![3]);
        assert_eq!(g.mods_see(&[3], true), vec![3]);
        assert_eq!(g.mods_see(&[SELECT], true), vec![SELECT]);

        let mut g = Gate::new();
        let _ = g.step(
            &[SELECT, R3],
            false,
            slots,
            [0.0; 4],
            slots,
            gamepad::bit(SLOT_SELECT),
            Combo::SelectR3,
            16,
            true,
            false,
        );
        g.give_back();
        g.note_exit_holds(&[0], [0.0; 6], 0.33);
        assert!(!g.focused());
        assert_eq!(g.mods_see(&[0, 3], true), vec![3]);
    }

    #[test]
    fn axes_and_high_buttons_stay_hidden_until_released() {
        let mut g = Gate::new();
        let dead = 0.33;
        g.note_exit_holds(&[16, 3], [0.0, 0.6, 0.0, 0.0, 0.9, 0.0], dead);
        assert_eq!(g.mods_see(&[16, 3, 1], true), vec![1]);
        // The left pair is latched together (hypot 0.6). Trigger 4 was held, so 0.4 stays hidden.
        assert_eq!(g.mods_axes([0.1, 0.6, 0.0, 0.0, 0.4, 0.0], true, dead), [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        // A frame that did not read the pad is not a release.
        assert_eq!(g.mods_see(&[16], false), vec![16]);
        assert_eq!(g.mods_axes([0.0, 0.6, 0.0, 0.0, 0.9, 0.0], false, dead)[1], 0.6);
        assert_eq!(g.mods_see(&[3, 1], true), vec![1]);
        assert_eq!(g.mods_see(&[16], true), vec![16]);
        let back = g.mods_axes([0.0, 0.0, 0.0, 0.0, 0.0, 0.4], true, dead);
        assert_eq!(back, [0.0, 0.0, 0.0, 0.0, 0.0, 0.4]);
        assert_eq!(g.mods_axes([0.0, 0.5, 0.0, 0.0, 0.8, 0.4], true, dead), [0.0, 0.5, 0.0, 0.0, 0.8, 0.4]);
        // A stick that springs back inside the game's dead zone is released. The next push is seen.
        let mut g = Gate::new();
        g.note_exit_holds(&[], [0.0, 0.9, 0.0, 0.0, 0.0, 0.0], dead);
        assert_eq!(g.mods_axes([0.0, 0.25, 0.0, 0.0, 0.0, 0.0], true, dead)[1], 0.25);
        assert_eq!(g.mods_axes([0.0, 1.0, 0.0, 0.0, 0.0, 0.0], true, dead)[1], 1.0);
        // Each axis is inside 0.33, but the pair is outside the round zone, so it stays latched.
        let mut g = Gate::new();
        g.note_exit_holds(&[], [0.30, 0.30, 0.0, 0.0, 0.0, 0.0], dead);
        assert_eq!(g.mods_axes([0.30, 0.30, 0.0, 0.0, 0.0, 0.0], true, dead), [0.0; 6]);
        // A trigger inside the dead zone is not a hold. 0.2 with dead 0.33 never latches.
        let mut g = Gate::new();
        g.note_exit_holds(&[], [0.0, 0.0, 0.0, 0.0, 0.2, 0.0], dead);
        assert_eq!(g.mods_axes([0.0, 0.0, 0.0, 0.0, 0.2, 0.4], true, dead), [0.0, 0.0, 0.0, 0.0, 0.2, 0.4]);
        // A trigger held on the way out stays hidden until it rests below the floor.
        // 0.004 is where some Android pads sit, and it never becomes exactly 0.
        let mut g = Gate::new();
        g.note_exit_holds(&[], [0.0, 0.0, 0.0, 0.0, 0.9, 0.0], dead);
        assert_eq!(g.mods_axes([0.0, 0.0, 0.0, 0.0, 0.5, 0.4], true, dead), [0.0, 0.0, 0.0, 0.0, 0.0, 0.4]);
        assert_eq!(g.mods_axes([0.0, 0.0, 0.0, 0.0, 0.004, 0.0], true, dead)[4], 0.004);
        assert_eq!(g.mods_axes([0.0, 0.0, 0.0, 0.0, 0.2, 0.0], true, dead)[4], 0.2);
        // A dead zone of 0 still releases below the 0.05 floor, and latches above it.
        let mut g = Gate::new();
        g.note_exit_holds(&[], [0.0, 0.0, 0.0, 0.0, 0.2, 0.004], 0.0);
        assert_eq!(g.mods_axes([0.0, 0.0, 0.0, 0.0, 0.2, 0.004], true, 0.0), [0.0, 0.0, 0.0, 0.0, 0.0, 0.004]);
        assert_eq!(g.mods_axes([0.0, 0.0, 0.0, 0.0, 0.04, 0.0], true, 0.0)[4], 0.04);
        // A dead zone of 0 still releases a stick inside the 0.05 floor.
        let mut g = Gate::new();
        g.note_exit_holds(&[], [0.2, 0.0, 0.0, 0.0, 0.0, 0.0], 0.0);
        assert_eq!(g.mods_axes([0.04, 0.0, 0.0, 0.0, 0.0, 0.0], true, 0.0)[0], 0.04);
    }

    #[test]
    fn the_time_list_starts_under_the_group_chips() {
        let layout = thor_logic::screen_layout([1240, 1080], 2.5);
        let page = FocusIn { tab: thor_logic::TIME_TAB, ..FocusIn::default() };
        let shown = thor_logic::Shown {
            gm: page.gm_tab,
            time: page.time_tab,
            progress: page.progress_tab,
            treasure: page.treasure_tab,
            bestiary: page.bestiary_tab,
            pets: page.pets_tab,
            blue: page.blue_tab,
            fishing: page.fishing_tab,
        };
        let (pins, pin_n) = thor_logic::visible_pins(&page.nav_pins, page.nav_n, shown);
        let bar = thor_logic::nav_geom(&layout, &pins, pin_n, page.nav_shrunk, page.tab);
        let page_layout = thor_logic::page_for(&layout, page.tab, bar.occlude);
        let chips = super::super::thor_time::group_chips();
        let labels: Vec<&str> = chips.iter().map(|(_, label)| *label).collect();
        let geom = super::super::thor_time::time_geom(page_layout.body, page_layout.target, &labels, true);
        let mut ws = widgets(&layout, &page);
        let list = ws.iter().find(|w| w.id == Wid::List).expect("the departure table").rect;
        assert!((list[1] - geom.list[1]).abs() < 0.6, "list {list:?} geom {:?}", geom.list);
        assert!(list[1] > page_layout.body[1] + 8.0, "the table is not the whole page");
        for (i, r) in geom.chips.iter().enumerate() {
            assert!(r[1] + r[3] <= list[1] + 0.6, "chip {i} sits in the list");
            ws.push(Widget { id: Wid::Time(i as u8), rect: *r });
        }
        let from = ws.iter().position(|w| w.id == Wid::List).unwrap();
        let up = step(&ws, from, Dir::Up).expect("a chip is above the table");
        assert!(matches!(ws[up].id, Wid::Time(_)), "up from the table landed on {:?}", ws[up].id);
    }

    #[test]
    fn bestiary_rows_open_from_the_pad_and_close_is_on_the_card() {
        let layout = thor_logic::screen_layout([1240, 1080], 2.5);
        let page = FocusIn { tab: thor_logic::BESTIARY_TAB, beast_n: 4, ..FocusIn::default() };
        let ws = widgets(&layout, &page);
        assert!(ws.iter().any(|w| w.id == Wid::BeastRow(0)));
        assert!(ws.iter().any(|w| w.id == Wid::BeastRow(3)));
        let from = ws.iter().position(|w| w.id == Wid::BeastRow(0)).unwrap();
        assert_eq!(ws[step(&ws, from, Dir::Down).unwrap()].id, Wid::BeastRow(1));
        let open = FocusIn { tab: thor_logic::BESTIARY_TAB, beast_card: true, beast_lines: 8, ..FocusIn::default() };
        let ws = widgets(&layout, &open);
        assert!(ws.iter().any(|w| w.id == Wid::Close), "focus inside the card reaches Close");
        assert!(ws.iter().all(|w| !matches!(w.id, Wid::BeastRow(_))));
        let close = ws.iter().position(|w| w.id == Wid::Close).unwrap();
        assert!(step(&ws, close, Dir::Down).or_else(|| step(&ws, close, Dir::Up)).is_some());
    }

    #[test]
    fn pets_focus_starts_on_the_chips_and_steps_into_the_open_list() {
        let short = thor_logic::screen_layout([800, 480], 2.0);
        let page = FocusIn {
            tab: thor_logic::PETS_TAB,
            pets_tab: true,
            pets_chip: 0,
            job_chips: 2,
            job_cmd: 3,
            job_rows: 0,
            ..FocusIn::default()
        };
        let ws = widgets(&short, &page);
        let chip = ws.iter().position(|w| w.id == Wid::JobChip(0)).unwrap();
        assert_eq!(ws[step(&ws, chip, Dir::Right).unwrap()].id, Wid::JobChip(1));
        assert!(matches!(ws[step(&ws, chip, Dir::Down).unwrap()].id, Wid::JobRow(_)));
        assert!(ws.iter().filter(|w| matches!(w.id, Wid::JobRow(_))).count() <= 3);
        let wide = thor_logic::screen_layout([1920, 1080], 2.0);
        let split =
            FocusIn { tab: thor_logic::PETS_TAB, pets_tab: true, job_cmd: 2, job_rows: 2, ..FocusIn::default() };
        let ws = widgets(&wide, &split);
        let left = ws.iter().position(|w| w.id == Wid::JobRow(0)).unwrap();
        assert_eq!(ws[step(&ws, left, Dir::Right).unwrap()].id, Wid::JobRow(2));
        let tall = thor_logic::screen_layout([1080, 1920], 2.0);
        let long =
            FocusIn { tab: thor_logic::PETS_TAB, pets_tab: true, job_cmd: 0, job_rows: 40, ..FocusIn::default() };
        let ws = widgets(&tall, &long);
        let rows = ws.iter().filter(|w| matches!(w.id, Wid::JobRow(_))).count();
        assert!(rows < 40, "a row past the page is not a focus stop, got {rows}");
    }

    #[test]
    fn pets_pad_stops_above_the_target_strip() {
        let layout = thor_logic::screen_layout([1240, 1080], 2.5);
        let page = FocusIn {
            tab: thor_logic::PETS_TAB,
            pets_tab: true,
            job_cmd: 12,
            job_rows: 0,
            target_pad: 90.0,
            ..FocusIn::default()
        };
        let ws = widgets(&layout, &page);
        let shown = thor_logic::Shown { pets: true, ..thor_logic::Shown::with_gm(page.gm_tab) };
        let (pins, pin_n) = thor_logic::visible_pins(&page.nav_pins, page.nav_n, shown);
        let bar = thor_logic::nav_geom(&layout, &pins, pin_n, false, page.tab);
        let floor = bar.pill[1] - page.target_pad;
        let rows: Vec<_> = ws.iter().filter(|w| matches!(w.id, Wid::JobRow(_))).collect();
        assert!(!rows.is_empty());
        assert!(rows.len() < 12, "rows under the strip are not stops, got {}", rows.len());
        for w in rows {
            assert!(w.rect[1] + w.rect[3] <= floor + 0.6, "row {:?} under the strip {floor}", w.rect);
        }
    }

    #[test]
    fn the_target_card_is_not_a_pad_stop() {
        for (px, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let page = FocusIn { tab: 0, loot_card: true, ..FocusIn::default() };
            let shown = thor_logic::Shown {
                gm: page.gm_tab,
                time: page.time_tab,
                progress: page.progress_tab,
                treasure: page.treasure_tab,
                bestiary: page.bestiary_tab,
                pets: page.pets_tab,
                blue: page.blue_tab,
                fishing: page.fishing_tab,
            };
            let (pins, pin_n) = thor_logic::visible_pins(&page.nav_pins, page.nav_n, shown);
            let bar = thor_logic::nav_geom(&layout, &pins, pin_n, false, 0);
            let loot = thor_logic::loot_card(&layout, bar.pill);
            let card = thor_logic::target_card(&layout, bar.pill, Some(loot.card), None, None, false);
            let ws = widgets(&layout, &page);
            assert!(ws.iter().all(|w| w.rect != card.card), "pad focus does not land on the card {px:?}");
            assert!(ws.iter().any(|w| w.id == Wid::MapTools), "the tools button is still a stop {px:?}");
            let from = ws.iter().position(|w| w.id == Wid::MapTools).unwrap();
            for dir in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
                if let Some(next) = step(&ws, from, dir) {
                    assert_ne!(ws[next].rect, card.card, "stepping from tools landed on the card {px:?}");
                }
            }
        }
    }
}
