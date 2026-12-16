//! The companion's pages, drawn with the client's menu frames and font (`GameUi`), never generic widgets.
//! Touches become commands here. Nothing in this module sends a packet.

use super::game_ui::GameUi;
use super::iteminfo::{self, Ctx};
use super::thor_logic::{self, Bag};
use crate::inventory::{self, ItemInfo};
use std::collections::{BTreeMap, BTreeSet};

/// Android's touch slop, in dp. Device pixels are this times the screen density.
const SLIDE_DP: f32 = 8.0;
/// A held chip whose finger has travelled this far is sliding: a second finger down is not a rollover.
/// Keys use the density slop ([`SLIDE_DP`]); this is the chip rule's floor, for panels where 8 dp is less.
const CHIP_ROLL_PX: f32 = 12.0;
/// Shown when Pin is tapped and the row already holds 16 commands. A pin is not dropped to make room.
const PIN_FULL: &str = "16 pins: unpin one first";
const WHITE: [u8; 4] = [0x80, 0x80, 0x80, 0x80];
const YELLOW: [u8; 4] = [0x30, 0x78, 0x80, 0x80];
const GREY: [u8; 4] = [0x60, 0x60, 0x60, 0x80];
/// A saved part this character does not own. BGRA, so the red byte is the high one.
const RED: [u8; 4] = [0x30, 0x30, 0xc0, 0x80];
/// Job-menu gold and support blue (0x80e09620 / 0x804070a0), as companion [B, G, R, A].
const JOB_MAIN: [u8; 4] = [0x20, 0x96, 0xe0, 0x80];
const JOB_SUB: [u8; 4] = [0xa0, 0x70, 0x40, 0x80];
#[cfg(feature = "dev-tools")]
const CAMP_TAB_LABEL: &str = "Camps";
#[cfg(not(feature = "dev-tools"))]
const CAMP_TAB_LABEL: &str = "";
const TABS: [&str; 14] = [
    "Map",
    "Gear",
    "Party",
    "Items",
    "Keyboard",
    "Wiki",
    "GM",
    "Chat",
    CAMP_TAB_LABEL,
    "Time",
    "Progress",
    "Treasure",
    "Bestiary",
    "Crossbar",
];
const CROSS_CATS: [&str; 7] = ["Spells", "Job abilities", "Weapon skills", "Items", "Macros", "Library", "Clear"];
const CHANNELS: [&str; 6] = ["Say", "Party", "LS", "LS2", "Shout", "Tell"];
const STATS: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
const ELEMS: [&str; 8] = ["Fire", "Ice", "Wind", "Earth", "Thund.", "Water", "Light", "Dark"];
const FILTERS: [&str; 4] = ["PC", "NPC", "Mob", "NM"];

/// Who a map dot is, in retail name-colour order. Shapes differ so the colours are not the only cue.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Party,
    Alliance,
    Pc,
    Npc,
    /// Unclaimed monster.
    Mob,
    /// Claimed by us or our party.
    Ours,
    /// Claimed by another party of our alliance. The colour is the nameplate's red and magenta blend.
    Allied,
    /// Claimed by someone else.
    Other,
    /// Call for help.
    Aggro,
    Dead,
}

#[derive(Clone, Copy)]
pub struct Dot {
    pub id: u32,
    pub x: f32,
    pub z: f32,
    pub kind: Mark,
    pub target: bool,
    pub nm: Option<&'static str>,
    /// Placed from Wide Scan only (position as of the scan): drawn hollow and dimmer. Live entities are solid.
    pub scan: bool,
}

pub struct MapIn<'a> {
    pub name: &'a str,
    pub size: [usize; 2],
    pub rgba: &'a [u8],
    pub region: super::map::Region,
    pub pos: (f32, f32),
    pub facing: f32,
    pub dots: &'a [Dot],
}

/// One pointer transition, in the order the platform delivered it. A frame may hold many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// 1 finger, 2 stylus, 4 eraser, 0 unknown. The eraser counts as a stylus.
    Down {
        id: i32,
        pos: [f32; 2],
        tool: u8,
    },
    Move {
        id: i32,
        pos: [f32; 2],
    },
    Up {
        id: i32,
        pos: [f32; 2],
    },
    Cancel,
}

/// A contact that is still on the screen. `moved` is travel from `origin` past 8 dp.
#[derive(Clone, Copy)]
struct Contact {
    pos: [f32; 2],
    origin: [f32; 2],
    tool: u8,
    moved: bool,
    /// Where this finger was when the pinch pair locked.
    pair_from: [f32; 2],
    /// Slid after the pair locked. A drag from before the partner landed does not count.
    pair_moved: bool,
    /// Already dragging when the partner landed. That drag is not the start of a pinch.
    dragged_at_pair: bool,
}

/// The held control, mixed into the frame hash so a press repaints. None is its own value.
fn press_bits(press: Option<Kind>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    press.hash(&mut hasher);
    hasher.finish()
}

/// Stylus or the eraser end. A finger beside either one is a palm.
fn is_stylus(tool: u8) -> bool {
    matches!(tool, 2 | 4)
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[derive(Clone, Copy, PartialEq, Hash)]
enum Kind {
    Tab(u8),
    Menu,
    /// The More button on the floating bar.
    NavMore,
    /// Shrink, or the one button the shrunk bar is.
    NavShrink,
    /// Pill padding, the dimmed page, or the sheet's empty panel. Not the page under it.
    NavGrab,
    /// A tab in the More sheet. A tap switches; a hold pins.
    SheetTab(u8),
    SheetClose,
    Zoom(i8),
    Gear(u8),
    Page(i8),
    Close,
    Bag(u8),
    Sort,
    /// The game's sort of the open bag (`items::auto_sort_c`, c2s 0x03A).
    Pack,
    Item(u8, u8),
    List,
    Channel(u8),
    Char(char),
    Back,
    Enter,
    Shift,
    Caps,
    Sym,
    Space,
    Recent(u8),
    Pin(u8),
    WikiBack,
    WikiFwd,
    WikiHome,
    WikiGo,
    Quest(u8),
    Search,
    Filter(u8),
    /// The Map tab's Auto Wide Scan button (Off / 15 s / 20 s).
    AutoScan,
    /// The Map tab's names button, beside the filters.
    MapNames,
    /// Opens the pins list.
    MapPins,
    /// Freehand lines on the map.
    MapDraw,
    /// Clears this zone's freehand lines.
    MapClear,
    /// Opens the map tools sheet.
    MapTools,
    /// Closes that sheet: Close, or a tap on the map around the card.
    MapToolsClose,
    /// The sheet's empty card. A tap here stays on the sheet.
    MapToolsGrab,
    /// One pin in the list. The second value is 0 rename, 1 recolour, 2 delete.
    MapPin(u8, u8),
    /// The pins list, off a row. A drag scrolls it.
    MapPinList,
    /// Keeps the name typed for a pin.
    MapPinDone,
    /// 0 track this dot, 1 track its kind, 2 stop tracking.
    MapTrack(u8),
    /// A kind or notable monster in this zone's list. The index is into `zone_kinds`.
    MapSeen(u8),
    /// Show this dot's kind as a habitat outline.
    MapHabitat,
    /// A straight line from you to this pin or tracked target.
    MapGuide,
    Status,
    /// The job and craft list. A drag scrolls it. A tap does nothing.
    Levels,
    /// One of the three swipe suggestions.
    Swipe(u8),
    ChatTab(u8),
    /// The pill, off a label. A drag scrolls the labels.
    ChatPill,
    ChatLine(u16),
    ChatReply,
    ChatJump,
    /// One emote button. The index is into [`super::thor_chat::EMOTES`].
    Emote(u8),
    /// The "motion only" chip.
    EmoteMotion,
    /// The emote grid, off a button. A drag scrolls it.
    EmoteGrid,
    /// Action row under a long-pressed chip.
    ChipEdit,
    ChipPinToggle,
    ChipDismiss,
    ChipUndoPin,
    /// A GM page button.
    Gm(u8),
    /// A camps header button.
    Camp(u8),
    /// One camp spot's button: the stable slot, then 0 on/off, 1 radius −, 2 radius +, 3 remove.
    Spot(u8, u8),
    /// A recent name on the GM page.
    Pick(u8),
    /// One row of a GM picker. The index is into the filtered list.
    GmRow(u16),
    /// "Type an id" or "Type a name" under a picker.
    GmFallback,
    /// The monster picker's zone button.
    GmZone,
    /// Leave the picker, or return from the zone list to the monsters.
    GmBack,
    /// One row of a server custom menu on the companion.
    MenuPick(u8),
    /// Cancel that menu (the same answer as Escape on the top screen).
    MenuBack,
    /// Star a Home Point or a survival guide. The id is the point id.
    GuideStar(u16),
    /// Travel to a Home Point or a guide the open menu already offered.
    GuideGo(u16),
    /// A Warps group. 0 home points, 1 survival guides, 2 outpost warps, 3 telepoints, 4 waypoints.
    WarpGroup(u8),
    /// A Progress section. 1 quests, 2 warps, 3 spells, 4 trusts, 6 key items, 7 skills.
    /// 0 was Guides and 5 was Maps; both open Warps.
    ListSec(u8),
    /// 0 shows every row of a checklist, 1 only the missing ones.
    ListShow(u8),
    /// A Time tab departure group. 0 all, 1 ferries, 2 airships, 3 manaclipper.
    TimeGroup(u8),
    /// Opens one quest or mission. The index is into the loaded book.
    QuestOpen(u16),
    /// Starts the guide line. The index is into `quest_go` from the last paint.
    QuestGuide(u16),
    /// Current, Missions, Completed, Back, Pin, or the completed-list fold.
    QuestBar(u8),
    /// One treasure-pool row. The index is the pool slot.
    Pool(u8),
    /// Lot, Pass, Lot all, Pass all.
    Lot(u8),
    /// Floating Lot (0) or Pass (1), above the bar.
    Bubble(u8),
    /// Lot (0) or Pass (1) on one treasure row. The first value is the pool slot.
    RowBubble(u8, u8),
    /// The floating card, off the bubbles. Opens the Treasure tab.
    BubbleOpen,
    /// A Loot Rules switch, or 4 for Install loot-rules.
    Rule(u8),
    /// Opens the Loot Rules sheet.
    LootRules,
    /// Back from that sheet to the pool.
    RulesBack,
    /// Bestiary filters: 0 zone, 1 family, 2 NMs.
    Beast(u8),
    /// One bestiary row. The index is into `beast_rows`. An unseen row does not open the card.
    BeastRow(u16),
    /// The compact card for the targeted monster. A tap opens the Bestiary card. Not a pad stop.
    TargetCard,
    /// One crossbar slot. The index is the layer times 8 plus the button.
    Cross(u8),
    /// A Crossbar setup, category, or Back button.
    CrossBar(u8),
    /// One row of the Crossbar picker.
    CrossRow(u16),
    /// The live overlay's card. A tap here does not reach the control underneath.
    CrossCover,
    /// Commands or Job on the short Pets page.
    JobChip(u8),
    /// One Pets row. The index is into `pet_rows`.
    JobRow(u16),
}

/// One row of the crossbar picker. Built when a category opens, then drawn as-is.
#[derive(Clone)]
struct CrossPick {
    name: String,
    put: super::thor_cross::Put,
    spell: Option<u16>,
    ability: Option<u16>,
    item: Option<u16>,
}

/// Spell and ability names, built when those tables load. A job change does not rebuild them.
struct CrossMaps {
    spells: std::collections::HashMap<String, (u16, u32)>,
    ws: std::collections::HashMap<String, super::thor_cross::AbilFacts>,
    ja: std::collections::HashMap<String, super::thor_cross::AbilFacts>,
    pet: std::collections::HashMap<String, super::thor_cross::AbilFacts>,
}

/// One cached Progress row. Built when the guide list changes, then drawn as-is.
struct GRow {
    text: String,
    ink: [u8; 4],
    star: Option<u16>,
    go: Option<u16>,
}

/// The row under a long-pressed chip. Nothing is edited or pinned until a button is tapped.
#[derive(Clone)]
struct ChipAction {
    cmd: String,
    from_pin: bool,
    anchor: [f32; 4],
}

/// An unpin that can be put back until `until`. No extra confirm, including a default.
struct ChipUndo {
    cmd: String,
    index: usize,
    until: std::time::Instant,
}

/// A line from Android's keyboard, sorted before anything changes (`Model::ime_line`).
#[derive(Debug, PartialEq)]
enum ImeLine {
    /// Nothing but blanks while Tell asks for a name.
    Blank,
    /// The first word is not a name (letters only, up to 15).
    BadName,
    /// Goes to the chat line. `name`: a tell name that came with it; `msg` may then be empty.
    Send { name: Option<String>, msg: String },
}

/// The Keyboard tab's Android text box, as sent to Java (`setImeField`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImeCmd {
    pub show: bool,
    /// False outside the game world: the box is greyed out and refuses lines.
    pub enabled: bool,
    pub hint: &'static str,
    /// Surface pixels.
    pub rect: [i32; 4],
}

pub struct WikiCmd {
    pub show: bool,
    pub url: String,
    pub back: bool,
    pub forward: bool,
    pub home: bool,
    pub rect: [i32; 4],
}

/// A dot's card. Both lines are built when the dot is tapped. The flags choose Track / Kind.
struct MapPopup {
    name: String,
    extra: String,
    at: [f32; 2],
    id: u32,
    monster: bool,
    nm: bool,
    x: f32,
    z: f32,
}

/// What the map is following. `how`: 1 one monster, 2 a kind, 3 an NM, 4 a point (a pin or a gathering dot).
pub(super) struct Tracked {
    how: u8,
    id: u32,
    name: String,
    x: f32,
    z: f32,
    known: bool,
}

/// A monster kind or notable monster the map has plotted in this zone. The list tracks from these.
struct ZoneKind {
    name: String,
    nm: bool,
    x: f32,
    z: f32,
}

/// The bestiary card's kind. A row index would point at a different monster after a filter change.
#[derive(Clone)]
struct BeastPick {
    zone: u16,
    name: String,
}

/// The loadout an ask or the rename pad is about. A list index would point at a different row after a delete.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PupWho {
    name: String,
    slots: [u8; 14],
}

fn fold_pup_who(h: u64, who: Option<&PupWho>) -> u64 {
    let fold = |h: u64, v: u64| h.wrapping_mul(0x100000001b3).wrapping_add(v);
    let Some(who) = who else {
        return fold(h, 0xff);
    };
    let mut name = 1u64;
    for b in who.name.bytes() {
        name = name.wrapping_mul(131).wrapping_add(b as u64);
    }
    let mut slots = 0u64;
    for b in who.slots {
        slots = slots.wrapping_mul(131).wrapping_add(b as u64);
    }
    fold(fold(h, name), slots)
}

pub struct Model {
    pub tab: u8,
    hits: Vec<([f32; 4], Kind)>,
    /// The last paint's hits. A tab, symbol layer, shift, or search in this batch has moved on.
    hits_stale: bool,
    press: Option<Kind>,
    /// Fingers and styli still touching. A swallowed palm is not in here.
    contacts: BTreeMap<i32, Contact>,
    /// `dpi / 160`. Touch slop is [`SLIDE_DP`] times this. The chip-hold slop is 8 dp at this density too.
    density: f32,
    /// The contact a key, a swipe, or a stroke follows. The first down, until it lifts or a rollover.
    primary: Option<i32>,
    /// Distance of the pinch once it has started. On the map either finger sliding starts it.
    /// The first sample does not zoom.
    pinch: Option<f32>,
    /// The second finger down, with the primary. A later finger does not take its place.
    pinch_ids: Option<(i32, i32)>,
    /// Finger ids ignored because a stylus is down. Their later moves are not a pinch.
    swallowed: BTreeSet<i32>,
    /// When the current click went down. Empty during a pinch, so a resting pair is not a held key.
    down_at: Option<std::time::Instant>,
    /// The hold already opened the action row, so it is not offered again until the finger lifts.
    long_armed: bool,
    /// The long press opened the row. The release is not also a tap.
    long_sent: bool,
    /// Edit was chosen from the action row. The lift does not also send.
    /// Read by the frame stamp and by tests.
    chip_edited: bool,
    /// The finger left the press by more than the 8 dp hold slop. A long-press then does not open the row.
    chip_drift: bool,
    /// The command under the finger when it went down. A later insert into recents does not retarget it.
    chip_cmd: Option<String>,
    /// Command text painted with each chip hit. The lists can shift before the next press.
    chip_paint: Vec<(Kind, String)>,
    /// Last chip gesture: 0 none, 1 sent, 2 edited, 3 pinned. Not drawn.
    chip_did: u8,
    /// Action row under a chip, and the buttons hit before the keys.
    chip_action: Option<ChipAction>,
    chip_buttons: Vec<([f32; 4], Kind)>,
    /// Undo for the unpin that just happened.
    chip_undo: Option<ChipUndo>,
    /// A short line after Pin was refused. Drawn on the keyboard until it expires or the next press.
    chip_status: String,
    chip_status_until: Option<std::time::Instant>,
    /// Layout size from the last frame, so the action row stays on the companion.
    layout_size: [f32; 2],
    /// The line a chip tap just queued behind Enter. That Enter sends the command.
    /// Cleared once a game frame has drained `swkbd_out`, or when the line is edited.
    bare_line: Option<String>,
    /// How many times a game frame has drained `swkbd_out`, and that count when `bare_line` was set.
    swkbd_gen: u64,
    bare_gen: u64,
    gear: Option<u8>,
    help: Option<(u16, u8, u8, bool)>,
    help_page: usize,
    help_rows: usize,
    help_pages: usize,
    pub(super) bag: u8,
    sort_name: bool,
    scroll: f32,
    /// Party member scroll is in layout pixels. The item list uses `scroll` in rows, and a tab change clears it.
    party_scroll: f32,
    party_max: f32,
    /// List row height from the last layout (at least a 7 mm target). Drag uses it.
    row_h: f32,
    /// Momentum after a list drag lifts, and what it moves: 0 nothing, 1 the item list, 2 the chat log.
    fling: thor_logic::Fling,
    fling_on: u8,
    /// When the event being applied arrived (the platform sample's stamp), else the frame clock.
    ev_at: Option<std::time::Instant>,
    /// Why the last Sort tap did nothing, until then.
    pack_note: Option<(&'static str, std::time::Instant)>,
    menu_open: bool,
    key_scroll: f32,
    key_max: f32,
    keys_overflow: bool,
    gear_scroll: f32,
    gear_max: f32,
    status_scroll: f32,
    status_max: f32,
    /// Scroll of the job and craft list, in layout pixels.
    levels_scroll: f32,
    levels_max: f32,
    bag_scroll: f32,
    bag_max: f32,
    bag_rail: bool,
    menu_scroll: f32,
    menu_max: f32,
    /// Map dot filters, bits PC, NPC, Mob, NM. All on until the player turns one off.
    filters: u8,
    /// Config `thor_auto_scan` (seconds, 0 Off), as the Map tab's button shows it.
    auto_scan: u16,
    /// The button was tapped: the next pass writes `auto_scan` to the config and saves it.
    auto_scan_tapped: bool,
    /// Auto Wide Scan was just turned on: `AUTO_SCAN_WARNING` shows on the map until then.
    scan_note: Option<std::time::Instant>,
    /// When the last backspace landed, so a held key can repeat.
    back_at: Option<std::time::Instant>,
    /// Visible rows, and how many rows the list has. Drag clamps to `list_len - list_rows`.
    list_rows: f32,
    list_len: usize,
    channel: u8,
    shift: bool,
    caps: bool,
    sym: bool,
    tell: Option<String>,
    search: String,
    search_on: bool,
    recent: Vec<String>,
    pins: Vec<String>,
    loaded: bool,
    links: Vec<String>,
    web: [f32; 4],
    wiki_url: Option<String>,
    wiki_back: bool,
    wiki_fwd: bool,
    wiki_home: bool,
    wiki_external: bool,
    /// The retail hand is drawn when the pad is on this screen.
    pub(super) hand: bool,
    focus: Option<super::thor_focus::Wid>,
    web_focus: bool,
    /// Config `thor_gm_tab`. Off, the GM tab is not in the row.
    gm_tab: bool,
    /// Config `thor_time_tab`. Off, the Time tab is not in the row.
    time_tab: bool,
    /// Config `thor_time_group`. Which departure chip is on. The countdown is not in [`Self::stamp`]:
    /// other tabs must not redraw when it ticks. The open Time tab mixes the shown text in on its own,
    /// once a real second, and only when that text changes.
    time_group: u8,
    /// Set when a filter chip is tapped, so the choice is written once.
    time_group_tapped: bool,
    /// Filter chips from the last paint, for the pad.
    time_chips: Vec<(u8, [f32; 4])>,
    /// Config `thor_progress_tab`. Off, the Progress tab is not in the row.
    progress_tab: bool,
    /// Config `thor_treasure_tab`. Off, the Treasure tab is not in the row.
    treasure_tab: bool,
    /// Config `thor_loot_bubbles`. Off, the floating Lot / Pass card is never drawn.
    loot_bubbles: bool,
    /// The floating card is drawn. [`Self::loot_bits`] is what the frame hash reads.
    loot_show: bool,
    /// The card's place stays while a finger or a press hides the drawing, so the target strip does not jump.
    loot_reserve: bool,
    /// Whether the card shows, which item, and how many are waiting. Mixed into [`Self::stamp`].
    loot_bits: u64,
    /// The item the card last drew. A bubble press acts on this, not on whatever is oldest now.
    loot_painted: Option<PoolPick>,
    /// A bubble press already happened. Further presses wait until the card is drawn again.
    loot_held: bool,
    /// Oldest item still waiting, and how many. One read, then the hash, the gate and the paint share it.
    card_pick: Option<PoolPick>,
    loot_waiting: u16,
    /// The snap above still matches the pool. A new frame, or a bubble press, clears it.
    loot_snap_ok: bool,
    /// Which tab to restore when the pool empties, and which drops have already opened it.
    loot_watch: super::thor_logic::LootWatch,
    /// The Loot Rules sheet is open. The pool page itself is only the rows and the Lot line.
    rules_open: bool,
    /// The pool slot the last tap selected, with the item it showed. Lot and Pass send only
    /// while that slot still holds that item.
    pool_at: Option<PoolPick>,
    /// Pool rows from the last paint, for the pad. Lot and Pass are zero once that row has answered.
    pool_rows: Vec<PoolRowHit>,
    /// The item each pool row last drew. A row bubble acts on this, once, until the row is drawn again.
    row_paint: [Option<PoolPick>; 10],
    row_held: [bool; 10],
    /// Loot Rules' switches, read from its settings file while this tab is open.
    rules: super::thor_loot::Rules,
    rules_installed: bool,
    rules_enabled: bool,
    tracker_installed: bool,
    loot_note: String,
    loot_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// Turn loot-rules on or off on the next pass, through the mod manager's enable switch.
    loot_power: Option<bool>,
    /// When the loot files were last checked. Not every frame.
    loot_at: Option<std::time::Instant>,
    /// `world\nname` the cached paths were built for.
    loot_who: String,
    loot_rules_path: std::path::PathBuf,
    loot_char_path: std::path::PathBuf,
    loot_acct_path: std::path::PathBuf,
    /// File stamps from the last check. The dirty hash reads these and does not stat.
    pub(super) loot_rules_stamp: u64,
    pub(super) loot_char_stamp: u64,
    pub(super) loot_acct_stamp: u64,
    loot_drops: Vec<super::thor_loot::Drop>,
    loot_live: u64,
    loot_live_drops: Vec<super::thor_loot::Drop>,
    /// Rule and tracker buttons from the last paint.
    rule_rows: Vec<(u8, [f32; 4])>,
    /// Config `thor_bestiary_tab`. Off, the Bestiary tab is not in the row.
    bestiary_tab: bool,
    /// Config `thor_target_card`. Off, the compact card is not drawn.
    target_on: bool,
    target_watch: super::thor_bestiary::TargetWatch,
    /// Folded into [`Self::stamp`]. Target id, index, health, and the card's data generation.
    target_bits: u64,
    target_show: bool,
    /// A modal, the Party tab, or a text field is up. The card stays noted and is not drawn.
    target_hide: bool,
    /// The level on the card: a check, else a scan tied to this life. `None` is the estimate.
    target_known: Option<u8>,
    target_id: u32,
    target_index: u16,
    target_zone: u16,
    target_name: String,
    /// gm-data for the mob on the card. Refreshed when the zone, the name, or the file changes.
    fact_zone: u16,
    fact_name: String,
    fact_stamp: u64,
    fact_nm: bool,
    fact_est: Option<(u16, u16)>,
    beast_all: bool,
    beast_family: usize,
    /// Zone the family index belongs to. A zone change clears it.
    beast_zone: u16,
    /// The family the Family button is showing. Empty means every family.
    beast_family_name: String,
    beast_nm: bool,
    beast_key: u64,
    beast_head: String,
    beast_note: String,
    beast_rows: Vec<super::thor_bestiary::Row>,
    /// The open detail card. The name is the kind, not a row index, so a filter change cannot swap it.
    beast_card: Option<BeastPick>,
    /// The list row that opened the card. A name, not an index: a filter can reorder the list
    /// before Back. Closing the card looks the row up again.
    beast_from: Option<BeastPick>,
    beast_scroll: f32,
    beast_max: f32,
    /// Wrapped lines from the last paint. The pad's Close button uses the same plate.
    beast_lines: usize,
    /// When Hotbars was last asked for its slots. Not every frame. The live overlay uses the same cache.
    cross_at: Option<std::time::Instant>,
    /// A mix of that answer. A same-length edit still changes it. The dirty hash uses this and does not stat.
    pub(super) cross_stamp: u64,
    /// A drawn slot is still on recast, so the hash ticks once a second.
    pub(super) cross_recast: bool,
    cross_note: String,
    cross_list_note: &'static str,
    cross_slots: Vec<super::thor_cross::Slot>,
    cross_library: Vec<super::thor_cross::LibRow>,
    cross_bad: Option<&'static str>,
    cross_missing: bool,
    cross_installed: bool,
    cross_loaded: bool,
    /// Hotbars' own `on` switch. A loaded mod can still be off.
    cross_on: bool,
    cross_pad: bool,
    /// The installed mod.toml declares show_crossbar. The catalogue's Hotbars does not.
    cross_fork: bool,
    /// The last `show_crossbar` sent to the mod. None until the first apply, and again when the mod loads.
    cross_top_sent: Option<bool>,
    cross_was_loaded: bool,
    cross_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// Turn Hotbars on, in gamepad mode, on the next pass.
    cross_power: Option<bool>,
    /// Ask Hotbars for its slots on the next pass even if a second has not elapsed.
    cross_force: bool,
    /// The job pair the open editor will write. Captured when the slot was tapped.
    cross_pair: Option<(&'static str, &'static str)>,
    cross_maps: Option<CrossMaps>,
    /// Pointers of the action and name tables the maps were built from.
    cross_maps_key: (usize, usize),
    cross_bound_inv: u64,
    cross_faces_ready: bool,
    /// 0 the diamonds, 1 the category list, 2 a pick list.
    cross_edit: u8,
    cross_slot: u8,
    cross_cat: u8,
    cross_picks: Vec<CrossPick>,
    cross_cells: Vec<(u8, [f32; 4])>,
    /// The trigger layer Hotbars will fire. None when the triggers are up, the slot editor is open,
    /// or the live overlay is not allowed. One read fills this for the overlay and the Crossbar tab.
    pub(super) cross_held: Option<super::thor_cross::Side>,
    /// When `hotbar_held` last ran. The next read waits [`super::thor_cross::READ_GAP`].
    cross_poll_at: Option<std::time::Instant>,
    /// The live overlay drew this frame. The wiki page and the Android text box stay hidden while it is set.
    cross_cover: bool,
    /// The overlay card, in layout units. A tap inside it is swallowed; a tap outside still lands.
    cross_cover_rect: Option<[f32; 4]>,
    /// How many times a trigger read was taken. The cadence test checks this.
    #[cfg(test)]
    cross_reads: u32,
    cross_rows: Vec<(u16, [f32; 4])>,
    cross_bars: Vec<(u8, [f32; 4])>,
    cross_who: String,
    guides_ready: bool,
    guides: Vec<super::thor_guides::Guide>,
    homes: Vec<super::thor_guides::Guide>,
    telepoints: Vec<super::thor_guides::Guide>,
    waypoints: Vec<super::thor_guides::Guide>,
    guide_favs: std::collections::BTreeSet<u16>,
    guide_favs_loaded: bool,
    home_favs: std::collections::BTreeSet<u16>,
    home_favs_loaded: bool,
    guide_key: u64,
    /// Region-table size last seen, so a late load wakes the tab once.
    guide_meta: u64,
    guide_rows: Vec<GRow>,
    /// Star (0) and travel (1) buttons from the last paint, for the pad.
    guide_btns: Vec<(u16, u8, [f32; 4])>,
    /// Button specs for the paint in progress. Kept so a frame does not allocate a new list.
    guide_paint: Vec<(u16, u8, [f32; 4], bool)>,
    /// Which Progress section is open. See [`progress_section`].
    list_sec: u8,
    /// Config `thor_warp_group`. 0 home points, 1 survival guides, 2 outpost warps, 3 telepoints, 4 waypoints.
    warp_group: u8,
    /// Set when a warp chip is tapped, so the choice is written once.
    warp_group_tapped: bool,
    /// Warp group chips from the last paint, for the pad.
    warp_chips: Vec<(u8, [f32; 4])>,
    /// A checklist shows only its missing rows.
    list_missing: bool,
    /// Cached checklist rows for `list_sec`. Rebuilt when the checklist bits change, not when you walk.
    check_rows: Vec<GRow>,
    check_key: u64,
    /// Section and filter buttons from the last paint, for the pad.
    /// Sections are 0..4 and 6..7 (5 was Maps). 8 all, 9 missing, 10..15 the quest bar.
    list_btns: Vec<(u8, [f32; 4])>,
    /// 0 current quests, 1 current missions, 2 completed.
    quest_view: u8,
    quest_open: Option<u16>,
    /// The open record, so Pin does not look the book up again while the page sits.
    quest_open_pin: Option<super::thor_quests::Pin>,
    /// `book_stamp` last seen. A new quest-data.txt closes a detail page that would now be a different record.
    quest_book: Option<u64>,
    /// Completed starts folded.
    quest_fold: bool,
    quest_built: bool,
    quest_key: u64,
    quest_rows: Vec<super::thor_quests::ViewRow>,
    /// Guide targets from the last paint. The button's index points here.
    quest_go: Vec<(u16, f32, f32)>,
    /// Open (sub 0) and Guide (sub 1) hits for the pad.
    quest_btns: Vec<(u16, u8, [f32; 4])>,
    quest_paint: Vec<(super::thor_quests::RowAct, [f32; 4])>,
    /// Config `thor_swipe`. A drag across letters enters a word. A short tap still types.
    swipe: bool,
    /// Config `thor_android_keyboard`. The Keyboard tab shows Android's text box instead of the keys.
    android_kb: bool,
    /// Where the Android text box goes, in layout units. Zero when this paint did not place one.
    ime_rect: [f32; 4],
    /// Android keyboard, Tell channel: who each line goes to. None asks for the name (the line's first word).
    ime_tell_to: Option<String>,
    /// Android keyboard: why the last line was not taken (it stays in the box).
    ime_note: &'static str,
    trail: Vec<[f32; 2]>,
    /// When each drawn trail point was sampled. Same length as `trail`. Points older than 600 ms go.
    trail_at: Vec<std::time::Instant>,
    /// The whole swipe, including points that have faded off the drawn line. Recognition uses this.
    swipe_path: Vec<[f32; 2]>,
    swiping: bool,
    /// The key under the finger during a swipe. Cleared when the finger lifts.
    under: Option<Kind>,
    /// Pointer id that owns `trail`. A different pointer cancels the swipe.
    swipe_ptr: i32,
    /// Swipes that could not be placed yet. A send drops them so they do not land on the next line.
    swipe_hold: Vec<Vec<String>>,
    /// The text last inserted for a swipe, including the trailing space.
    swipe_word: String,
    swipe_alts: Vec<String>,
    swipe_q: [f32; 2],
    swipe_p: [f32; 2],
    swipe_a: [f32; 2],
    swipe_key: f32,
    /// The companion screen is up.
    companion_up: bool,
    pub(super) wiki_key: Option<i32>,
    pub(super) wiki_scroll: [i32; 2],
    map_pan: [f32; 2],
    /// The corner square last drawn, so a redraw does not build the string again while the cell holds.
    grid_key: super::thor_map::Square,
    grid_text: String,
    /// Axis labels for the open map. Cleared and refilled from static letter and number strings.
    axis: Vec<super::thor_map::AxisLabel>,
    /// Config `thor_map_names`. On shows one name per monster kind, and notable-monster names.
    show_names: bool,
    names_tapped: bool,
    /// Config `thor_map_habitats`. Off hides the shade. Marks are still kept.
    show_habitats: bool,
    habitats_tapped: bool,
    habitats: Vec<super::thor_map::Habitat>,
    /// When set, only this kind's outline is drawn.
    habitat_focus: Option<String>,
    habitat_dirty: bool,
    /// When the habitat file was last due. A dirty set waits a minute, then this, between writes.
    habitat_at: Option<std::time::Instant>,
    /// Screen points of the outline being drawn. Cleared and refilled; capacity stays.
    hab_screen: Vec<[f32; 2]>,
    /// Config `thor_map_guide`. A line along walkable ground, or straight when no path is found.
    show_guide: bool,
    guide_tapped: bool,
    /// World point of the guide line. None when there is no line.
    guide: Option<(f32, f32)>,
    /// The line follows the tracked target instead of a fixed pin.
    guide_follow: bool,
    guide_dist: i32,
    guide_bear: &'static str,
    guide_text: String,
    /// World points of the walk. Empty when the line is straight.
    guide_path: Vec<(f32, f32)>,
    guide_search: Option<super::thor_map::WalkSearch>,
    /// Player and target where the current search was started.
    guide_anchor: Option<(f32, f32)>,
    guide_target: Option<(f32, f32)>,
    /// No walk was found, so the map says so and draws a straight line.
    guide_straight: bool,
    guide_said: bool,
    /// Steps taken while a search is still running, so an idle panel keeps working on it.
    guide_steps: u32,
    /// Dots from the last paint, so a tap can name one without building the list again.
    seen: Vec<super::thor_map::DotSeen>,
    /// `(id, nm)` to the index in `seen`. Rebuilt once a frame so a lookup is not a scan of every dot.
    /// A `BTreeMap` so `Model::new` can stay `const` (`HashMap::new` is not).
    seen_ix: std::collections::BTreeMap<(u32, bool), usize>,
    /// Kinds and notable monsters plotted in this zone, for the track list.
    zone_kinds: Vec<ZoneKind>,
    kind_order: Vec<usize>,
    kind_pick: Vec<usize>,
    kinds: Vec<super::thor_map::KindSlot>,
    /// A tap on a dot: its name, and a level line when gm-data has one.
    popup: Option<MapPopup>,
    /// Pins and freehand lines for `pins_zone`, loaded when that zone changes.
    pins_zone: u16,
    /// The zone and character last seen on a tick. `u16::MAX` and 0 mean none yet.
    world_zone: u16,
    world_char: u32,
    marks_loaded: bool,
    map_pins: Vec<super::thor_map::Pin>,
    strokes: Vec<super::thor_map::Stroke>,
    stroke_open: bool,
    /// Bumps when a pin or a stroke point changes, so a still player still redraws the line.
    stroke_n: u32,
    draw_on: bool,
    draw_ink: u8,
    /// The tools sheet is over the map.
    map_tools: bool,
    pins_open: bool,
    pins_scroll: f32,
    pins_max: f32,
    pins_panel: [f32; 4],
    pin_edit: Option<u8>,
    pin_name: String,
    map_area: [f32; 4],
    map_xf: Option<super::thor_map::Xform>,
    /// The primary finger, in layout pixels.
    finger: [f32; 2],
    map_note: String,
    map_note_until: Option<std::time::Instant>,
    pub(super) track: Option<Tracked>,
    /// Whole yalms last written into `track_label`, so the label is not built every frame.
    track_dist: i32,
    track_label: String,
    /// Wide Scan generation already checked for the tracked NM.
    track_gen: u64,
    /// Away members' lines, rebuilt only when the roster's zones change.
    party_sig: u64,
    party_away: Vec<String>,
    party_n: usize,
    bag_n: usize,
    bag_ids: Vec<u8>,
    hold: super::thor_focus::Hold,
    prev_pad: Vec<u8>,
    /// The map texture last given to the UI. The previous one is released when the zone changes.
    map_tex: String,
    /// Companion item icons, oldest first, capped so a long session does not keep every icon.
    icons: Vec<String>,
    pub(super) chat: super::thor_chat::Board,
    camp: super::thor_page::CampView,
    camp_lo: i32,
    camp_hi: i32,
    /// Set once from the character's level. Later stepper taps are the player's.
    camp_band: bool,
    camp_name: String,
    gm_lines: Vec<String>,
    gm_names: Vec<String>,
    /// A recent name or the last one sent, ahead of the current target.
    picked: String,
    speed: i32,
    weather: i32,
    pending: Option<super::thor_page::Pending>,
    /// Zone or monster name on the confirm button, when the pending id was picked from a list.
    confirm_label: String,
    ask: Option<super::thor_page::Ask>,
    ask_text: String,
    /// Zone the monster picker lists. Set from the zone you are in when Spawn or Goto id opens.
    mob_zone: u16,
    /// The open monster picker sends `!spawnmob` (else `!gotoid`).
    mob_spawn: bool,
    /// The zone list is choosing `mob_zone`, not sending `!zone`.
    zone_for_mob: bool,
    /// The rows last drawn. A tap resolves against this list, not a fresh read of who is in the zone.
    pick_rows: Vec<PickChoice>,
    /// The tab the open prompt was asked from (a prompt over a prompt keeps the first one's).
    ask_from: u8,
    page_max: f32,
    /// A server custom menu is covering the page (the companion is up and `gmtell` is open).
    server_menu: bool,
    /// How many options that menu has. The pad's focus list is these rows plus Back.
    gm_menu_n: usize,
    gm_menu_scroll: f32,
    gm_menu_max: f32,
    /// Last cursor this menu revealed. `usize::MAX` until the first paint, so a new prompt scrolls to its row.
    gm_menu_cursor: usize,
    /// `/say` lines waiting on the one-second chat gate. A refresh stays last.
    queued: Vec<super::thor_page::PendingSay>,
    /// A refused say is not tried again until this instant.
    say_hold: Option<std::time::Instant>,
    /// One list refresh after a camp action's BC reply, or at this instant.
    refresh_wait: Option<super::thor_page::RefreshWait>,
    /// Spot ids in the order their buttons were first drawn. A hit stores the index, not the row.
    spot_slots: Vec<String>,
    /// The Camps page drew its lsb-bots note on a row of its own (no room beside the level band).
    camp_note_row: bool,
    /// Saved pins. The bar draws five. Extra slots keep a hidden job pin. `nav_n` is how many count.
    nav_pins: [u8; super::thor_logic::NAV_PIN_SAVED],
    nav_n: u8,
    nav_shrunk: bool,
    /// The More sheet is covering the page.
    nav_sheet: bool,
    /// Pins have been read from config once.
    nav_loaded: bool,
    /// The next `absorb` writes the pins and the shrunk flag.
    nav_dirty: bool,
    /// "Five tabs are pinned" until this instant.
    nav_note_until: Option<std::time::Instant>,
    /// Extra scroll on a list that draws under the bar, so the last row can clear it.
    nav_clear: f32,
    /// Cancel (B) was down last frame. Used when the pad is with the game.
    cancel_was: bool,
    /// This B press already closed the sheet or answered a server menu. Held B stays out of the game.
    cancel_eaten: bool,
    /// When a touch last closed a companion overlay. Android Back inside
    /// [`thor_logic::BACK_AFTER_TOUCH_MS`] stays on the companion.
    touch_closed: Option<std::time::Instant>,
    /// A map press that started in the bottom edge band of a shrunk bar. Pan waits until the
    /// gesture is a swipe, or it has gone sideways or down.
    edge_hold: bool,
    /// How many times this frame's slot pass has reclaimed. Tests check it stays at one per pass.
    #[cfg(test)]
    reclaim_n: u32,
    /// Keys handed to the game. A pin rename must not bump this.
    #[cfg(test)]
    keys_sent: u32,
    /// Commands that passed the tap gate. `World` has no test constructor, so this is the send.
    #[cfg(test)]
    pet_sent: Vec<String>,
    /// Config `thor_pets_tab` and SMN, BST or PUP on main or sub.
    pets_on: bool,
    /// Config `thor_blue_tab` and Blue Mage on main or sub.
    blue_on: bool,
    /// "Teaches:" on the target card. Config `thor_blue_notice`.
    pub(super) blue_notice: bool,
    /// 0 all, 1 missing, 2 set, 3 seen teacher.
    blue_chip: u8,
    blue_chip_tapped: bool,
    /// 0 is every family.
    blue_family: u8,
    blue_family_tapped: bool,
    /// The spell whose card is open.
    blue_card: Option<u16>,
    blue_scroll: f32,
    blue_max: f32,
    /// Spell ids in the order the rows were painted.
    blue_ids: Vec<u16>,
    /// Families the picker cycles, not including 0.
    blue_fams: Vec<u8>,
    blue_row_n: usize,
    /// Lines in the open spell card. Sizes the plate the same way focus does.
    blue_lines: usize,
    /// The last list rebuild. Scrolling does not change it.
    blue_key: u64,
    blue_cached: Option<super::thor_blue::Page>,
    /// Fishing is registered. The page is not drawn yet, so this stays false.
    fishing_on: bool,
    /// Config `thor_pets_tap`. On by default. Off, a row is view only.
    pets_tap: bool,
    /// 0 commands, 1 job. The short page's chip.
    pets_chip: u8,
    pets_chip_tapped: bool,
    /// 0 equipped, 1 upgrades. Config `thor_gear_view`.
    gear_view: u8,
    gear_view_tapped: bool,
    /// The slot whose path card is open.
    upgrade_card: Option<u8>,
    /// The row to put the pad back on when the card closes.
    upgrade_from: Option<u8>,
    upgrade_scroll: f32,
    upgrade_max: f32,
    upgrade_lines: usize,
    /// Line step used when the path card opens, so the plate matches the one paint draws.
    upgrade_step: f32,
    /// Scroll of the upgrade list.
    upgrade_list: f32,
    upgrade_list_max: f32,
    /// Bags, job and job-data.txt generation the cached page was built from.
    upgrade_key: u64,
    upgrade_cached: Option<super::thor_upgrades::Page>,
    /// The rows last drawn, in hit order. A tap reads this list.
    pet_rows: Vec<super::thor_pets::Line>,
    /// Command and job rows in that paint. The pad's focus list uses the same counts.
    pet_cmd_n: usize,
    pet_job_n: usize,
    /// This character's automaton loadouts. Disk stays in the tick, and tests never write it.
    pup_book: super::thor_pets::Book,
    /// The Apply the player started. Opening the list does not set this.
    pup_apply: Option<super::thor_pets::Apply>,
    /// Loadout whose missing parts the player has not answered yet. Name and the 14 slot bytes.
    pup_ask: Option<PupWho>,
    pup_pick: Option<u8>,
    /// The loadout the rename pad was opened on. The typed name is `pup_draft`.
    pup_rename: Option<PupWho>,
    /// The rename pad. While it is set, the job list is that pad.
    pup_draft: Option<String>,
    /// A loadout action already used this paint. The next paint clears it.
    pup_spent: bool,
    pup_shift: bool,
    pup_note: String,
    /// Cancel, read by the next tick if a step was already in flight.
    pup_cancel: bool,
    /// Last zone, zone-in counter, Mog House flag and job the tick saw. The first value is not a change.
    pup_zone: Option<u16>,
    pup_gen: Option<u64>,
    pup_house: Option<bool>,
    pup_job: Option<(u8, u8)>,
    /// The next Pets paint scrolls the job list to the ask, the queue, or the rename pad.
    pup_reveal: bool,
    /// The zone a "this zone" habitat reset chose.
    #[cfg(test)]
    reset_zone: Option<u16>,
}

/// Camps/GM status while a queued say waits for the player to finish their chat line.
const WAIT_TYPING: &str = "Waiting: chat line open";

#[derive(Clone)]
enum PickAct {
    Zone(u16),
    Mob { spawn: bool, id: u32 },
    Name { bring: bool, name: String },
}

#[derive(Clone)]
struct PickChoice {
    label: String,
    nm: bool,
    act: PickAct,
}

fn beast_cache_key(generation: u64, mark: u64, all: bool, nm: bool, family: usize, stamp: u64, zone: u16) -> u64 {
    generation
        .wrapping_mul(0x100000001b3)
        .wrapping_add(mark)
        .wrapping_mul(0x100000001b3)
        .wrapping_add(all as u64)
        .wrapping_mul(0x100000001b3)
        .wrapping_add(nm as u64)
        .wrapping_mul(0x100000001b3)
        .wrapping_add(family as u64)
        .wrapping_mul(0x100000001b3)
        .wrapping_add(stamp)
        .wrapping_mul(0x100000001b3)
        .wrapping_add(zone as u64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PoolPick {
    slot: u8,
    item: u16,
    start: u32,
}

/// One treasure row from the last paint. `lot` and `pass` are zero when the row shows its state.
#[derive(Clone, Copy)]
struct PoolRowHit {
    slot: u8,
    body: [f32; 4],
    lot: [f32; 4],
    pass: [f32; 4],
}

/// What the loadout queue reads. Tests fill a small stand-in. `World` has no test constructor.
pub(super) trait PupSrc {
    fn zone(&self) -> u16;
    fn zone_gen(&self) -> u64;
    fn zoning(&self) -> bool;
    fn in_house(&self) -> bool;
    fn jobs(&self) -> (u8, u8);
    fn playonline_locked(&self) -> bool;
    fn char_name(&self) -> &str;
    fn world_name(&self) -> &str;
    fn side(&self) -> Option<usize>;
    fn slots(&self, side: usize) -> Option<[u8; 14]>;
    fn activated(&self, side: usize) -> bool;
    fn bonus(&self, side: usize) -> i32;
    fn owned(&self, side: usize, slot: usize, byte: u8) -> bool;
    fn rec(&self, id: u16) -> Option<(u16, u32)>;
    fn item_name(&self, id: u16) -> String;
    fn refusal_line(&self) -> String;
    fn throttle_ready(&self) -> bool;
    fn sent_at(&self) -> Option<std::time::Instant>;
    fn remove_all(&mut self, side: usize);
    fn set_slot(&mut self, slot: usize, item: u16) -> Result<(), &'static str>;
    fn refuse_out(&mut self);
}

impl PupSrc for super::World {
    fn zone(&self) -> u16 {
        self.pos_zone
    }

    fn zone_gen(&self) -> u64 {
        self.zone_user_gen
    }

    fn zoning(&self) -> bool {
        self.zoning_since.is_some()
    }

    fn in_house(&self) -> bool {
        self.myroom.is_some()
    }

    fn jobs(&self) -> (u8, u8) {
        self.stats.as_ref().map(|s| (s.main.0, s.sub.0)).unwrap_or((0, 0))
    }

    fn playonline_locked(&self) -> bool {
        super::World::retail_locked(self)
    }

    fn char_name(&self) -> &str {
        &self.name
    }

    fn world_name(&self) -> &str {
        &self.world_name
    }

    fn side(&self) -> Option<usize> {
        super::pupset::side(self)
    }

    fn slots(&self, side: usize) -> Option<[u8; 14]> {
        super::pupset::read_slots(self, side)
    }

    fn activated(&self, side: usize) -> bool {
        super::pupset::activated(self, side)
    }

    fn bonus(&self, side: usize) -> i32 {
        super::pupset::capacity_bonus(self, side)
    }

    fn owned(&self, side: usize, slot: usize, byte: u8) -> bool {
        super::pupset::part_owned(self, side, slot, byte)
    }

    fn rec(&self, id: u16) -> Option<(u16, u32)> {
        super::pupset::rec(self, id)
    }

    fn item_name(&self, id: u16) -> String {
        super::pupset::item_name(self, id)
    }

    fn refusal_line(&self) -> String {
        super::pupset::refusal_line(self)
    }

    fn throttle_ready(&self) -> bool {
        !self.ext_job_sent.is_some_and(|t| t.elapsed() < super::bluset::THROTTLE)
    }

    fn sent_at(&self) -> Option<std::time::Instant> {
        self.ext_job_sent
    }

    fn remove_all(&mut self, side: usize) {
        let _ = super::pupset::remove_all_side(self, side);
    }

    fn set_slot(&mut self, slot: usize, item: u16) -> Result<(), &'static str> {
        super::pupset::set_slot(self, slot, item)
    }

    fn refuse_out(&mut self) {
        super::pupset::refuse_out(self);
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        self.save_habitats();
        self.flush_pup_now();
    }
}

impl Model {
    pub const fn new() -> Self {
        Self {
            tab: 0,
            hits: Vec::new(),
            hits_stale: false,
            press: None,
            contacts: BTreeMap::new(),
            density: 1.0,
            primary: None,
            pinch: None,
            pinch_ids: None,
            swallowed: BTreeSet::new(),
            down_at: None,
            long_armed: false,
            long_sent: false,
            chip_edited: false,
            chip_drift: false,
            chip_cmd: None,
            chip_paint: Vec::new(),
            chip_did: 0,
            chip_action: None,
            chip_buttons: Vec::new(),
            chip_undo: None,
            chip_status: String::new(),
            chip_status_until: None,
            layout_size: [0.0; 2],
            bare_line: None,
            swkbd_gen: 0,
            bare_gen: 0,
            gear: None,
            help: None,
            help_page: 0,
            help_rows: 4,
            help_pages: 1,
            bag: 0,
            sort_name: false,
            scroll: 0.0,
            party_scroll: 0.0,
            party_max: 0.0,
            row_h: 16.0,
            fling: thor_logic::Fling::new(),
            fling_on: 0,
            ev_at: None,
            pack_note: None,
            menu_open: false,
            key_scroll: 0.0,
            key_max: 0.0,
            keys_overflow: false,
            gear_scroll: 0.0,
            gear_max: 0.0,
            status_scroll: 0.0,
            status_max: 0.0,
            levels_scroll: 0.0,
            levels_max: 0.0,
            bag_scroll: 0.0,
            bag_max: 0.0,
            bag_rail: false,
            menu_scroll: 0.0,
            menu_max: 0.0,
            filters: 0x0f,
            auto_scan: 0,
            auto_scan_tapped: false,
            scan_note: None,
            back_at: None,
            list_rows: 1.0,
            list_len: 0,
            channel: 0,
            shift: false,
            caps: false,
            sym: false,
            tell: None,
            search: String::new(),
            search_on: false,
            recent: Vec::new(),
            pins: Vec::new(),
            loaded: false,
            links: Vec::new(),
            web: [0.0; 4],
            wiki_url: None,
            wiki_back: false,
            wiki_fwd: false,
            wiki_home: false,
            wiki_external: false,
            hand: false,
            focus: None,
            web_focus: false,
            gm_tab: false,
            time_tab: true,
            time_group: 0,
            time_group_tapped: false,
            time_chips: Vec::new(),
            progress_tab: true,
            treasure_tab: true,
            loot_bubbles: true,
            loot_show: false,
            loot_reserve: false,
            loot_bits: 0,
            loot_painted: None,
            loot_held: false,
            card_pick: None,
            loot_waiting: 0,
            loot_snap_ok: false,
            loot_watch: super::thor_logic::LootWatch::new(),
            rules_open: false,
            pool_at: None,
            pool_rows: Vec::new(),
            row_paint: [None; 10],
            row_held: [false; 10],
            rules: super::thor_loot::Rules::defaults(),
            rules_installed: false,
            rules_enabled: false,
            tracker_installed: false,
            loot_note: String::new(),
            loot_rx: None,
            loot_power: None,
            loot_at: None,
            loot_who: String::new(),
            loot_rules_path: std::path::PathBuf::new(),
            loot_char_path: std::path::PathBuf::new(),
            loot_acct_path: std::path::PathBuf::new(),
            loot_rules_stamp: 0,
            loot_char_stamp: 0,
            loot_acct_stamp: 0,
            loot_drops: Vec::new(),
            loot_live: 0,
            loot_live_drops: Vec::new(),
            rule_rows: Vec::new(),
            bestiary_tab: true,
            target_on: true,
            target_watch: super::thor_bestiary::TargetWatch::new(),
            target_bits: 0,
            target_show: false,
            target_hide: false,
            target_known: None,
            target_id: 0,
            target_index: 0,
            target_zone: 0,
            target_name: String::new(),
            fact_zone: 0,
            fact_name: String::new(),
            fact_stamp: 0,
            fact_nm: false,
            fact_est: None,
            beast_all: false,
            beast_family: 0,
            beast_zone: u16::MAX,
            beast_family_name: String::new(),
            beast_nm: false,
            beast_key: u64::MAX,
            beast_head: String::new(),
            beast_note: String::new(),
            beast_rows: Vec::new(),
            beast_card: None,
            beast_from: None,
            beast_scroll: 0.0,
            beast_max: 0.0,
            beast_lines: 1,
            cross_at: None,
            cross_stamp: 0,
            cross_recast: false,
            cross_note: String::new(),
            cross_list_note: "",
            cross_slots: Vec::new(),
            cross_library: Vec::new(),
            cross_bad: None,
            cross_missing: true,
            cross_installed: false,
            cross_loaded: false,
            cross_on: false,
            cross_pad: false,
            cross_fork: false,
            cross_top_sent: None,
            cross_was_loaded: false,
            cross_rx: None,
            cross_power: None,
            cross_force: false,
            cross_pair: None,
            cross_maps: None,
            cross_maps_key: (0, 0),
            cross_bound_inv: 0,
            cross_faces_ready: false,
            cross_edit: 0,
            cross_slot: 0,
            cross_cat: 0,
            cross_picks: Vec::new(),
            cross_cells: Vec::new(),
            cross_held: None,
            cross_poll_at: None,
            cross_cover: false,
            cross_cover_rect: None,
            #[cfg(test)]
            cross_reads: 0,
            cross_rows: Vec::new(),
            cross_bars: Vec::new(),
            cross_who: String::new(),
            guides_ready: false,
            guides: Vec::new(),
            homes: Vec::new(),
            telepoints: Vec::new(),
            waypoints: Vec::new(),
            guide_favs: std::collections::BTreeSet::new(),
            guide_favs_loaded: false,
            home_favs: std::collections::BTreeSet::new(),
            home_favs_loaded: false,
            guide_key: 0,
            guide_meta: 0,
            guide_rows: Vec::new(),
            guide_btns: Vec::new(),
            guide_paint: Vec::new(),
            list_sec: 0,
            warp_group: 0,
            warp_group_tapped: false,
            warp_chips: Vec::new(),
            list_missing: false,
            check_rows: Vec::new(),
            check_key: 0,
            list_btns: Vec::new(),
            quest_view: 0,
            quest_open: None,
            quest_open_pin: None,
            quest_book: None,
            quest_fold: true,
            quest_built: false,
            quest_key: 0,
            quest_rows: Vec::new(),
            quest_go: Vec::new(),
            quest_btns: Vec::new(),
            quest_paint: Vec::new(),
            swipe: true,
            android_kb: false,
            ime_rect: [0.0; 4],
            ime_tell_to: None,
            ime_note: "",
            trail: Vec::new(),
            swipe_path: Vec::new(),
            trail_at: Vec::new(),
            swiping: false,
            under: None,
            swipe_ptr: 0,
            swipe_hold: Vec::new(),
            swipe_word: String::new(),
            swipe_alts: Vec::new(),
            swipe_q: [0.0; 2],
            swipe_p: [0.0; 2],
            swipe_a: [0.0; 2],
            swipe_key: 16.0,
            companion_up: false,
            wiki_key: None,
            wiki_scroll: [0; 2],
            map_pan: [0.0; 2],
            grid_key: super::thor_map::Square::Hidden,
            grid_text: String::new(),
            axis: Vec::new(),
            show_names: true,
            names_tapped: false,
            show_habitats: false,
            habitats_tapped: false,
            habitats: Vec::new(),
            habitat_focus: None,
            habitat_dirty: false,
            habitat_at: None,
            hab_screen: Vec::new(),
            show_guide: true,
            guide_tapped: false,
            guide: None,
            guide_follow: false,
            guide_dist: -1,
            guide_bear: "",
            guide_text: String::new(),
            guide_path: Vec::new(),
            guide_search: None,
            guide_anchor: None,
            guide_target: None,
            guide_straight: false,
            guide_said: false,
            guide_steps: 0,
            seen: Vec::new(),
            seen_ix: std::collections::BTreeMap::new(),
            zone_kinds: Vec::new(),
            kind_order: Vec::new(),
            kind_pick: Vec::new(),
            kinds: Vec::new(),
            popup: None,
            pins_zone: u16::MAX,
            world_zone: u16::MAX,
            world_char: 0,
            marks_loaded: false,
            map_pins: Vec::new(),
            strokes: Vec::new(),
            stroke_open: false,
            stroke_n: 0,
            draw_on: false,
            draw_ink: 2,
            map_tools: false,
            pins_open: false,
            pins_scroll: 0.0,
            pins_max: 0.0,
            pins_panel: [0.0; 4],
            pin_edit: None,
            pin_name: String::new(),
            map_area: [0.0; 4],
            map_xf: None,
            finger: [0.0; 2],
            map_note: String::new(),
            map_note_until: None,
            track: None,
            track_dist: -1,
            track_label: String::new(),
            track_gen: u64::MAX,
            party_sig: u64::MAX,
            party_away: Vec::new(),
            party_n: 0,
            bag_n: 1,
            bag_ids: Vec::new(),
            hold: super::thor_focus::Hold::fresh(),
            prev_pad: Vec::new(),
            map_tex: String::new(),
            icons: Vec::new(),
            chat: super::thor_chat::Board::new(),
            camp: super::thor_page::CampView::new(),
            camp_lo: 1,
            camp_hi: 3,
            camp_band: false,
            camp_name: String::new(),
            gm_lines: Vec::new(),
            gm_names: Vec::new(),
            picked: String::new(),
            speed: 0,
            weather: 0,
            pending: None,
            confirm_label: String::new(),
            ask: None,
            ask_text: String::new(),
            mob_zone: 0,
            mob_spawn: false,
            zone_for_mob: false,
            pick_rows: Vec::new(),
            ask_from: super::thor_logic::GM_TAB,
            page_max: 0.0,
            server_menu: false,
            gm_menu_n: 0,
            gm_menu_scroll: 0.0,
            gm_menu_max: 0.0,
            gm_menu_cursor: usize::MAX,
            queued: Vec::new(),
            say_hold: None,
            refresh_wait: None,
            spot_slots: Vec::new(),
            camp_note_row: false,
            nav_pins: super::thor_logic::pin_slots(&super::thor_logic::DEFAULT_NAV_PINS),
            nav_n: 5,
            nav_shrunk: false,
            nav_sheet: false,
            nav_loaded: false,
            nav_dirty: false,
            nav_note_until: None,
            nav_clear: 0.0,
            cancel_was: false,
            cancel_eaten: false,
            touch_closed: None,
            edge_hold: false,
            pets_on: false,
            blue_on: false,
            blue_notice: true,
            blue_chip: 0,
            blue_chip_tapped: false,
            blue_family: 0,
            blue_family_tapped: false,
            blue_card: None,
            blue_scroll: 0.0,
            blue_max: 0.0,
            blue_ids: Vec::new(),
            blue_fams: Vec::new(),
            blue_row_n: 0,
            blue_lines: 1,
            blue_key: 0,
            blue_cached: None,
            fishing_on: false,
            pets_tap: true,
            pets_chip: 0,
            pets_chip_tapped: false,
            gear_view: 0,
            gear_view_tapped: false,
            upgrade_card: None,
            upgrade_from: None,
            upgrade_scroll: 0.0,
            upgrade_max: 0.0,
            upgrade_lines: 1,
            upgrade_step: 16.0,
            upgrade_list: 0.0,
            upgrade_list_max: 0.0,
            upgrade_key: 0,
            upgrade_cached: None,
            pet_rows: Vec::new(),
            pet_cmd_n: 0,
            pet_job_n: 0,
            pup_book: super::thor_pets::Book::blank(),
            pup_apply: None,
            pup_ask: None,
            pup_pick: None,
            pup_rename: None,
            pup_draft: None,
            pup_spent: false,
            pup_shift: false,
            pup_note: String::new(),
            pup_cancel: false,
            pup_zone: None,
            pup_gen: None,
            pup_house: None,
            pup_job: None,
            pup_reveal: false,
            #[cfg(test)]
            reclaim_n: 0,
            #[cfg(test)]
            keys_sent: 0,
            #[cfg(test)]
            pet_sent: Vec::new(),
            #[cfg(test)]
            reset_zone: None,
        }
    }

    pub(super) fn cross_edit_bits(&self) -> u64 {
        let mut h = self.cross_edit as u64
            ^ (self.cross_slot as u64) << 8
            ^ (self.cross_cat as u64) << 16
            ^ (self.cross_picks.len() as u64) << 24
            ^ (self.cross_pad as u64) << 40
            ^ (self.cross_on as u64) << 41
            ^ (self.cross_loaded as u64) << 42
            ^ (self.cross_installed as u64) << 43
            ^ (self.cross_rx.is_some() as u64) << 44
            ^ (self.cross_fork as u64) << 45;
        let fold = |h: u64, b: u8| h.wrapping_mul(131).wrapping_add(b as u64);
        for b in self.cross_note.bytes().take(120) {
            h = fold(h, b);
        }
        if let Some(bad) = self.cross_bad {
            h = fold(h, 1);
            for b in bad.bytes() {
                h = fold(h, b);
            }
        }
        h
    }

    /// Layout-pixel pan of the companion map. The repaint hash and the Wide Scan dots follow it.
    pub(super) fn map_pan(&self) -> [f32; 2] {
        self.map_pan
    }

    pub fn stamp(&self) -> u64 {
        let mut h = self.tab as u64;
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(self.bag as u64);
        h ^= ((self.scroll * 64.0) as u32 as u64) << 30;
        h ^= (self.party_scroll as u32) as u64;
        h ^= (self.pack_note.is_some() as u64) << 29;
        h ^= (self.scan_note.is_some() as u64) << 31;
        h ^= self.gear.unwrap_or(99) as u64;
        h ^= (self.help.map(|h| h.0).unwrap_or(0) as u64) << 16;
        h ^= self.help_page as u64;
        h ^=
            (self.shift as u64) | ((self.caps as u64) << 1) | ((self.sym as u64) << 2) | ((self.sort_name as u64) << 3);
        h ^= self.search.len() as u64 ^ self.tell.as_ref().map(|s| s.len() as u64).unwrap_or(0) << 8;
        h ^= self.recent.len() as u64 ^ (self.pins.len() as u64) << 4 ^ (self.search_on as u64) << 12;
        h ^= (self.chip_action.is_some() as u64) << 26
            ^ (self.chip_undo.is_some() as u64) << 27
            ^ (self.chip_edited as u64) << 28
            ^ self.chip_status.len() as u64;
        h ^= (self.menu_open as u64) << 20;
        h ^= (self.nav_shrunk as u64) << 52 ^ (self.nav_sheet as u64) << 53 ^ (self.nav_n as u64) << 54;
        let mut pin_bits = 0u64;
        for (i, id) in self.nav_pins.iter().enumerate().take(self.nav_n as usize) {
            pin_bits |= (*id as u64) << (i * 8);
        }
        h ^= pin_bits.wrapping_mul(0x9E37_79B9);
        let pin_note = self.nav_note_until.is_some_and(|t| std::time::Instant::now() < t);
        h ^= (pin_note as u64) << 57;
        h ^= self.filters as u64 ^ (self.auto_scan as u64) << 32;
        h ^= (self.gear_scroll as u32) as u64 ^ ((self.bag_scroll as u32) as u64) << 8;
        h ^= (self.status_scroll as u32) as u64;
        h ^= (self.levels_scroll as u32 as u64).wrapping_mul(0x9E37_79B9);
        h ^= (self.menu_scroll as u32) as u64 ^ (self.key_scroll as u32 as u64) << 8;
        h ^= (self.web_focus as u64) << 22;
        h ^= (self.android_kb as u64) << 25;
        h ^= (self.ime_note.len() as u64) << 26;
        h ^= (self.time_tab as u64) << 35;
        h ^= (self.progress_tab as u64) << 36;
        h ^= (self.treasure_tab as u64) << 37;
        h ^= (self.rules.on as u64) << 40 ^ (self.rules.drop as u64) << 42 ^ (self.rules.stack as u64) << 43;
        h ^= (self.rules_installed as u64) << 44
            ^ (self.rules_enabled as u64) << 45
            ^ (self.tracker_installed as u64) << 46
            ^ (self.loot_rx.is_some() as u64) << 47;
        h ^= (self.bestiary_tab as u64) << 49 ^ (self.beast_all as u64) << 50 ^ (self.beast_nm as u64) << 51;
        // These used to share bits with the fields above (a note's length, the slot, the family).
        // pass_rest and the server menu both used bit 41. A tell name's length started at bit 34
        // and ran into the tab flags beside gm_tab (bit 33). Folding keeps each change on its own.
        let fold = |h: u64, v: u64| h.wrapping_mul(0x100000001b3).wrapping_add(v);
        h = fold(h, self.rules.pass_rest as u64);
        h = fold(h, self.server_menu as u64);
        h = fold(h, self.gm_tab as u64);
        h = fold(h, self.pets_on as u64);
        h = fold(h, self.pets_chip as u64);
        h = fold(h, self.blue_chip as u64);
        h = fold(h, self.blue_family as u64);
        h = fold(h, self.blue_card.unwrap_or(0) as u64);
        h = fold(h, self.blue_scroll as u32 as u64);
        h = fold(h, self.gear_view as u64);
        h = fold(h, self.upgrade_card.unwrap_or(99) as u64);
        h = fold(h, self.upgrade_scroll as u32 as u64);
        h = fold(h, self.upgrade_list as u32 as u64);
        h = fold(h, self.ime_tell_to.as_ref().map_or(0, |n| n.len() + 1) as u64);
        // Covered is its own bit. `target_bits` stays on the mob, so opening the chat line still repaints.
        h = fold(h, u64::from(self.target_show && !self.target_hide));
        h = fold(h, self.target_bits);
        let pick = self.pool_at.map(|p| p.slot as u64 ^ (p.item as u64) << 8 ^ p.start as u64).unwrap_or(0);
        h = fold(h, pick);
        h = fold(h, self.loot_bits);
        h = fold(h, self.rules_open as u64);
        h = fold(h, self.time_group as u64);
        h = fold(h, self.warp_group as u64);
        let mut note = 0u64;
        for b in self.loot_note.bytes().take(120) {
            note = note.wrapping_mul(131).wrapping_add(b as u64);
        }
        h = fold(fold(h, note), self.beast_family as u64);
        if let Some(pick) = &self.beast_card {
            let mut name = pick.zone as u64;
            for b in pick.name.bytes().take(48) {
                name = name.wrapping_mul(131).wrapping_add(b as u64);
            }
            h = fold(h, name);
            h = fold(h, self.beast_scroll as u32 as u64);
            h = fold(h, self.beast_lines as u64);
        }
        h = fold(h, self.cross_edit_bits());
        if let Some(side) = self.cross_held {
            h = fold(h, side as u64 + 1);
        }
        h ^= self.trail.len() as u64 ^ (self.swipe_alts.len() as u64) << 4 ^ (self.swiping as u64) << 8;
        h ^= (self.swipe_hold.len() as u64) << 12;
        h ^= (self.map_pan[0] as i32 as u32 as u64) ^ ((self.map_pan[1] as i32 as u32 as u64) << 16);
        h ^= self.show_names as u64 ^ (self.show_habitats as u64) << 1 ^ (self.show_guide as u64) << 2;
        if let Some((x, z)) = self.guide {
            h ^= (x * 10.0) as i32 as u64 ^ ((z * 10.0) as i32 as u64) << 16;
        }
        h ^= self.guide_dist as u64 ^ (self.guide_text.len() as u64) << 8;
        h ^= self.guide_path.len() as u64 ^ (self.guide_straight as u64) << 3 ^ (self.guide_said as u64) << 5;
        h ^= self.guide_steps as u64;
        if let Some(p) = self.guide_path.last() {
            h ^= (p.0 * 10.0) as i32 as u64 ^ ((p.1 * 10.0) as i32 as u64) << 12;
        }
        h ^= self.habitats.iter().map(|k| k.points.len() as u64).sum::<u64>() << 4;
        if let Some(s) = &self.habitat_focus {
            let mut acc = 0u64;
            for b in s.bytes() {
                acc = acc.wrapping_mul(131).wrapping_add(b as u64);
            }
            h ^= acc << 16;
        }
        h ^= self.kinds.len() as u64;
        if let Some(p) = &self.popup {
            let mut name_h = 0u64;
            for b in p.name.bytes().take(48) {
                name_h = name_h.wrapping_mul(131).wrapping_add(b as u64);
            }
            h ^= p.id as u64
                ^ ((p.x * 10.0) as i32 as u64) << 8
                ^ ((p.z * 10.0) as i32 as u64) << 24
                ^ name_h << 4
                ^ (p.nm as u64) << 3;
        }
        let note_up = self.map_note_until.is_some_and(|t| std::time::Instant::now() < t);
        h ^= (note_up as u64) << 15;
        h ^= self.map_pins.len() as u64 ^ (self.strokes.len() as u64) << 8 ^ (self.stroke_n as u64) << 16;
        h ^= (self.draw_on as u64) << 1
            ^ (self.pins_open as u64) << 2
            ^ (self.pin_edit.is_some() as u64) << 3
            ^ (self.map_tools as u64) << 4;
        h ^= self.pin_name.len() as u64 ^ (self.map_note.len() as u64) << 8 ^ (self.pins_scroll as u32 as u64) << 20;
        if let Some(t) = &self.track {
            h ^= t.how as u64 ^ (t.id as u64) << 8 ^ (t.known as u64) << 4;
            h ^= (t.x * 10.0) as i32 as u64 ^ ((t.z * 10.0) as i32 as u64) << 20;
        }
        h ^= self.track_dist as u64 ^ (self.track_label.len() as u64) << 12;
        h ^= self.party_sig ^ (self.party_away.len() as u64) << 8;
        h ^= match self.grid_key {
            super::thor_map::Square::Hidden => 1,
            super::thor_map::Square::Unknown => 2,
            super::thor_map::Square::At { col, row, ox, oy } => {
                col as u32 as u64
                    ^ ((row as u32 as u64) << 12)
                    ^ ((ox as u16 as u64) << 28)
                    ^ ((oy as u16 as u64) << 44)
            }
        };
        h ^= self.chat.bits();
        h ^= self.camp.spots.len() as u64 ^ (self.camp.status.len() as u64) << 8;
        h ^= self.gm_lines.len() as u64 ^ (self.gm_names.len() as u64) << 4 ^ self.picked.len() as u64;
        h ^= self.speed as u64 ^ (self.weather as u64) << 12;
        h ^= self.ask_text.len() as u64 ^ self.camp_name.len() as u64;
        h ^= self.camp_lo as u64 ^ (self.camp_hi as u64) << 8;
        h ^= (self.pending.is_some() as u64) ^ (self.ask.is_some() as u64) << 1;
        h ^= self.gm_menu_n as u64;
        h ^= self.gm_menu_scroll.to_bits() as u64;
        h ^= self.gm_menu_cursor as u64;
        h ^= self.mob_zone as u64 ^ (self.zone_for_mob as u64) << 20 ^ (self.mob_spawn as u64) << 21;
        h ^= match self.ask {
            Some(super::thor_page::Ask::Zones) => 3,
            Some(super::thor_page::Ask::Mobs { spawn }) => 4 + u64::from(spawn),
            Some(super::thor_page::Ask::Names { bring }) => 6 + u64::from(bring),
            Some(_) => 1,
            None => 0,
        };
        for (i, s) in self.camp.spots.iter().enumerate().take(12) {
            let mut idh = 0u64;
            for b in s.id.bytes() {
                idh = idh.wrapping_mul(131).wrapping_add(b as u64);
            }
            h = h
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add((s.on as u64) ^ ((s.zone as u64) << 1) ^ i as u64 ^ idh);
            h ^= s.r.to_bits() as u64 ^ s.dist.to_bits() as u64;
        }
        if let Some(last) = self.gm_lines.last() {
            h ^= last.len() as u64;
        }
        if let Some(id) = self.focus {
            h ^= wid_bits(id);
        }
        // A Lot or Pass hold has to repaint: the pressed bar is the only thing that changed.
        h = fold(h, press_bits(self.press));
        // The caret blinks on the keyboard, and on Find. The map tab stays idle while nothing else changes.
        if self.tab == 4 || self.search_on || self.finding() {
            let phase = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() / 500)
                .unwrap_or(0);
            h ^= phase as u64;
        }
        h
    }

    /// Pulls pinned and recent commands out of config once, then folds in newly sent ones.
    pub fn absorb(&mut self, cmds: Vec<String>, cfg: &mut crate::config::Config) {
        if !self.loaded {
            let (pins, ready) = thor_logic::seed_pins(&cfg.thor_pins, cfg.thor_pins_ready, cfg.thor_quick_prior);
            let mut recent = thor_logic::load_recents(&cfg.thor_recent);
            // A command that is already pinned is not also a recent chip.
            recent.retain(|r| !pins.iter().any(|p| p == r));
            let dirty = pins != cfg.thor_pins || ready != cfg.thor_pins_ready || recent != cfg.thor_recent;
            self.pins = pins;
            self.recent = recent;
            self.loaded = true;
            if dirty {
                self.persist_quick(cfg, ready);
            }
        }
        if !self.nav_loaded {
            let (pins, n) = thor_logic::sanitize_pins(&cfg.thor_nav_pins);
            self.nav_pins = pins;
            self.nav_n = n;
            self.nav_shrunk = cfg.thor_nav_shrunk;
            self.nav_loaded = true;
        }
        if self.nav_dirty {
            self.write_nav(cfg);
        }
        let mut changed = false;
        // `note_command` stores newest first. Inserting that order at index 0 would leave the oldest on top.
        for c in cmds.into_iter().rev() {
            let Some(c) = thor_logic::command_chip(&c) else { continue };
            if self.pins.iter().any(|p| p == &c) {
                continue;
            }
            if self.recent.first().is_some_and(|r| r == &c) {
                continue;
            }
            self.recent.retain(|r| r != &c);
            self.recent.insert(0, c);
            self.recent.truncate(8);
            changed = true;
        }
        if changed {
            self.persist_quick(cfg, cfg.thor_pins_ready);
        }
    }

    #[cfg(test)]
    pub fn apply(
        &mut self,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
    ) -> bool {
        self.apply_at(w, cfg, events, layout, screen, span, std::time::Instant::now())
    }

    /// `apply`, with each event's arrival time (same length as `events`; a missing stamp is the frame clock).
    /// Fling speed is measured over these, so a frame that carries several samples still reads their spacing.
    pub fn apply_stamped(
        &mut self,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        stamps: &[Option<std::time::Instant>],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
    ) -> bool {
        self.apply_inner(w, cfg, events, stamps, layout, screen, span, std::time::Instant::now())
    }

    /// The companion is animating a fling: pace it like a touch.
    pub(super) fn flinging(&self) -> bool {
        self.fling.active()
    }

    /// `now` is the frame clock. A hold repeats from it; a batch of taps does not need time to pass.
    #[cfg(test)]
    fn apply_at(
        &mut self,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
        now: std::time::Instant,
    ) -> bool {
        self.apply_inner(w, cfg, events, &[], layout, screen, span, now)
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_inner(
        &mut self,
        mut w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        stamps: &[Option<std::time::Instant>],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
        now: std::time::Instant,
    ) -> bool {
        // A chip Enter stays until a game frame has drained swkbd_out. A companion pass with no
        // game frame must not drop it: that Enter is still waiting in the queue.
        self.layout_size = [layout[0] as f32, layout[1] as f32];
        self.retire_bare();
        if self.chip_status_until.is_some_and(|t| now >= t) {
            self.chip_status.clear();
            self.chip_status_until = None;
        }
        self.expire_chip_undo(now);
        self.note_gm_tab(cfg.thor_gm_tab);
        self.note_time_tab(cfg.thor_time_tab);
        if !self.time_group_tapped {
            self.time_group = super::thor_time::normalize_group(cfg.thor_time_group);
        }
        if !self.warp_group_tapped {
            self.warp_group = warp_group_id(cfg.thor_warp_group);
        }
        self.note_progress_tab(cfg.thor_progress_tab);
        self.note_treasure_tab(cfg.thor_treasure_tab);
        self.note_bestiary_tab(cfg.thor_bestiary_tab);
        self.pets_tap = cfg.thor_pets_tap;
        self.note_job_tabs(cfg, w.as_deref());
        self.chat.set_battle_in_all(cfg.thor_battle_in_all);
        self.note_loot(cfg, w.as_deref());
        self.take_loot(cfg, w.as_deref_mut());
        self.note_server_menu(w.as_deref());
        self.note_swipe(cfg.thor_swipe);
        self.android_kb = cfg.thor_android_keyboard;
        if !self.auto_scan_tapped {
            self.auto_scan = super::thor_logic::auto_scan_setting(cfg.thor_auto_scan);
        }
        if !self.names_tapped {
            self.show_names = cfg.thor_map_names;
        }
        if !self.habitats_tapped {
            self.show_habitats = cfg.thor_map_habitats;
        }
        if !self.guide_tapped {
            self.show_guide = cfg.thor_map_guide;
        }
        super::thor_quests::set_shown(cfg.thor_quest_pin);
        self.expire_note(now);
        self.note_world(w.as_deref(), now);
        self.take_habitat_reset(w.as_ref().map(|world| world.pos_zone));
        self.note_loot_card(cfg.thor_loot_bubbles, w.as_deref());
        self.note_target(cfg.thor_target_card, w.as_deref(), now);
        for (i, ev) in events.iter().enumerate() {
            self.ev_at = stamps.get(i).copied().flatten().filter(|t| *t <= now);
            match *ev {
                Touch::Down { id, pos, tool } => {
                    self.on_down(id, pos, tool, layout, screen, now, w.as_deref_mut(), span, cfg)
                }
                Touch::Move { id, pos } => self.on_move(id, pos, layout, screen, span, now),
                Touch::Up { id, pos } => self.on_up(id, pos, layout, screen, now, w.as_deref_mut(), span, cfg),
                Touch::Cancel => self.on_cancel(),
            }
        }
        self.ev_at = None;
        self.step_fling(now);
        if self.pack_note.is_some_and(|(_, t)| now >= t) {
            self.pack_note = None;
        }
        if self.scan_note.is_some_and(|t| now >= t) {
            self.scan_note = None;
        }
        self.drop_palms();
        // Age the trail on the frame clock, including a finger that has paused.
        if self.swiping {
            self.retain_trail(now);
        }
        self.persist_auto_scan(cfg);
        self.persist_names(cfg);
        self.persist_habitats(cfg);
        self.persist_guide(cfg);
        self.persist_time_group(cfg);
        self.persist_pets_chip(cfg);
        self.persist_blue_chip(cfg);
        self.persist_gear_view(cfg);
        self.persist_warp_group(cfg);
        self.note_cross(cfg, w.as_deref_mut(), now);
        self.take_cross(cfg, w.as_deref_mut());
        let held = self.tick_hold(now, w.as_deref_mut(), cfg);
        // After this frame's taps, so a press aimed at the page underneath is not retargeted onto Treasure.
        self.note_pool_open(cfg.thor_open_treasure, cfg.thor_treasure_at, w.as_deref_mut());
        // A lot, a pass, or a tab change in this batch moves or hides the card before the next paint.
        self.note_loot_card(cfg.thor_loot_bubbles, w.as_deref());
        self.note_target(cfg.thor_target_card, w.as_deref(), now);
        held
    }

    /// Writes the Pets chip (Commands or Job). Tests skip the file so they cannot replace the player's config.
    fn persist_pets_chip(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.pets_chip_tapped) {
            return;
        }
        cfg.thor_pets_chip = self.pets_chip;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the pets chip: {e:#}");
        }
    }

    /// Writes the Blue Magic chip and family. Tests skip the file so they cannot replace the player's config.
    fn persist_blue_chip(&mut self, cfg: &mut crate::config::Config) {
        let chip = std::mem::take(&mut self.blue_chip_tapped);
        let family = std::mem::take(&mut self.blue_family_tapped);
        if !chip && !family {
            return;
        }
        cfg.thor_blue_chip = self.blue_chip;
        cfg.thor_blue_family = self.blue_family;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the blue magic chip: {e:#}");
        }
    }

    /// Writes the Gear chip (Equipped or Upgrades). Tests skip the file so they cannot replace the player's config.
    fn persist_gear_view(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.gear_view_tapped) {
            return;
        }
        cfg.thor_gear_view = self.gear_view;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the gear view: {e:#}");
        }
    }

    /// True while the Gear tab is showing Upgrades. The equipped grid does not use this.
    pub(super) fn gear_upgrades(&self) -> bool {
        super::thor_upgrades::view_id(self.gear_view) == super::thor_upgrades::VIEW_UPGRADES
    }

    /// Writes a tapped Warps group. Tests skip the file so they cannot replace the player's config.
    fn persist_warp_group(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.warp_group_tapped) {
            return;
        }
        cfg.thor_warp_group = self.warp_group;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the warp group: {e:#}");
        }
    }

    /// Writes a tapped Time filter. Tests skip the file so they cannot replace the player's config.
    fn persist_time_group(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.time_group_tapped) {
            return;
        }
        cfg.thor_time_group = self.time_group;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the time filter: {e:#}");
        }
    }

    /// Writes a tapped guide setting. Tests skip the file so they cannot replace the player's config.
    fn persist_guide(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.guide_tapped) {
            return;
        }
        cfg.thor_map_guide = self.show_guide;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the guide line: {e:#}");
        }
    }

    /// Writes a tapped habitat setting. Tests skip the file so they cannot replace the player's config.
    fn persist_habitats(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.habitats_tapped) {
            return;
        }
        cfg.thor_map_habitats = self.show_habitats;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving map habitats: {e:#}");
        }
    }

    fn take_habitat_reset(&mut self, here: Option<u16>) {
        let which = super::thor_map::take_habitat_reset();
        if which == 0 {
            return;
        }
        // "This zone" is the zone the player is standing in, not the map tab's last file.
        let zone = if which == 1 { here } else { None };
        #[cfg(test)]
        {
            self.reset_zone = zone;
        }
        if which == 1 && here.is_none() {
            return;
        }
        if which == 2 || here.is_some_and(|z| z == self.pins_zone) {
            self.habitats.clear();
            self.habitat_focus = None;
            self.habitat_dirty = false;
        }
        if cfg!(test) {
            return;
        }
        super::thor_map::forget_habitat(&super::thor_map::marks_dir(), zone);
    }

    /// Writes a tapped names setting. Tests skip the file so they cannot replace the player's config.
    fn persist_names(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.names_tapped) {
            return;
        }
        cfg.thor_map_names = self.show_names;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving map names: {e:#}");
        }
    }

    /// Writes a tapped Auto Wide Scan setting. Tests skip the file so they cannot replace the player's config.
    fn persist_auto_scan(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.auto_scan_tapped) {
            return;
        }
        cfg.thor_auto_scan = self.auto_scan;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the auto Wide Scan setting: {e:#}");
        }
    }

    /// A click is in progress. A pinch clears this, the same way a second moving finger used to.
    pub(super) fn finger_down(&self) -> bool {
        self.down_at.is_some()
    }

    /// Chat, find, a pin name, or another companion text field is up, so the desktop window's keys go there.
    #[cfg(not(target_os = "android"))]
    pub(super) fn accepts_keys(&self) -> bool {
        self.pin_edit.is_some()
            || self.finding()
            || self.typing_search()
            || self.ask.is_some()
            || self.tell.is_some()
            || self.tab == 4
    }

    /// Characters from the desktop window's keyboard or IME. The on-screen keys use the same path.
    #[cfg(not(target_os = "android"))]
    pub(super) fn desktop_type(&mut self, mut w: Option<&mut super::World>, text: &str) {
        if self.pin_edit.is_some() {
            for ch in text.chars() {
                self.push_pin_char(ch);
            }
            return;
        }
        for ch in text.chars() {
            if !ch.is_control() {
                self.type_char(w.as_deref_mut(), ch);
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    pub(super) fn desktop_backspace(&mut self, w: Option<&mut super::World>) {
        self.backspace(w);
    }

    #[cfg(not(target_os = "android"))]
    pub(super) fn desktop_enter(&mut self, w: Option<&mut super::World>) {
        if self.pin_edit.is_some() {
            self.commit_pin_name();
            return;
        }
        self.enter(w);
    }

    /// The wheel over a list. A notch is about one row. The map is left alone: the wheel is for the list under the pointer.
    #[cfg(not(target_os = "android"))]
    pub(super) fn wheel_scroll(&mut self, x: f32, y: f32, notches: f32, layout: [u32; 2], screen: [u32; 2]) {
        if notches == 0.0 || !notches.is_finite() {
            return;
        }
        let p = thor_logic::to_layout([x, y], screen, layout);
        let Some(kind) = self.hit(p) else { return };
        // The strip is not a list. The wheel scrolls the page under it. The map has no list.
        if kind == Kind::TargetCard && self.tab == 0 {
            return;
        }
        let saved = self.press;
        self.press = if kind == Kind::TargetCard { self.page_wheel() } else { Some(kind) };
        self.scroll_by([0.0, notches * 48.0], layout, screen);
        self.press = saved;
    }

    /// The pinch pair has started. One finger may still be anchored. Map zoom uses that pair.
    pub(super) fn pinching(&self) -> bool {
        self.pinch.is_some()
    }

    /// The surface was dropped or the touch queue was cleared. A finger still down is not a hold.
    pub(super) fn cancel(&mut self) {
        self.on_cancel();
    }

    /// Companion density (`dpi / 160`). Slop and a fresh key layout both read it.
    pub(super) fn note_density(&mut self, density: f32) {
        if density.is_finite() && density >= 0.5 {
            self.density = density;
        }
    }

    fn slide_px(&self) -> f32 {
        let d = if self.density.is_finite() && self.density >= 0.5 { self.density } else { 1.0 };
        SLIDE_DP * d
    }

    fn stylus_held(&self) -> bool {
        self.contacts.values().any(|c| is_stylus(c.tool))
    }

    fn on_down(
        &mut self,
        id: i32,
        pos: [f32; 2],
        tool: u8,
        layout: [u32; 2],
        screen: [u32; 2],
        now: std::time::Instant,
        mut w: Option<&mut super::World>,
        span: &mut f32,
        cfg: &mut crate::config::Config,
    ) {
        self.swallowed.remove(&id);
        // Any touch stops a fling where it is.
        self.stop_fling();
        // A stylus is already drawing. A finger, or an unknown contact, is a palm.
        if !is_stylus(tool) && self.stylus_held() {
            self.swallowed.insert(id);
            return;
        }
        // The pen lands on a finger that was down. That finger does not own the stroke.
        if is_stylus(tool)
            && self.primary.is_some_and(|pid| self.contacts.get(&pid).is_some_and(|c| !is_stylus(c.tool)))
        {
            self.stylus_takes_over();
        }
        if self.contacts.contains_key(&id) {
            return;
        }
        self.contacts.insert(
            id,
            Contact { pos, origin: pos, tool, moved: false, pair_from: pos, pair_moved: false, dragged_at_pair: false },
        );
        // A chip stays a tap until it leaves the 8 dp slop. Its rollover follows the same slop (12 px at least):
        // travel inside it is still the chip's tap, so a second finger there rolls over (its key is typed, the
        // chip is not sent) instead of being dropped on a dense panel. Past it, the travel is a slide.
        let chip = self.held_chip().is_some();
        let chip_roll = self.chip_slop().max(CHIP_ROLL_PX);
        let primary_moved = self.primary.is_some_and(|pid| {
            self.contacts.get(&pid).is_some_and(|c| c.moved || (chip && dist2(c.pos, c.origin) > chip_roll))
        });
        // A leftover finger stays where it is. It is not the click. This down is, once nothing else owns it.
        // A primary left over from a pinch (down_at cleared) owns no click: this down takes over.
        if (self.primary.is_none() || self.down_at.is_none()) && self.pinch.is_none() {
            self.begin_primary(id, pos, tool, layout, screen, now, w.as_deref());
        } else if self.primary.is_some() && !primary_moved && self.pinch.is_none() && self.down_at.is_some() {
            // The first finger has not slid, and nothing is pinching: type it now.
            // The finger that just landed becomes the one a key follows.
            self.commit_rollover(now, w.as_deref_mut(), span, layout, screen, cfg);
            self.begin_primary(id, pos, tool, layout, screen, now, w.as_deref());
        }
        // The second finger down is the pinch partner, even before it slides. A later finger does not replace it.
        self.ensure_pinch_pair();
    }

    fn on_move(
        &mut self,
        id: i32,
        pos: [f32; 2],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
        now: std::time::Instant,
    ) {
        if self.swallowed.contains(&id) {
            return;
        }
        let is_primary = self.primary == Some(id);
        let click = self.down_at.is_some();
        let slop = self.slide_px();
        // A chip stays a tap until it leaves the 8 dp chip slop. Drift is judged against that.
        let chip_slop = self.chip_slop();
        let (delta, moved, left_origin) = {
            let Some(c) = self.contacts.get_mut(&id) else { return };
            let delta = [pos[0] - c.pos[0], pos[1] - c.pos[1]];
            c.pos = pos;
            if dist2(pos, c.origin) > slop {
                c.moved = true;
            }
            if dist2(pos, c.pair_from) > slop {
                c.pair_moved = true;
            }
            (delta, c.moved, dist2(pos, c.origin) > chip_slop)
        };
        if is_primary && left_origin {
            self.chip_drift = true;
        }
        // Ink and the swipe trail see the sample. A pinch that starts on it is not also a drag.
        if is_primary && click && self.pinch.is_none() {
            let p = thor_logic::to_layout(pos, screen, layout);
            if self.swiping {
                self.push_trail_point(p, now);
                self.under = self.hit(p);
            }
        }
        self.note_pinch(span);
        if is_primary {
            self.finger = thor_logic::to_layout(pos, screen, layout);
        }
        if is_primary && click && self.pinch.is_none() {
            let origin = self.contacts.get(&id).map(|c| c.origin).unwrap_or(pos);
            let from = thor_logic::to_layout(origin, screen, layout);
            let here = thor_logic::to_layout(pos, screen, layout);
            let lh = layout[1] as f32;
            let edge = thor_logic::nav_edge(lh);
            let up = from[1] - here[1];
            let sideways = (here[0] - from[0]).abs();
            let in_band = from[1] >= lh - edge;
            let candidate = self.nav_shrunk && !self.nav_sheet && !self.server_menu && !self.inking();
            if candidate && in_band && up > edge * 0.45 && up > sideways * 1.2 {
                self.nav_shrunk = false;
                self.nav_dirty = true;
                self.hits_stale = true;
                self.long_sent = true;
                // The rest of this gesture is the bar's, not a pan or a stroke.
                self.press = Some(Kind::NavGrab);
                self.edge_hold = false;
                return;
            }
            // Small moves in the band must not pan the map before the gesture is decided.
            if self.edge_hold {
                let sideways_or_down = up < 0.0 || sideways > up.max(0.0) * 1.2;
                if !candidate || !in_band || (moved && sideways_or_down) {
                    self.edge_hold = false;
                } else {
                    return;
                }
            }
        }
        if is_primary && click && self.pinch.is_none() && moved {
            if self.inking() {
                self.stroke_to(self.finger);
            } else {
                self.scroll_by(delta, layout, screen);
                self.track_fling(delta, layout, screen, now);
            }
        }
    }

    fn on_up(
        &mut self,
        id: i32,
        pos: [f32; 2],
        layout: [u32; 2],
        screen: [u32; 2],
        now: std::time::Instant,
        w: Option<&mut super::World>,
        span: &mut f32,
        cfg: &mut crate::config::Config,
    ) {
        if self.swallowed.remove(&id) {
            return;
        }
        let slop = self.slide_px();
        // Keep the contact until the pinch has seen this lift. A spread with no Move is still a pinch.
        let prev = if let Some(c) = self.contacts.get_mut(&id) {
            let prev = c.pos;
            c.pos = pos;
            if dist2(pos, c.origin) > slop {
                c.moved = true;
            }
            if dist2(pos, c.pair_from) > slop {
                c.pair_moved = true;
            }
            Some(prev)
        } else {
            None
        };
        let Some(prev) = prev else {
            self.end_pinch_if_broken();
            return;
        };
        let was_primary = self.primary == Some(id);
        let click = self.down_at.is_some();
        self.note_pinch(span);
        let Some(contact) = self.contacts.remove(&id) else {
            self.end_pinch_if_broken();
            return;
        };
        let moved = contact.moved;
        // Only the finger that owns the chip. Another contact lifting must not cancel its hold.
        if was_primary && dist2(pos, contact.origin) > self.chip_slop() {
            self.chip_drift = true;
        }
        let drawing = was_primary && self.inking();
        // A drag that started on the overlay card does not scroll or fling the page under it.
        if was_primary
            && click
            && self.pinch.is_none()
            && moved
            && !self.edge_hold
            && self.press != Some(Kind::CrossCover)
        {
            if drawing {
                self.stroke_to(thor_logic::to_layout(pos, screen, layout));
            } else {
                let delta = [pos[0] - prev[0], pos[1] - prev[1]];
                if delta[0].abs() > 0.01 || delta[1].abs() > 0.01 {
                    self.scroll_by(delta, layout, screen);
                }
                self.track_fling(delta, layout, screen, now);
                if self.fling_on != 0 {
                    let t = self.ev_at.unwrap_or(now);
                    if !self.fling.release(t) {
                        self.fling_on = 0;
                    }
                }
            }
        }
        if drawing {
            self.finish_stroke();
        }
        if was_primary {
            if click && self.pinch.is_none() {
                self.release_primary(pos, moved, now, w, span, layout, screen, cfg);
            }
            self.edge_hold = false;
            self.primary = None;
            self.down_at = None;
            self.long_armed = false;
            self.chip_drift = false;
            if click {
                self.back_at = None;
            }
        }
        self.end_pinch_if_broken();
    }

    fn on_cancel(&mut self) {
        self.stop_fling();
        self.clear_pointer();
    }

    /// The surface is dropped and rebuilt, and the finger is still down.
    pub(super) fn abandon(&mut self) {
        self.clear_pointer();
    }

    fn clear_pointer(&mut self) {
        self.press = None;
        self.edge_hold = false;
        self.swiping = false;
        self.clear_trail();
        self.contacts.clear();
        self.swallowed.clear();
        self.primary = None;
        self.pinch = None;
        self.pinch_ids = None;
        self.down_at = None;
        self.long_armed = false;
        self.long_sent = false;
        self.chip_edited = false;
        self.chip_drift = false;
        self.close_chip_menu();
        self.back_at = None;
    }

    /// The pen replaces every finger. The finger's stroke is dropped, not recognised.
    fn stylus_takes_over(&mut self) {
        self.press = None;
        self.swiping = false;
        self.clear_trail();
        self.primary = None;
        self.down_at = None;
        self.pinch = None;
        self.pinch_ids = None;
        self.long_armed = false;
        self.long_sent = false;
        self.chip_edited = false;
        self.chip_drift = false;
        self.close_chip_menu();
        let fingers: Vec<i32> = self.contacts.iter().filter(|(_, c)| !is_stylus(c.tool)).map(|(id, _)| *id).collect();
        for id in fingers {
            self.contacts.remove(&id);
            self.swallowed.insert(id);
        }
    }

    /// Any finger still tracked beside a stylus is a palm, including one that arrived first.
    fn drop_palms(&mut self) {
        if !self.stylus_held() {
            return;
        }
        let palms: Vec<i32> = self.contacts.iter().filter(|(_, c)| !is_stylus(c.tool)).map(|(id, _)| *id).collect();
        for id in palms {
            if self.primary == Some(id) {
                self.press = None;
                self.primary = None;
                self.down_at = None;
                self.swiping = false;
                self.clear_trail();
            }
            self.contacts.remove(&id);
            self.swallowed.insert(id);
        }
    }

    fn begin_primary(
        &mut self,
        id: i32,
        pos: [f32; 2],
        _tool: u8,
        layout: [u32; 2],
        screen: [u32; 2],
        now: std::time::Instant,
        w: Option<&super::World>,
    ) {
        self.primary = Some(id);
        self.down_at = Some(now);
        self.long_armed = false;
        self.long_sent = false;
        // A new press starts its own drag: no leftover part-row from the last one.
        self.chat.reset_drag();
        self.chip_edited = false;
        self.chip_drift = false;
        self.chip_status.clear();
        self.chip_status_until = None;
        let p = thor_logic::to_layout(pos, screen, layout);
        self.finger = p;
        // Inventory is here, so an item row is the slot and not an empty press.
        self.press = self.resolve(p, screen, w);
        let lh = layout[1] as f32;
        self.edge_hold = self.tab == 0
            && self.nav_shrunk
            && !self.nav_sheet
            && !self.server_menu
            && !self.inking()
            && p[1] >= lh - thor_logic::nav_edge(lh);
        self.swipe_ptr = id;
        self.arm_swipe(p, now);
        self.chip_cmd = match self.press {
            Some(kind @ (Kind::Recent(_) | Kind::Pin(_))) => {
                self.painted_cmd(kind).or_else(|| self.chip_text(Some(kind)))
            }
            _ => None,
        };
        // A press that is not one of the row's buttons dismisses it. Undo goes with it.
        if !self.press.is_some_and(is_chip_button) {
            self.close_chip_menu();
        }
    }

    /// The primary has not slid. Type its key, and leave the contact down so a later pinch can see it.
    fn commit_rollover(
        &mut self,
        now: std::time::Instant,
        w: Option<&mut super::World>,
        span: &mut f32,
        layout: [u32; 2],
        screen: [u32; 2],
        cfg: &mut crate::config::Config,
    ) {
        let key = self.press.is_some_and(keyboard_key);
        if self.held_chip().is_some() {
            // A second finger is not this chip's lift. Sending here would run the command under a palm.
            self.swiping = false;
            self.clear_trail();
            self.press = None;
        } else if key {
            // Armed on the down, but the finger never slid, so this is the key and not a word.
            self.swiping = false;
            self.clear_trail();
            let pos = self.primary.and_then(|id| self.contacts.get(&id)).map(|c| c.pos).unwrap_or([0.0; 2]);
            self.type_unmoved(pos, now, w, span, layout, screen, cfg);
        } else {
            // Items, gear, the map, and the tab bar are not keys. A second finger used to cancel the click.
            self.swiping = false;
            self.clear_trail();
            self.press = None;
        }
        self.primary = None;
        self.down_at = None;
        self.long_armed = false;
        self.long_sent = false;
        self.chip_drift = false;
        // That click is finished. The finger now down can delete on its own lift.
        self.back_at = None;
    }

    fn release_primary(
        &mut self,
        pos: [f32; 2],
        moved: bool,
        now: std::time::Instant,
        mut w: Option<&mut super::World>,
        span: &mut f32,
        layout: [u32; 2],
        screen: [u32; 2],
        cfg: &mut crate::config::Config,
    ) {
        let p = thor_logic::to_layout(pos, screen, layout);
        if self.swiping {
            self.push_trail_point(p, now);
            if self.finish_swipe(true, moved, w.as_deref_mut()) {
                self.press = None;
                return;
            }
        }
        if !moved && !self.long_sent {
            self.type_unmoved(pos, now, w, span, layout, screen, cfg);
        } else {
            // A drag on the channel pill stops on a label. A tap (not moved) leaves the scroll where it is.
            if matches!(self.press, Some(Kind::ChatTab(_) | Kind::ChatPill)) {
                let before = self.chat.tab_scroll;
                self.chat.snap_tabs();
                self.mark_chat_scroll(before, self.chat.emote_scroll);
            }
            self.press = None;
        }
    }

    /// A tap, or a rollover. Back deletes once here; the hold-repeat path is the frame tick.
    /// A chip lift sends. The action row is a separate tap.
    fn type_unmoved(
        &mut self,
        pos: [f32; 2],
        now: std::time::Instant,
        mut w: Option<&mut super::World>,
        span: &mut f32,
        layout: [u32; 2],
        screen: [u32; 2],
        cfg: &mut crate::config::Config,
    ) {
        if let Some(kind) = self.press
            && is_chip_button(kind)
        {
            self.press = None;
            self.chip_menu_act(kind, w, cfg, now);
            return;
        }
        if self.long_sent {
            self.press = None;
            return;
        }
        let held_ms = self.down_at.map(|t| now.saturating_duration_since(t).as_millis() as u64).unwrap_or(0);
        if self.held_chip().is_some() {
            let scrolling = self.keys_overflow && self.chip_drift;
            match thor_logic::chip_gesture(held_ms, self.chip_drift, scrolling) {
                thor_logic::ChipGesture::Send => {
                    if let Some(cmd) = self.held_chip() {
                        self.use_chip(&cmd, true, w);
                    }
                }
                thor_logic::ChipGesture::Menu => {
                    // The lift crossed the hold with no frame in between. Open the row, do not send.
                    if self.chip_action.is_none() {
                        self.open_chip_menu();
                    }
                }
                thor_logic::ChipGesture::Ignore => {}
            }
            self.press = None;
            return;
        }
        if matches!(self.press, Some(Kind::Back)) {
            if self.back_at.is_none() {
                self.backspace(w.as_deref_mut());
                self.back_at = Some(now);
            }
            self.press = None;
            return;
        }
        let p = thor_logic::to_layout(pos, screen, layout);
        // The down already chose the control. A roll inside the slop must not switch to the key under the lift.
        let kind = self.press.take().or_else(|| self.resolve(p, screen, w.as_deref()));
        let covered = self.back_open().top().is_some();
        // The sheet covers the picture. A miss must not open a dot, a pin card, or clear the guide.
        if kind.is_none() && self.tab == 0 && self.help.is_none() && !self.menu_open && !self.map_tools {
            self.tap_map(p, w.as_deref());
        }
        if let Some(kind) = kind {
            self.act(kind, w, span);
        }
        // The gesture that closed the overlay can also arrive as Android Back on the top display.
        if covered && self.back_open().top().is_none() {
            self.touch_closed = Some(now);
        }
    }

    /// The second contact down stays the partner. A third finger does not take its place.
    fn ensure_pinch_pair(&mut self) {
        if self.pinch_ids.is_some() || self.contacts.len() < 2 {
            return;
        }
        let ids: Vec<i32> = self.contacts.keys().copied().collect();
        let first = self.primary.filter(|id| self.contacts.contains_key(id)).unwrap_or(ids[0]);
        let Some(second) = ids.into_iter().find(|id| *id != first) else { return };
        self.pinch_ids = Some((first, second));
        // Travel from before the partner landed is a drag, not the pinch.
        for id in [first, second] {
            if let Some(c) = self.contacts.get_mut(&id) {
                c.pair_from = c.pos;
                c.pair_moved = false;
                c.dragged_at_pair = c.moved;
            }
        }
    }

    /// The map picture is up. A menu, a help card, or a gear card covers it.
    fn map_pinch(&self) -> bool {
        self.tab == 0
            && !self.menu_open
            && self.help.is_none()
            && self.gear.is_none()
            && !self.nav_sheet
            && !self.map_tools
    }

    /// On the map picture, a finger that was still when its partner landed can start the pinch by sliding.
    /// A drag that was already going stays a drag. A menu or a list waits until both fingers slide.
    /// The sample that starts the pair does not zoom, and that click stops dragging.
    fn note_pinch(&mut self, span: &mut f32) {
        if self.pinch_ids.is_some_and(|(a, b)| !self.contacts.contains_key(&a) || !self.contacts.contains_key(&b)) {
            self.pinch = None;
            self.pinch_ids = None;
        }
        self.ensure_pinch_pair();
        let Some((a, b)) = self.pinch_ids else { return };
        let map = self.map_pinch();
        let (pa, pb, slid) = {
            let (Some(ca), Some(cb)) = (self.contacts.get(&a), self.contacts.get(&b)) else { return };
            let fresh = |c: &Contact| c.pair_moved && !c.dragged_at_pair;
            // Both already dragging: the pair that remains after a lift starts again. One drag and a
            // resting finger stays a drag. A finger that was still starts the pinch by sliding.
            let slid = if map {
                fresh(ca) || fresh(cb) || (ca.dragged_at_pair && cb.dragged_at_pair)
            } else {
                ca.moved && cb.moved
            };
            (ca.pos, cb.pos, slid)
        };
        if !slid {
            return;
        }
        if self.pinch.is_none() {
            // The sample that starts the pair does not zoom. The next one does.
            self.pinch = Some(dist2(pa, pb).max(1.0));
            self.stop_for_pinch();
            return;
        }
        self.zoom_pair(pa, pb, span);
    }

    fn zoom_pair(&mut self, a: [f32; 2], b: [f32; 2], span: &mut f32) {
        let d = dist2(a, b).max(1.0);
        if let Some(prev) = self.pinch
            && self.tab == 0
        {
            let ratio = d / prev;
            // The reference moves only when a zoom is applied: small per-sample steps add up instead of
            // being thrown away, so a slow or one-finger-anchored pinch still zooms.
            if (ratio - 1.0).abs() > 0.02 {
                *span = super::thor::zoom_span(*span, ratio.log(1.25));
                self.pinch = Some(d);
            }
            return;
        }
        self.pinch = Some(d);
    }

    fn stop_for_pinch(&mut self) {
        self.swiping = false;
        self.clear_trail();
        self.press = None;
        self.down_at = None;
        self.long_armed = false;
        self.chip_drift = false;
    }

    fn end_pinch_if_broken(&mut self) {
        let pair_gone =
            self.pinch_ids.is_some_and(|(a, b)| !self.contacts.contains_key(&a) || !self.contacts.contains_key(&b));
        if self.contacts.len() < 2 || pair_gone {
            self.pinch = None;
            self.pinch_ids = None;
        }
    }

    /// Backspace repeats while the finger stays down. A long press is offered once, on the same clock.
    fn tick_hold(
        &mut self,
        now: std::time::Instant,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
    ) -> bool {
        let Some(start) = self.down_at else { return false };
        let Some(id) = self.primary else { return false };
        if self.pinch.is_some() || self.long_sent {
            return false;
        }
        // A key that has slid is not a held Backspace. A chip still inside its slop is not that slide:
        // on a dense panel the 12 px flag trips before 8 dp.
        let slid = self.contacts.get(&id).is_some_and(|c| c.moved);
        if slid && self.held_chip().is_none() {
            return false;
        }
        let held = now.saturating_duration_since(start);
        let held_ms = held.as_millis() as u64;
        if let Some(Kind::SheetTab(id)) = self.press {
            if held >= std::time::Duration::from_millis(thor_logic::CHIP_HOLD_MS) {
                self.toggle_nav_pin(id, cfg);
                self.long_armed = true;
                self.long_sent = true;
            }
            return false;
        }
        // The hold changes nothing. At 500 ms a still finger opens the row; a moving one never does.
        if self.held_chip().is_some() {
            let scrolling = self.keys_overflow && self.chip_drift;
            if thor_logic::chip_gesture(held_ms, self.chip_drift, scrolling) == thor_logic::ChipGesture::Menu
                && !self.long_armed
            {
                self.open_chip_menu();
            }
            return false;
        }
        if let Some(Kind::JobRow(i)) = self.press
            && self.pet_rows.get(i as usize).is_some_and(|line| line.hold)
            && held >= std::time::Duration::from_millis(thor_logic::CHIP_HOLD_MS)
        {
            // A two-hour runs once, on the hold. The lift then sees long_sent and does not send it again.
            self.pet_run(w, i, true);
            self.long_sent = true;
            return false;
        }
        if !self.long_sent && matches!(self.press, Some(Kind::Back)) {
            let gap =
                self.back_at.is_none_or(|t| now.saturating_duration_since(t) >= std::time::Duration::from_millis(70));
            if held >= std::time::Duration::from_millis(380) && gap {
                self.backspace(w);
                self.back_at = Some(now);
            }
        }
        self.maybe_pin(now);
        false
    }

    /// Pad edges, through the same actions a tap uses. True when B leaves the companion.
    pub fn apply_pad(
        &mut self,
        buttons: &[u8],
        axes: [f32; 6],
        entered: bool,
        dt: f32,
        mut w: Option<&mut super::World>,
        layout: &thor_logic::ScreenLayout,
        span: &mut f32,
    ) -> bool {
        self.note_upgrade_step(layout);
        self.hand = true;
        self.wiki_key = None;
        self.wiki_scroll = [0; 2];
        if entered {
            self.prev_pad = buttons.to_vec();
            self.hold = super::thor_focus::Hold::default();
            self.web_focus = false;
            self.focus = None;
            return false;
        }
        let dt_ms = (dt.max(0.0) * 1000.0).min(250.0) as u32;
        self.note_server_menu(w.as_deref());
        if self.server_menu {
            // The wiki page had the pad inside the WebView. The menu is what the arrows move now.
            self.web_focus = false;
        }
        let cmds = super::thor_focus::commands(
            buttons,
            &self.prev_pad,
            axes,
            &mut self.hold,
            self.tab,
            self.chat.tab,
            self.web_focus,
            dt_ms,
        );
        self.prev_pad = buttons.to_vec();
        if self.server_menu {
            for c in cmds {
                self.menu_pad(c, w.as_deref_mut(), dt);
            }
            return false;
        }
        let enabled = self.loot_bubbles;
        self.note_loot_card(enabled, w.as_deref());
        let spots = self.spot_hits();
        let ws = self.page_widgets(layout, &self.focus_in(), &spots);
        let mut release = false;
        let mut stick = false;
        for c in cmds {
            match c {
                super::thor_focus::Cmd::Move(d) if self.tab == super::thor_logic::CHAT_TAB => {
                    self.chat_move(d, &ws, layout);
                }
                super::thor_focus::Cmd::Move(d) if self.nudge_blue(d, layout) => {}
                super::thor_focus::Cmd::Move(d) => {
                    let i = self.focus.and_then(|id| ws.iter().position(|w| w.id == id)).unwrap_or(0);
                    if let Some(n) = super::thor_focus::step(&ws, i, d) {
                        self.focus = Some(ws[n].id);
                    }
                }
                super::thor_focus::Cmd::Activate => self.activate(w.as_deref_mut(), span, layout, &ws),
                super::thor_focus::Cmd::Fold => {
                    self.nav_shrunk = !self.nav_shrunk;
                    self.nav_sheet = false;
                    self.nav_dirty = true;
                    self.hits_stale = true;
                    self.focus = None;
                }
                super::thor_focus::Cmd::Back => release = self.pad_back(),
                super::thor_focus::Cmd::Tab(d) => self.shift_tab(d, w.as_deref_mut(), span),
                super::thor_focus::Cmd::Channel(d) if self.tab == super::thor_logic::CHAT_TAB => {
                    self.chat.cycle(d as i32);
                    self.focus = Some(super::thor_focus::Wid::ChatTab(self.chat.tab));
                }
                super::thor_focus::Cmd::Channel(_) => {}
                super::thor_focus::Cmd::Zoom(n) if self.tab == 0 => {
                    *span = super::thor::zoom_span(*span, n as f32);
                }
                super::thor_focus::Cmd::Zoom(n) if self.tab == super::thor_logic::CHAT_TAB => {
                    self.chat.page(n as i32);
                }
                super::thor_focus::Cmd::Zoom(_) => {}
                super::thor_focus::Cmd::Backspace => self.backspace(w.as_deref_mut()),
                super::thor_focus::Cmd::Space => self.type_user_char(w.as_deref_mut(), ' '),
                super::thor_focus::Cmd::Send => self.enter(w.as_deref_mut()),
                super::thor_focus::Cmd::Web(d) => {
                    self.wiki_key = Some(match d {
                        super::thor_focus::Dir::Up => 19,
                        super::thor_focus::Dir::Down => 20,
                        super::thor_focus::Dir::Left => 21,
                        super::thor_focus::Dir::Right => 22,
                    });
                }
                super::thor_focus::Cmd::WebOpen => self.wiki_key = Some(66),
                super::thor_focus::Cmd::Scroll(rx, ry) => {
                    if self.tab == super::thor_logic::CHAT_TAB {
                        stick = true;
                    }
                    self.pad_scroll(rx, ry, dt);
                }
            }
        }
        // A released stick sends no Scroll (`|ry|` under 0.2). The page timer still has to start over,
        // or the next flick waits out whatever the last hold left behind.
        if !stick {
            self.chat.page_ms = 0;
        }
        release
    }

    fn shift_tab(&mut self, d: i8, w: Option<&mut super::World>, span: &mut f32) {
        let n = super::thor_logic::step_shown(self.tab, d, self.shown());
        self.act(Kind::Tab(n), w, span);
    }

    /// What a wheel notch scrolls when it lands on the target strip. Chat's Emote channel scrolls
    /// the button grid. The other Chat channels, Party, and Items scroll on a list hit. The long
    /// pages scroll with no press.
    #[cfg(not(target_os = "android"))]
    fn page_wheel(&self) -> Option<Kind> {
        if self.tab == super::thor_logic::CHAT_TAB && self.chat.tab == super::thor_chat::EMOTE {
            return Some(Kind::EmoteGrid);
        }
        match self.tab {
            t if t == super::thor_logic::CHAT_TAB || t == 2 || t == 3 => Some(Kind::List),
            _ => None,
        }
    }

    /// Drop the detail card. The pad goes back to the row that opened it, looked up by name.
    fn close_beast_card(&mut self) {
        let opened = self.beast_from.take();
        let was_open = self.beast_card.take().is_some();
        self.beast_scroll = 0.0;
        if was_open
            && let Some(pick) = opened
            && let Some(i) = self.beast_rows.iter().position(|r| r.zone == pick.zone && r.name == pick.name)
            && let Ok(i) = u16::try_from(i)
        {
            self.focus = Some(super::thor_focus::Wid::BeastRow(i));
        }
    }

    fn pad_back(&mut self) -> bool {
        if self.nav_sheet {
            self.nav_sheet = false;
            self.hits_stale = true;
            return false;
        }
        if self.map_tools {
            self.map_tools = false;
            self.hits_stale = true;
            return false;
        }
        if self.web_focus {
            self.web_focus = false;
            return false;
        }
        if self.help.is_some() || self.gear.is_some() {
            self.help = None;
            self.gear = None;
            return false;
        }
        if self.pup_ask.is_some() || self.pup_draft.is_some() {
            self.pup_ask = None;
            self.close_pup_pad();
            self.hits_stale = true;
            return false;
        }
        if self.beast_card.is_some() {
            self.close_beast_card();
            self.hits_stale = true;
            return false;
        }
        if self.tab == super::thor_logic::BLUE_TAB && self.blue_card.is_some() {
            self.blue_card = None;
            self.hits_stale = true;
            return false;
        }
        if self.tab == 1 && self.upgrade_card.is_some() {
            self.close_upgrade();
            self.hits_stale = true;
            return false;
        }
        if self.rules_open {
            self.close_rules();
            return false;
        }
        if self.popup.is_some() {
            self.popup = None;
            self.hits_stale = true;
            return false;
        }
        if self.chip_action.is_some() {
            self.close_chip_menu();
            self.hits_stale = true;
            return false;
        }
        if self.search_on {
            self.search_on = false;
            return false;
        }
        if self.picker_open() || matches!(self.ask, Some(super::thor_page::Ask::ZoneForMob)) {
            self.picker_back();
            return false;
        }
        if self.menu_open {
            self.menu_open = false;
            return false;
        }
        if self.tab == super::thor_logic::CHAT_TAB && self.chat.offer {
            self.chat.offer = false;
            return false;
        }
        if self.finding() {
            self.chat.find = false;
            return false;
        }
        true
    }

    fn chat_move(
        &mut self,
        d: super::thor_focus::Dir,
        ws: &[super::thor_focus::Widget],
        layout: &thor_logic::ScreenLayout,
    ) {
        use super::thor_focus::{Dir, Wid};
        self.follow_chat_focus();
        let on_line = matches!(self.focus, None | Some(Wid::ChatLine(_)) | Some(Wid::List));
        let vertical = matches!(d, Dir::Up | Dir::Down);
        if vertical && on_line {
            let delta = if matches!(d, Dir::Up) { -1 } else { 1 };
            if self.chat.step_line(delta) {
                if let Some(c) = self.chat.cursor.and_then(|i| u16::try_from(i).ok()) {
                    self.focus = Some(Wid::ChatLine(c));
                }
                return;
            }
        }
        if self.nudge_chat_strip(d, layout) {
            return;
        }
        let i = self.focus.and_then(|id| ws.iter().position(|w| w.id == id)).unwrap_or(0);
        if let Some(n) = super::thor_focus::step(ws, i, d) {
            self.focus = Some(ws[n].id);
            if let Wid::ChatTab(t) = ws[n].id {
                self.chat.set_tab(t);
            } else if let Wid::ChatLine(i) = ws[n].id {
                let idx = i as usize;
                if self.chat.cursor != Some(idx) {
                    self.chat.offer = false;
                    // `step_line` already stops following a row that is not the newest. This
                    // path has to as well, or the next sync puts the cursor back on the tail.
                    if idx + 1 < self.chat.len() {
                        self.chat.follow.follow = false;
                    }
                }
                self.chat.cursor = Some(idx);
            }
        }
    }

    /// Step onto an emote or channel tab that is scrolled off the strip, and bring it on screen.
    fn nudge_chat_strip(&mut self, d: super::thor_focus::Dir, layout: &thor_logic::ScreenLayout) -> bool {
        use super::thor_focus::{Dir, Wid};
        let Some(focus) = self.focus else { return false };
        let chrome = self.chat_chrome_in(&self.view_for(layout));
        match focus {
            Wid::Emote(_) | Wid::EmoteMotion => self.nudge_emotes(focus, d, &chrome),
            Wid::ChatTab(_) if matches!(d, Dir::Left | Dir::Right) => self.nudge_tabs(focus, d, &chrome),
            _ => false,
        }
    }

    fn nudge_emotes(
        &mut self,
        focus: super::thor_focus::Wid,
        d: super::thor_focus::Dir,
        chrome: &super::thor_chat::Chrome,
    ) -> bool {
        use super::thor_focus::{Wid, Widget};
        let scroll = self.chat.emote_scroll;
        let mut strip = Vec::new();
        if chrome.motion[3] > 1.0 {
            strip.push(Widget { id: Wid::EmoteMotion, rect: chrome.motion });
        }
        for &(id, r) in &chrome.emotes {
            strip.push(Widget { id: Wid::Emote(id), rect: [r[0], r[1] - scroll, r[2], r[3]] });
        }
        let Some(from) = strip.iter().position(|w| w.id == focus) else { return false };
        let Some(n) = super::thor_focus::step(&strip, from, d) else { return false };
        let Wid::Emote(id) = strip[n].id else { return false };
        if super::thor_chat::visible_emotes(chrome, scroll).iter().any(|(e, _)| *e == id) {
            return false;
        }
        let Some(&(_, home)) = chrome.emotes.iter().find(|(e, _)| *e == id) else { return false };
        let before = self.chat.emote_scroll;
        self.chat.reveal_emote(home, chrome.emote_clip, chrome.emote_max);
        self.focus = Some(Wid::Emote(id));
        self.mark_chat_scroll(self.chat.tab_scroll, before);
        true
    }

    fn nudge_tabs(
        &mut self,
        focus: super::thor_focus::Wid,
        d: super::thor_focus::Dir,
        chrome: &super::thor_chat::Chrome,
    ) -> bool {
        use super::thor_focus::{Wid, Widget};
        let scroll = self.chat.tab_scroll;
        let mut strip = Vec::new();
        for &(id, r) in &chrome.tabs {
            let rect = if chrome.rail { [r[0], r[1] - scroll, r[2], r[3]] } else { [r[0] - scroll, r[1], r[2], r[3]] };
            strip.push(Widget { id: Wid::ChatTab(id), rect });
        }
        let Some(from) = strip.iter().position(|w| w.id == focus) else { return false };
        let Some(n) = super::thor_focus::step(&strip, from, d) else { return false };
        let Wid::ChatTab(id) = strip[n].id else { return false };
        if super::thor_chat::visible_tabs(chrome, scroll).iter().any(|(t, _)| *t == id) {
            return false;
        }
        let before = self.chat.tab_scroll;
        self.chat.set_tab(id);
        self.chat.reveal_tab(chrome);
        self.focus = Some(Wid::ChatTab(id));
        self.mark_chat_scroll(before, self.chat.emote_scroll);
        true
    }

    fn mark_chat_scroll(&mut self, tab: f32, emote: f32) {
        if (self.chat.tab_scroll - tab).abs() > 1e-3 || (self.chat.emote_scroll - emote).abs() > 1e-3 {
            self.hits_stale = true;
        }
    }

    /// While the log is following, sync moves the cursor onto the newest row. The focus ring follows it.
    fn follow_chat_focus(&mut self) {
        if !matches!(self.focus, Some(super::thor_focus::Wid::ChatLine(_))) {
            return;
        }
        if let Some(c) = self.chat.cursor.and_then(|i| u16::try_from(i).ok()) {
            self.focus = Some(super::thor_focus::Wid::ChatLine(c));
        }
    }

    fn activate(
        &mut self,
        w: Option<&mut super::World>,
        span: &mut f32,
        layout: &thor_logic::ScreenLayout,
        ws: &[super::thor_focus::Widget],
    ) {
        let Some(id) = self.focus.or_else(|| ws.first().map(|w| w.id)) else { return };
        self.focus = Some(id);
        use super::thor_focus::Wid;
        match id {
            Wid::Web => self.web_focus = true,
            Wid::Item(row) => {
                let Some(world) = w else { return };
                let index = self.viewed_rows(world).get(row as usize).map(|slot| slot.index);
                if let Some(index) = index {
                    self.act(Kind::Item(self.bag, index), Some(world), span);
                }
            }
            Wid::Bag(i) => {
                if let Some(c) = self.bag_ids.get(i as usize).copied() {
                    self.act(Kind::Bag(c), w, span);
                }
            }
            Wid::Key(i) => {
                if let Some(k) = self.key_kind_at(layout, i) {
                    self.act(k, w, span);
                }
            }
            Wid::ChatLine(i) => self.act(Kind::ChatLine(i), w, span),
            Wid::ChatTab(t) => self.act(Kind::ChatTab(t), w, span),
            Wid::ChatReply => self.act(Kind::ChatReply, w, span),
            Wid::ChatJump => self.act(Kind::ChatJump, w, span),
            other => {
                if let Some(k) = kind_of(other, self.pins.len()) {
                    self.act(k, w, span);
                }
            }
        }
    }

    fn key_kind_at(&self, layout: &thor_logic::ScreenLayout, index: u16) -> Option<Kind> {
        let (mut area, mut search) = if self.finding() {
            (super::thor_chat::find_keys(layout.body, layout.target), true)
        } else if self.tab == 5 && self.search_on {
            let wiki = thor_logic::wiki_layout(layout, self.links.len(), true, false);
            (wiki.keys.unwrap_or(layout.body), true)
        } else {
            (layout.body, false)
        };
        if self.picker_open() {
            let split = thor_logic::picker_split(area, layout.target, layout.gap, self.show_zone_button());
            area = split.keys;
            search = true;
        }
        let chips = if search { 0 } else { self.pins.len() + self.recent.len() };
        let placed = thor_logic::keys_layout(layout, area, search, self.sym, chips);
        let (id, _) = placed.keys.get(index as usize)?;
        Some(key_kind(*id, self.shift || self.caps))
    }

    /// A finger drag. Lists, the keyboard, and the map all read it. The picture is drawn at
    /// `-map_pan`, so subtracting the delta makes the map follow the finger.
    fn scroll_by(&mut self, delta: [f32; 2], layout: [u32; 2], screen: [u32; 2]) {
        let dy = delta[1] * layout[1] as f32 / screen[1].max(1) as f32;
        let dx = delta[0] * layout[0] as f32 / screen[0].max(1) as f32;
        if self.server_menu {
            if matches!(self.press, Some(Kind::List | Kind::MenuPick(_))) {
                self.gm_menu_scroll = (self.gm_menu_scroll - dy).clamp(0.0, self.gm_menu_max);
            }
            return;
        }
        if self.beast_card.is_some() && self.tab == super::thor_logic::BESTIARY_TAB {
            self.beast_scroll = (self.beast_scroll - dy).clamp(0.0, self.beast_max);
        } else if self.blue_card.is_some() && self.tab == super::thor_logic::BLUE_TAB {
            self.blue_scroll = (self.blue_scroll - dy).clamp(0.0, self.blue_max);
        } else if self.upgrade_card.is_some() && self.tab == 1 {
            self.upgrade_scroll = (self.upgrade_scroll - dy).clamp(0.0, self.upgrade_max);
        } else if self.help.is_none() {
            if self.tab == 1
                && self.gear_upgrades()
                && matches!(self.press, None | Some(Kind::List | Kind::JobRow(_) | Kind::JobChip(_)))
            {
                self.upgrade_list = (self.upgrade_list - dy).clamp(0.0, self.upgrade_list_max);
            } else if self.tab == 2 && matches!(self.press, Some(Kind::List)) {
                self.party_scroll = (self.party_scroll - dy).clamp(0.0, self.party_max);
            } else if self.picker_open() && matches!(self.press, Some(Kind::List | Kind::GmRow(_))) {
                // A drag that started on a row scrolls the list. The lift is a tap only when it did not move.
                self.scroll = (self.scroll - dy).clamp(0.0, self.page_max);
            } else if matches!(
                self.tab,
                super::thor_logic::GM_TAB
                    | super::thor_logic::CAMPS_TAB
                    | super::thor_logic::TIME_TAB
                    | super::thor_logic::PROGRESS_TAB
                    | super::thor_logic::TREASURE_TAB
                    | super::thor_logic::BESTIARY_TAB
                    | super::thor_logic::CROSSBAR_TAB
                    | super::thor_logic::PETS_TAB
                    | super::thor_logic::BLUE_TAB
            ) && matches!(
                self.press,
                None | Some(
                    Kind::List
                        | Kind::Pool(_)
                        | Kind::RowBubble(_, _)
                        | Kind::Rule(_)
                        | Kind::Cross(_)
                        | Kind::CrossRow(_)
                        | Kind::CrossBar(_)
                        | Kind::BeastRow(_)
                        | Kind::JobRow(_)
                        | Kind::JobChip(_)
                )
            ) {
                // GM and Camps scroll in pixels. A drag that starts on a row bubble scrolls the pool.
                // A lift that moved is not a tap, so the bubble does not fire.
                self.scroll = (self.scroll - dy).clamp(0.0, self.page_max);
            } else if matches!(self.press, Some(Kind::List | Kind::Item(_, _)))
                && self.tab != super::thor_logic::CHAT_TAB
            {
                self.drag_items(dy);
            } else if self.tab == 0 && self.press.is_none() && !self.nav_sheet {
                self.map_pan[0] = (self.map_pan[0] - dx).clamp(-400.0, 400.0);
                self.map_pan[1] = (self.map_pan[1] - dy).clamp(-400.0, 400.0);
            } else if self.pins_open
                && matches!(self.press, Some(Kind::MapPin(_, _) | Kind::MapPinList | Kind::MapSeen(_)))
            {
                self.pins_scroll = (self.pins_scroll - dy).clamp(0.0, self.pins_max);
            }
        }
        match self.press {
            Some(
                Kind::Char(_)
                | Kind::Shift
                | Kind::Caps
                | Kind::Sym
                | Kind::Space
                | Kind::Back
                | Kind::Enter
                | Kind::Channel(_)
                | Kind::Recent(_)
                | Kind::Pin(_),
            ) if self.keys_overflow && !self.swiping => {
                self.key_scroll = (self.key_scroll - dy).clamp(0.0, self.key_max);
            }
            Some(Kind::Gear(_)) => self.gear_scroll = (self.gear_scroll - dy).clamp(0.0, self.gear_max),
            Some(Kind::Status) => self.status_scroll = (self.status_scroll - dy).clamp(0.0, self.status_max),
            Some(Kind::Levels) => self.levels_scroll = (self.levels_scroll - dy).clamp(0.0, self.levels_max),
            Some(Kind::Bag(_)) if self.bag_rail => {
                self.bag_scroll = (self.bag_scroll - dy).clamp(0.0, self.bag_max);
            }
            Some(Kind::Bag(_)) => self.bag_scroll = (self.bag_scroll - dx).clamp(0.0, self.bag_max),
            Some(Kind::Tab(_)) if self.menu_open => {
                self.menu_scroll = (self.menu_scroll - dy).clamp(0.0, self.menu_max);
            }
            Some(Kind::ChatTab(_) | Kind::ChatPill) => {
                let before = self.chat.tab_scroll;
                self.chat.scroll_rail(dx, dy);
                self.mark_chat_scroll(before, self.chat.emote_scroll);
            }
            Some(Kind::Emote(_) | Kind::EmoteMotion | Kind::EmoteGrid) => {
                let before = self.chat.emote_scroll;
                self.chat.scroll_emotes(dy);
                self.mark_chat_scroll(self.chat.tab_scroll, before);
            }
            Some(Kind::ChatLine(_) | Kind::List) if self.tab == super::thor_logic::CHAT_TAB => self.chat.drag(dy),
            _ => {}
        }
    }

    /// A finger drag of `dy` layout px on the item list, sub-row. False when an end stopped it.
    fn drag_items(&mut self, dy: f32) -> bool {
        let max = (self.list_len as f32 - self.list_rows).max(0.0);
        let want = self.scroll - dy / self.row_h.max(1.0);
        self.scroll = want.clamp(0.0, max);
        (self.scroll - want).abs() < 1e-4
    }

    /// What a drag of the current press would fling: 1 the item list, 2 the chat log, 0 nothing.
    fn fling_target(&self) -> u8 {
        if self.help.is_some() {
            return 0;
        }
        match self.press {
            Some(Kind::List | Kind::Item(_, _)) if self.tab == 3 => 1,
            Some(Kind::ChatLine(_) | Kind::List) if self.tab == super::thor_logic::CHAT_TAB => 2,
            _ => 0,
        }
    }

    /// One drag sample for the fling, in layout px, stamped with the event's arrival.
    fn track_fling(&mut self, delta: [f32; 2], layout: [u32; 2], screen: [u32; 2], now: std::time::Instant) {
        let on = self.fling_target();
        if on == 0 {
            self.stop_fling();
            return;
        }
        if self.fling_on != on {
            self.fling.stop();
        }
        self.fling_on = on;
        let dy = delta[1] * layout[1] as f32 / screen[1].max(1) as f32;
        self.fling.track(self.ev_at.unwrap_or(now), dy);
    }

    fn stop_fling(&mut self) {
        self.fling.stop();
        self.fling_on = 0;
    }

    /// One frame of momentum. It stops at either end of the list, on a tab change, or once slow.
    fn step_fling(&mut self, now: std::time::Instant) {
        if !self.fling.active() {
            return;
        }
        let dy = self.fling.step(now);
        let kept = match self.fling_on {
            1 if self.tab == 3 && self.help.is_none() => self.drag_items(dy),
            2 if self.tab == super::thor_logic::CHAT_TAB => {
                if self.chat.fling_blocked(dy) {
                    false
                } else {
                    self.chat.drag(dy);
                    true
                }
            }
            _ => false,
        };
        if !kept {
            self.stop_fling();
        }
    }

    fn pad_scroll(&mut self, rx: f32, ry: f32, dt: f32) {
        let dy = -ry * 180.0 * dt;
        let dx = rx * 180.0 * dt;
        match self.tab {
            0 => {
                self.map_pan[0] = (self.map_pan[0] + dx).clamp(-400.0, 400.0);
                self.map_pan[1] = (self.map_pan[1] + dy).clamp(-400.0, 400.0);
            }
            1 => {
                if self.upgrade_card.is_some() {
                    self.upgrade_scroll = (self.upgrade_scroll + dy).clamp(0.0, self.upgrade_max);
                } else if self.gear_upgrades() {
                    self.upgrade_list = (self.upgrade_list + dy).clamp(0.0, self.upgrade_list_max);
                } else {
                    match self.focus {
                        Some(super::thor_focus::Wid::Status) => {
                            self.status_scroll = (self.status_scroll + dy).clamp(0.0, self.status_max);
                        }
                        Some(super::thor_focus::Wid::Levels) => {
                            self.levels_scroll = (self.levels_scroll + dy).clamp(0.0, self.levels_max);
                        }
                        _ => self.gear_scroll = (self.gear_scroll + dy).clamp(0.0, self.gear_max),
                    }
                }
            }
            2 => self.party_scroll = (self.party_scroll + dy).clamp(0.0, self.party_max),
            3 => {
                if matches!(self.focus, Some(super::thor_focus::Wid::Bag(_))) && self.bag_rail {
                    self.bag_scroll = (self.bag_scroll + dy).clamp(0.0, self.bag_max);
                } else if matches!(self.focus, Some(super::thor_focus::Wid::Bag(_))) {
                    self.bag_scroll = (self.bag_scroll + dx).clamp(0.0, self.bag_max);
                } else {
                    let max = (self.list_len as f32 - self.list_rows).max(0.0);
                    self.scroll = (self.scroll + dy / self.row_h.max(1.0)).clamp(0.0, max);
                }
            }
            4 => self.key_scroll = (self.key_scroll + dy).clamp(0.0, self.key_max),
            5 if self.search_on => self.key_scroll = (self.key_scroll + dy).clamp(0.0, self.key_max),
            super::thor_logic::GM_TAB
            | super::thor_logic::CAMPS_TAB
            | super::thor_logic::TIME_TAB
            | super::thor_logic::PROGRESS_TAB
            | super::thor_logic::TREASURE_TAB
            | super::thor_logic::CROSSBAR_TAB
            | super::thor_logic::PETS_TAB => self.scroll = (self.scroll + dy).clamp(0.0, self.page_max),
            super::thor_logic::BESTIARY_TAB => {
                if self.beast_card.is_some() {
                    self.beast_scroll = (self.beast_scroll + dy).clamp(0.0, self.beast_max);
                } else {
                    self.scroll = (self.scroll + dy).clamp(0.0, self.page_max);
                }
            }
            super::thor_logic::BLUE_TAB => {
                if self.blue_card.is_some() {
                    self.blue_scroll = (self.blue_scroll + dy).clamp(0.0, self.blue_max);
                } else {
                    self.scroll = (self.scroll + dy).clamp(0.0, self.page_max);
                }
            }
            5 => {
                let px = (rx * 360.0 * dt) as i32;
                let py = (-ry * 360.0 * dt) as i32;
                self.wiki_scroll = [px, py];
            }
            super::thor_logic::CHAT_TAB => match self.focus {
                Some(super::thor_focus::Wid::Emote(_) | super::thor_focus::Wid::EmoteMotion) => {
                    let before = self.chat.emote_scroll;
                    self.chat.scroll_emotes(-dy);
                    self.mark_chat_scroll(self.chat.tab_scroll, before);
                }
                Some(super::thor_focus::Wid::ChatTab(_)) => {
                    let before = self.chat.tab_scroll;
                    self.chat.scroll_rail(-dx, -dy);
                    self.mark_chat_scroll(before, self.chat.emote_scroll);
                }
                _ => self.chat_stick_page(ry, dt),
            },
            _ => {}
        }
    }

    /// Right stick pages the log. Stick up (positive Y) moves toward older lines, then repeats.
    fn chat_stick_page(&mut self, ry: f32, dt: f32) {
        if ry.abs() < 0.45 {
            self.chat.page_ms = 0;
            return;
        }
        let dir = if ry > 0.0 { -1 } else { 1 };
        let dt_ms = (dt.max(0.0) * 1000.0).min(250.0) as u32;
        if self.chat.page_ms == 0 {
            self.chat.page(dir);
            self.chat.page_ms = 1;
            return;
        }
        self.chat.page_ms = self.chat.page_ms.saturating_add(dt_ms);
        if self.chat.page_ms >= 280 {
            self.chat.page(dir);
            self.chat.page_ms = 140;
        }
    }

    fn hit(&self, p: [f32; 2]) -> Option<Kind> {
        if let Some(kind) = self.cover_at(p) {
            return Some(kind);
        }
        if let Some((_, k)) = self.chip_buttons.iter().rev().find(|(r, _)| in_rect(p, *r)) {
            return Some(*k);
        }
        self.hits
            .iter()
            .rev()
            .find(|(r, k)| {
                if *k == Kind::TargetCard && (!self.target_show || self.target_hide) {
                    return false;
                }
                p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
            })
            .map(|(_, k)| *k)
    }

    /// The overlay card, when a trigger layer is still held. A rect left from the last paint does not
    /// swallow a tap after the triggers come up, or after a tab change cleared the hold.
    fn cover_at(&self, p: [f32; 2]) -> Option<Kind> {
        // The Crossbar tab highlights the held layer itself and does not keep this card.
        if self.cross_held.is_none() || self.tab == super::thor_logic::CROSSBAR_TAB {
            return None;
        }
        self.cross_cover_rect.filter(|r| in_rect(p, *r)).map(|_| Kind::CrossCover)
    }

    /// Painted hits, or the layout this batch has already changed.
    fn resolve(&mut self, p: [f32; 2], screen: [u32; 2], w: Option<&super::World>) -> Option<Kind> {
        if let Some(kind) = self.cover_at(p) {
            return Some(kind);
        }
        let layout = thor_logic::screen_for(screen, self.density, self.shown());
        self.note_upgrade_step(&layout);
        if let Some(k) = self.menu_touch(p, &layout, w) {
            return Some(k);
        }
        if self.hits_stale { self.fresh_hit(p, screen, w) } else { self.hit(p) }
    }

    /// Keys and controls from the current tab, shift, and symbol layer. Not the last paint.
    fn fresh_hit(&mut self, p: [f32; 2], screen: [u32; 2], w: Option<&super::World>) -> Option<Kind> {
        let layout = thor_logic::screen_for(screen, self.density, self.shown());
        // The bar and the sheet sit over the page. A server menu sits over both.
        if !self.server_menu
            && let Some(k) = self.nav_at(p, &layout)
        {
            return Some(k);
        }
        // Ahead of the page, so a bubble is not a map pan or a list row.
        if let Some(k) = self.loot_at(p, &layout, w) {
            return Some(k);
        }
        // After the loot card, before the page. A point on the card opens the Bestiary; the page still gets the rest.
        if let Some(k) = self.target_at(p, &layout, w) {
            return Some(k);
        }
        let page_layout = self.view_for(&layout);
        if self.tab == 4 && self.picker_open() {
            return self.picker_touch(p, &page_layout, w);
        }
        let mut page = self.focus_in();
        // Item rows are counted at paint. A tab in this batch has not painted, so read the inventory.
        if self.tab == 3
            && let Some(world) = w
        {
            // Painted bag ids and the row count stay paired. Before the first paint, both come from the inventory.
            if self.bag_ids.is_empty() {
                let bags = thor_logic::open_bags(&world.inv.sizes, world.inv.sizes2[4] != 0, world.mh_floors);
                page.bags = bags.len().max(1);
            }
            page.items = self.viewed_rows(world).len();
        }
        // The Camps page lays its spot rows out from the stable slots, as its paint does (`spot_hits`), so a spot
        // tap in the same batch as a tab change still lands.
        let spots = if self.tab == super::thor_logic::CAMPS_TAB { self.spot_hits() } else { Vec::new() };
        // `page_widgets` shortens a reserved page itself. The key's identity uses that same page.
        let ws = self.page_widgets(&layout, &page, &spots);
        let id = ws.iter().rev().find(|w| in_rect(p, w.rect)).map(|w| w.id);
        // Pill and emote padding is not a widget. A drag that starts there still has to grab the strip.
        if id.is_none() && self.tab == super::thor_logic::CHAT_TAB {
            let chrome = self.chat_chrome_in(&page_layout);
            if in_rect(p, chrome.pill) {
                return Some(Kind::ChatPill);
            }
            if chrome.emote_clip[3] > 1.0 && in_rect(p, chrome.emote_clip) {
                return Some(Kind::EmoteGrid);
            }
        }
        // The painted card does this too. A stale frame has no hits yet: a tap on the page, outside the card, closes it.
        if id.is_none() && page.help && page.tab == super::thor_logic::TREASURE_TAB {
            let bar = self.current_nav(&layout);
            let help_layout = thor_logic::help_page(&layout, bar.occlude);
            let card = thor_logic::help_frame(help_layout.body, help_layout.target, page.help_rows.max(1));
            if in_rect(p, help_layout.body) && !in_rect(p, card) {
                return Some(Kind::Close);
            }
        }
        if id.is_none() && self.beast_card.is_some() && self.tab == super::thor_logic::BESTIARY_TAB {
            let bar = self.current_nav(&layout);
            let help_layout = thor_logic::help_page(&layout, bar.occlude);
            let plate = super::thor_bestiary::card_plate(help_layout.body, help_layout.target, self.beast_lines.max(1));
            // Same square as `close_at` (the item card's `help_close`) and the pad's Close widget.
            let close = super::thor_bestiary::close_at(plate, help_layout.target);
            if in_rect(p, close) || (in_rect(p, help_layout.body) && !in_rect(p, plate)) {
                return Some(Kind::Close);
            }
        }
        if id.is_none() && self.blue_card.is_some() && self.tab == super::thor_logic::BLUE_TAB {
            let bar = self.current_nav(&layout);
            let help_layout = thor_logic::help_page(&layout, bar.occlude);
            let plate = super::thor_bestiary::card_plate(help_layout.body, help_layout.target, self.blue_lines.max(1));
            let close = super::thor_bestiary::close_at(plate, help_layout.target);
            if in_rect(p, close) || (in_rect(p, help_layout.body) && !in_rect(p, plate)) {
                return Some(Kind::Close);
            }
        }
        if id.is_none() && self.upgrade_card.is_some() && self.tab == 1 {
            let bar = self.current_nav(&layout);
            let help_layout = thor_logic::help_page(&layout, bar.occlude);
            let plate =
                super::thor_bestiary::card_plate(help_layout.body, help_layout.target, self.upgrade_lines.max(1));
            let close = super::thor_bestiary::close_at(plate, help_layout.target);
            if in_rect(p, close) || (in_rect(p, help_layout.body) && !in_rect(p, plate)) {
                return Some(Kind::Close);
            }
        }
        if id.is_none() && self.map_tools && self.tab == 0 {
            let card = thor_logic::map_tools(&layout).card;
            // The painted card grabs its empty space. A stale frame has no hits yet, so do the same here:
            // a tap on the card stays on the sheet, and a tap on the map around it closes the sheet.
            if in_rect(p, card) {
                return Some(Kind::MapToolsGrab);
            }
            return Some(Kind::MapToolsClose);
        }
        // The Progress list widget is dropped once its buttons exist, so a drag on the empty page
        // would otherwise miss. The painted frame uses the same Kind::List hit.
        if id.is_none() && self.tab == super::thor_logic::PROGRESS_TAB && in_rect(p, page_layout.body) {
            return Some(Kind::List);
        }
        let id = id?;
        use super::thor_focus::Wid;
        match id {
            Wid::Key(i) => self.key_kind_at(&page_layout, i),
            Wid::Bag(i) => self.bag_kind(i, w),
            Wid::Item(row) => self.item_kind(row, w).or(Some(Kind::List)),
            other => kind_of(other, self.pins.len()),
        }
    }

    /// The same rows `item_list` draws, in the same order.
    fn viewed_rows(&self, world: &super::World) -> Vec<crate::inventory::Slot> {
        let mut rows = world.inv.viewed(self.bag);
        if self.bag == 0 {
            rows.retain(|s| s.index != 0);
        }
        if self.sort_name {
            rows.sort_by(|a, b| item_name(world, a.id).cmp(&item_name(world, b.id)));
        }
        rows
    }

    fn item_kind(&self, row: u16, w: Option<&super::World>) -> Option<Kind> {
        let world = w?;
        let index = self.viewed_rows(world).get(row as usize).map(|slot| slot.index)?;
        Some(Kind::Item(self.bag, index))
    }

    fn bag_kind(&self, i: u8, w: Option<&super::World>) -> Option<Kind> {
        if let Some(c) = self.bag_ids.get(i as usize).copied() {
            return Some(Kind::Bag(c));
        }
        let world = w?;
        let bags = thor_logic::open_bags(&world.inv.sizes, world.inv.sizes2[4] != 0, world.mh_floors);
        bags.get(i as usize).map(|b| Kind::Bag(b.container))
    }

    /// Letters follow the shift and caps that are on now, not the case painted last frame.
    fn cased(&self, ch: char) -> char {
        if !ch.is_ascii_alphabetic() {
            return ch;
        }
        if self.shift || self.caps { ch.to_ascii_uppercase() } else { ch.to_ascii_lowercase() }
    }

    /// Writes the pin row. Tests skip the file so a gesture check cannot replace the player's config.
    fn persist_quick(&self, cfg: &mut crate::config::Config, ready: bool) {
        cfg.thor_pins = self.pins.clone();
        cfg.thor_recent = self.recent.clone();
        cfg.thor_pins_ready = ready;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving quick commands: {e:#}");
        }
    }

    /// Writes the pins and the shrunk flag. Tests update the struct and do not touch the user's file.
    fn write_nav(&mut self, cfg: &mut crate::config::Config) {
        cfg.thor_nav_pins = self.nav_pins[..self.nav_n as usize].to_vec();
        cfg.thor_nav_shrunk = self.nav_shrunk;
        self.nav_dirty = false;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the tab bar: {e:#}");
        }
    }

    fn toggle_nav_pin(&mut self, id: u8, cfg: &mut crate::config::Config) {
        match thor_logic::toggle_pin(&self.nav_pins, self.nav_n, id, self.shown()) {
            Ok((pins, n)) => {
                self.nav_pins = pins;
                self.nav_n = n;
                self.nav_dirty = true;
                self.hits_stale = true;
                self.write_nav(cfg);
            }
            Err(()) => {
                self.nav_note_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            }
        }
    }

    /// Android Back and the pad's B. True when the sheet was open and is now closed.
    pub(super) fn close_nav_sheet(&mut self) -> bool {
        if self.server_menu || !self.nav_sheet {
            return false;
        }
        self.nav_sheet = false;
        self.hits_stale = true;
        true
    }

    /// Layers Android Back closes. A server menu is read from the world when one was passed.
    fn back_open(&self) -> thor_logic::BackLayers {
        thor_logic::BackLayers {
            menu: self.server_menu,
            sheet: self.nav_sheet,
            card: self.help.is_some()
                || self.gear.is_some()
                || self.pup_draft.is_some()
                || self.pup_ask.is_some()
                || self.blue_card.is_some()
                || self.upgrade_card.is_some(),
            beast: self.beast_card.is_some(),
            picker: self.picker_open() || matches!(self.ask, Some(super::thor_page::Ask::ZoneForMob)),
            pins: self.pins_open,
            maptools: self.map_tools,
            rules: self.rules_open,
            popup: self.popup.is_some(),
            chip: self.chip_action.is_some(),
            collapsed: self.menu_open,
            cross: self.cross_edit != 0,
        }
    }

    /// One Back press: the menu's Escape, or the same dismiss as that layer's own close control.
    fn dismiss_back(&mut self, layer: thor_logic::BackLayer, w: Option<&mut super::World>) {
        self.hits_stale = true;
        match layer {
            thor_logic::BackLayer::Menu => self.menu_key(w, egui::Key::Escape),
            thor_logic::BackLayer::Sheet => {
                let _ = self.close_nav_sheet();
            }
            thor_logic::BackLayer::Card => {
                self.help = None;
                self.gear = None;
                self.close_pup_pad();
                self.pup_ask = None;
                self.blue_card = None;
                self.close_upgrade();
            }
            thor_logic::BackLayer::Beast => self.close_beast_card(),
            thor_logic::BackLayer::Picker => self.picker_back(),
            thor_logic::BackLayer::Pins => {
                self.pins_open = false;
                self.commit_pin_name();
            }
            thor_logic::BackLayer::MapTools => self.map_tools = false,
            thor_logic::BackLayer::Rules => self.close_rules(),
            thor_logic::BackLayer::Popup => self.popup = None,
            thor_logic::BackLayer::Chip => self.close_chip_menu(),
            thor_logic::BackLayer::Collapsed => self.menu_open = false,
            thor_logic::BackLayer::Cross => self.cross_bar(w, 1),
        }
    }

    /// Android Back. True when the companion took it: an open overlay closes, or a touch closed
    /// one within [`thor_logic::BACK_AFTER_TOUCH_MS`]. False sends the press to the game.
    pub(super) fn system_back(&mut self, w: Option<&mut super::World>) -> bool {
        if w.is_some() {
            self.note_server_menu(w.as_deref());
        }
        let since =
            self.touch_closed.map(|t| std::time::Instant::now().saturating_duration_since(t).as_millis() as u64);
        match thor_logic::route_back(self.back_open(), since) {
            thor_logic::BackRoute::Game => false,
            thor_logic::BackRoute::Swallow => true,
            thor_logic::BackRoute::Close(layer) => {
                self.dismiss_back(layer, w);
                true
            }
        }
    }

    /// The sheet has B, and so does the rest of the press that closed it. A server menu does not.
    pub(super) fn blocks_pad_cancel(&self) -> bool {
        self.nav_sheet || self.cancel_eaten
    }

    /// The frame's menu, before the pad is polled, so B can be kept from the mods.
    pub(super) fn sync_menu(&mut self, w: &super::World) {
        self.note_server_menu(Some(w));
    }

    /// B while the pad is with the game. True when this frame's B must not reach the game.
    /// Only the More sheet takes it. A server menu takes it when that menu is drawn over the sheet.
    pub(super) fn eat_cancel(&mut self, down: bool, w: Option<&mut super::World>) -> bool {
        if w.is_some() {
            self.note_server_menu(w.as_deref());
        }
        let edge = down && !self.cancel_was;
        if edge && self.nav_sheet && self.server_menu {
            self.menu_key(w, egui::Key::Escape);
            self.cancel_eaten = true;
        } else if edge && self.nav_sheet {
            self.nav_sheet = false;
            self.hits_stale = true;
            self.cancel_eaten = true;
        }
        if !down {
            self.cancel_eaten = false;
        }
        let eat = down && (self.nav_sheet || self.cancel_eaten);
        self.cancel_was = down;
        eat
    }

    /// Top of the strip where a map note sits: the bar's top, margin included when the bar is shrunk.
    fn bar_note_y(&self, layout: &thor_logic::ScreenLayout) -> f32 {
        self.current_nav(layout).pill[1] - thor_logic::MAP_NOTE_H
    }

    fn nav_note_up(&self) -> bool {
        self.nav_note_until.is_some_and(|t| std::time::Instant::now() < t)
    }

    fn current_nav(&self, layout: &thor_logic::ScreenLayout) -> thor_logic::NavGeom {
        let (pins, n) = thor_logic::visible_pins(&self.nav_pins, self.nav_n, self.shown());
        thor_logic::nav_geom(layout, &pins, n, self.nav_shrunk, self.tab)
    }

    /// The full panel. A page rectangle passed back in still measures the strip from this.
    fn panel(layout: &thor_logic::ScreenLayout) -> thor_logic::ScreenLayout {
        let mut full = *layout;
        let (w, h) = (layout.size[0] as f32, layout.size[1] as f32);
        full.body = [0.0, 0.0, w.max(1.0), h.max(1.0)];
        full
    }

    /// Chat and Treasure draw a footer under the strip. The page stays tall enough for that
    /// footer; the list and the log stop at the strip's top instead of shrinking the whole page.
    fn strip_lifts_footer(&self) -> bool {
        self.tab == super::thor_logic::CHAT_TAB || (self.tab == super::thor_logic::TREASURE_TAB && !self.rules_open)
    }

    /// The strip when it is actually drawn. Hidden covers and a page too short for one row are out.
    fn drawn_strip(&self, layout: &thor_logic::ScreenLayout) -> Option<super::thor_logic::TargetGeom> {
        if !self.target_show || self.target_hide {
            return None;
        }
        let g = self.target_geom(layout);
        if g.hidden || g.card[3] <= 2.0 { None } else { Some(g) }
    }

    /// The page rectangle `draw` uses, so a stale hit lands on the same row.
    fn view_for(&self, layout: &thor_logic::ScreenLayout) -> thor_logic::ScreenLayout {
        let layout = Self::panel(layout);
        let bar = self.current_nav(&layout);
        // Counting the footer again would float it above the strip and leave a blank band below.
        // Pets has no footer, so its list still stops at the strip.
        let extra = if self.strip_lifts_footer() { 0.0 } else { self.target_extra(&layout) };
        thor_logic::page_for(&layout, self.tab, bar.occlude + self.loot_extra(&layout) + extra)
    }

    /// The page above the bar and the loot slot, before the target strip's own inset.
    fn page_under(&self, layout: &thor_logic::ScreenLayout) -> thor_logic::ScreenLayout {
        let layout = Self::panel(layout);
        let bar = self.current_nav(&layout);
        thor_logic::page_for(&layout, self.tab, bar.occlude + self.loot_extra(&layout))
    }

    /// Where the page already stops for the bar and the loot slot. The strip's inset is measured from here.
    fn content_floor(&self, layout: &thor_logic::ScreenLayout) -> f32 {
        let layout = Self::panel(layout);
        if self.tab != 0 && thor_logic::reserves_bar(self.tab) {
            let page = self.page_under(&layout);
            page.body[1] + page.body[3]
        } else {
            let body = layout.body;
            let bar = self.current_nav(&layout);
            let pad = bar.occlude + self.loot_extra(&layout);
            body[1] + (body[3] - pad.max(0.0)).max(0.0)
        }
    }

    /// How far the strip reaches above [`Self::content_floor`]. Zero when it is not drawn.
    fn target_extra(&self, layout: &thor_logic::ScreenLayout) -> f32 {
        let Some(g) = self.drawn_strip(layout) else { return 0.0 };
        (self.content_floor(layout) - g.card[1]).max(0.0)
    }

    /// Extra bottom inset while the loot slot is held. A finger hides the drawing and keeps this.
    fn loot_extra(&self, layout: &thor_logic::ScreenLayout) -> f32 {
        if !self.loot_reserve {
            return 0.0;
        }
        let bar = self.current_nav(layout);
        thor_logic::loot_card(layout, bar.pill).inset
    }

    /// The bar or the sheet under this point, ahead of whatever page is drawn there.
    fn nav_at(&self, p: [f32; 2], layout: &thor_logic::ScreenLayout) -> Option<Kind> {
        let bar = self.current_nav(layout);
        let sheet = if self.nav_sheet {
            let (ids, n) = thor_logic::sheet_ids(self.shown(), &self.nav_pins, self.nav_n);
            Some(thor_logic::nav_sheet(layout, &ids, n))
        } else {
            None
        };
        Some(match thor_logic::nav_hit(&bar, sheet.as_ref(), p)? {
            thor_logic::NavHit::Tab(id) => Kind::Tab(id),
            thor_logic::NavHit::More => Kind::NavMore,
            thor_logic::NavHit::Shrink => Kind::NavShrink,
            thor_logic::NavHit::Cell(id) => Kind::SheetTab(id),
            thor_logic::NavHit::Close => Kind::SheetClose,
            thor_logic::NavHit::Grab => Kind::NavGrab,
        })
    }

    fn open_chip_menu(&mut self) {
        let Some(kind) = self.press else { return };
        let Some(cmd) = self.held_chip() else { return };
        let anchor = self.hits.iter().find(|(_, k)| *k == kind).map(|(r, _)| *r).unwrap_or([0.0, 0.0, 160.0, 36.0]);
        self.chip_action = Some(ChipAction { cmd, from_pin: matches!(kind, Kind::Pin(_)), anchor });
        self.long_armed = true;
        self.long_sent = true;
        self.layout_chip_buttons();
    }

    fn layout_chip_buttons(&mut self) {
        self.chip_buttons.clear();
        let Some(action) = &self.chip_action else { return };
        let undo = self.chip_undo.is_some();
        let kinds: Vec<Kind> = if undo {
            vec![Kind::ChipUndoPin, Kind::ChipDismiss]
        } else {
            vec![Kind::ChipEdit, Kind::ChipPinToggle, Kind::ChipDismiss]
        };
        let bounds = if self.layout_size[0] < 1.0 || self.layout_size[1] < 1.0 {
            [0.0, 0.0, 10_000.0, 10_000.0]
        } else {
            [0.0, 0.0, self.layout_size[0], self.layout_size[1]]
        };
        let rects = thor_logic::chip_action_rects(action.anchor, kinds.len(), bounds);
        self.chip_buttons = rects.into_iter().zip(kinds).collect();
    }

    fn close_chip_menu(&mut self) {
        self.chip_action = None;
        self.chip_buttons.clear();
        self.chip_undo = None;
    }

    fn expire_chip_undo(&mut self, now: std::time::Instant) {
        if self.chip_undo.as_ref().is_some_and(|u| now >= u.until) {
            self.close_chip_menu();
        }
    }

    fn chip_menu_act(
        &mut self,
        kind: Kind,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        now: std::time::Instant,
    ) {
        match kind {
            Kind::ChipEdit => {
                if let Some(cmd) = self.chip_action.as_ref().map(|a| a.cmd.clone()) {
                    self.chip_edited = true;
                    self.use_chip(&cmd, false, w);
                }
                self.close_chip_menu();
            }
            Kind::ChipPinToggle => {
                let Some(action) = self.chip_action.clone() else { return };
                if action.from_pin {
                    self.unpin_cmd(&action.cmd, cfg, now);
                } else {
                    self.pin_cmd(&action.cmd, cfg, now);
                    self.close_chip_menu();
                }
            }
            Kind::ChipUndoPin => {
                self.undo_chip_unpin(cfg);
            }
            Kind::ChipDismiss => self.close_chip_menu(),
            _ => {}
        }
    }

    fn pin_cmd(&mut self, cmd: &str, cfg: &mut crate::config::Config, now: std::time::Instant) {
        if !self.pins.iter().any(|p| p == cmd) && self.pins.len() >= 16 {
            self.chip_status = PIN_FULL.to_string();
            self.chip_status_until = Some(now + std::time::Duration::from_secs(4));
            return;
        }
        self.chip_status.clear();
        self.chip_status_until = None;
        if !self.pins.iter().any(|p| p == cmd) {
            self.pins.insert(0, cmd.to_string());
        }
        self.recent.retain(|r| r != cmd);
        self.chip_did = 3;
        self.persist_quick(cfg, true);
    }

    /// Removes the pin at once. Undo puts it back for [`thor_logic::CHIP_UNDO_MS`], including a default.
    fn unpin_cmd(&mut self, cmd: &str, cfg: &mut crate::config::Config, now: std::time::Instant) {
        let Some(index) = self.pins.iter().position(|p| p == cmd) else { return };
        self.pins.remove(index);
        self.chip_undo = Some(ChipUndo {
            cmd: cmd.to_string(),
            index,
            until: now + std::time::Duration::from_millis(thor_logic::CHIP_UNDO_MS),
        });
        self.chip_did = 3;
        self.persist_quick(cfg, true);
        self.layout_chip_buttons();
    }

    fn undo_chip_unpin(&mut self, cfg: &mut crate::config::Config) {
        let Some(undo) = self.chip_undo.take() else { return };
        let index = undo.index.min(self.pins.len());
        self.pins.insert(index, undo.cmd);
        self.pins.truncate(16);
        self.persist_quick(cfg, true);
        self.close_chip_menu();
    }

    fn retire_bare(&mut self) {
        // Only after a game frame has taken `swkbd_out`. A companion pass on its own leaves the token,
        // so the Enter still queued can match when that frame finally runs.
        if self.swkbd_gen != self.bare_gen {
            self.bare_line = None;
            self.bare_gen = self.swkbd_gen;
        }
    }

    /// A game frame appended `swkbd_out` into its input. The token stays until the next companion pass.
    pub(super) fn note_swkbd_drained(&mut self) {
        self.swkbd_gen = self.swkbd_gen.wrapping_add(1);
    }

    #[cfg(test)]
    pub(super) fn set_density(&mut self, density: f32) {
        self.density = if density.is_finite() && density >= 0.5 { density } else { 1.0 };
    }

    fn chip_slop(&self) -> f32 {
        thor_logic::chip_slop_px(self.density)
    }

    fn forget_bare(&mut self) {
        self.bare_line = None;
    }

    fn chip_text(&self, kind: Option<Kind>) -> Option<String> {
        match kind {
            Some(Kind::Recent(i)) => self.recent.get(i as usize).cloned(),
            Some(Kind::Pin(i)) => self.pins.get(i as usize).cloned(),
            _ => None,
        }
    }

    /// The command painted on this chip. Empty when the hit was built by a test, not by `draw`.
    fn painted_cmd(&self, kind: Kind) -> Option<String> {
        self.chip_paint.iter().rev().find(|(k, _)| *k == kind).map(|(_, s)| s.clone())
    }

    /// The command captured at finger-down. Send and the action row use this, not a fresh lookup.
    fn held_chip(&self) -> Option<String> {
        match self.press {
            Some(Kind::Recent(_)) | Some(Kind::Pin(_)) => self.chip_cmd.clone(),
            _ => None,
        }
    }

    /// A complete chip is sent (Enter). Anything that is not a short command is left in the line.
    fn use_chip(&mut self, cmd: &str, want_send: bool, mut w: Option<&mut super::World>) {
        if self.ask.is_some() {
            // A GM/Camps prompt owns the keys: a chip would go to the chat line behind it.
            return;
        }
        let send = want_send && thor_logic::command_chip(cmd).as_deref() == Some(cmd);
        self.chip_did = if send { 1 } else { 2 };
        self.discard_swipe();
        if send {
            // The token is the Enter queued with this tap. It stays until a game frame drains
            // `swkbd_out`, so a companion pass with no game frame cannot drop it early.
            // A pad confirm's Enter is already in this game frame, before the next companion pass.
            self.bare_line = Some(cmd.to_string());
            self.bare_gen = self.swkbd_gen;
        } else {
            self.forget_bare();
        }
        let Some(world) = w.as_deref_mut() else { return };
        self.tell = None;
        // The command replaces the line. An open auto-translate list would eat Enter, and keys
        // already queued would land on the command before it is sent.
        world.fep = None;
        world.swkbd_out.clear();
        world.chat_input = cmd.to_string();
        world.chat_caret = None;
        world.chat_anchor = None;
        world.typing = true;
        if send {
            self.key(Some(world), egui::Key::Enter);
        }
    }

    /// True when this Enter is the chip tap's send, and the line is still that command.
    pub(super) fn bare_chip_send(&mut self, line: &str) -> bool {
        let matched = self.bare_line.as_deref() == Some(line);
        self.forget_bare();
        matched
    }

    /// A tab change: every page's transient state reset, the prompt kept. Opening Camps does not send a list.
    fn change_tab(&mut self, t: u8, w: Option<&mut super::World>) {
        if t == super::thor_logic::GM_TAB && !self.gm_tab {
            return;
        }
        if t == super::thor_logic::TIME_TAB && !self.time_tab {
            return;
        }
        if t == super::thor_logic::PROGRESS_TAB && !self.progress_tab {
            return;
        }
        if t == super::thor_logic::TREASURE_TAB && !self.treasure_tab {
            return;
        }
        if t == super::thor_logic::BESTIARY_TAB && !self.bestiary_tab {
            return;
        }
        if t == super::thor_logic::PETS_TAB && !self.pets_on {
            return;
        }
        if t == super::thor_logic::BLUE_TAB && !self.blue_on {
            return;
        }
        if t == super::thor_logic::FISHING_TAB && !self.fishing_on {
            return;
        }
        self.hits_stale = true;
        // The lift must not run the control from the page we left. Treasure can open under a finger.
        self.press = None;
        if self.tab == 4 && t != 4 {
            self.keep_ask();
        }
        self.discard_swipe();
        self.close_chip_menu();
        self.popup = None;
        self.finish_stroke();
        self.pins_open = false;
        self.pin_edit = None;
        self.draw_on = false;
        self.map_tools = false;
        // The pool's last paint must not lot an item after the player has left Treasure.
        if self.tab == super::thor_logic::TREASURE_TAB && t != super::thor_logic::TREASURE_TAB {
            self.pool_rows.clear();
            self.row_paint = [None; 10];
        }
        // A tap in the same batch as the tab change must not run the Pets row from the last paint.
        if self.tab == super::thor_logic::PETS_TAB && t != super::thor_logic::PETS_TAB {
            self.pet_rows.clear();
            self.pet_cmd_n = 0;
            self.pet_job_n = 0;
        }
        if self.tab == super::thor_logic::BLUE_TAB && t != super::thor_logic::BLUE_TAB {
            self.blue_card = None;
            self.blue_ids.clear();
            self.blue_row_n = 0;
        }
        if self.tab == 1 && t != 1 {
            self.upgrade_card = None;
            self.upgrade_from = None;
            self.upgrade_scroll = 0.0;
        }
        self.tab = t;
        self.rules_open = false;
        self.cross_edit = 0;
        // The poll for this frame already ran. A layer it still held would flash the overlay on the new tab.
        self.clear_cross_held();
        self.cross_pair = None;
        self.cross_picks.clear();
        self.cross_list_note = "";
        self.stop_fling();
        self.menu_open = false;
        self.nav_sheet = false;
        self.help = None;
        self.gear = None;
        self.pup_ask = None;
        self.close_pup_pad();
        self.beast_card = None;
        self.beast_scroll = 0.0;
        self.beast_from = None;
        self.scroll = 0.0;
        self.party_scroll = 0.0;
        self.key_scroll = 0.0;
        self.gear_scroll = 0.0;
        self.status_scroll = 0.0;
        self.levels_scroll = 0.0;
        self.bag_scroll = 0.0;
        self.menu_scroll = 0.0;
        self.search_on = false;
        self.tell = None;
        self.chat.find = false;
        self.web_focus = false;
        self.map_pan = [0.0; 2];
        if t != 5 {
            self.wiki_url = None;
        }
        let _ = w;
    }

    fn act(&mut self, kind: Kind, mut w: Option<&mut super::World>, span: &mut f32) {
        // The row is only its own buttons. A key, a chip tap, or a pad confirm dismisses it.
        if !is_chip_button(kind) {
            self.close_chip_menu();
        }
        if self.pin_edit.is_some() {
            match kind {
                Kind::Char(ch) => {
                    self.push_pin_char(ch);
                    return;
                }
                Kind::Space => {
                    self.push_pin_char(' ');
                    return;
                }
                Kind::Back => {
                    self.pin_name.pop();
                    return;
                }
                Kind::Enter | Kind::MapPinDone => {
                    self.commit_pin_name();
                    return;
                }
                _ => {}
            }
        }
        match kind {
            Kind::Menu => {
                self.hits_stale = true;
                self.menu_open = !self.menu_open;
            }
            Kind::NavMore => {
                self.hits_stale = true;
                self.nav_sheet = true;
            }
            Kind::NavShrink => {
                self.nav_shrunk = !self.nav_shrunk;
                self.nav_sheet = false;
                self.nav_dirty = true;
                self.hits_stale = true;
            }
            Kind::NavGrab => {}
            Kind::SheetClose => {
                self.nav_sheet = false;
                self.hits_stale = true;
            }
            Kind::SheetTab(t) => {
                if thor_logic::tab_visible(t, self.shown()) {
                    self.change_tab(t, w);
                }
            }
            Kind::Tab(t) => self.change_tab(t, w),
            Kind::Zoom(n) if self.tab == 0 => *span = super::thor::zoom_span(*span, n as f32),
            Kind::Gear(slot) => {
                self.hits_stale = true;
                self.gear = Some(slot);
                self.help_page = 0;
                self.help = None;
            }
            Kind::Page(d) => {
                if d < 0 {
                    self.help_page = self.help_page.saturating_sub(1);
                } else {
                    self.help_page = self.help_page.saturating_add(1);
                }
            }
            Kind::Close => {
                self.hits_stale = true;
                self.help = None;
                self.gear = None;
                self.close_beast_card();
                self.blue_card = None;
                self.close_upgrade();
            }
            Kind::Bag(c) => {
                self.hits_stale = true;
                self.bag = c;
                self.scroll = 0.0;
                self.stop_fling();
                self.help = None;
            }
            Kind::Sort => {
                self.hits_stale = true;
                self.sort_name = !self.sort_name;
            }
            Kind::Pack => {
                let Some(world) = w else { return };
                let gate = pack_gate(world, self.bag);
                if gate == thor_logic::SortGate::Ready {
                    // The client's own sort: it keeps LSB's 0x03A spacing (items::send_sort) and is never bypassed.
                    super::items::auto_sort_c(world, self.bag);
                    // Show the order the server will keep, not the by-name view.
                    self.sort_name = false;
                    self.hits_stale = true;
                    self.pack_note = None;
                } else {
                    let until = std::time::Instant::now() + std::time::Duration::from_millis(2_000);
                    self.pack_note = Some((gate.hint(), until));
                }
            }
            Kind::Item(c, i) => {
                self.hits_stale = true;
                self.help = Some((0, c, i, false));
                self.help_page = 0;
                self.gear = None;
            }
            Kind::Channel(c) => {
                self.hits_stale = true;
                self.ask = None;
                self.ask_text.clear();
                self.discard_swipe();
                self.channel = c;
                self.sym = false;
                if c == 5 {
                    self.tell = Some(String::new());
                    // Android keyboard: Tell asks for the name again.
                    self.ime_tell_to = None;
                    self.ime_note = "";
                } else {
                    // Also with no World yet: a tell name left asked for would swallow the next lines.
                    self.tell = None;
                    if let Some(world) = w {
                        let prefix = [" /say ", "/party ", "/linkshell ", "/linkshell2 ", "/shout "][c as usize];
                        super::chat_prefix(world, prefix.trim_start());
                        world.typing = true;
                    }
                }
            }
            Kind::Char(ch) => self.type_user_char(w, self.cased(ch)),
            Kind::Space => self.type_user_char(w, ' '),
            Kind::Back => self.backspace(w),
            Kind::Enter => self.enter(w),
            Kind::Shift => {
                self.hits_stale = true;
                self.shift = !self.shift;
                self.sym = false;
            }
            Kind::Caps => {
                self.hits_stale = true;
                self.caps = !self.caps;
            }
            Kind::Sym => {
                self.hits_stale = true;
                self.sym = !self.sym;
            }
            Kind::Recent(_) | Kind::Pin(_) => {
                if let Some(cmd) = self.chip_text(Some(kind)) {
                    // A tap sends. The pad's confirm is that tap. The action row is the touch hold.
                    self.use_chip(&cmd, true, w);
                }
            }
            Kind::WikiBack => self.wiki_back = true,
            Kind::WikiFwd => self.wiki_fwd = true,
            Kind::WikiHome => {
                self.wiki_home = true;
                self.wiki_url = Some(thor_logic::WIKI_HOME.to_string());
            }
            Kind::WikiGo => {
                let q = self.search.trim().to_string();
                if !q.is_empty() {
                    self.wiki_url = Some(thor_logic::search_url(&q));
                }
                self.search_on = false;
                self.hits_stale = true;
                self.discard_swipe();
            }
            Kind::Quest(i) => {
                if let Some(title) = self.links.get(i as usize).cloned() {
                    self.wiki_url = Some(thor_logic::wiki_url(&title));
                    self.search_on = false;
                    self.hits_stale = true;
                    self.discard_swipe();
                }
            }
            Kind::Search => {
                self.hits_stale = true;
                self.discard_swipe();
                if self.tab == super::thor_logic::CHAT_TAB {
                    self.chat.find = true;
                    self.tell = None;
                } else {
                    self.search_on = true;
                    self.tell = None;
                }
            }
            Kind::ChatTab(t) => {
                self.chat.set_tab(t);
                self.hits_stale = true;
            }
            Kind::ChatLine(i) => {
                self.chat_pick(i, w, span);
                self.hits_stale = true;
            }
            Kind::ChatReply => {
                if let Some(reply) = self.chat.selected().and_then(|r| r.reply.clone()) {
                    self.do_reply(w, span, reply);
                }
            }
            Kind::ChatJump => {
                self.chat.jump();
                self.hits_stale = true;
            }
            Kind::ChatPill => {}
            Kind::Emote(i) => {
                let Some(world) = w.as_deref_mut() else { return };
                let Some(line) = super::thor_chat::emote_command(i, world.target.is_some(), self.chat.motion) else {
                    return;
                };
                self.run_emote(world, &line);
            }
            Kind::EmoteMotion => {
                self.chat.toggle_motion();
                self.hits_stale = true;
            }
            Kind::EmoteGrid => {}
            Kind::Filter(i) => self.filters ^= 1 << i,
            Kind::MapTools => {
                self.hits_stale = true;
                self.pins_open = false;
                self.commit_pin_name();
                self.map_tools = true;
            }
            Kind::MapToolsClose => {
                self.map_tools = false;
                self.hits_stale = true;
            }
            Kind::MapToolsGrab => {}
            Kind::MapNames => {
                self.show_names = !self.show_names;
                self.names_tapped = true;
            }
            Kind::MapPins => {
                // The list opens as before. The sheet closes first, so the map takes the list.
                self.map_tools = false;
                self.pins_open = !self.pins_open;
                if !self.pins_open {
                    self.commit_pin_name();
                }
                self.hits_stale = true;
            }
            Kind::MapDraw => {
                if self.draw_on {
                    self.finish_stroke();
                }
                self.draw_on = !self.draw_on;
                if self.draw_on {
                    self.map_tools = false;
                }
                self.hits_stale = true;
            }
            Kind::MapClear => {
                self.finish_stroke();
                self.strokes.clear();
                self.store_marks();
            }
            Kind::MapPin(i, 0) => {
                self.commit_pin_name();
                if let Some(p) = self.map_pins.get(i as usize) {
                    self.pin_name = p.name.clone();
                    self.pin_edit = Some(i);
                }
            }
            Kind::MapPin(i, 1) => {
                if let Some(p) = self.map_pins.get_mut(i as usize) {
                    p.colour = (p.colour as usize + 1) as u8 % super::thor_map::PALETTE.len() as u8;
                    self.store_marks();
                }
            }
            Kind::MapPin(i, 2) => {
                let i = i as usize;
                if i < self.map_pins.len() {
                    self.map_pins.remove(i);
                    if self.pin_edit == Some(i as u8) {
                        self.pin_edit = None;
                    } else if let Some(edit) = self.pin_edit
                        && edit as usize > i
                    {
                        self.pin_edit = Some(edit - 1);
                    }
                    self.store_marks();
                }
            }
            Kind::MapPin(_, _) | Kind::MapPinList => {}
            Kind::MapTrack(0) => self.arm_track(false),
            Kind::MapTrack(1) => self.arm_track(true),
            Kind::MapTrack(_) => self.stop_track(),
            Kind::MapSeen(i) => self.track_listed(i),
            Kind::MapHabitat => self.toggle_habitat(),
            Kind::MapGuide => self.arm_guide(),
            Kind::AutoScan => {
                let was_on = thor_logic::auto_scan_every(self.auto_scan).is_some();
                self.auto_scan = thor_logic::auto_scan_next(self.auto_scan);
                self.auto_scan_tapped = true;
                // Turning it on shows the warning; 15 s -> 20 s keeps it as it was; Off clears it.
                if self.auto_scan == 0 {
                    self.scan_note = None;
                } else if !was_on {
                    let ms = std::time::Duration::from_millis(thor_logic::AUTO_SCAN_WARNING_MS);
                    self.scan_note = Some(std::time::Instant::now() + ms);
                }
            }
            Kind::Swipe(i) => self.replace_swipe(w, i),
            Kind::Gm(id) => self.press_gm(w, id),
            Kind::GmRow(i) => {
                let _ = self.choose_pick(w, i as usize);
            }
            Kind::GmFallback => self.picker_fallback(),
            Kind::GmZone => self.open_zone_for_mobs(),
            Kind::GmBack => self.picker_back(),
            Kind::MenuPick(i) => {
                if let Some(world) = w.as_deref_mut() {
                    let n = world.gmtell.open.as_ref().map(|p| p.options.len()).unwrap_or(0);
                    if (i as usize) < n {
                        super::gmtell::choose(world, Some(i as usize));
                    }
                }
                self.clear_menu_touch();
            }
            Kind::MenuBack => {
                if let Some(world) = w.as_deref_mut() {
                    super::gmtell::choose(world, None);
                }
                self.clear_menu_touch();
            }
            Kind::Camp(id) => {
                #[cfg(feature = "dev-tools")]
                self.press_camp(w, id);
                #[cfg(not(feature = "dev-tools"))]
                let _ = (id, &mut w);
            }
            Kind::Spot(i, action) => {
                #[cfg(feature = "dev-tools")]
                self.press_spot(w, i, action);
                #[cfg(not(feature = "dev-tools"))]
                let _ = (i, action, &mut w);
            }
            Kind::Pick(i) => self.pick_name(i),
            Kind::ChipEdit | Kind::ChipPinToggle | Kind::ChipDismiss | Kind::ChipUndoPin => {}
            Kind::GuideStar(id) => match self.warp_group {
                1 => self.toggle_guide(id),
                0 => self.toggle_home(id),
                _ => {}
            },
            Kind::GuideGo(id) => {
                if let Some(world) = w.as_deref_mut() {
                    match self.warp_group {
                        1 => {
                            let _ = super::event::choose_guide(world, id);
                        }
                        0 => {
                            let _ = super::event::choose_home(world, id);
                        }
                        _ => {}
                    }
                }
            }
            Kind::WarpGroup(id) => {
                let id = warp_group_id(id);
                if self.warp_group != id {
                    self.warp_group = id;
                    self.warp_group_tapped = true;
                    self.scroll = 0.0;
                    self.guide_key = 0;
                    self.guide_btns.clear();
                    if matches!(self.focus, Some(super::thor_focus::Wid::Guide(_, _))) {
                        self.focus = None;
                    }
                    self.hits_stale = true;
                }
            }
            Kind::ListSec(i) => {
                let i = progress_section(i);
                if self.list_sec != i {
                    self.list_sec = i;
                    self.quest_open = None;
                    self.quest_open_pin = None;
                    self.scroll = 0.0;
                    self.hits_stale = true;
                    // The guide stars stay until the next paint. A checklist tap must not hit them.
                    self.guide_btns.clear();
                    self.quest_btns.clear();
                }
            }
            Kind::ListShow(i) => {
                let missing = i != 0;
                if self.list_missing != missing {
                    self.list_missing = missing;
                    self.scroll = 0.0;
                    self.hits_stale = true;
                }
            }
            Kind::QuestOpen(i) => {
                self.quest_open = Some(i);
                self.quest_open_pin =
                    super::thor_quests::book().and_then(|book| super::thor_quests::identity(&book, i));
                self.scroll = 0.0;
                self.hits_stale = true;
            }
            Kind::QuestGuide(i) => self.aim_quest(w.as_deref(), i),
            Kind::QuestBar(i) => self.quest_bar_press(i),
            Kind::Pool(i) => {
                if let Some(world) = w.as_deref() {
                    if let Some(slot) = world.treasure.get(i as usize) {
                        if slot.state == 2 && slot.item != 0 {
                            self.pool_at = Some(PoolPick { slot: i, item: slot.item, start: slot.start });
                            self.help = Some((slot.item, 255, 255, false));
                            self.help_page = 0;
                            // The card is not in this frame's hits. The next tap reads the layout, including a tap outside it.
                            self.hits_stale = true;
                        }
                    }
                }
            }
            Kind::Lot(i) => self.lot_press(w.as_deref_mut(), i),
            Kind::Bubble(i) => self.bubble_press(w, i == 1),
            Kind::RowBubble(slot, which) => self.row_bubble_press(w, slot, which == 1),
            Kind::BubbleOpen => self.change_tab(super::thor_logic::TREASURE_TAB, w),
            Kind::Rule(i) => self.rule_press(w.as_deref_mut(), i),
            Kind::LootRules => {
                self.rules_open = true;
                self.help = None;
                self.scroll = 0.0;
                self.pool_rows.clear();
                self.rule_rows.clear();
                self.hits_stale = true;
            }
            Kind::RulesBack => self.close_rules(),
            Kind::BeastRow(i) => {
                if let Some(row) = self.beast_rows.get(i as usize)
                    && !row.unseen
                {
                    self.beast_card = Some(BeastPick { zone: row.zone, name: row.name.clone() });
                    self.beast_from = Some(BeastPick { zone: row.zone, name: row.name.clone() });
                    self.beast_scroll = 0.0;
                    self.beast_lines = 8;
                    // The card is not in this frame's hits. The next tap reads the layout, including a tap outside it.
                    self.hits_stale = true;
                }
            }
            Kind::TargetCard => self.open_target_card(w),
            Kind::Beast(i) => {
                self.close_beast_card();
                self.beast_key = u64::MAX;
                self.scroll = 0.0;
                match i {
                    0 => {
                        self.beast_all = !self.beast_all;
                        self.beast_family = 0;
                        self.beast_family_name.clear();
                    }
                    1 => self.beast_family = self.beast_family.wrapping_add(1),
                    _ => self.beast_nm = !self.beast_nm,
                }
            }
            Kind::Cross(i) => {
                if self.cross_edit == 0 {
                    self.cross_slot = i;
                    self.cross_edit = 1;
                    self.clear_cross_held();
                    self.cross_pair = w.as_deref().and_then(|world| {
                        world.stats.as_ref().and_then(|s| super::thor_cross::job_pair(s.main.0, s.sub.0))
                    });
                    self.cross_picks.clear();
                    self.cross_list_note = "";
                    self.scroll = 0.0;
                }
            }
            Kind::CrossBar(i) => self.cross_bar(w.as_deref_mut(), i),
            Kind::CrossRow(i) => self.cross_pick(w.as_deref_mut(), i),
            Kind::CrossCover => {}
            Kind::JobChip(i) => {
                if self.tab == 1 {
                    self.gear_chip_tap(i);
                } else if self.tab == super::thor_logic::BLUE_TAB {
                    self.blue_chip_tap(i);
                } else if self.pets_chip != i {
                    self.pets_chip = i;
                    self.pets_chip_tapped = true;
                    self.scroll = 0.0;
                    self.hits_stale = true;
                    self.pet_rows.clear();
                    self.pet_cmd_n = 0;
                    self.pet_job_n = 0;
                }
            }
            Kind::JobRow(i) => {
                if self.tab == 1 {
                    self.open_upgrade(i);
                } else if self.tab == super::thor_logic::BLUE_TAB {
                    self.blue_open(i);
                } else {
                    self.pet_run(w, i, false);
                }
            }
            Kind::TimeGroup(id) => {
                let id = super::thor_time::normalize_group(id);
                if self.time_group != id {
                    self.time_group = id;
                    self.time_group_tapped = true;
                    self.scroll = 0.0;
                    self.hits_stale = true;
                }
            }
            Kind::List | Kind::Zoom(_) | Kind::Status | Kind::Levels | Kind::MapPinDone => {}
        }
    }

    fn note_swipe(&mut self, on: bool) {
        if self.swipe == on {
            return;
        }
        self.swipe = on;
        if !on {
            self.swiping = false;
            self.clear_trail();
            self.swipe_alts.clear();
            self.swipe_word.clear();
            self.swipe_hold.clear();
        }
    }

    fn arm_swipe(&mut self, p: [f32; 2], now: std::time::Instant) {
        self.swiping = false;
        self.clear_trail();
        // A keyboard that scrolls keeps the drag for scrolling: no swipe there.
        if !self.swipe || self.sym || self.keys_overflow {
            return;
        }
        let Some(Kind::Char(ch)) = self.press else { return };
        if !ch.is_ascii_alphabetic() {
            return;
        }
        self.swiping = true;
        self.trail = vec![p];
        self.trail_at = vec![now];
        self.swipe_path = vec![p];
        self.under = self.press;
    }

    fn clear_swipe_offer(&mut self) {
        self.swipe_alts.clear();
        self.swipe_word.clear();
    }

    /// The game is sending the line. Chips and a swipe still waiting would show up on the next line.
    pub(super) fn drop_swipe_for_send(&mut self) {
        self.clear_swipe_offer();
        self.swipe_hold.clear();
    }

    /// Game Enter is sending the chat line. Search and a tell name are not that send, so they keep the swipe.
    pub(super) fn drop_swipe_for_game_enter(&mut self) {
        if self.tell.is_none() && !self.typing_search() {
            self.drop_swipe_for_send();
        }
    }

    /// The line context went away (another tab, a chip, search). A parked swipe must not land later.
    fn discard_swipe(&mut self) {
        self.clear_swipe_offer();
        self.swipe_hold.clear();
    }

    /// True when the drag was a swipe, so the key under the finger must not also type.
    fn finish_swipe(&mut self, up: bool, moved: bool, w: Option<&mut super::World>) -> bool {
        if !self.swiping || !up {
            return false;
        }
        self.swiping = false;
        self.under = None;
        // The drawn line is only the last 600 ms. The word is the whole stroke.
        let drawn = std::mem::take(&mut self.trail);
        self.trail_at.clear();
        let path = if self.swipe_path.len() >= 2 {
            std::mem::take(&mut self.swipe_path)
        } else {
            self.swipe_path.clear();
            drawn
        };
        let long = moved && path.len() >= 2 && path_len(&path) >= self.swipe_key.max(8.0) * 0.40;
        if !long {
            return false;
        }
        let mapped = super::swipe::from_layout(&path, self.swipe_q, self.swipe_p, self.swipe_a);
        let words = if mapped.is_empty() { Vec::new() } else { super::swipe::decode(&mapped) };
        if words.is_empty() {
            // A drag, not a tap. The finger left the first letter, so that letter is not typed.
            return true;
        }
        self.insert_swipe(w, words);
        true
    }

    fn insert_swipe(&mut self, w: Option<&mut super::World>, words: Vec<String>) {
        if self.ask.is_some() {
            self.discard_swipe();
            return;
        }
        if words.is_empty() {
            return;
        }
        self.place_swipe(w, words);
    }

    fn clear_trail(&mut self) {
        self.trail.clear();
        self.trail_at.clear();
        self.swipe_path.clear();
        self.under = None;
    }

    /// Drops points older than 600 ms. The point under the finger stays, and stays visible.
    fn retain_trail(&mut self, now: std::time::Instant) {
        const KEEP: std::time::Duration = std::time::Duration::from_millis(600);
        if self.trail_at.len() != self.trail.len() {
            self.trail_at = vec![now; self.trail.len()];
        }
        let mut i = 0;
        while i + 1 < self.trail.len() {
            if now.saturating_duration_since(self.trail_at[i]) > KEEP {
                self.trail.remove(i);
                self.trail_at.remove(i);
            } else {
                i += 1;
            }
        }
        // A resting finger adds no point. The one under it must not fade off the keys.
        if let Some(t) = self.trail_at.last_mut() {
            *t = now;
        }
        if self.trail.is_empty()
            && let Some(p) = self.swipe_path.last().copied()
        {
            self.trail.push(p);
            self.trail_at.push(now);
        }
    }

    fn push_trail_point(&mut self, p: [f32; 2], now: std::time::Instant) {
        self.retain_trail(now);
        // An empty drawn line compares as if there were no previous point, so a still finger puts the dot back.
        let last = if self.trail.is_empty() { None } else { self.trail.last().copied() };
        let far = last.is_none_or(|q| (q[0] - p[0]).abs() > 0.2 || (q[1] - p[1]).abs() > 0.2);
        if !far {
            return;
        }
        // Keep the start of the stroke. A very long swipe thins the middle, not the first point.
        if self.swipe_path.len() >= 1024 {
            self.swipe_path.remove(self.swipe_path.len() / 2);
        }
        self.swipe_path.push(p);
        self.trail.push(p);
        self.trail_at.push(now);
    }

    fn place_swipe(&mut self, w: Option<&mut super::World>, words: Vec<String>) {
        let Some(best) = words.first().cloned() else { return };
        let shown = self.case_word(&best);
        self.swipe_alts = words.into_iter().skip(1).take(3).map(|s| self.case_word(&s)).collect();
        if self.tell.is_some() {
            // The name is one token. "Bo" and a swipe of "bob" is "bob", never "Bobob" or "hibob".
            let name: String = shown.chars().take(20).collect();
            self.swipe_word = name.clone();
            if let Some(t) = self.tell.as_mut() {
                *t = name;
            }
        } else {
            let text = self.spaced_word(&shown, w.as_deref());
            self.swipe_word = text.clone();
            self.push_text(w, &text);
        }
        if self.shift {
            self.shift = false;
        }
    }

    fn replace_swipe(&mut self, w: Option<&mut super::World>, i: u8) {
        self.apply_swipe_alt(w, i);
    }

    fn apply_swipe_alt(&mut self, w: Option<&mut super::World>, i: u8) {
        let Some(alt) = self.swipe_alts.get(i as usize).cloned() else { return };
        let old = self.swipe_word.clone();
        if old.is_empty() {
            return;
        }
        // Keep the spaces the swipe put around the word, or the new word glues to the text before it.
        let lead = if old.starts_with(' ') { " " } else { "" };
        let trail = if old.ends_with(' ') { " " } else { "" };
        let replacement = format!("{lead}{alt}{trail}");
        if !self.swap_swipe_text(w, &old, &replacement) {
            return;
        }
        self.swipe_word = replacement;
        if let Some(slot) = self.swipe_alts.get_mut(i as usize) {
            *slot = old.trim().to_string();
        }
    }

    fn swap_swipe_text(&mut self, w: Option<&mut super::World>, old: &str, replacement: &str) -> bool {
        if self.typing_search() {
            if let Some(head) = self.search.strip_suffix(old) {
                self.search = format!("{head}{replacement}");
                return true;
            }
            return false;
        }
        if self.finding() {
            if let Some(head) = self.chat.query.strip_suffix(old) {
                self.chat.query = format!("{head}{replacement}");
                return true;
            }
            return false;
        }
        if let Some(t) = self.tell.as_mut()
            && let Some(head) = t.strip_suffix(old)
        {
            *t = format!("{head}{replacement}");
            return true;
        }
        let Some(world) = w else { return false };
        if let Some(head) = world.chat_input.strip_suffix(old) {
            world.chat_input = format!("{head}{replacement}");
            world.typing = true;
            return true;
        }
        if let Some(egui::Event::Text(t)) =
            world.swkbd_out.iter_mut().rev().find(|ev| matches!(ev, egui::Event::Text(_)))
            && t == old
        {
            *t = replacement.to_string();
            return true;
        }
        false
    }

    fn case_word(&self, word: &str) -> String {
        if self.caps {
            word.to_ascii_uppercase()
        } else if self.shift {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        } else {
            word.to_string()
        }
    }

    fn spaced_word(&self, word: &str, w: Option<&super::World>) -> String {
        // A tell name is one token. A trailing space would count against the 20-character cap
        // and would be sent as a second space before the message.
        if self.tell.is_some() {
            return word.to_string();
        }
        let ends = if self.typing_search() {
            self.search.ends_with(' ')
        } else if let Some(t) = self.tell.as_deref() {
            t.ends_with(' ')
        } else {
            w.map(|world| preview_body(&world.chat_input).ends_with(' ')).unwrap_or(false)
        };
        // Every swipe ends with a space, so the next one does not glue on. A line that already has
        // text and no space gets one in front as well (`hi` then a swipe is `hi cure `).
        let nonempty = if self.typing_search() {
            !self.search.is_empty()
        } else if let Some(t) = self.tell.as_deref() {
            !t.is_empty()
        } else {
            w.is_some_and(|world| !preview_body(&world.chat_input).is_empty())
        };
        let lead = if nonempty && !ends { " " } else { "" };
        format!("{lead}{word} ")
    }

    fn push_text(&mut self, w: Option<&mut super::World>, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.typing_search() {
            for ch in text.chars() {
                if self.search.chars().count() >= 48 {
                    break;
                }
                self.search.push(ch);
            }
            return;
        }
        if self.finding() {
            for ch in text.chars() {
                if self.chat.query.chars().count() >= 48 {
                    break;
                }
                self.chat.query.push(ch);
            }
            return;
        }
        if self.tell.is_some() {
            if let Some(t) = self.tell.as_mut() {
                for ch in text.chars() {
                    if t.chars().count() >= 20 {
                        break;
                    }
                    t.push(ch);
                }
            }
            return;
        }
        let Some(world) = w else { return };
        world.typing = true;
        world.swkbd_out.push(egui::Event::Text(text.to_string()));
    }

    fn note_swipe_anchors(&mut self, placed: &thor_logic::KeysLayout) {
        // `keys` are unscrolled. The trail is where the keys are drawn, shifted up by the scroll.
        let scroll = self.key_scroll.clamp(0.0, placed.max_scroll);
        let center = |ch: char| {
            placed
                .keys
                .iter()
                .find(|(id, _)| *id == thor_logic::KeyId::Char(ch))
                .map(|(_, r)| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5 - scroll])
        };
        if let (Some(q), Some(p), Some(a)) = (center('q'), center('p'), center('a')) {
            self.swipe_q = q;
            self.swipe_p = p;
            self.swipe_a = a;
        }
        if placed.key > 1.0 {
            self.swipe_key = placed.key;
        }
    }

    fn typing_search(&self) -> bool {
        self.tab == 5 && self.search_on
    }

    fn finding(&self) -> bool {
        self.tab == super::thor_logic::CHAT_TAB && self.chat.find
    }

    fn chat_pick(&mut self, i: u16, w: Option<&mut super::World>, span: &mut f32) {
        let idx = i as usize;
        let reply = self.chat.row(idx).and_then(|r| r.reply.clone());
        if self.chat.cursor == Some(idx) && self.chat.offer {
            if let Some(reply) = reply {
                self.do_reply(w, span, reply);
            }
            return;
        }
        self.chat.cursor = Some(idx);
        // Leave follow alone. The picked row stays the reply target through `sync`, and the
        // log keeps tracking the bottom until that row would leave the window.
        self.chat.offer = reply.is_some();
        self.focus = Some(super::thor_focus::Wid::ChatLine(i));
    }

    /// `/tell Name` plus the line being typed. Text left in the box after the line was closed is not part of it.
    fn tell_line(name: &str, typing: bool, input: &str) -> String {
        let body = if typing { super::strip_channel(input) } else { "" };
        if body.is_empty() { format!("/tell {name} ") } else { format!("/tell {name} {body}") }
    }

    fn do_reply(&mut self, mut w: Option<&mut super::World>, span: &mut f32, reply: super::thor_chat::Reply) {
        self.chat.offer = false;
        self.chat.find = false;
        self.act(Kind::Tab(4), w.as_deref_mut(), span);
        self.channel = super::thor_chat::keyboard_channel(&reply);
        self.sym = false;
        match reply {
            super::thor_chat::Reply::Tell(name) if name.is_empty() => {
                self.tell = Some(String::new());
                // Android keyboard: Tell asks for the name, as the Tell button does.
                self.ime_tell_to = None;
                self.ime_note = "";
            }
            super::thor_chat::Reply::Tell(name) => {
                self.tell = None;
                // Android keyboard: lines go to this sender, not a name kept from an earlier Tell.
                self.ime_tell_to = thor_logic::tell_name_ok(&name).then(|| name.clone());
                self.ime_note = "";
                if let Some(world) = w.as_deref_mut() {
                    world.chat_input = Self::tell_line(&name, world.typing, &world.chat_input);
                    world.chat_caret = None;
                    world.chat_anchor = None;
                    world.typing = true;
                }
            }
            other => {
                self.tell = None;
                if let Some(world) = w.as_deref_mut() {
                    super::chat_prefix(world, &super::thor_chat::keyboard_prefix(&other));
                }
            }
        }
    }

    /// A key or a space.
    fn type_user_char(&mut self, w: Option<&mut super::World>, ch: char) {
        if self.ask.is_some() {
            self.push_ask(ch);
            // One-shot Shift. Leaving it down would capitalise the rest of the name.
            self.shift = false;
            return;
        }
        self.type_char(w, ch);
    }

    fn type_char(&mut self, w: Option<&mut super::World>, ch: char) {
        // An edit is not the chip's Enter, even when the text is still that command.
        self.forget_bare();
        self.clear_swipe_offer();
        if self.ask.is_some() {
            self.push_ask(ch);
            return;
        }
        if self.typing_search() {
            if self.search.chars().count() < 48 {
                self.search.push(ch);
                self.shift = false;
            }
            return;
        }
        if self.finding() {
            if self.chat.query.chars().count() < 48 {
                self.chat.query.push(ch);
            }
            // Same as search and tell: Shift is for one letter.
            self.shift = false;
            return;
        }
        if self.tell.is_some() {
            let room = self.tell.as_ref().is_some_and(|t| t.chars().count() < 20);
            if room && let Some(t) = self.tell.as_mut() {
                t.push(ch);
            }
            if room {
                self.shift = false;
            }
            return;
        }
        let Some(world) = w else { return };
        world.typing = true;
        world.swkbd_out.push(egui::Event::Text(ch.to_string()));
        self.shift = false;
    }

    fn backspace(&mut self, w: Option<&mut super::World>) {
        if self.pin_edit.is_some() {
            self.pin_name.pop();
            return;
        }
        self.forget_bare();
        if self.ask.is_some() {
            self.ask_text.pop();
            self.clear_swipe_offer();
            return;
        }
        if self.typing_search() {
            self.search.pop();
            self.clear_swipe_offer();
            return;
        }
        if self.finding() {
            self.chat.query.pop();
            self.clear_swipe_offer();
            return;
        }
        if self.tell.is_some() {
            if let Some(t) = self.tell.as_mut() {
                t.pop();
            }
            self.clear_swipe_offer();
            return;
        }
        self.clear_swipe_offer();
        self.key(w, egui::Key::Backspace);
    }

    pub(super) fn note_screen(&mut self, up: bool) {
        self.companion_up = up;
    }

    fn enter(&mut self, mut w: Option<&mut super::World>) {
        if self.ask.is_some_and(super::thor_page::picker_ask) {
            // The keyboard is filtering the list. Enter does not take row 0, and it does not send.
            return;
        }
        if let Some(ask) = self.ask.take() {
            let text = std::mem::take(&mut self.ask_text);
            let done = super::thor_page::finish_ask(ask, &text);
            if let Some(zone) = done.mob_zone {
                self.mob_zone = zone;
                self.zone_for_mob = false;
                self.ask = Some(super::thor_page::Ask::Mobs { spawn: self.mob_spawn });
                self.scroll = 0.0;
                self.hits_stale = true;
                self.pick_rows.clear();
                return;
            }
            if let Some(name) = done.camp_name {
                self.camp_name = name;
            }
            if let Some(super::thor_page::Pending::Bring(ref n)) = done.pending {
                super::thor_page::remember_name(&mut self.gm_names, n);
                self.picked = n.clone();
            }
            if let Some(line) = done.line.clone() {
                self.note_sent_name(&line);
                self.send_lines(w.as_deref_mut(), &[line], done.listen);
            }
            self.put_pending(done.pending);
            if done.tab == self.ask_from {
                self.tab = done.tab;
            } else {
                // Another page than the prompt came from (a camp name asked on GM lands on Camps): a real tab
                // change, with its own scroll and the Camps refresh.
                self.change_tab(done.tab, w);
            }
            // A chip menu opened over the prompt must not leave hidden buttons on the GM/Camps page.
            self.close_chip_menu();
            // The page changes: later taps in this batch must not hit the keyboard's old keys.
            self.hits_stale = true;
            self.discard_swipe();
            return;
        }
        if self.finding() {
            self.chat.find = false;
            self.clear_swipe_offer();
            // The keyboard leaves the page: later taps in this batch must not hit its old keys.
            self.hits_stale = true;
            return;
        }
        if self.typing_search() {
            let q = self.search.trim().to_string();
            if !q.is_empty() {
                self.wiki_url = Some(thor_logic::search_url(&q));
            }
            self.search_on = false;
            self.hits_stale = true;
            self.clear_swipe_offer();
            return;
        }
        if let Some(name) = self.tell.take() {
            let name = name.trim().to_string();
            if let Some(world) = w
                && !name.is_empty()
            {
                world.chat_input = Self::tell_line(&name, world.typing, &world.chat_input);
                world.chat_caret = None;
                world.chat_anchor = None;
                world.typing = true;
            }
            self.clear_swipe_offer();
            return;
        }
        self.clear_swipe_offer();
        self.swipe_hold.clear();
        self.key(w, egui::Key::Enter);
    }

    fn key(&mut self, w: Option<&mut super::World>, key: egui::Key) {
        #[cfg(test)]
        {
            self.keys_sent = self.keys_sent.wrapping_add(1);
        }
        let Some(world) = w else { return };
        world.typing = true;
        let ev = |pressed| egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        world.swkbd_out.extend([ev(true), ev(false)]);
    }

    /// The Android text box on the Keyboard tab. `in_world`: there is a chat line to type into. Outside the game
    /// world the box is shown disabled and lines are refused (the text stays in it).
    pub fn take_ime(&self, screen: [u32; 2], layout: [u32; 2], menu: bool, in_world: bool) -> ImeCmd {
        // Hiding the box (setImeField show=false) only sets GONE. The EditText keeps its text.
        let show = self.tab == 4
            && self.android_kb
            && self.ask.is_none()
            && !(self.menu_open && menu)
            && self.help.is_none()
            && !self.cross_cover
            && self.ime_rect[3] >= 1.0;
        if !show {
            return ImeCmd::default();
        }
        let hint = if !in_world {
            "Chat opens in the game world"
        } else if self.ime_asks_name() {
            "Tell: name first (or name and message)"
        } else {
            "Type here"
        };
        ImeCmd { show, enabled: in_world, hint, rect: thor_logic::to_px(self.ime_rect, screen, layout) }
    }

    /// The Keyboard tab is showing the Android page (not Write, not a Help card over it).
    fn ime_page_up(&self) -> bool {
        self.tab == 4 && self.android_kb && self.ask.is_none() && self.help.is_none()
    }

    /// Android keyboard on the Tell channel with no name yet: the next line's first word is the name.
    fn ime_asks_name(&self) -> bool {
        self.channel == 5 && (self.tell.is_some() || self.ime_tell_to.is_none())
    }

    /// A line from Android's keyboard goes to the Tell channel (not a `/command`). Java does not join such a
    /// line with other text when it was refused and goes back into the box.
    pub(super) fn ime_tell_line(&self, text: &str) -> bool {
        self.channel == 5 && !text.trim_start().starts_with('/')
    }

    /// A line from Android's keyboard; `enter` then sends it through the companion's Enter. The selected
    /// channel applies to each line (a line starting with `/` is a command and goes as typed). On Tell, the
    /// line is the message; with no name yet, its first word is the name, and a line of just a name sets it.
    /// False: the line was not taken and stays in the box (no chat line, or a bad name). Nothing has changed then.
    pub(super) fn ime_input(&mut self, w: Option<&mut super::World>, text: &str, enter: bool) -> bool {
        // Touches in this batch may have left the Android page (Chat's Find, the wiki search, Help): the line
        // would land in that page's text. Refused, Java keeps it in the box.
        if !self.ime_page_up() {
            return false;
        }
        let Some(world) = w else { return false };
        // A tell buffer only belongs to Tell asking for a name. Left over from another channel, it would
        // swallow this line.
        if !self.ime_asks_name() {
            self.tell = None;
        }
        let (name, msg) = match self.ime_line(text) {
            // A blank line while the name is asked for: nothing to send, nothing lost.
            ImeLine::Blank => return true,
            ImeLine::BadName => {
                self.ime_note = "Name first: letters only, up to 15.";
                return false;
            }
            ImeLine::Send { name, msg } => (name, msg),
        };
        let just_name = name.is_some() && msg.trim().is_empty();
        // Taken. A leftover tell buffer is cleared: this line brought the name, or it is a command, which
        // goes to the chat line and not into the name (the name is still asked for after a command).
        self.tell = None;
        self.ime_note = "";
        self.ime_take_line(name);
        if just_name {
            // Just the name: the next line is the message.
            self.clear_swipe_offer();
            return true;
        }
        if !msg.is_empty() {
            self.clear_swipe_offer();
            self.ime_channel(world, msg.trim_start().starts_with('/'));
            self.push_text(Some(&mut *world), &msg);
        }
        if enter {
            self.enter(Some(world));
        }
        true
    }

    /// What a line from Android's keyboard is, before anything changes. A line starting with `/` is a command
    /// even while Tell asks for a name.
    fn ime_line(&self, text: &str) -> ImeLine {
        let command = text.trim_start().starts_with('/');
        if command || !self.ime_asks_name() {
            return ImeLine::Send { name: None, msg: text.to_string() };
        }
        let typed = self.tell.as_deref().map(str::trim).filter(|n| !n.is_empty());
        match thor_logic::ime_tell_split(typed, text) {
            None => ImeLine::Blank,
            Some((n, _)) if !thor_logic::tell_name_ok(&n) => ImeLine::BadName,
            Some((n, m)) => ImeLine::Send { name: Some(n), msg: m },
        }
    }

    /// A line was taken: the tell buffer is done with, and a name that came with the line is kept for the
    /// following ones.
    fn ime_take_line(&mut self, name: Option<String>) {
        self.tell = None;
        if let Some(n) = name {
            self.ime_tell_to = Some(n);
        }
    }

    /// Puts the selected channel in front of the line, as the companion's channel buttons do. A command line
    /// drops a channel-only prefix instead, so `/wave` is not sent as `/party /wave`.
    fn ime_channel(&self, world: &mut super::World, command: bool) {
        if command {
            if super::strip_channel(world.chat_input.trim_start()).trim().is_empty() {
                world.chat_input.clear();
                (world.chat_caret, world.chat_anchor) = (None, None);
            }
            return;
        }
        let input = if world.typing { world.chat_input.as_str() } else { "" };
        let Some(line) = self.ime_prefixed(input) else { return };
        world.chat_input = line;
        (world.chat_caret, world.chat_anchor) = (None, None);
        world.typing = true;
    }

    /// The chat line with the selected channel in front (as `chat_prefix` makes it), or None to leave `input`
    /// as it is. Shout also carries a Chat reply to a yell: a line already on `/yell` keeps it, or the prefix
    /// would stack (`/shout /yell hi`), since `/yell` is not a command `strip_channel` replaces.
    fn ime_prefixed(&self, input: &str) -> Option<String> {
        let prefix = thor_logic::ime_line_prefix(self.channel, self.ime_tell_to.as_deref())?;
        let line = input.trim_start();
        let head = line.split(' ').next().unwrap_or("");
        if self.channel == 4 && head.eq_ignore_ascii_case("/yell") {
            return None;
        }
        Some(format!("{prefix}{}", super::strip_channel(line)))
    }

    pub fn take_wiki(&mut self, screen: [u32; 2], layout: [u32; 2], menu: bool) -> WikiCmd {
        // The menu is only drawn in the menu fallback. A size change that drops the Menu button
        // must not leave the WebView hidden.
        if !menu {
            self.menu_open = false;
        }
        // A WebView under one unit tall is a stray strip over the keys: detach it instead.
        // A server menu is drawn in this body. The Wiki WebView would cover it, so the page stays hidden.
        let show = self.tab == 5
            && !(self.menu_open && menu)
            && self.help.is_none()
            && !self.server_menu
            && !self.cross_cover
            && self.web[3] >= 1.0;
        let url = self.wiki_url.take().unwrap_or_default();
        let cmd = WikiCmd {
            show,
            url,
            back: self.wiki_back,
            forward: self.wiki_fwd,
            home: self.wiki_home,
            rect: if show { thor_logic::to_px(self.web, screen, layout) } else { [0; 4] },
        };
        self.wiki_back = false;
        self.wiki_fwd = false;
        self.wiki_home = false;
        cmd
    }

    pub fn draw(
        &mut self,
        w: Option<&super::World>,
        gu: &mut GameUi,
        layout: &thor_logic::ScreenLayout,
        _screen: [u32; 2],
        span: f32,
        map: Option<MapIn<'_>>,
        set_name: Option<&str>,
        external: bool,
    ) {
        self.wiki_external = external;
        self.note_server_menu(w);
        self.hits.clear();
        self.hits_stale = false;
        let enabled = self.loot_bubbles;
        self.note_loot_card(enabled, w);
        self.note_target(self.target_on, w, std::time::Instant::now());
        self.chip_paint.clear();
        self.keys_overflow = false;
        self.row_h = layout.target;
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        self.layout_size = [lw, lh];
        if self.chip_action.is_some() {
            self.layout_chip_buttons();
        }
        gu.plain_frame(0.0, 0.0, lw, lh);
        // Scrolling lists use the full panel and pad the scroll. A page with a fixed bottom
        // control lays that control out above the bar, and grows when the bar is shrunk.
        let bar = self.current_nav(layout);
        let page = self.view_for(layout);
        self.nav_clear =
            thor_logic::scroll_pad(self.tab, bar.occlude + self.loot_extra(layout) + self.target_extra(layout));
        let page = &page;
        match self.tab {
            0 => self.map_page(gu, w, layout, span, map),
            1 => self.gear_page(gu, w, layout, page, set_name),
            2 => self.party_page(gu, w, page.body),
            3 => self.items_page(gu, w, page),
            4 => self.keyboard_page(gu, w, page),
            5 => self.wiki_page(gu, w, page, external),
            super::thor_logic::CHAT_TAB => self.chat_page(gu, w, page),
            super::thor_logic::GM_TAB => self.gm_page(gu, w, page),
            super::thor_logic::CAMPS_TAB => {
                #[cfg(feature = "dev-tools")]
                self.camps_page(gu, w, page);
            }
            super::thor_logic::TIME_TAB => self.time_page(gu, w, page),
            super::thor_logic::PROGRESS_TAB => self.progress_page(gu, w, page),
            super::thor_logic::TREASURE_TAB => self.treasure_page(gu, w, page),
            super::thor_logic::BESTIARY_TAB => self.bestiary_page(gu, w, page),
            super::thor_logic::CROSSBAR_TAB => self.cross_page(gu, w, page),
            super::thor_logic::PETS_TAB => self.pets_page(gu, w, page),
            super::thor_logic::BLUE_TAB => self.blue_page(gu, w, page),
            super::thor_logic::FISHING_TAB => {
                let body = page.body;
                gu.companion_text(
                    "Coming in a later build",
                    body[0] + body[2] / 2.0,
                    body[1] + layout.target,
                    1,
                    WHITE,
                );
            }
            _ => {
                let body = page.body;
                gu.companion_text("coming soon", body[0] + body[2] / 2.0, body[1] + layout.target, 1, WHITE);
            }
        }
        if !layout.menu {
            self.menu_open = false;
        }
        // After the page, before a modal. The help scrim and the loot card are painted later, so they win a shared point.
        self.paint_target_card(gu, w, layout);
        let help_layout = thor_logic::help_page(layout, bar.occlude);
        self.help_window(gu, w, &help_layout);
        // After the page, before the bar, so a bubble wins over the page and the pill stays on top.
        self.paint_loot_card(gu, w, layout);
        if self.nav_sheet {
            self.draw_sheet(gu, layout);
        } else {
            self.draw_bar(gu, &bar);
        }
        if self.companion_up {
            self.paint_gm_menu(gu, w, layout);
        }
        if self.hand {
            self.draw_hand(gu, layout);
        }
        self.draw_cross_live(gu, w, layout, bar.occlude);
        // The list just painted is this frame. A cover noted above must not throw it away.
        self.hits_stale = false;
    }

    /// The held layer, over every tab except Crossbar (that tab already highlights it). A tap on the
    /// card is swallowed; a tap outside it still reaches the page and the bar. It is gone on the frame
    /// the triggers come up.
    fn draw_cross_live(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        pad: f32,
    ) {
        self.cross_cover = false;
        self.cross_cover_rect = None;
        if self.tab == super::thor_logic::CROSSBAR_TAB {
            return;
        }
        let Some(side) = self.cross_held else { return };
        let Some(world) = w else { return };
        if !self.cross_live_ready(world) {
            return;
        }
        let live = super::thor_cross::live_layer(layout.body, pad, side as u8);
        self.cross_cover = true;
        self.cross_cover_rect = Some(live.backing);
        self.hits.push((live.backing, Kind::CrossCover));
        let b = live.backing;
        draw_ffxi_window(gu, b);
        let name = super::thor_cross::SIDE_NAME[side as usize];
        gu.companion_text(name, live.title_at[0], live.title_at[1], 0, WHITE);
        for cell in &live.cells {
            self.paint_cross_cell(gu, w, cell, Some(side), false);
        }
    }

    fn focus_in(&self) -> super::thor_focus::FocusIn {
        super::thor_focus::FocusIn {
            tab: self.tab,
            menu_open: self.menu_open,
            help: self.help.is_some() || self.gear.is_some(),
            help_rows: self.help_rows.max(1),
            help_pages: self.help_pages,
            search: self.search_on,
            android: self.android_kb && self.ask.is_none(),
            sym: self.sym,
            external: self.wiki_external,
            bags: self.bag_n.max(1),
            party: self.party_n,
            items: self.list_len,
            chips: self.pins.len() + self.recent.len(),
            names: self.gm_names.len().min(6),
            quests: self.links.len(),
            swipes: if self.swipe && !self.sym { self.swipe_alts.len().min(3) } else { 0 },
            menu_scroll: self.menu_scroll,
            gear_scroll: self.gear_scroll,
            bag_scroll: self.bag_scroll,
            key_scroll: self.key_scroll,
            party_scroll: self.party_scroll,
            list_scroll: self.scroll,
            chat_lines: self.chat.window().1 as u16,
            chat_line0: self.chat.window().0.min(u16::MAX as usize) as u16,
            chat_reply: self.chat.offer && self.chat.selected().is_some_and(|r| r.reply.is_some()),
            chat_jump: self.chat.follow.fresh > 0,
            chat_find: self.chat.find,
            chat_tab_scroll: self.chat.tab_scroll,
            chat_channel: self.chat.tab,
            chat_emote_scroll: self.chat.emote_scroll,
            chat_clear: self.chat.clear_rows().min(u16::MAX as usize) as u16,
            camp_note_row: self.camp_note_row,
            gm_tab: self.gm_tab,
            time_tab: self.time_tab,
            progress_tab: self.progress_tab,
            treasure_tab: self.treasure_tab,
            rules_open: self.rules_open,
            loot_card: self.loot_reserve,
            loot_drawn: self.loot_show,
            target_pad: 0.0,
            chat_stop: -1.0,
            bestiary_tab: self.bestiary_tab,
            beast_card: self.beast_card.is_some(),
            beast_lines: self.beast_lines.max(1),
            beast_n: self.beast_rows.len(),
            beast_note: !self.beast_note.is_empty(),
            picker: self.picker_open(),
            picker_zone: self.show_zone_button(),
            picker_rows: if self.picker_open() { self.pick_rows.len() } else { 0 },
            prompt: if self.server_menu { self.gm_menu_n } else { 0 },
            prompt_scroll: self.gm_menu_scroll,
            nav_pins: self.nav_pins,
            pets_tab: self.pets_on,
            blue_tab: self.blue_on,
            fishing_tab: self.fishing_on,
            pets_chip: if self.tab == super::thor_logic::BLUE_TAB { self.blue_chip } else { self.pets_chip },
            job_chips: if self.tab == super::thor_logic::BLUE_TAB && self.blue_card.is_none() {
                super::thor_blue::CHIP_N as usize
            } else {
                0
            },
            job_cmd: self.pet_cmd_n,
            job_rows: if self.tab == super::thor_logic::BLUE_TAB {
                if self.blue_card.is_some() { 0 } else { self.blue_row_n }
            } else {
                self.pet_job_n
            },
            blue_card: self.blue_card.is_some(),
            blue_lines: self.blue_lines.max(1),
            gear_view: super::thor_upgrades::view_id(self.gear_view),
            upgrade_card: self.upgrade_card.is_some(),
            upgrade_lines: self.upgrade_lines.max(1),
            upgrade_list: self.upgrade_list,
            gear_stop: -1.0,
            nav_n: self.nav_n,
            nav_shrunk: self.nav_shrunk,
            nav_sheet: self.nav_sheet,
            map_tools: self.map_tools,
            draw_on: self.draw_on,
        }
    }

    /// Config `thor_gm_tab`. Turning it off while that page or one of its pickers is showing goes back to the map.
    fn note_gm_tab(&mut self, on: bool) {
        if self.gm_tab == on {
            return;
        }
        self.gm_tab = on;
        self.hits_stale = true;
        if on {
            return;
        }
        if self.ask.is_some() && self.ask_from == super::thor_logic::GM_TAB {
            self.close_picker();
            self.ask_from = 0;
            return;
        }
        if self.tab == super::thor_logic::GM_TAB {
            self.tab = 0;
            self.scroll = 0.0;
        }
    }

    pub(super) fn shown(&self) -> thor_logic::Shown {
        thor_logic::Shown {
            gm: self.gm_tab,
            time: self.time_tab,
            progress: self.progress_tab,
            treasure: self.treasure_tab,
            bestiary: self.bestiary_tab,
            pets: self.pets_on,
            blue: self.blue_on,
            fishing: self.fishing_on,
        }
    }

    /// Config `thor_time_tab`. Turning it off while that page is showing goes back to the map.
    fn note_time_tab(&mut self, on: bool) {
        if self.time_tab == on {
            return;
        }
        self.time_tab = on;
        self.hits_stale = true;
        if !on && self.tab == super::thor_logic::TIME_TAB {
            self.tab = 0;
            self.scroll = 0.0;
        }
    }

    /// Config `thor_progress_tab`. Turning it off while that page is showing goes back to the map.
    fn note_progress_tab(&mut self, on: bool) {
        if self.progress_tab == on {
            return;
        }
        self.progress_tab = on;
        self.hits_stale = true;
        if !on && self.tab == super::thor_logic::PROGRESS_TAB {
            self.tab = 0;
            self.scroll = 0.0;
        }
    }

    /// Config `thor_treasure_tab`. Turning it off while that page is showing goes back to the map.
    fn note_treasure_tab(&mut self, on: bool) {
        if self.treasure_tab == on {
            return;
        }
        self.treasure_tab = on;
        self.hits_stale = true;
        if !on && self.tab == super::thor_logic::TREASURE_TAB {
            self.tab = 0;
            self.scroll = 0.0;
            self.rules_open = false;
        }
    }

    /// Config `thor_bestiary_tab`. Turning it off while that page is showing goes back to the map
    /// and closes a detail card, so the card cannot block Treasure or swallow Back from the map.
    fn note_bestiary_tab(&mut self, on: bool) {
        if self.bestiary_tab == on {
            return;
        }
        self.bestiary_tab = on;
        self.hits_stale = true;
        if !on && self.tab == super::thor_logic::BESTIARY_TAB {
            self.tab = 0;
            self.scroll = 0.0;
            self.beast_card = None;
            self.beast_scroll = 0.0;
            self.beast_from = None;
        }
    }

    /// Pets appears on SMN, BST and PUP. Blue Magic appears on BLU. Fishing stays out until that
    /// page is drawn. Leaving a job, or turning the setting off, returns to the map.
    pub(super) fn note_job_tabs(&mut self, cfg: &crate::config::Config, w: Option<&super::World>) {
        let (main, sub) = w.and_then(|w| w.stats.as_ref()).map(|s| (s.main.0, s.sub.0)).unwrap_or((0, 0));
        self.note_pet_jobs(cfg, main, sub);
    }

    fn note_pet_jobs(&mut self, cfg: &crate::config::Config, main: u8, sub: u8) {
        if !self.pets_chip_tapped {
            self.pets_chip = super::thor_pets::chip_id(cfg.thor_pets_chip);
        }
        if !self.blue_chip_tapped {
            self.blue_chip = super::thor_blue::chip_id(cfg.thor_blue_chip);
        }
        if !self.blue_family_tapped {
            self.blue_family = cfg.thor_blue_family;
        }
        if !self.gear_view_tapped {
            self.gear_view = super::thor_upgrades::view_id(cfg.thor_gear_view);
        }
        self.blue_notice = cfg.thor_blue_notice;
        let pets = cfg.thor_pets_tab && super::thor_pets::pet_job(main, sub);
        let blue = cfg.thor_blue_tab && super::thor_pets::blue_job(main, sub);
        // Fishing is saved. Its page is not drawn yet, so the tab stays hidden.
        let _fish = cfg.thor_fishing_tab && super::thor_pets::fishing_applies();
        if self.pets_on == pets && self.blue_on == blue && !self.fishing_on {
            return;
        }
        let left_pets = self.tab == super::thor_logic::PETS_TAB && !pets;
        let left_blue = self.tab == super::thor_logic::BLUE_TAB && !blue;
        let left_fish = self.tab == super::thor_logic::FISHING_TAB;
        self.pets_on = pets;
        self.blue_on = blue;
        self.fishing_on = false;
        self.hits_stale = true;
        // The ask and the rename pad go with the panel. The queue stays until the tick, so a job
        // change can still say why it stopped, and that tick sends nothing once the panel is off.
        if !pets {
            self.pup_ask = None;
            self.close_pup_pad();
        }
        if !blue {
            self.blue_card = None;
        }
        if left_pets || left_blue || left_fish {
            self.tab = 0;
            self.scroll = 0.0;
            self.press = None;
        }
        if left_pets {
            self.pet_rows.clear();
            self.pet_cmd_n = 0;
            self.pet_job_n = 0;
        }
        if left_blue {
            self.blue_ids.clear();
            self.blue_row_n = 0;
        }
    }

    /// Lot, Pass, Lot all, or Pass all. Each send is the treasure window's own packet, and only for a
    /// slot still in the pool that we have not already answered.
    fn lot_press(&mut self, w: Option<&mut super::World>, which: u8) {
        let Some(world) = w else { return };
        if which == 2 && super::treasure::bag_full(world) {
            super::textcmd::refuse(world, 0x7d);
            return;
        }
        let rows: Vec<super::thor_loot::PoolSlot> =
            world.treasure.iter().enumerate().map(|(i, s)| super::thor_loot::PoolSlot::from_slot(i as u8, s)).collect();
        let ids: Vec<u8> = match which {
            0 | 1 => {
                let Some(pick) = self.pool_at else { return };
                let still = super::thor_loot::same_waiting(&rows, pick.slot, pick.item, pick.start);
                if !still {
                    self.pool_at = None;
                    return;
                }
                vec![pick.slot]
            }
            2 | 3 => super::thor_loot::targets(&rows),
            _ => return,
        };
        for index in ids {
            let Some(slot) = world.treasure.get(index as usize) else { continue };
            if let Some(pick) = self.pool_at.filter(|_| which < 2) {
                if slot.item != pick.item || slot.start != pick.start {
                    self.pool_at = None;
                    continue;
                }
            }
            let item = slot.item;
            if which == 1 || which == 3 {
                super::treasure::pass(world, index);
            } else {
                super::treasure::cast_lot(world, index, item);
            }
        }
    }

    /// Lot or Pass on the floating card, for the item that card drew. A second press does nothing
    /// until the card is drawn again. The Treasure tab's selection is put back afterwards, including
    /// when the lot is refused.
    fn bubble_press(&mut self, w: Option<&mut super::World>, pass: bool) {
        let Some(pick) = self.loot_painted else { return };
        let owned = w.as_deref().map(pool_slots);
        let hit = super::thor_loot::press_painted(
            &mut self.loot_held,
            pick.slot,
            pick.item,
            pick.start,
            owned.as_deref().unwrap_or(&[]),
        );
        let kept = self.pool_at;
        self.pool_at = Some(pick);
        if hit.is_some() {
            // lot_press checks the slot again, then sends the treasure window's packet.
            self.lot_press(w, if pass { 1 } else { 0 });
        }
        self.pool_at = kept;
        // The pool's acted flags may have changed. The paint reads them again.
        self.loot_snap_ok = false;
    }

    /// Lot or Pass on one treasure row, for the item that row drew. A second press does nothing
    /// until the row is drawn again. The row's selection is put back afterwards.
    fn row_bubble_press(&mut self, w: Option<&mut super::World>, slot: u8, pass: bool) {
        let owned = w.as_deref().map(pool_slots).unwrap_or_default();
        self.row_bubble_on(slot, pass, &owned, w);
    }

    /// True when this lift would send Lot or Pass. False when the press is spent, or the pool no
    /// longer holds the item the row drew.
    fn row_bubble_on(
        &mut self,
        slot: u8,
        pass: bool,
        slots: &[super::thor_loot::PoolSlot],
        w: Option<&mut super::World>,
    ) -> bool {
        let i = slot as usize;
        if i >= self.row_paint.len() {
            return false;
        }
        let Some(pick) = self.row_paint[i] else { return false };
        if pick.slot != slot {
            return false;
        }
        let hit = super::thor_loot::press_painted(&mut self.row_held[i], pick.slot, pick.item, pick.start, slots);
        let kept = self.pool_at;
        self.pool_at = Some(pick);
        let send = hit.is_some();
        if send {
            self.lot_press(w, if pass { 1 } else { 0 });
        }
        self.pool_at = kept;
        self.loot_snap_ok = false;
        send
    }

    /// The card's hash bits from the last [`Self::note_loot_card`]. The frame syncs that before the hash.
    pub(super) fn loot_card_bits(&self) -> u64 {
        self.loot_bits
    }

    /// A new companion frame. The pool is read once here; later notes in the frame reuse it
    /// until a bubble press changes which item is waiting.
    pub(super) fn begin_loot_frame(&mut self, w: Option<&super::World>) {
        self.loot_snap_ok = false;
        let enabled = self.loot_bubbles;
        self.note_loot_card(enabled, w);
    }

    /// The compact card for the current target. Called before the frame hash, so a health change
    /// wakes an idle panel, and again before paint so the card matches that hash.
    pub(super) fn note_target(&mut self, enabled: bool, w: Option<&super::World>, now: std::time::Instant) {
        self.note_cover(w);
        let Some(world) = w else {
            self.apply_target(enabled, 0, false, None, None, &super::widescan::Scan::default(), 0, None, 0, false, now);
            return;
        };
        if !enabled {
            self.apply_target(false, world.pos_zone, false, None, None, &world.scan, 0, None, 0, false, now);
            return;
        }
        let aimed = world.target.is_some();
        let target = world.target.and_then(|id| super::thor_bestiary::entity_snap(world, id));
        // The held corpse is only a candidate when nothing is targeted. An id with no entity is not it.
        let corpse = if aimed {
            None
        } else {
            self.target_watch.held_key().and_then(|(id, _)| super::thor_bestiary::entity_snap(world, id))
        };
        let who = target.as_ref().or(corpse.as_ref());
        let checked = who.and_then(|s| world.bestiary.check_of(s.id, s.index));
        self.apply_target(
            true,
            world.pos_zone,
            aimed,
            target.as_ref(),
            corpse.as_ref(),
            &world.scan,
            world.bestiary.generation(),
            checked,
            super::gmdata::catalog_stamp(),
            world.item_info.is_some(),
            now,
        );
    }

    /// The same decision as [`Self::note_target`], fed the fields a `World` would have supplied.
    fn apply_target(
        &mut self,
        enabled: bool,
        zone: u16,
        aimed: bool,
        target: Option<&super::thor_bestiary::MobSnap>,
        corpse: Option<&super::thor_bestiary::MobSnap>,
        scan: &super::widescan::Scan,
        book_gen: u64,
        checked: Option<(u8, u64)>,
        catalog: u64,
        items: bool,
        now: std::time::Instant,
    ) {
        self.target_on = enabled;
        if !enabled {
            self.clear_target();
            return;
        }
        match self.target_watch.follow(now, zone, target, aimed, corpse, true) {
            Some(snap) => {
                let known = self.target_watch.shown_level(scan, &snap, checked);
                self.refresh_facts(zone, &snap.name);
                let generation =
                    super::thor_bestiary::card_generation(book_gen, known, zone, &snap.name, catalog, items);
                // A covered card is not drawn, so the page's hits stay as they are.
                if !self.target_show && !self.target_hide {
                    self.hits_stale = true;
                }
                self.target_bits = super::thor_logic::target_bits(true, snap.id, snap.index, snap.hpp, generation);
                self.target_show = true;
                self.target_id = snap.id;
                self.target_index = snap.index;
                self.target_zone = zone;
                self.target_name = snap.name;
                self.target_known = known;
            }
            None => {
                if self.target_show && !self.target_hide {
                    self.hits_stale = true;
                }
                self.target_show = false;
                self.target_bits = 0;
                self.target_name.clear();
                self.target_known = None;
            }
        }
    }

    /// gm-data for this kind. The file is read when the target or the catalog stamp changes, not every paint.
    fn refresh_facts(&mut self, zone: u16, name: &str) {
        let stamp = super::gmdata::catalog_stamp();
        if self.fact_zone == zone && self.fact_name == name && self.fact_stamp == stamp {
            return;
        }
        let (_family, nm, est) = super::thor_bestiary::catalog_facts(super::gmdata::catalog().as_deref(), zone, name);
        self.fact_zone = zone;
        self.fact_name = name.to_string();
        self.fact_stamp = stamp;
        self.fact_nm = nm;
        self.fact_est = est;
    }

    fn clear_target(&mut self) {
        self.target_watch.clear_hold();
        if self.target_show && !self.target_hide {
            self.hits_stale = true;
        }
        self.target_show = false;
        self.target_bits = 0;
        self.target_name.clear();
        self.target_known = None;
    }

    /// True when a sheet, a card, the Party tab, or a text field should hide the compact card.
    /// A finger on the page does not. Treasure does not: the card stays beside that list.
    fn note_cover(&mut self, w: Option<&super::World>) {
        let hide = self.target_covered(w);
        if hide == self.target_hide {
            return;
        }
        // The strip is an overlay. A gate (Keyboard, map tools, a sheet) only drops hits when it
        // covers or uncovers a card that is actually drawn. With no card, the page stays put.
        let was_drawn = self.target_show && !self.target_hide;
        self.target_hide = hide;
        let now_drawn = self.target_show && !hide;
        if was_drawn != now_drawn {
            self.hits_stale = true;
        }
    }

    fn target_covered(&self, w: Option<&super::World>) -> bool {
        super::thor_logic::TargetCover {
            beast: self.beast_card.is_some()
                || (self.tab == super::thor_logic::BLUE_TAB && self.blue_card.is_some())
                || (self.tab == 1 && self.upgrade_card.is_some()),
            help: self.help.is_some(),
            gear: self.gear.is_some(),
            map_tools: self.map_tools,
            pins: self.pins_open,
            popup: self.popup.is_some(),
            rules: self.rules_open,
            sheet: self.nav_sheet,
            chip: self.chip_action.is_some(),
            collapsed: self.menu_open,
            server_menu: self.server_menu,
            cross: (self.cross_held.is_some() && self.tab != super::thor_logic::CROSSBAR_TAB) || self.cross_edit != 0,
            keyboard: self.tab == 4 || w.is_some_and(|world| world.swkbd.is_some()),
            text: w.is_some_and(|world| world.typing)
                || self.tell.is_some()
                || self.search_on
                || self.finding()
                || self.ask.is_some()
                || self.pin_edit.is_some(),
            party: self.tab == 2,
        }
        .hides()
    }

    /// A tap on the compact card. The full Bestiary card is set after the tab change, which clears it.
    fn open_target_card(&mut self, mut w: Option<&mut super::World>) {
        if !self.bestiary_tab || !self.target_show || self.target_name.is_empty() {
            return;
        }
        let zone = self.target_zone;
        let name = self.target_name.clone();
        if let Some(world) = w.as_deref_mut() {
            world.bestiary.see(zone, &name);
        }
        self.change_tab(super::thor_logic::BESTIARY_TAB, w);
        if self.tab == super::thor_logic::BESTIARY_TAB {
            self.beast_card = Some(BeastPick { zone, name });
            self.beast_from = None;
            self.beast_scroll = 0.0;
            self.beast_lines = 8;
            self.hits_stale = true;
        }
    }

    /// The compact card, ahead of the page and behind the loot card. A miss is the page.
    /// A cover wins: the point falls through to the sheet that is actually up.
    fn target_at(&self, p: [f32; 2], layout: &thor_logic::ScreenLayout, w: Option<&super::World>) -> Option<Kind> {
        if !self.target_show || self.target_covered(w) {
            return None;
        }
        // The same gate as `paint_target_card`. A missing entity, or one that took this id's slot,
        // is not drawn, so it must not take the tap.
        let world = w?;
        let snap = super::thor_bestiary::entity_snap(world, self.target_id)?;
        if snap.index != self.target_index {
            return None;
        }
        let geom = self.target_geom(layout);
        if geom.hidden {
            return None;
        }
        match super::thor_logic::target_hit(p, geom.card, layout.body) {
            Some(super::thor_logic::TargetHit::Open) => Some(Kind::TargetCard),
            _ => None,
        }
    }

    fn target_geom(&self, layout: &thor_logic::ScreenLayout) -> super::thor_logic::TargetGeom {
        let bar = self.current_nav(layout);
        let loot = self.loot_reserve.then(|| super::thor_logic::loot_card(layout, bar.pill).card);
        let (footer, head) = self.page_clearance(layout);
        let map_page = self.tab == 0 && super::thor_logic::map_foot_shown(self.loot_reserve) && !self.map_tools;
        super::thor_logic::target_card(layout, bar.pill, loot, footer, head, map_page)
    }

    /// Fixed controls the strip must sit above: Chat's Find and Reply, and Treasure's lot row.
    /// Measured on the page before the strip's own inset. The crossbar picker hides the strip,
    /// so it does not reserve a band here. Pets passes the header, the chips and two rows as
    /// the band the strip sits under.
    fn page_clearance(&self, layout: &thor_logic::ScreenLayout) -> (Option<[f32; 4]>, Option<[f32; 4]>) {
        if self.tab == super::thor_logic::CHAT_TAB {
            return self.chat_clearance(layout);
        }
        if self.tab == super::thor_logic::TREASURE_TAB && !self.rules_open {
            let page = self.page_under(layout);
            let chrome = super::thor_loot::pool_chrome(page.body, page.target, page.gap);
            return (Some(chrome.band()), None);
        }
        if self.tab == super::thor_logic::PETS_TAB {
            // Header, chips and two rows stay above the strip. The strip shrinks or hides to keep them.
            let page = self.page_under(layout);
            let top = super::thor_pets::list_top(page.body, page.target, page.gap, page.size);
            let rows = 2.0 * page.target + page.gap;
            let bottom = top + rows;
            let h = (bottom - page.body[1]).max(1.0);
            return (None, Some([page.body[0], page.body[1], page.body[2], h]));
        }
        if self.tab == super::thor_logic::BLUE_TAB {
            // Header, chips and two spell rows stay above the strip.
            let page = self.page_under(layout);
            let top = super::thor_blue::list_top(page.body, page.target, page.gap, page.size);
            let rows = 2.0 * super::thor_blue::row_height(page.size, page.target, page.gap);
            let bottom = top + rows;
            let h = (bottom - page.body[1]).max(1.0);
            return (None, Some([page.body[0], page.body[1], page.body[2], h]));
        }
        (None, None)
    }

    /// Find, Reply, and the channel pill on Chat. Other tabs have neither.
    fn chat_clearance(&self, layout: &thor_logic::ScreenLayout) -> (Option<[f32; 4]>, Option<[f32; 4]>) {
        if self.tab != super::thor_logic::CHAT_TAB {
            return (None, None);
        }
        let page = self.page_under(layout);
        let chrome = self.chat_chrome(&page, self.chat_body(&page));
        let footer = band_of(&[chrome.find, chrome.reply, chrome.jump]);
        let head = (chrome.pill[3] > 1.0).then_some(chrome.pill);
        (footer, head)
    }

    pub(super) fn note_loot_card(&mut self, enabled: bool, w: Option<&super::World>) {
        self.loot_bubbles = enabled;
        if !self.loot_snap_ok {
            let (pick, waiting) = w.map(card_snap).unwrap_or((None, 0));
            self.card_pick = pick;
            self.loot_waiting = waiting;
            self.loot_snap_ok = true;
        }
        let gate = self.loot_gate(w);
        let show = gate.shows();
        self.loot_bits = card_bits(show, self.card_pick, self.loot_waiting);
        self.loot_show = show;
        self.loot_reserve = gate.reserves();
    }

    fn loot_gate(&self, w: Option<&super::World>) -> super::thor_logic::LootGate {
        // Holding the card's own Lot or Pass is that card's press. Leave it out of the gate so the
        // card stays up and the pressed bar can draw. Any other finger or button still hides it.
        let own = self.loot_painted.is_some() && matches!(self.press, Some(Kind::Bubble(_)));
        super::thor_logic::LootGate {
            enabled: self.loot_bubbles,
            waiting: self.card_pick.is_some(),
            treasure: self.tab == super::thor_logic::TREASURE_TAB,
            map_tools: self.map_tools,
            sheet: self.nav_sheet || self.pins_open,
            rules: self.rules_open,
            item_card: self.help.is_some()
                || self.gear.is_some()
                || self.beast_card.is_some()
                || self.blue_card.is_some()
                || self.upgrade_card.is_some(),
            chip: self.chip_action.is_some(),
            collapsed: self.menu_open,
            popup: self.popup.is_some(),
            menu: self.server_menu || self.cross_edit != 0,
            cross: self.cross_held.is_some() && self.tab != super::thor_logic::CROSSBAR_TAB,
            keyboard: self.tab == 4 || w.is_some_and(|world| world.swkbd.is_some()),
            text: w.is_some_and(|world| world.typing)
                || self.tell.is_some()
                || self.search_on
                || self.finding()
                || self.ask.is_some()
                || self.pin_edit.is_some(),
            finger: self.finger_down() && !own,
            press: self.press.is_some() && !own,
        }
    }

    /// A bubble or the card body, before the page under it. The bar is tested first by the caller.
    fn loot_at(&self, p: [f32; 2], layout: &thor_logic::ScreenLayout, w: Option<&super::World>) -> Option<Kind> {
        // The finger went down for this hit. The card decided at the start of the batch is still the target.
        if !self.loot_show {
            return None;
        }
        let mut gate = self.loot_gate(w);
        gate.finger = false;
        gate.press = false;
        if !gate.shows() {
            return None;
        }
        let bar = self.current_nav(layout);
        let card = thor_logic::loot_card(layout, bar.pill);
        match thor_logic::loot_hit(p, &card, [0.0; 4]) {
            Some(thor_logic::LootHit::Lot) => Some(Kind::Bubble(0)),
            Some(thor_logic::LootHit::Pass) => Some(Kind::Bubble(1)),
            Some(thor_logic::LootHit::Open) => Some(Kind::BubbleOpen),
            _ => None,
        }
    }

    /// Drops the Loot Rules sheet and the hit rows from whichever page was under it.
    fn close_rules(&mut self) {
        self.rules_open = false;
        self.scroll = 0.0;
        self.pool_rows.clear();
        self.rule_rows.clear();
        self.hits_stale = true;
    }

    /// Opens Treasure when enough drops are still waiting, and goes back when the pool is empty,
    /// unless the player picked a tab. Typing, or a picker on another page, holds the switch until
    /// that closes. `open_at` is Open Treasure at N drops.
    fn note_pool_open(&mut self, open: bool, open_at: u8, w: Option<&mut super::World>) {
        let Some(world) = w.as_deref() else {
            // A logged-out watch must not carry the previous character's return tab.
            self.loot_watch = super::thor_logic::LootWatch::new();
            self.row_paint = [None; 10];
            self.row_held = [false; 10];
            return;
        };
        let mut drops = [super::thor_logic::PoolDrop { slot: 0, item: 0, start: 0 }; 10];
        let mut n = 0usize;
        let mut waiting = 0usize;
        for (i, slot) in world.treasure.iter().enumerate().take(drops.len()) {
            if slot.state == 2 && slot.item != 0 {
                drops[n] = super::thor_logic::PoolDrop { slot: i as u8, item: slot.item, start: slot.start };
                n += 1;
                if super::thor_loot::slot_waiting(slot.state, slot.item, slot.acted, slot.own_lot) {
                    waiting += 1;
                }
            }
        }
        let blocked = self.pool_blocked(Some(world));
        let step = super::thor_logic::watch_loot(
            &mut self.loot_watch,
            self.tab,
            self.treasure_tab,
            open,
            blocked,
            &drops[..n],
            waiting,
            open_at,
        );
        self.apply_loot_tab(step, w);
    }

    /// Closes a sheet the new drop would hide, then moves. A held trigger stays held: this frame's
    /// poll already ran, and clearing it blanks the overlay until the next read.
    fn apply_loot_tab(&mut self, step: super::thor_logic::LootStep, w: Option<&mut super::World>) {
        if step.show_pool && (self.rules_open || self.help.is_some()) {
            self.close_rules();
            self.help = None;
        }
        if step.tab == self.tab {
            return;
        }
        let held = self.cross_held;
        let cover = self.cross_cover;
        let rect = self.cross_cover_rect;
        let t = if super::thor_logic::tab_visible(step.tab, self.shown()) { step.tab } else { 0 };
        self.change_tab(t, w);
        if held.is_some() {
            self.cross_held = held;
            self.cross_cover = cover;
            self.cross_cover_rect = rect;
        }
    }

    /// Chat line, the software keyboard, a finger still down, or an overlay the player is using.
    /// On Treasure those overlays hold the empty-pool return until they close.
    fn pool_blocked(&self, w: Option<&super::World>) -> bool {
        if w.is_some_and(|world| world.typing || world.swkbd.is_some())
            || self.ime_page_up()
            || self.tell.is_some()
            || self.search_on
            || self.finding()
            || self.ask.is_some()
            || self.pin_edit.is_some()
            || self.finger_down()
            || self.press.is_some()
        {
            return true;
        }
        // Drawn over the page on every tab, including Treasure. An empty pool waits for them.
        if self.server_menu
            || self.nav_sheet
            || self.map_tools
            || self.rules_open
            || self.help.is_some()
            || self.beast_card.is_some()
            || self.upgrade_card.is_some()
            || self.popup.is_some()
            || self.pins_open
            || self.menu_open
            || self.chip_action.is_some()
        {
            return true;
        }
        if self.tab == super::thor_logic::TREASURE_TAB {
            return false;
        }
        self.picker_open() || self.gear.is_some() || self.cross_edit != 0
    }

    fn note_loot(&mut self, _cfg: &crate::config::Config, w: Option<&super::World>) {
        if self.tab != super::thor_logic::TREASURE_TAB {
            return;
        }
        self.refresh_loot_disk(w);
        self.pull_loot_memory(w);
    }

    /// Stats and, when a stamp changed, reads the tracker files. At most once a second, and only
    /// while the Treasure tab is open.
    fn refresh_loot_disk(&mut self, w: Option<&super::World>) {
        if let Some(world) = w
            && !loot_who_is(&self.loot_who, &world.world_name, &world.name)
        {
            self.loot_who = format!("{}\n{}", world.world_name, world.name);
            self.loot_char_path = super::thor_loot::tracker_character_file(&world.world_name, &world.name);
            self.loot_at = None;
        }
        let now = std::time::Instant::now();
        if self.loot_at.is_some_and(|t| now.saturating_duration_since(t) < std::time::Duration::from_secs(1)) {
            return;
        }
        self.loot_at = Some(now);
        self.rules_installed = super::thor_loot::mod_installed("loot-rules");
        self.tracker_installed = super::thor_loot::mod_installed("loot-tracker");
        if self.loot_rules_path.as_os_str().is_empty() {
            self.loot_rules_path = super::thor_loot::rules_file();
            self.loot_acct_path = super::thor_loot::tracker_account_file();
        }
        let rules = super::thor_loot::file_stamp(&self.loot_rules_path);
        let character = super::thor_loot::file_stamp(&self.loot_char_path);
        let account = super::thor_loot::file_stamp(&self.loot_acct_path);
        if character != self.loot_char_stamp || account != self.loot_acct_stamp {
            self.loot_drops = super::thor_loot::saved_drops_at(&self.loot_char_path, &self.loot_acct_path);
        }
        self.loot_rules_stamp = rules;
        self.loot_char_stamp = character;
        self.loot_acct_stamp = account;
    }

    /// The loaded mod's switches, from its memory, and the tracker's open window when its text changes.
    fn pull_loot_memory(&mut self, w: Option<&super::World>) {
        let Some(world) = w else { return };
        let loaded = world.lua.mod_loaded("loot-rules");
        self.rules_enabled = loaded;
        self.rules.on = loaded;
        if loaded {
            if let Some(v) = world.lua.setting_bool("loot-rules", "pass_rest") {
                self.rules.pass_rest = v;
            }
            if let Some(v) = world.lua.setting_bool("loot-rules", "drop") {
                self.rules.drop = v;
            }
            if let Some(v) = world.lua.setting_bool("loot-rules", "stack") {
                self.rules.stack = v;
            }
        }
        if !self.tracker_installed {
            return;
        }
        let sig = world.lua.mix_window(0, "loot-tracker", "loot");
        if sig != self.loot_live {
            self.loot_live = sig;
            self.loot_live_drops = super::thor_loot::drops_from_lines(&world.lua.window_texts("loot-tracker", "loot"));
        }
    }

    fn take_loot(&mut self, cfg: &mut crate::config::Config, mut w: Option<&mut super::World>) {
        if let Some(on) = self.loot_power.take() {
            self.set_rules_power(cfg, w.as_deref_mut(), on);
        }
        let done = self.loot_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if done.is_some() {
            self.loot_rx = None;
        }
        if let Some(res) = done {
            match res {
                Ok(_) => self.set_rules_power(cfg, w, true),
                Err(e) => self.loot_note = e.chars().take(120).collect(),
            }
        }
    }

    /// The Mods page's enable switch: the config entry, then one `apply_setting` of `@enabled`.
    fn set_rules_power(&mut self, cfg: &mut crate::config::Config, w: Option<&mut super::World>, on: bool) {
        let character = w.as_deref().map(|world| super::uiconf::character(&world.world_name, &world.name));
        let job = w.as_deref().and_then(super::uiconf::job_of);
        let switched = if let Some(m) = cfg.mods.iter_mut().find(|m| m.name == "loot-rules") {
            m.switch(character.as_deref(), job, on)
        } else if on {
            cfg.mods.insert(0, crate::config::ModRef::new("loot-rules", true));
            true
        } else {
            false
        };
        if !switched {
            self.loot_note = "Loot Rules could not be switched yet.".into();
            return;
        }
        if !cfg!(test)
            && let Err(e) = cfg.save()
        {
            self.loot_note = e.to_string().chars().take(120).collect();
            return;
        }
        let mirror = |list: &mut Vec<crate::config::ModRef>| {
            if let Some(m) = list.iter_mut().find(|m| m.name == "loot-rules") {
                let _ = m.switch(character.as_deref(), job, on);
            } else if on {
                list.insert(0, crate::config::ModRef::new("loot-rules", true));
            }
        };
        if let Some(world) = w {
            if let Some(s) = world.settings.as_mut() {
                mirror(&mut s.s.mods);
            }
            if let Some(mm) = world.modmgr.as_mut() {
                mirror(&mut mm.s.s.mods);
            }
            let mut host = std::mem::take(&mut world.lua);
            host.apply_setting(world, "loot-rules", super::lua::ENABLED, on.into());
            world.lua = host;
            let pages = world.lua.settings_pages(&cfg.mods);
            if let Some(s) = world.settings.as_mut() {
                s.set_mod_pages(pages.clone());
            }
            if let Some(mm) = world.modmgr.as_mut() {
                mm.refresh(pages);
            }
        }
        self.rules_enabled = on;
        self.rules.on = on;
        self.loot_note.clear();
    }

    fn rule_press(&mut self, w: Option<&mut super::World>, i: u8) {
        if i == 4 {
            self.loot_note.clear();
            if self.rules_installed {
                self.loot_power = Some(true);
                return;
            }
            if self.loot_rx.is_none() {
                self.loot_rx = Some(super::thor_loot::begin_install());
            }
            return;
        }
        if !self.rules_installed || i >= 4 {
            return;
        }
        if i == 0 {
            if self.rules_enabled {
                self.loot_power = Some(false);
            }
            return;
        }
        if !self.rules_enabled {
            return;
        }
        let next = !self.rules.get(i as usize);
        let key = super::thor_loot::RULE_KEYS[i as usize];
        let Some(world) = w else { return };
        let mut host = std::mem::take(&mut world.lua);
        host.apply_setting(world, "loot-rules", key, next.into());
        world.lua = host;
        self.rules.set(i as usize, next);
        self.loot_note.clear();
    }

    /// Loot Rules' switches, and Loot Tracker's saved rows. Drawn in the sheet, not on the pool.
    fn paint_loot_rest(
        &mut self,
        gu: &mut GameUi,
        _w: Option<&super::World>,
        list: [f32; 4],
        mut cy: f32,
        row_h: f32,
    ) -> f32 {
        self.rule_rows.clear();
        let scroll = self.scroll;
        let line = |gu: &mut GameUi, text: &str, y: f32| {
            let label = fit_label(gu, text, (list[2] - 16.0).max(1.0));
            gu.companion_text(&label, list[0] + 8.0, y, 0, WHITE);
        };
        cy += 8.0;
        if row_in(list, cy, row_h, scroll) {
            line(gu, "Loot Rules", list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0);
        }
        cy += row_h;
        if self.rules_installed && self.rules_enabled {
            for i in 0..4 {
                if row_in(list, cy, row_h, scroll) {
                    let y = list[1] + cy - scroll;
                    let rect = [list[0] + 4.0, y, (list[2] - 8.0).max(1.0), row_h];
                    let on = if self.rules.get(i) { "On" } else { "Off" };
                    let label = fit_label(gu, &format!("{}: {on}", super::thor_loot::RULE_LABELS[i]), rect[2] - 8.0);
                    if let Some(hit) = clip_row(list, rect) {
                        self.button(gu, rect, &label, Kind::Rule(i as u8));
                        if let Some(last) = self.hits.last_mut() {
                            last.0 = hit;
                        }
                        self.rule_rows.push((i as u8, hit));
                    }
                }
                cy += row_h + 2.0;
            }
        } else {
            let status =
                if self.rules_installed { "Loot Rules is turned off." } else { "Loot Rules is not installed." };
            if row_in(list, cy, row_h, scroll) {
                line(gu, status, list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0);
            }
            cy += row_h;
            if row_in(list, cy, row_h, scroll) {
                let y = list[1] + cy - scroll;
                let rect = [list[0] + 4.0, y, (list[2] * 0.7).max(1.0), row_h];
                let label = if self.loot_rx.is_some() { "Installing…" } else { super::thor_loot::INSTALL_LABEL };
                if let Some(hit) = clip_row(list, rect) {
                    self.button(gu, rect, label, Kind::Rule(4));
                    if let Some(last) = self.hits.last_mut() {
                        last.0 = hit;
                    }
                    self.rule_rows.push((4, hit));
                }
            }
            cy += row_h + 2.0;
        }
        if !self.loot_note.is_empty() && row_in(list, cy, row_h, scroll) {
            line(gu, &self.loot_note, list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0);
        }
        if !self.loot_note.is_empty() {
            cy += row_h;
        }
        cy += 8.0;
        if row_in(list, cy, row_h, scroll) {
            line(gu, "Loot Tracker", list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0);
        }
        cy += row_h;
        if !self.tracker_installed {
            if row_in(list, cy, row_h, scroll) {
                line(gu, "Loot Tracker is not installed.", list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0);
            }
            cy += row_h;
            return cy;
        }
        let drops: &[super::thor_loot::Drop] =
            if !self.loot_drops.is_empty() { &self.loot_drops } else { &self.loot_live_drops };
        if drops.is_empty() {
            if row_in(list, cy, row_h, scroll) {
                line(gu, "Loot Tracker has no saved drops.", list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0);
            }
            cy += row_h;
            return cy;
        }
        for row in drops {
            if row_in(list, cy, row_h, scroll) {
                let y = list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0;
                line(gu, &format!("{}  {}  {}", row.item, row.from, row.who), y);
            }
            cy += row_h;
        }
        cy
    }

    fn sync_bestiary(&mut self, world: &super::World) {
        let cat = super::gmdata::catalog();
        let stamp = super::gmdata::catalog_stamp();
        if self.beast_zone != world.pos_zone {
            let changed = self.beast_zone != u16::MAX;
            self.beast_zone = world.pos_zone;
            if changed && !self.beast_all {
                self.beast_family = 0;
                self.beast_family_name.clear();
                self.scroll = 0.0;
            }
        }
        let key = beast_cache_key(
            world.bestiary.generation(),
            world.bestiary.mark(),
            self.beast_all,
            self.beast_nm,
            self.beast_family,
            stamp,
            world.pos_zone,
        );
        if self.beast_key == key {
            return;
        }
        let mut family = self.beast_family;
        let mut page = super::thor_bestiary::view(
            &world.bestiary,
            cat.as_deref(),
            world.pos_zone,
            self.beast_all,
            family,
            self.beast_nm,
        );
        if family >= page.families.len() {
            family = 0;
            page = super::thor_bestiary::view(
                &world.bestiary,
                cat.as_deref(),
                world.pos_zone,
                self.beast_all,
                family,
                self.beast_nm,
            );
        }
        self.beast_family = family;
        self.beast_family_name = page.families.get(family).cloned().unwrap_or_default();
        self.beast_head = page.head;
        self.beast_note = page.note;
        self.beast_rows = page.rows;
        self.beast_key = beast_cache_key(
            world.bestiary.generation(),
            world.bestiary.mark(),
            self.beast_all,
            self.beast_nm,
            family,
            stamp,
            world.pos_zone,
        );
    }

    /// Hotbars' show_crossbar follows the companion setting, including while another tab is open.
    /// Whether Hotbars is installed is checked at most once a second. Its slots are asked of the
    /// mod on that same cadence, on every tab, so the live overlay can draw the cache. Not every frame.
    fn note_cross(&mut self, cfg: &crate::config::Config, mut w: Option<&mut super::World>, now: std::time::Instant) {
        let loaded = w.as_ref().is_some_and(|world| world.lua.mod_loaded(super::thor_cross::MOD_ID));
        self.note_cross_loaded(loaded);
        let slow = self.cross_at.is_none_or(|t| now.saturating_duration_since(t).as_secs() >= 1);
        if slow {
            self.cross_at = Some(now);
            self.cross_installed = super::thor_cross::mod_installed();
            self.cross_fork = self.cross_installed && super::thor_cross::has_crossbar_setting();
        }
        let want = cfg.thor_crossbar_top;
        if self.cross_fork
            && self.cross_top_sent != Some(want)
            && (loaded || self.cross_installed)
            && let Some(world) = w.as_deref_mut()
        {
            let mut host = std::mem::take(&mut world.lua);
            host.apply_setting(world, super::thor_cross::MOD_ID, "show_crossbar", want.into());
            world.lua = host;
            self.cross_top_sent = Some(want);
        }
        // No character: drop the previous job's mode and slots now, not on the one-second cache.
        if w.is_none() {
            self.drop_cross_world();
            return;
        }
        if !slow && !self.cross_force {
            return;
        }
        self.cross_force = false;
        let Some(world) = w.as_deref() else {
            return;
        };
        self.note_cross_mode(world);
        // Off the Crossbar tab, skip the slot query while Hotbars itself is off. The overlay cannot show.
        if self.tab == super::thor_logic::CROSSBAR_TAB || self.cross_on {
            self.note_cross_book(world);
        }
        self.cross_recast = cross_recasting(&self.cross_slots, world);
    }

    /// True when the live overlay is allowed: Hotbars installed, loaded, on, in gamepad mode, and a job is known.
    fn cross_live_ready(&self, world: &super::World) -> bool {
        self.cross_installed
            && self.cross_loaded
            && self.cross_on
            && self.cross_pad
            && world.stats.as_ref().and_then(|s| super::thor_cross::job_pair(s.main.0, s.sub.0)).is_some()
    }

    /// One read of the trigger layer, at most every [`super::thor_cross::READ_GAP`], and only while the
    /// overlay is allowed. True when the layer changed. The Crossbar tab uses this same read.
    pub(super) fn poll_cross_held(&mut self, world: Option<&super::World>) -> bool {
        self.poll_cross_held_at(world, std::time::Instant::now())
    }

    fn poll_cross_held_at(&mut self, world: Option<&super::World>, now: std::time::Instant) -> bool {
        // Editing, logged out, or the overlay not allowed: no read, and no layer left over.
        let Some(world) = world else { return self.clear_cross_held() };
        if self.cross_edit != 0 || !self.cross_live_ready(world) {
            return self.clear_cross_held();
        }
        if !self.take_cross_read(now) {
            return false;
        }
        let ptr = world as *const super::World;
        let next = super::thor_cross::Side::from_index(world.lua.hotbar_held(ptr).wrapping_sub(1));
        if next.is_none() {
            return self.clear_cross_held();
        }
        let changed = next != self.cross_held;
        self.cross_held = next;
        changed
    }

    /// True when this instant may call `hotbar_held`. A second call inside the gap does not move the clock.
    fn take_cross_read(&mut self, now: std::time::Instant) -> bool {
        if self.cross_poll_at.is_some_and(|t| now.saturating_duration_since(t) < super::thor_cross::READ_GAP) {
            return false;
        }
        self.cross_poll_at = Some(now);
        #[cfg(test)]
        {
            self.cross_reads = self.cross_reads.wrapping_add(1);
        }
        true
    }

    fn clear_cross_held(&mut self) -> bool {
        self.cross_cover = false;
        self.cross_cover_rect = None;
        self.cross_held.take().is_some()
    }

    /// Hotbars just loaded or unloaded. A fresh load refreshes slots this frame. An unload drops the held layer.
    fn note_cross_loaded(&mut self, loaded: bool) {
        if loaded && !self.cross_was_loaded {
            self.cross_top_sent = None;
            self.cross_force = true;
        }
        if !loaded {
            self.clear_cross_held();
        }
        self.cross_was_loaded = loaded;
        self.cross_loaded = loaded;
    }

    /// Logged out, or not in the world yet. The last character's bar must not linger.
    fn drop_cross_world(&mut self) {
        self.cross_on = false;
        self.cross_pad = false;
        self.clear_cross_slots();
        self.clear_cross_held();
        self.cross_recast = false;
    }

    fn note_cross_mode(&mut self, world: &super::World) {
        let id = super::thor_cross::MOD_ID;
        if world.lua.mod_loaded(id) {
            // On comes from the setting. The mode, including a //hb mode override, comes back with the slots.
            self.cross_on = world.lua.setting_bool(id, "on").unwrap_or(false);
            return;
        }
        let dir = super::thor_cross::hotbar_dir();
        self.cross_on = super::thor_cross::read_bool(&dir.join("settings.json"), "on").unwrap_or(false);
        let path = super::thor_cross::mode_path(&dir, &world.world_name, &world.name);
        self.cross_pad = super::thor_cross::read_mode(&path).as_deref() == Some("Gamepad");
    }

    fn note_cross_book(&mut self, world: &super::World) {
        let id = super::thor_cross::MOD_ID;
        let Some((main, sub)) = world.stats.as_ref().and_then(|s| super::thor_cross::job_pair(s.main.0, s.sub.0))
        else {
            self.clear_cross_slots();
            return;
        };
        if !world.lua.mod_loaded(id) {
            self.clear_cross_slots();
            return;
        }
        let world_ptr = world as *const super::World;
        let vals = match world.lua.call_provided(world_ptr, id, "pad_slots", &[main.into(), sub.into()]) {
            Ok(v) => v,
            Err(e) => {
                if self.cross_fork {
                    self.cross_note = e.chars().take(120).collect();
                }
                return;
            }
        };
        let book = super::thor_cross::book_of(vals.first().unwrap_or(&serde_json::Value::Null));
        let stamp = super::thor_cross::view_stamp(&book);
        let who = format!("{}\n{}\n{main}\n{sub}", world.world_name, world.name);
        let fresh = self.cross_who != who || self.cross_stamp != stamp || self.cross_bad != book.bad;
        if fresh {
            self.cross_slots = book.slots;
            self.cross_library = book.library;
            self.cross_bad = book.bad;
            self.cross_missing = book.missing;
            self.cross_who = who;
            self.cross_stamp = stamp;
            self.cross_faces_ready = false;
        }
        if book.mode == "gamepad" || book.mode == "hotbars" {
            self.cross_pad = book.mode == "gamepad";
        }
        self.cross_bind(world, fresh);
    }

    fn clear_cross_slots(&mut self) {
        if self.cross_slots.is_empty() && self.cross_who.is_empty() && self.cross_bad.is_none() {
            self.cross_missing = true;
            return;
        }
        self.cross_slots.clear();
        self.cross_library.clear();
        self.cross_who.clear();
        self.cross_bad = None;
        self.cross_missing = true;
        self.cross_stamp = 0;
        self.cross_faces_ready = false;
    }

    /// Spell and ability names are built when those tables change. Faces are filled again when the
    /// slots, those maps, or the inventory change, not on the one-second poll.
    fn cross_bind(&mut self, world: &super::World, fresh: bool) {
        let Some((actions, names)) = world.actions.as_ref().zip(world.names.as_ref()) else {
            self.cross_faces_ready = false;
            return;
        };
        let key = (std::sync::Arc::as_ptr(actions) as usize, std::sync::Arc::as_ptr(names) as usize);
        if self.cross_maps.is_none() || self.cross_maps_key != key {
            let (ws, ja, pet) = ability_index(world);
            self.cross_maps = Some(CrossMaps { spells: spell_index(world), ws, ja, pet });
            self.cross_maps_key = key;
            self.cross_faces_ready = false;
        }
        if self.cross_faces_ready && !fresh && self.cross_bound_inv == world.inv.slots_gen {
            return;
        }
        for i in 0..self.cross_slots.len() {
            let lines = self.cross_slots[i].lines.clone();
            let face = {
                let Some(maps) = self.cross_maps.as_ref() else { return };
                super::thor_cross::bind_face(
                    &lines,
                    |name| maps.spells.get(&name.to_ascii_lowercase()).copied(),
                    |name, kind| {
                        let map = match kind {
                            "ws" => &maps.ws,
                            "pet" => &maps.pet,
                            _ => &maps.ja,
                        };
                        map.get(&name.to_ascii_lowercase()).copied()
                    },
                    |name| item_named(world, name),
                )
            };
            self.cross_slots[i].face = face;
        }
        self.cross_faces_ready = true;
        self.cross_bound_inv = world.inv.slots_gen;
    }

    fn take_cross(&mut self, cfg: &mut crate::config::Config, mut w: Option<&mut super::World>) {
        if let Some(on) = self.cross_power.take() {
            self.set_hotbar_power(cfg, w.as_deref_mut(), on);
        }
        let done = self.cross_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if done.is_some() {
            self.cross_rx = None;
        }
        if let Some(res) = done {
            match res {
                Ok(_) => {
                    self.cross_installed = true;
                    self.cross_fork = true;
                    if let Some(world) = w.as_deref_mut()
                        && world.lua.mod_loaded(super::thor_cross::MOD_ID)
                    {
                        let mut host = std::mem::take(&mut world.lua);
                        host.apply_setting(world, super::thor_cross::MOD_ID, super::lua::ENABLED, false.into());
                        world.lua = host;
                    }
                    self.set_hotbar_power(cfg, w.as_deref_mut(), true);
                }
                Err(e) => self.cross_note = e.chars().take(120).collect(),
            }
        }
    }

    /// The Mods page's enable switch, then Hotbars on, in gamepad mode, with the game-screen window following the setting.
    fn set_hotbar_power(&mut self, cfg: &mut crate::config::Config, w: Option<&mut super::World>, on: bool) {
        let id = super::thor_cross::MOD_ID;
        let character = w.as_deref().map(|world| super::uiconf::character(&world.world_name, &world.name));
        let job = w.as_deref().and_then(super::uiconf::job_of);
        let switched = if let Some(m) = cfg.mods.iter_mut().find(|m| m.name == id) {
            m.switch(character.as_deref(), job, on)
        } else if on {
            cfg.mods.insert(0, crate::config::ModRef::new(id, true));
            true
        } else {
            false
        };
        if !switched {
            self.cross_note = "Hotbars could not be switched yet.".into();
            return;
        }
        if !cfg!(test)
            && let Err(e) = cfg.save()
        {
            self.cross_note = e.to_string().chars().take(120).collect();
            return;
        }
        let mirror = |list: &mut Vec<crate::config::ModRef>| {
            if let Some(m) = list.iter_mut().find(|m| m.name == id) {
                let _ = m.switch(character.as_deref(), job, on);
            } else if on {
                list.insert(0, crate::config::ModRef::new(id, true));
            }
        };
        let show = cfg.thor_crossbar_top;
        if let Some(world) = w {
            if let Some(s) = world.settings.as_mut() {
                mirror(&mut s.s.mods);
            }
            if let Some(mm) = world.modmgr.as_mut() {
                mirror(&mut mm.s.s.mods);
            }
            let mut host = std::mem::take(&mut world.lua);
            if on {
                host.apply_setting(world, id, "on", true.into());
                host.apply_setting(world, id, "mode", "Gamepad".into());
                if self.cross_fork {
                    host.apply_setting(world, id, "show_crossbar", show.into());
                    self.cross_top_sent = Some(show);
                }
                self.cross_pad = true;
                self.cross_on = true;
            }
            host.apply_setting(world, id, super::lua::ENABLED, on.into());
            world.lua = host;
            let pages = world.lua.settings_pages(&cfg.mods);
            if let Some(s) = world.settings.as_mut() {
                s.set_mod_pages(pages.clone());
            }
            if let Some(mm) = world.modmgr.as_mut() {
                mm.refresh(pages);
            }
        }
        self.cross_note.clear();
        self.cross_force = true;
    }

    fn cross_bar(&mut self, w: Option<&mut super::World>, i: u8) {
        match i {
            0 => {
                if self.cross_rx.is_some() {
                    return;
                }
                self.cross_note.clear();
                if self.cross_installed && self.cross_fork {
                    self.cross_power = Some(true);
                } else {
                    self.cross_rx = Some(super::thor_cross::begin_install());
                }
            }
            1 => {
                self.scroll = 0.0;
                self.cross_picks.clear();
                self.cross_list_note = "";
                self.cross_edit = if self.cross_edit == 2 { 1 } else { 0 };
                if self.cross_edit != 0 {
                    self.clear_cross_held();
                }
            }
            8 => self.write_cross(w, &super::thor_cross::Put::Clear),
            n => {
                self.cross_cat = n;
                self.cross_edit = 2;
                self.clear_cross_held();
                self.scroll = 0.0;
                self.fill_cross_picks(w.as_deref());
            }
        }
    }

    fn cross_pick(&mut self, w: Option<&mut super::World>, i: u16) {
        let Some(put) = self.cross_picks.get(i as usize).map(|p| p.put.clone()) else { return };
        self.write_cross(w, &put);
    }

    fn write_cross(&mut self, w: Option<&mut super::World>, put: &super::thor_cross::Put) {
        let Some(world) = w else {
            self.cross_note = "Log in first.".into();
            return;
        };
        let Some((main, sub)) = self.cross_pair else {
            self.cross_note = "Waiting for your job.".into();
            self.cross_edit = 0;
            return;
        };
        let now = world.stats.as_ref().and_then(|s| super::thor_cross::job_pair(s.main.0, s.sub.0));
        if now != Some((main, sub)) {
            self.cross_note = "Your job changed. Pick the slot again.".into();
            self.cross_edit = 0;
            self.cross_picks.clear();
            self.cross_pair = None;
            self.scroll = 0.0;
            return;
        }
        let id = super::thor_cross::MOD_ID;
        if !world.lua.mod_loaded(id) {
            self.cross_note = "Turn Hotbars on first.".into();
            return;
        }
        let value = super::thor_cross::put_json(put);
        let args = [main.into(), sub.into(), serde_json::json!(self.cross_slot), value];
        let world_ptr = world as *const super::World;
        match world.lua.call_provided(world_ptr, id, "pad_put", &args) {
            Ok(vals) if vals.first().and_then(|v| v.as_bool()) == Some(true) => {
                self.cross_note.clear();
                self.cross_who.clear();
                self.cross_force = true;
                self.cross_edit = 0;
                self.cross_picks.clear();
                self.cross_list_note = "";
                self.cross_pair = None;
                self.scroll = 0.0;
            }
            Ok(vals) => {
                let why = vals.get(1).and_then(|v| v.as_str()).unwrap_or("Hotbars did not take that edit");
                self.cross_note = why.chars().take(120).collect();
            }
            Err(e) => self.cross_note = e.chars().take(120).collect(),
        }
    }

    fn fill_cross_picks(&mut self, w: Option<&super::World>) {
        self.cross_picks.clear();
        self.cross_list_note = "";
        let Some(world) = w else {
            self.cross_list_note = "Log in first.";
            return;
        };
        match self.cross_cat {
            2 => fill_spells(&mut self.cross_picks, world, &mut self.cross_list_note),
            3 => fill_abilities(&mut self.cross_picks, world, &mut self.cross_list_note),
            4 => fill_weapons(&mut self.cross_picks, world, &mut self.cross_list_note),
            5 => fill_items(&mut self.cross_picks, world),
            6 => fill_macros(&mut self.cross_picks, world),
            7 => {
                for row in &self.cross_library {
                    self.cross_picks.push(CrossPick {
                        name: row.name.clone(),
                        put: super::thor_cross::Put::Ref(row.id.clone()),
                        spell: None,
                        ability: None,
                        item: None,
                    });
                }
                if self.cross_picks.is_empty() {
                    self.cross_list_note = "No library macros for this job.";
                }
            }
            _ => {}
        }
        if self.cross_picks.is_empty() && self.cross_list_note.is_empty() {
            self.cross_list_note = "Nothing in this list.";
        }
    }

    fn cross_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        self.cross_cells.clear();
        self.cross_rows.clear();
        self.cross_bars.clear();
        let body = layout.body;
        let line = 18.0_f32;
        let mut top = body[1];
        let status = cross_status(w, self);
        let max_w = (body[2] - 8.0).max(1.0);
        let [first, second] = super::thor_cross::wrap_two(status, max_w, |s| gu.text_width(s));
        gu.companion_text(&first, body[0] + 4.0, top + 1.0, 0, WHITE);
        top += line;
        if !second.is_empty() {
            gu.companion_text(&second, body[0] + 4.0, top + 1.0, 0, WHITE);
            top += line;
        }
        if !self.cross_note.is_empty() {
            let note = fit_label(gu, &self.cross_note, (body[2] - 8.0).max(1.0));
            gu.companion_text(&note, body[0] + 4.0, top + 1.0, 0, YELLOW);
            top += line;
        }
        let job_known = w.is_some_and(|world| {
            world.stats.as_ref().and_then(|s| super::thor_cross::job_pair(s.main.0, s.sub.0)).is_some()
        });
        let setup = w.is_some()
            && job_known
            && self.cross_edit == 0
            && (!self.cross_installed || !self.cross_fork || !self.cross_loaded || !self.cross_on || !self.cross_pad);
        let above = body[1] + (body[3] - self.nav_clear).max(1.0);
        if setup && top + layout.target <= above {
            let label = if self.cross_rx.is_some() {
                "Installing…"
            } else if !self.cross_installed {
                "Install Hotbars"
            } else if !self.cross_fork {
                "Install this build's Hotbars"
            } else if !self.cross_loaded || !self.cross_on {
                "Turn Hotbars on"
            } else {
                "Use the crossbar"
            };
            let rect = [body[0] + 4.0, top, (body[2] * 0.72).max(1.0), layout.target];
            self.button(gu, rect, label, Kind::CrossBar(0));
            self.cross_bars.push((0, rect));
            top += layout.target + layout.gap;
        }
        let rest = [body[0], top, body[2], (body[1] + body[3] - top).max(1.0)];
        if w.is_none() || !job_known {
            self.page_max = 0.0;
            self.scroll = 0.0;
            return;
        }
        if self.cross_edit == 1 {
            self.cross_categories(gu, layout, rest);
            return;
        }
        if self.cross_edit == 2 {
            self.cross_picker(gu, w, layout, rest);
            return;
        }
        self.cross_board(gu, w, rest);
    }

    fn cross_categories(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout, body: [f32; 4]) {
        self.hits.push((body, Kind::List));
        let row_h = layout.target;
        let mut cy = 0.0_f32;
        for i in 0..8 {
            if row_in(body, cy, row_h, self.scroll) {
                let y = body[1] + cy - self.scroll;
                let rect = [body[0] + 4.0, y, (body[2] - 8.0).max(1.0), row_h];
                let (id, label) = if i == 0 { (1, "Back") } else { (i as u8 + 1, CROSS_CATS[i - 1]) };
                self.button(gu, rect, label, Kind::CrossBar(id));
                self.cross_bars.push((id, rect));
            }
            cy += row_h + layout.gap;
        }
        self.page_max = (cy + self.nav_clear - body[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    fn cross_picker(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        body: [f32; 4],
    ) {
        // Back is a fixed footer. The slot list above it scrolls; Back itself stays above the bar.
        let body = thor_logic::above_bar(body, self.nav_clear);
        let (list, back) = super::thor_cross::split_list(body, layout.target, layout.gap);
        self.hits.push((list, Kind::List));
        gu.parts().0.set_clip(Some(list));
        if !self.cross_list_note.is_empty() && self.scroll < 4.0 {
            let label = fit_label(gu, self.cross_list_note, (list[2] - 8.0).max(1.0));
            gu.companion_text(&label, list[0] + 4.0, list[1] + 2.0, 0, WHITE);
        }
        let row_h = (layout.target * 0.9).max(24.0);
        let rows = super::thor_cross::visible_rows(list, row_h, self.cross_picks.len(), self.scroll);
        for (i, rect) in rows {
            let Some(pick) = self.cross_picks.get(i as usize) else { continue };
            let name = pick.name.clone();
            let face = super::thor_cross::Face {
                spell: pick.spell,
                ability: pick.ability,
                item: pick.item,
                ..super::thor_cross::Face::default()
            };
            gu.rect(
                rect[0] + 2.0,
                rect[1] + 1.0,
                (rect[2] - 4.0).max(1.0),
                (rect[3] - 2.0).max(1.0),
                [0.10, 0.12, 0.18, 0.94],
            );
            self.paint_cross_icon(gu, w, &face, rect[0] + 4.0, rect[1] + 2.0, (rect[3] - 6.0).max(8.0));
            let label = fit_label(gu, &name, (rect[2] - 40.0).max(1.0));
            gu.companion_text(&label, rect[0] + 36.0, rect[1] + (rect[3] - 16.0).max(0.0) / 2.0, 0, WHITE);
            self.hits.push((rect, Kind::CrossRow(i)));
            self.cross_rows.push((i, rect));
        }
        gu.parts().0.set_clip(None);
        self.button(gu, back, "Back", Kind::CrossBar(1));
        self.cross_bars.push((1, back));
        self.page_max = (self.cross_picks.len() as f32 * row_h - list[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    fn cross_board(&mut self, gu: &mut GameUi, w: Option<&super::World>, body: [f32; 4]) {
        self.hits.push((body, Kind::List));
        // The same read as the overlay. This page does not ask Hotbars again.
        let held = self.cross_held;
        let (cells, heads, max) = super::thor_cross::board(body, self.scroll, self.nav_clear);
        gu.parts().0.set_clip(Some(body));
        for head in heads {
            let label = super::thor_cross::SIDE_NAME[head.layer as usize];
            gu.companion_text(label, head.x, head.y, 0, WHITE);
        }
        for cell in cells {
            self.paint_cross_cell(gu, w, &cell, held, true);
        }
        gu.parts().0.set_clip(None);
        self.page_max = max;
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    fn paint_cross_cell(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        cell: &super::thor_cross::Cell,
        held: Option<super::thor_cross::Side>,
        touch: bool,
    ) {
        let r = cell.rect;
        let side = super::thor_cross::Side::from_index(cell.index / 8);
        let (name, face, dim) = self
            .cross_slots
            .get(cell.index as usize)
            .map(|slot| {
                let dim = w.map(|world| cross_dim(&slot.face, world)).unwrap_or(super::thor_cross::Dim::Ready);
                (slot.name.clone(), slot.face, dim)
            })
            .unwrap_or_else(|| (String::new(), super::thor_cross::Face::default(), super::thor_cross::Dim::Ready));
        let edge = if held.is_some() && held == side { [0.95, 0.78, 0.28, 1.0] } else { [0.45, 0.48, 0.55, 1.0] };
        gu.rect(r[0], r[1], r[2], r[3], [0.10, 0.12, 0.18, 0.94]);
        let b = 1.5;
        gu.rect(r[0], r[1], r[2], b, edge);
        gu.rect(r[0], r[1] + r[3] - b, r[2], b, edge);
        gu.rect(r[0], r[1], b, r[3], edge);
        gu.rect(r[0] + r[2] - b, r[1], b, r[3], edge);
        if !name.is_empty() {
            let icon = (r[2] * 0.46).max(8.0);
            self.paint_cross_icon(gu, w, &face, r[0] + (r[2] - icon) / 2.0, r[1] + 4.0, icon);
            if dim != super::thor_cross::Dim::Ready {
                gu.rect(r[0], r[1], r[2], r[3], [0.02, 0.02, 0.05, 0.55]);
            }
            if let super::thor_cross::Dim::Recast(secs) = dim {
                let text = super::thor_cross::recast_text(secs);
                gu.companion_text(&text, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 - 8.0, 1, YELLOW);
            }
            let label = fit_label(gu, &name, (r[2] - 4.0).max(1.0));
            gu.companion_text_scaled(&label, r[0] + r[2] / 2.0, r[1] + r[3] - 16.0, 1, WHITE, 0.72);
        }
        let hint = super::thor_cross::BUTTON_HINT[(cell.index % 8) as usize];
        gu.companion_text(hint, r[0] + 2.0, r[1] + 1.0, 0, GREY);
        if held.is_some() && held != side {
            gu.rect(r[0], r[1], r[2], r[3], [0.0, 0.0, 0.0, 0.35]);
        }
        // The cells themselves are not buttons on the overlay. The card hit swallows taps that land on it.
        if touch {
            self.hits.push((r, Kind::Cross(cell.index)));
            self.cross_cells.push((cell.index, r));
        }
    }

    fn paint_cross_icon(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        face: &super::thor_cross::Face,
        x: f32,
        y: f32,
        size: f32,
    ) {
        if let Some(id) = face.item {
            let cache = w.and_then(|world| world.item_info.as_deref().map(|c| c as &dyn ItemInfo));
            self.icon(gu, cache, id, x, y, size);
            return;
        }
        let Some(world) = w else { return };
        let icon = if let Some(id) = face.spell {
            super::lua::window::Icon::Spell(id)
        } else if let Some(id) = face.ability {
            super::lua::window::Icon::Ability(id)
        } else {
            return;
        };
        let Some((lib, idx)) = icon.sprite(world) else { return };
        let sw = gu.sprite_width(lib, idx).max(1.0);
        let sh = gu.sprite_height(lib, idx).max(1.0);
        let s = size / sw.max(sh);
        gu.sprite_scaled(lib, idx, x, y, s, s, 0x8080_8080);
    }

    fn blue_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let names = blue_family_names(gu);
        // Take the cached page out so this paint can borrow it without copying every card line.
        let keep = w.is_some();
        let page = match w {
            Some(world) => {
                let key =
                    super::thor_blue::page_stamp(world, self.blue_chip, self.blue_family, layout.size, gu.draws_ttf());
                if self.blue_key != key || self.blue_cached.is_none() {
                    // The header is fitted with the face this skin draws. Retail is the DAT font.
                    let mut measure = |s: &str| gu.text_width(s);
                    let built = super::thor_blue::open_page(
                        world,
                        &names,
                        self.blue_chip,
                        self.blue_family,
                        layout.size,
                        &mut measure,
                    );
                    self.blue_key = key;
                    self.blue_cached = Some(built);
                }
                self.blue_cached.take().unwrap_or_else(super::thor_blue::Page::empty)
            }
            None => super::thor_blue::Page::empty(),
        };
        self.blue_ids = page.rows.iter().map(|r| r.id).collect();
        self.blue_fams = page.families.clone();
        self.blue_row_n = page.rows.len();
        self.clamp_blue_focus(layout);
        let laid = |scroll| {
            super::thor_blue::layout(
                layout.body,
                layout.target,
                layout.gap,
                layout.size,
                page.rows.len(),
                scroll,
                self.nav_clear,
            )
        };
        let geom = laid(self.scroll);
        self.page_max = (geom.content_h - geom.list[3]).max(0.0);
        let scroll = self.scroll.clamp(0.0, self.page_max);
        let geom = if (scroll - self.scroll).abs() > 0.5 {
            self.scroll = scroll;
            laid(self.scroll)
        } else {
            self.scroll = scroll;
            geom
        };
        for (i, line) in page.header.split('\n').enumerate() {
            let y = geom.header[1] + i as f32 * 16.0;
            if y + 16.0 > geom.header[1] + geom.header[3] + 1.0 {
                break;
            }
            gu.companion_text(&fit_label(gu, line, geom.header[2] - 8.0), geom.header[0] + 4.0, y, 0, WHITE);
        }
        for (i, r) in geom.chips.iter().enumerate().take(geom.chip_n as usize) {
            let label = blue_chip_label(i, self.blue_family, &names, r[2]);
            let on =
                i as u8 == self.blue_chip || (i == super::thor_blue::CHIP_FAMILY as usize && self.blue_family != 0);
            let ink = if on { YELLOW } else { WHITE };
            self.hits.push((*r, Kind::JobChip(i as u8)));
            gu.companion_text(&fit_label(gu, &label, r[2] - 8.0), r[0] + r[2] * 0.5, r[1] + 2.0, 1, ink);
        }
        self.hits.push((geom.list, Kind::List));
        gu.parts().0.set_clip(Some(geom.list));
        if page.rows.is_empty() && !page.mode_note.is_empty() {
            gu.companion_text(&page.mode_note, geom.list[0] + 4.0, geom.list[1] + 4.0, 0, GREY);
        }
        for placed in &geom.rows {
            let Some(row) = page.rows.get(placed.index) else { continue };
            let title = fit_label(gu, &row.title, placed.rect[2] - 8.0);
            gu.companion_text(&title, placed.rect[0] + 4.0, placed.text_y, 0, WHITE);
            if matches!(geom.mode, super::thor_blue::PageMode::Wrap) && placed.advice_y > 0.0 && !row.advice.is_empty()
            {
                let advice = fit_label(gu, &row.advice, placed.rect[2] - 8.0);
                gu.companion_text(&advice, placed.rect[0] + 4.0, placed.advice_y, 0, GREY);
            }
            if let Some(id) = u16::try_from(placed.index).ok() {
                self.hits.push((placed.rect, Kind::JobRow(id)));
            }
        }
        gu.parts().0.set_clip(None);
        if let Some(id) = self.blue_card {
            if let Some(row) = page.rows.iter().find(|r| r.id == id) {
                self.paint_blue_card(gu, layout, &row.card);
            } else {
                self.blue_card = None;
            }
        }
        if keep {
            self.blue_cached = Some(page);
        }
    }

    /// The spell card. Same plate and close square as a Bestiary card. Opening it sends nothing.
    fn paint_blue_card(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout, lines: &[String]) {
        let bar = self.current_nav(layout);
        let help = thor_logic::help_page(layout, bar.occlude);
        let probe = super::thor_bestiary::card_plate(help.body, help.target, 1);
        let text_w = (probe[2] - 16.0).max(1.0);
        let mut measure = |s: &str| gu.text_width(s);
        let wrapped = super::thor_blue::wrap_lines(lines, text_w, &mut measure);
        let step = super::thor_blue::card_step(help.target);
        // One extra row keeps the close control's band, so the text can start under the X.
        self.blue_lines = super::thor_blue::plate_rows(wrapped.len(), step).saturating_add(1);
        let plate = super::thor_bestiary::card_plate(help.body, help.target, self.blue_lines);
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        draw_popup_scrim(gu, lw, lh);
        // Body close, then the plate, then the X. A tap on the text is the plate, not a row under it.
        self.hits.push((layout.body, Kind::Close));
        self.hits.push((plate, Kind::List));
        draw_ffxi_window(gu, plate);
        let close = super::thor_bestiary::close_at(plate, help.target);
        let inner_top = super::thor_blue::card_text_top(plate, close);
        let inner_h = (plate[1] + plate[3] - 8.0 - inner_top).max(step);
        let content = wrapped.len() as f32 * step;
        self.blue_max = (content - inner_h).max(0.0);
        self.blue_scroll = self.blue_scroll.clamp(0.0, self.blue_max);
        let clip = [plate[0] + 8.0, inner_top, (plate[2] - 16.0).max(1.0), inner_h];
        gu.parts().0.set_clip(Some(clip));
        let mut y = inner_top - self.blue_scroll;
        for line in &wrapped {
            if y + step > clip[1] && y < clip[1] + clip[3] {
                gu.companion_text(&fit_label(gu, line, clip[2]), clip[0], y, 0, WHITE);
            }
            y += step;
        }
        gu.parts().0.set_clip(None);
        self.paint_close_x(gu, plate, close, Kind::Close);
    }

    /// Down and up walk every spell row. The list scrolls so the focused row stays on the page.
    /// At either end the normal step takes over, so the hand can leave the list.
    fn nudge_blue(&mut self, d: super::thor_focus::Dir, layout: &thor_logic::ScreenLayout) -> bool {
        if self.tab != super::thor_logic::BLUE_TAB || self.blue_card.is_some() || self.blue_row_n == 0 {
            return false;
        }
        let Some(super::thor_focus::Wid::JobRow(cur)) = self.focus else { return false };
        let vertical = matches!(d, super::thor_focus::Dir::Up | super::thor_focus::Dir::Down);
        if !vertical {
            return false;
        }
        // A touch filter can leave the hand on a row the new list does not have.
        if (cur as usize) >= self.blue_row_n {
            self.clamp_blue_focus(layout);
            return true;
        }
        let next = if matches!(d, super::thor_focus::Dir::Down) {
            let i = cur as usize + 1;
            if i >= self.blue_row_n {
                return false;
            }
            i
        } else if cur == 0 {
            return false;
        } else {
            cur as usize - 1
        };
        self.reveal_blue_row(next, layout);
        self.focus = Some(super::thor_focus::Wid::JobRow(next as u16));
        true
    }

    /// The focused row index stays inside the list. A filter that shortens the list lands on the last row.
    fn clamp_blue_focus(&mut self, layout: &thor_logic::ScreenLayout) {
        let Some(super::thor_focus::Wid::JobRow(cur)) = self.focus else { return };
        if self.blue_row_n == 0 || (cur as usize) < self.blue_row_n {
            return;
        }
        let last = self.blue_row_n - 1;
        self.focus = Some(super::thor_focus::Wid::JobRow(last as u16));
        self.reveal_blue_row(last, layout);
    }

    fn reveal_blue_row(&mut self, index: usize, layout: &thor_logic::ScreenLayout) {
        let row_h = super::thor_blue::row_height(layout.size, layout.target, layout.gap);
        let gap = layout.gap.max(0.0);
        let step = row_h + gap;
        let top = super::thor_blue::list_top(layout.body, layout.target, layout.gap, layout.size);
        let room = (layout.body[1] + layout.body[3] - top).max(1.0);
        let list_h = (room - self.nav_clear.max(0.0)).clamp(1.0, room);
        let y = index as f32 * step;
        let row_bot = y + row_h;
        if y < self.scroll {
            self.scroll = y;
        } else if row_bot > self.scroll + list_h {
            self.scroll = (row_bot - list_h).max(0.0);
        }
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        self.hits_stale = true;
    }

    fn blue_chip_tap(&mut self, i: u8) {
        if i == super::thor_blue::CHIP_FAMILY {
            self.blue_family = super::thor_blue::next_family(self.blue_family, &self.blue_fams);
            self.blue_family_tapped = true;
        } else {
            let next = super::thor_blue::chip_id(i);
            if self.blue_chip == next {
                return;
            }
            self.blue_chip = next;
            self.blue_chip_tapped = true;
        }
        self.scroll = 0.0;
        self.hits_stale = true;
        self.blue_card = None;
    }

    /// Opens the spell card. The list sends nothing.
    fn blue_open(&mut self, i: u16) {
        let Some(&id) = self.blue_ids.get(i as usize) else { return };
        self.blue_card = if self.blue_card == Some(id) { None } else { Some(id) };
        self.blue_scroll = 0.0;
        self.hits_stale = true;
    }

    fn pets_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let mut page = w.map(super::thor_pets::snapshot).unwrap_or_else(super::thor_pets::Page::empty);
        if let Some(world) = w {
            let (main, sub) = world.stats.as_ref().map(|s| (s.main.0, s.sub.0)).unwrap_or((0, 0));
            if super::thor_pets::is_pup(main, sub) {
                let extra = super::thor_pets::panel_lines(&self.pup_panel(world));
                if !extra.is_empty() {
                    let mut job = extra;
                    job.append(&mut page.job);
                    page.job = job;
                }
            }
        }
        if self.pup_reveal {
            self.pup_reveal = false;
            let step = layout.target + layout.gap;
            self.scroll = match super::thor_pets::page_mode(layout.size) {
                super::thor_pets::PageMode::Column if !page.commands.is_empty() => page.commands.len() as f32 * step,
                _ => 0.0,
            };
        }
        let geom = super::thor_pets::layout(
            layout.body,
            layout.target,
            layout.gap,
            layout.size,
            page.commands.len(),
            page.job.len(),
            self.pets_chip,
            self.scroll,
            self.nav_clear,
        );
        self.pet_cmd_n = page.commands.len();
        self.pet_job_n = page.job.len();
        // `layout` already shortened the list by `nav_clear`. Adding it again over-scrolls into empty space.
        self.page_max = (geom.content_h - geom.list[3]).max(0.0);
        let scroll = self.scroll.clamp(0.0, self.page_max);
        let geom = if (scroll - self.scroll).abs() > 0.5 {
            self.scroll = scroll;
            super::thor_pets::layout(
                layout.body,
                layout.target,
                layout.gap,
                layout.size,
                page.commands.len(),
                page.job.len(),
                self.pets_chip,
                self.scroll,
                self.nav_clear,
            )
        } else {
            self.scroll = scroll;
            geom
        };
        self.pet_rows = super::thor_pets::visible_lines(&page, geom.mode, self.pets_chip);
        // The rows just stored are the paint the next taps read. A loadout action from the previous paint is finished.
        self.pup_painted();
        gu.companion_text(
            &fit_label(gu, &page.header, geom.header[2] - 8.0),
            geom.header[0] + 4.0,
            geom.header[1],
            0,
            WHITE,
        );
        if geom.detail[3] > 1.0 && !page.detail.is_empty() {
            gu.companion_text(
                &fit_label(gu, &page.detail, geom.detail[2] - 8.0),
                geom.detail[0] + 4.0,
                geom.detail[1],
                0,
                GREY,
            );
        }
        if let (Some(hpp), Some(mpp)) = (page.hpp, page.mpp)
            && geom.detail[3] > 1.0
        {
            let y = geom.header[1] + geom.header[3] - 6.0;
            let w = (geom.header[2] * 0.22).min(80.0);
            self.pet_bar(gu, geom.header[0] + 4.0, y, w, hpp as f32 / 100.0, [0.25, 0.75, 0.30, 1.0]);
            self.pet_bar(gu, geom.header[0] + 8.0 + w, y, w, mpp as f32 / 100.0, [0.30, 0.45, 0.85, 1.0]);
        }
        for (i, r) in geom.chips.iter().enumerate().take(geom.chip_n as usize) {
            let label = if i == 0 { "Commands" } else { "Job" };
            let ink = if i as u8 == self.pets_chip { YELLOW } else { WHITE };
            self.hits.push((*r, Kind::JobChip(i as u8)));
            gu.companion_text(label, r[0] + r[2] * 0.5, r[1] + 2.0, 1, ink);
        }
        // Empty list space, including the gap between rows, still takes the wheel.
        self.hits.push((geom.list, Kind::List));
        gu.parts().0.set_clip(Some(geom.list));
        for placed in geom.commands.iter().chain(geom.job.iter()) {
            let Some(line) = self.pet_rows.get(placed.index) else { continue };
            let ink = if line.red {
                RED
            } else if line.dim {
                GREY
            } else {
                WHITE
            };
            let label = fit_label(gu, &line.text, placed.rect[2] - 8.0);
            gu.companion_text(&label, placed.rect[0] + 4.0, placed.text_y, 0, ink);
            if let Some(id) = u16::try_from(placed.index).ok() {
                self.hits.push((placed.rect, Kind::JobRow(id)));
            }
        }
        gu.parts().0.set_clip(None);
    }

    fn pet_bar(&self, gu: &mut GameUi, x: f32, y: f32, w: f32, fill: f32, color: [f32; 4]) {
        gu.rect(x, y, w, 4.0, [0.15, 0.15, 0.18, 1.0]);
        gu.rect(x, y, w * fill.clamp(0.0, 1.0), 4.0, color);
    }

    /// One command, the same path an emote uses. A dimmed row and a two-hour that was only tapped do nothing.
    /// A pad confirm is a tap, so it does not run a two-hour. Apply follows `thor_pets_tap`. Saving, renaming,
    /// deleting and viewing a loadout do not.
    fn pet_run(&mut self, w: Option<&mut super::World>, i: u16, held: bool) {
        if self.tab != super::thor_logic::PETS_TAB {
            return;
        }
        let Some(line) = self.pet_rows.get(i as usize).cloned() else { return };
        if line.act != super::thor_pets::Act::None {
            let Some(world) = w else { return };
            self.pup_act(world, &line);
            return;
        }
        if line.command.is_empty() || !super::thor_pets::tap_runs(self.pets_tap, held, line.dim, line.timer) {
            return;
        }
        #[cfg(test)]
        self.pet_sent.push(line.command.clone());
        if let Some(world) = w {
            self.run_emote(world, &line.command);
        }
    }

    /// The loadout block, from the book and the automaton the world has now. Drawing it sends nothing.
    fn pup_panel(&self, w: &impl PupSrc) -> super::thor_pets::Panel {
        let side = w.side();
        let slots = side.and_then(|s| w.slots(s));
        let activated = side.is_some_and(|s| w.activated(s));
        let retail = w.playonline_locked();
        let tap_off = !self.pets_tap && self.pup_apply.is_none();
        let refusal = if tap_off {
            super::thor_pets::TAP_HINT.to_string()
        } else if retail {
            super::thor_pets::Stop::Retail.text().to_string()
        } else if activated {
            w.refusal_line()
        } else {
            String::new()
        };
        let loadouts = self
            .pup_book
            .rows
            .iter()
            .map(|row| {
                let parts = (0..14)
                    .filter_map(|slot| {
                        let byte = row.slots[slot];
                        if byte == 0 {
                            return None;
                        }
                        let missing = side.is_none_or(|s| !w.owned(s, slot, byte));
                        Some(super::thor_pets::PartLine { text: self.part_label(w, slot, byte), missing })
                    })
                    .collect();
                super::thor_pets::LoadoutView { name: row.name.clone(), parts }
            })
            .collect();
        let ask = self
            .pup_ask
            .as_ref()
            .map(|who| {
                let names = super::thor_pets::missing_parts(
                    who.slots,
                    |slot, byte| side.is_some_and(|s| w.owned(s, slot, byte)),
                    |slot, byte| self.part_label(w, slot, byte),
                );
                if names.is_empty() { String::new() } else { super::thor_pets::ask_line(&names) }
            })
            .unwrap_or_default();
        super::thor_pets::Panel {
            loadouts,
            applying: self.pup_apply.as_ref().map(|a| a.progress()),
            ask,
            draft: self.pup_draft.clone(),
            shift: self.pup_shift,
            refusal,
            dim_apply: tap_off || retail || activated || slots.is_none(),
            note: self.pup_note.clone(),
            picked: self.pup_pick,
            full: self.pup_book.rows.len() >= super::thor_pets::LOADOUT_CAP,
        }
    }

    fn part_label(&self, w: &impl PupSrc, slot: usize, byte: u8) -> String {
        super::pupset::slot_item(slot, byte)
            .map(|id| w.item_name(id))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("part {byte}"))
    }

    /// Folded into the Pets frame hash only. Another tab does not repaint when a step advances.
    pub(super) fn pup_bits(&self) -> u64 {
        let fold = |h: u64, v: u64| h.wrapping_mul(0x100000001b3).wrapping_add(v);
        let mut h = self.pup_book.rows.len() as u64;
        h = fold(h, self.pup_pick.unwrap_or(0xff) as u64);
        h = fold_pup_who(h, self.pup_ask.as_ref());
        h = fold_pup_who(h, self.pup_rename.as_ref());
        h = fold(h, self.pup_apply.as_ref().map(|a| a.progress().0 as u64).unwrap_or(0));
        h = fold(h, self.pup_apply.as_ref().map(|a| a.progress().1 as u64).unwrap_or(0));
        h = fold(h, self.pup_shift as u64);
        h = fold(h, (self.pup_book.bad || self.pup_book.hold) as u64);
        if let Some(draft) = &self.pup_draft {
            let mut d = 1u64;
            for b in draft.bytes().take(64) {
                d = d.wrapping_mul(131).wrapping_add(b as u64);
            }
            h = fold(h, d);
        }
        let mut note = 0u64;
        for b in self.pup_note.bytes().take(80) {
            note = note.wrapping_mul(131).wrapping_add(b as u64);
        }
        h = fold(h, note);
        for row in self.pup_book.rows.iter().take(super::thor_pets::LOADOUT_CAP) {
            let mut name = 0u64;
            for b in row.name.bytes() {
                name = name.wrapping_mul(131).wrapping_add(b as u64);
            }
            h = fold(h, name);
            for b in row.slots {
                h = fold(h, b as u64);
            }
        }
        h
    }

    /// The Blue Magic chip, family and open card. Mixed on that tab only, with the world wake.
    pub(super) fn blue_bits(&self) -> u64 {
        let fold = |h: u64, v: u64| h.wrapping_mul(0x100000001b3).wrapping_add(v);
        let mut h = fold(0, self.blue_chip as u64);
        h = fold(h, self.blue_family as u64);
        h = fold(h, self.blue_card.unwrap_or(0) as u64);
        fold(h, self.blue_scroll as u32 as u64)
    }

    /// One look at the queue, before the companion decides to skip an idle frame.
    /// A zone or job change is not a Cancel: the gate names it. A Mog House keeps `pos_zone`.
    pub(super) fn tick_pup(&mut self, w: &mut impl PupSrc, now: std::time::Instant) -> bool {
        let mut wake = self.ensure_pup(w, now);
        let (main, sub) = w.jobs();
        let house = w.in_house();
        let entered = w.zone_gen();
        let zoned = w.zoning()
            || self.pup_zone.is_some_and(|z| z != w.zone())
            || self.pup_gen.is_some_and(|g| g != entered)
            || self.pup_house.is_some_and(|h| h != house);
        let jobbed = self.pup_job.is_some_and(|j| j != (main, sub));
        if zoned || jobbed {
            self.pup_ask = None;
            self.close_pup_pad();
            wake = true;
        }
        if w.zone() != 0 {
            self.pup_zone = Some(w.zone());
        }
        self.pup_gen = Some(entered);
        self.pup_house = Some(house);
        self.pup_job = Some((main, sub));
        if self.pup_apply.is_some() {
            wake |= self.pump_pup(w, now);
        } else {
            self.pup_cancel = false;
        }
        wake
    }

    fn ensure_pup(&mut self, w: &impl PupSrc, now: std::time::Instant) -> bool {
        if cfg!(test) || w.char_name().is_empty() {
            return false;
        }
        let who = super::thor_pets::character_key(w.world_name(), w.char_name());
        if self.pup_book.who == who {
            if self.pup_book.dirty {
                let path = self.pup_book.path.clone();
                super::thor_pets::flush(&mut self.pup_book, &path, now, false);
            }
            return false;
        }
        if self.pup_book.dirty && !self.pup_book.path.as_os_str().is_empty() {
            let path = self.pup_book.path.clone();
            super::thor_pets::flush(&mut self.pup_book, &path, now, true);
        }
        let path = super::thor_pets::record_path(w.world_name(), w.char_name());
        let mut loaded = super::thor_pets::load_at(&path);
        loaded.who = who;
        loaded.path = path;
        if loaded.hold {
            self.pup_note = "The old loadout file could not be read, so it was left in place.".into();
        } else if loaded.bad {
            self.pup_note = "The old loadout file could not be read and was kept aside.".into();
        } else {
            self.pup_note.clear();
        }
        self.pup_book = loaded;
        self.pup_apply = None;
        self.pup_ask = None;
        self.pup_pick = None;
        self.close_pup_pad();
        self.pup_cancel = false;
        true
    }

    fn flush_pup_now(&mut self) {
        if cfg!(test) || !self.pup_book.dirty || self.pup_book.path.as_os_str().is_empty() {
            return;
        }
        let path = self.pup_book.path.clone();
        super::thor_pets::flush(&mut self.pup_book, &path, std::time::Instant::now(), true);
    }

    /// Send at most the one step [`thor_pets::pump`] asked for, and only after it has checked the gate.
    fn pump_pup(&mut self, w: &mut impl PupSrc, now: std::time::Instant) -> bool {
        let side = self.pup_apply.as_ref().map(|a| a.side()).unwrap_or(0);
        let (main, sub) = w.jobs();
        let slots = w.slots(side);
        let live = super::thor_pets::Live {
            now,
            zone: w.zone(),
            zone_gen: w.zone_gen(),
            zoning: w.zoning(),
            house: w.in_house(),
            main,
            sub,
            activated: side <= 1 && w.activated(side),
            retail_locked: w.playonline_locked(),
            cancel: self.pup_cancel,
            slots,
            bonus: w.bonus(side),
            throttle_ready: w.throttle_ready(),
            panel: self.pets_on,
        };
        let decision = super::thor_pets::pump(self.pup_apply.as_mut(), &live, |id| w.rec(id).map(|(_, n)| n));
        self.pup_cancel = false;
        match decision {
            super::thor_pets::Decision::Wait => false,
            super::thor_pets::Decision::Done => {
                self.pup_apply = None;
                true
            }
            super::thor_pets::Decision::Stop(why) => {
                self.pup_apply = None;
                if why != super::thor_pets::Stop::Cancel {
                    let line = if why == super::thor_pets::Stop::Activated {
                        let text = w.refusal_line();
                        if text.is_empty() { why.text().to_string() } else { text }
                    } else {
                        why.text().to_string()
                    };
                    if !line.is_empty() {
                        self.pup_note = line;
                    }
                }
                true
            }
            super::thor_pets::Decision::Send(step) => {
                let mark = w.sent_at();
                let failed = match step {
                    super::thor_pets::Step::RemoveAll => {
                        w.remove_all(side);
                        None
                    }
                    super::thor_pets::Step::Set { slot, value } => {
                        let item = if value == 0 { 0 } else { super::pupset::slot_item(slot, value).unwrap_or(0) };
                        match w.set_slot(slot, item) {
                            Ok(()) => None,
                            Err("one change a second: wait and call again") => None,
                            Err(e) => Some(e),
                        }
                    }
                };
                if let Some(e) = failed {
                    self.pup_apply = None;
                    self.pup_note = e.to_string();
                    return true;
                }
                if w.sent_at() != mark
                    && let Some(before) = slots
                    && let Some(apply) = self.pup_apply.as_mut()
                {
                    super::thor_pets::note_sent(apply, now, before, step);
                }
                true
            }
        }
    }

    /// The next taps read a new paint. One loadout action is allowed against each paint.
    fn pup_painted(&mut self) {
        self.pup_spent = false;
    }

    fn close_pup_pad(&mut self) {
        self.pup_draft = None;
        self.pup_rename = None;
    }

    /// The row whose name and 14 slot bytes are this loadout. None once it has left the book.
    fn pup_row(&self, who: &PupWho) -> Option<u8> {
        self.pup_book
            .rows
            .iter()
            .position(|r| r.name == who.name && r.slots == who.slots)
            .and_then(|i| u8::try_from(i).ok())
    }

    fn pup_act(&mut self, w: &mut impl PupSrc, line: &super::thor_pets::Line) {
        self.hits_stale = true;
        // The rows on screen are the last paint. Once a queue has started, an ask has opened, the
        // rename pad has opened, or a delete or a save has run, a later loadout tap in this frame
        // is dropped. Yes still answers the question that is already open.
        let loadout_tap = matches!(
            line.act,
            super::thor_pets::Act::Save
                | super::thor_pets::Act::Apply(_)
                | super::thor_pets::Act::Rename
                | super::thor_pets::Act::Delete
        );
        if self.pup_apply.is_some() && (loadout_tap || matches!(line.act, super::thor_pets::Act::AskYes)) {
            return;
        }
        if self.pup_spent && loadout_tap {
            return;
        }
        self.ensure_pup(w, std::time::Instant::now());
        match line.act {
            super::thor_pets::Act::None => {}
            super::thor_pets::Act::Save => self.pup_save(w),
            super::thor_pets::Act::Apply(i) => {
                if line.dim {
                    if self.pets_tap && w.side().is_some_and(|s| w.activated(s)) {
                        w.refuse_out();
                    }
                    return;
                }
                if self.pup_apply.is_none() {
                    self.consider_apply(w, i, true);
                }
            }
            super::thor_pets::Act::Pick(i) => self.pup_pick = Some(i),
            super::thor_pets::Act::Rename => {
                let Some(i) = self.pup_pick else { return };
                let Some(row) = self.pup_book.rows.get(i as usize) else { return };
                let who = PupWho { name: row.name.clone(), slots: row.slots };
                self.pup_draft = Some(who.name.clone());
                self.pup_rename = Some(who);
                self.pup_shift = false;
                self.pup_ask = None;
                self.pup_reveal = true;
                self.pup_spent = true;
            }
            super::thor_pets::Act::Delete => {
                let Some(i) = self.pup_pick else { return };
                if super::thor_pets::delete_at(&mut self.pup_book, i as usize) {
                    self.pup_pick = None;
                    self.pup_note.clear();
                    self.pup_spent = true;
                }
            }
            super::thor_pets::Act::Cancel => {
                self.pup_apply = None;
                self.pup_cancel = false;
                self.pup_note.clear();
            }
            super::thor_pets::Act::AskYes => {
                let Some(who) = self.pup_ask.take() else { return };
                // The row may have moved or left the book since the question opened. A missing one sends nothing.
                let Some(i) = self.pup_row(&who) else { return };
                self.consider_apply(w, i, false);
            }
            super::thor_pets::Act::AskNo => self.pup_ask = None,
            super::thor_pets::Act::Shift => self.pup_shift = !self.pup_shift,
            super::thor_pets::Act::Type(ch) => {
                let shift = self.pup_shift;
                if let Some(draft) = self.pup_draft.as_mut()
                    && draft.chars().count() < 16
                {
                    let ch = if shift && ch.is_ascii_alphabetic() { ch.to_ascii_uppercase() } else { ch };
                    draft.push(ch);
                }
                self.pup_shift = false;
            }
            super::thor_pets::Act::TypeBack => {
                if let Some(draft) = self.pup_draft.as_mut() {
                    draft.pop();
                }
            }
            super::thor_pets::Act::TypeOk => {
                let Some(who) = self.pup_rename.clone() else { return };
                let Some(draft) = self.pup_draft.clone() else { return };
                let Some(i) = self.pup_row(&who) else {
                    self.close_pup_pad();
                    return;
                };
                match super::thor_pets::rename_at(&mut self.pup_book, i as usize, &draft) {
                    Ok(()) => self.close_pup_pad(),
                    Err(e) => self.pup_note = e.into(),
                }
            }
            super::thor_pets::Act::DraftCancel => self.close_pup_pad(),
        }
    }

    fn pup_save(&mut self, w: &impl PupSrc) {
        // The tap was a save, including one that only leaves a note. A second tap waits for the next paint.
        self.pup_spent = true;
        let Some(side) = w.side() else {
            self.pup_note = super::thor_pets::Stop::NoBlock.text().into();
            return;
        };
        let Some(slots) = w.slots(side) else {
            self.pup_note = super::thor_pets::Stop::NoBlock.text().into();
            return;
        };
        match super::thor_pets::insert_current(&mut self.pup_book, slots) {
            Ok(i) => {
                self.pup_pick = u8::try_from(i).ok();
                self.pup_note.clear();
            }
            Err(e) => self.pup_note = e.into(),
        }
    }

    /// `ask` shows the missing-part question first. Yes calls this with `ask` clear, and the same
    /// whole-set check runs on what is left. Nothing is sent unless every remaining part fits.
    fn consider_apply(&mut self, w: &mut impl PupSrc, index: u8, ask: bool) {
        if !self.pets_tap {
            self.pup_note = super::thor_pets::TAP_HINT.into();
            return;
        }
        if w.playonline_locked() {
            self.pup_note = super::thor_pets::Stop::Retail.text().into();
            return;
        }
        let Some(side) = w.side() else {
            self.pup_note = super::thor_pets::Stop::NoBlock.text().into();
            return;
        };
        if w.activated(side) {
            w.refuse_out();
            return;
        }
        let Some(current) = w.slots(side) else {
            self.pup_note = super::thor_pets::Stop::NoBlock.text().into();
            return;
        };
        let Some(row) = self.pup_book.rows.get(index as usize) else { return };
        let saved = row.slots;
        let name = row.name.clone();
        if ask {
            let missing = super::thor_pets::missing_parts(
                saved,
                |slot, byte| w.owned(side, slot, byte),
                |slot, byte| self.part_label(w, slot, byte),
            );
            if !missing.is_empty() {
                self.pup_ask = Some(PupWho { name, slots: saved });
                self.pup_pick = Some(index);
                self.pup_reveal = true;
                self.pup_spent = true;
                return;
            }
        }
        let desired = super::thor_pets::desired_slots(current, saved, |slot, byte| w.owned(side, slot, byte));
        if current == desired {
            self.pup_ask = None;
            self.pup_note = "Already set".into();
            return;
        }
        if let Some(line) = super::thor_pets::reject_set(
            desired,
            w.bonus(side),
            |id| w.rec(id),
            |slot, byte| self.part_label(w, slot, byte),
        ) {
            self.pup_ask = None;
            self.pup_note = line;
            return;
        }
        let (main, sub) = w.jobs();
        let now = std::time::Instant::now();
        match super::thor_pets::begin(
            current,
            desired,
            w.bonus(side),
            |id| w.rec(id).map(|(_, n)| n),
            w.zone(),
            main,
            sub,
            side,
        ) {
            Some(mut apply) => {
                apply.arm(now, w.zone_gen(), w.in_house(), name);
                self.pup_apply = Some(apply);
                self.pup_ask = None;
                self.pup_note.clear();
                self.pup_cancel = false;
                self.pup_reveal = true;
                self.pup_spent = true;
            }
            None => {
                self.pup_ask = None;
                let slot = (0..14).find(|i| desired[*i] != current[*i]).unwrap_or(0);
                let byte = desired[slot];
                self.pup_note = format!("Doesn't fit: {}", self.part_label(w, slot, byte));
            }
        }
    }

    fn bestiary_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let (list, buttons) = super::thor_bestiary::bar(layout.body, layout.target, layout.gap);
        self.hits.push((list, Kind::List));
        if let Some(world) = w {
            self.sync_bestiary(world);
        }
        let family_owned = if self.beast_family == 0 || self.beast_family_name.is_empty() {
            "Family".to_string()
        } else {
            self.beast_family_name.clone()
        };
        let labels = [
            if self.beast_all { "All zones" } else { "This zone" },
            family_owned.as_str(),
            if self.beast_nm { "NMs" } else { "All" },
        ];
        for (i, r) in buttons.iter().enumerate() {
            self.button(gu, *r, &fit_label(gu, labels[i], r[2] - 8.0), Kind::Beast(i as u8));
        }
        if w.is_none() {
            self.close_beast_card();
            self.page_max = 0.0;
            return;
        }
        gu.parts().0.set_clip(Some(list));
        let row_h = super::thor_bestiary::row_height(layout.target);
        let scroll = self.scroll;
        let note = !self.beast_note.is_empty();
        let slots = 1 + usize::from(note) + self.beast_rows.len();
        for slot in 0..slots {
            let Some(rect) = super::thor_bestiary::row_rect(list, row_h, scroll, slot) else { continue };
            let mid = rect[1] + (row_h - 16.0).max(0.0) / 2.0;
            if slot == 0 {
                let label = fit_label(gu, &self.beast_head, (list[2] - 16.0).max(1.0));
                gu.companion_text(&label, list[0] + 8.0, mid, 0, WHITE);
            } else if note && slot == 1 {
                let label = fit_label(gu, &self.beast_note, (list[2] - 16.0).max(1.0));
                gu.companion_text(&label, list[0] + 8.0, mid, 0, WHITE);
            } else {
                let at = slot - 1 - usize::from(note);
                let painted = self.beast_rows.get(at).map(|row| (row.unseen, row.name.clone(), row.status.clone()));
                if let Some((unseen, name, status)) = painted {
                    self.paint_beast_row(gu, list, rect, unseen, &name, &status, mid, at);
                }
            }
        }
        gu.parts().0.set_clip(None);
        self.page_max = (super::thor_bestiary::list_content_h(slots, row_h) - list[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        self.paint_beast_card(gu, w, layout);
    }

    /// A dot and the name, with the short status on the right. The name is fitted; the status is not.
    fn paint_beast_row(
        &mut self,
        gu: &mut GameUi,
        list: [f32; 4],
        rect: [f32; 4],
        unseen: bool,
        name: &str,
        status: &str,
        mid: f32,
        index: usize,
    ) {
        let cy = rect[1] + rect[3] / 2.0;
        let ink = if unseen {
            [0.35, 0.35, 0.4, 1.0]
        } else if status.starts_with('x') {
            [0.95, 0.78, 0.25, 1.0]
        } else {
            [0.72, 0.78, 0.86, 1.0]
        };
        let rad = if unseen { (rect[3] * 0.28).max(6.0) } else { (rect[3] * 0.22).max(5.0) };
        disc(gu, [list[0] + 16.0, cy], rad, ink);
        let status_w = if status.is_empty() { 0.0 } else { gu.text_width(status) + 8.0 };
        let name_x = list[0] + 28.0;
        let right = list[0] + list[2] - 8.0;
        let room = (right - status_w - name_x).max(1.0);
        let label = fit_label(gu, name, room);
        gu.companion_text(&label, name_x, mid, 0, WHITE);
        if !status.is_empty() {
            let ink = if status.starts_with('x') { YELLOW } else { GREY };
            gu.companion_text(status, (right - gu.text_width(status)).max(name_x), mid, 0, ink);
        }
        if let Some(id) = u16::try_from(index).ok()
            && let Some(hit) = clip_row(list, rect)
        {
            self.hits.push((hit, Kind::BeastRow(id)));
        }
    }

    /// A solid plate over the page, the same kind of card as a treasure item. X, a tap outside, or Back closes it.
    fn paint_beast_card(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let Some(pick) = self.beast_card.clone() else { return };
        let Some(world) = w else {
            self.close_beast_card();
            return;
        };
        let cat = super::gmdata::catalog();
        let Some(detail) = super::thor_bestiary::detail(&world.bestiary, cat.as_deref(), pick.zone, &pick.name) else {
            self.close_beast_card();
            return;
        };
        let copy = super::thor_bestiary::card_copy(&detail);
        let drop_text = super::thor_bestiary::drop_lines(&detail, |id| {
            let table = world.item_info.as_ref().and_then(|c| c.item(id)).map(|it| it.name.clone());
            super::thor_bestiary::drop_item_name(id, table.as_deref())
        });
        let mut measure = |s: &str| gu.text_width(s);
        // `layout` is already the page above the bar, the same rectangle the list uses.
        let geom = super::thor_bestiary::card_layout(
            layout.body,
            layout.target,
            &copy.title,
            &copy.lines,
            &drop_text,
            &mut measure,
        );
        self.beast_lines = geom.rows.max(1);
        self.beast_max = geom.max_scroll;
        self.beast_scroll = self.beast_scroll.clamp(0.0, self.beast_max);
        let [_, y, _, fh] = geom.plate;
        // The same window and square X as an item card. A tap outside the plate still closes it.
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        draw_popup_scrim(gu, lw, lh);
        self.hits.push((layout.body, Kind::Close));
        self.hits.push((geom.plate, Kind::List));
        draw_ffxi_window(gu, geom.plate);
        // The title stays in the top band with the close control. The body scrolls under both.
        gu.parts().0.set_clip(Some(geom.plate));
        for line in geom.lines.iter().take(geom.title_n) {
            if line.y + 16.0 < y || line.y > y + fh {
                continue;
            }
            gu.companion_text(&line.text, line.x, line.y, 0, WHITE);
        }
        gu.parts().0.set_clip(Some(geom.body_clip));
        let scroll = self.beast_scroll;
        let clip_top = geom.body_clip[1];
        let clip_bot = geom.body_clip[1] + geom.body_clip[3];
        for line in geom.lines.iter().skip(geom.title_n) {
            let ly = line.y - scroll;
            if ly + 16.0 < clip_top || ly > clip_bot {
                continue;
            }
            gu.companion_text(&line.text, line.x, ly, 0, WHITE);
        }
        for line in &geom.drop_lines {
            let ly = line.y - scroll;
            if ly + 16.0 < clip_top || ly > clip_bot {
                continue;
            }
            gu.companion_text(&line.text, line.x, ly, 0, WHITE);
        }
        gu.parts().0.set_clip(None);
        self.paint_close_x(gu, geom.plate, geom.close, Kind::Close);
    }

    /// The items this paint drew. A finger or a held button leaves the last draw alone, so the
    /// lift still acts on that item and refuses a drop that took the slot.
    fn paint_row_picks(&mut self, picks: &[Option<PoolPick>; 10]) {
        if self.finger_down() || self.press.is_some() {
            return;
        }
        self.row_paint = *picks;
        self.row_held = [false; 10];
    }

    /// The pool: icon, name, quantity, time left, and the high lot. A waiting row has Lot and Pass
    /// on the right; a row already answered shows that instead. A tap on the row body opens the item
    /// card. Lot all, Pass all and Loot Rules stay on the bottom row.
    fn treasure_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        if self.rules_open {
            self.paint_row_picks(&[None; 10]);
            self.paint_rules_sheet(gu, w, layout);
            return;
        }
        let mut chrome = super::thor_loot::pool_chrome(layout.body, layout.target, layout.gap);
        self.lift_pool(layout, &mut chrome);
        let list = chrome.list;
        self.hits.push((list, Kind::List));
        self.pool_rows.clear();
        self.rule_rows.clear();
        let Some(world) = w else {
            self.paint_row_picks(&[None; 10]);
            gu.parts().0.set_clip(Some(list));
            if self.scroll < 4.0 {
                gu.companion_text("Nothing in the treasure pool.", list[0] + 8.0, list[1] + 8.0, 0, WHITE);
            }
            gu.parts().0.set_clip(None);
            self.paint_lot_bar(gu, &chrome);
            self.page_max = 0.0;
            self.scroll = 0.0;
            return;
        };
        if self.pool_at.is_some_and(|pick| {
            world
                .treasure
                .get(pick.slot as usize)
                .is_none_or(|s| s.state != 2 || s.item != pick.item || s.start != pick.start)
        }) {
            self.pool_at = None;
        }
        let rows: Vec<super::thor_loot::PoolSlot> =
            world.treasure.iter().enumerate().map(|(i, s)| super::thor_loot::PoolSlot::from_slot(i as u8, s)).collect();
        let shown = super::thor_loot::listed(&rows);
        gu.parts().0.set_clip(Some(list));
        let now = std::time::Instant::now();
        let row_h = (layout.target * 1.15).max(28.0).min(list[3].max(1.0));
        let icon = (row_h * 0.72).min(layout.target);
        let scroll = self.scroll;
        let mut cy = 4.0_f32;
        let mut picks = [None; 10];
        if shown.is_empty() {
            if row_in(list, cy, row_h, scroll) {
                let y = list[1] + cy - scroll + (row_h - 16.0).max(0.0) / 2.0;
                gu.companion_text("Nothing in the treasure pool.", list[0] + 8.0, y, 0, WHITE);
            }
            cy += row_h;
        }
        let cache = world.item_info.as_deref().map(|c| c as &dyn ItemInfo);
        for slot in &shown {
            if row_in(list, cy, row_h, scroll) {
                let y = list[1] + cy - scroll;
                let rect = [list[0] + 2.0, y, (list[2] - 4.0).max(1.0), row_h];
                let waiting = super::thor_loot::eligible(slot);
                let lead = icon + 8.0;
                let geom = super::thor_loot::pool_row(rect, layout.target, layout.gap, lead, waiting);
                let picked = self.pool_at.is_some_and(|p| p.slot == slot.index && p.item == slot.item);
                if picked {
                    gu.rect(rect[0], rect[1], rect[2], rect[3], [0.25, 0.28, 0.18, 0.55]);
                }
                self.icon(gu, cache, slot.item, rect[0] + 2.0, y + (row_h - icon) / 2.0, icon);
                let name = item_name(world, slot.item);
                let qty = if slot.qty > 1 { format!(" x{}", slot.qty) } else { String::new() };
                let left = match slot.seen {
                    Some(seen) => super::thor_loot::format_left(super::thor_loot::time_left_ms(seen, now)),
                    None => "—".to_string(),
                };
                let mine = if waiting { String::new() } else { format!("  {}", super::thor_loot::mine_label(slot)) };
                let rest = format!("{qty}  {left}  {}{mine}", super::thor_loot::high_label(slot));
                // The name is shortened into the room beside the bubbles. The bubbles shrink only
                // when that room is already down to one glyph.
                let room = geom.name[2].max(1.0);
                let named = fit_label(gu, &name, room);
                let spare = (room - gu.text_width(&named)).max(0.0);
                let label = if spare > 8.0 {
                    let tail = fit_label(gu, &rest, spare);
                    if tail.is_empty() { named } else { format!("{named}{tail}") }
                } else {
                    named
                };
                let text_y = geom.name[1] + (geom.name[3] - 16.0).max(0.0) / 2.0;
                gu.companion_text(&label, geom.name[0], text_y, 0, WHITE);
                let body = clip_row(list, geom.body).unwrap_or([0.0; 4]);
                let lot = if waiting { clip_row(list, geom.lot).unwrap_or([0.0; 4]) } else { [0.0; 4] };
                let pass = if waiting { clip_row(list, geom.pass).unwrap_or([0.0; 4]) } else { [0.0; 4] };
                if body[2] > 1.0 && body[3] > 1.0 {
                    self.hits.push((body, Kind::Pool(slot.index)));
                }
                self.pool_rows.push(PoolRowHit { slot: slot.index, body, lot, pass });
                if waiting {
                    // The body hit is already pushed, so a point on a bubble hits the bubble.
                    self.paint_loot_bubble(gu, lot, "Lot", Kind::RowBubble(slot.index, 0));
                    self.paint_loot_bubble(gu, pass, "Pass", Kind::RowBubble(slot.index, 1));
                    if (slot.index as usize) < picks.len() {
                        picks[slot.index as usize] =
                            Some(PoolPick { slot: slot.index, item: slot.item, start: slot.start });
                    }
                }
            }
            cy += row_h + 2.0;
        }
        // After the rows, so a hold keeps the item the finger went down on.
        self.paint_row_picks(&picks);
        gu.parts().0.set_clip(None);
        self.paint_lot_bar(gu, &chrome);
        self.page_max = (cy - list[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    /// Loot Rules and Loot Tracker, with Back on the bottom edge. Back returns to the pool.
    fn paint_rules_sheet(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        draw_popup_scrim(gu, lw, lh);
        draw_ffxi_window(gu, layout.body);
        let (list, back) = super::thor_loot::rules_sheet(layout.body, layout.target, layout.gap);
        self.hits.push((list, Kind::List));
        self.pool_rows.clear();
        gu.parts().0.set_clip(Some(list));
        let cy = self.paint_loot_rest(gu, w, list, 4.0, layout.target);
        gu.parts().0.set_clip(None);
        self.button(gu, back, "Back", Kind::RulesBack);
        self.page_max = (cy - list[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    /// Lot / Pass and Loot Rules sit after the scrolled rows, so a row that meets them cannot take their taps.
    fn paint_lot_bar(&mut self, gu: &mut GameUi, chrome: &super::thor_loot::PoolChrome) {
        for (i, r) in chrome.lots.iter().enumerate() {
            let label = fit_label(gu, super::thor_loot::LOT_LABELS[i], r[2] - 8.0);
            self.button(gu, *r, &label, Kind::Lot(i as u8));
        }
        let label = fit_label(gu, super::thor_loot::RULES_BUTTON, chrome.rules[2] - 8.0);
        self.button(gu, chrome.rules, &label, Kind::LootRules);
    }

    /// Name, level, health, and the Bestiary lines for the targeted monster. No scrim: the page stays usable.
    fn paint_target_card(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        if !self.target_show || self.target_hide {
            return;
        }
        let Some(world) = w else { return };
        let Some(snap) = super::thor_bestiary::entity_snap(world, self.target_id) else { return };
        if snap.index != self.target_index {
            return;
        }
        let info = super::thor_bestiary::brief(
            &snap,
            world.pos_zone,
            &world.bestiary,
            self.fact_nm,
            self.fact_est,
            self.target_known,
            self.fact_stamp,
            world.item_info.is_some(),
            |id| {
                let table = world.item_info.as_ref().and_then(|c| c.item(id)).map(|it| it.name.clone());
                super::thor_bestiary::drop_item_name(id, table.as_deref())
            },
        );
        let geom = self.target_geom(layout);
        if geom.hidden {
            return;
        }
        draw_ffxi_window(gu, geom.card);
        self.hits.push((geom.card, Kind::TargetCard));
        let row_y = |r: [f32; 4]| r[1] + (r[3] - 14.0).max(0.0) * 0.5;
        let level_w = gu.text_width(&info.level);
        let name_room = (geom.title[2] - level_w - 6.0).max(0.0);
        let teaches = super::thor_blue::notice_line(world, self.blue_notice);
        let shown = if geom.one_line && teaches.is_some() {
            super::thor_blue::marked_name(&info.name)
        } else {
            info.name.clone()
        };
        let name = fit_label(gu, &shown, name_room);
        gu.companion_text(&name, geom.title[0], row_y(geom.title), 0, WHITE);
        let level_x = geom.title[0] + geom.title[2] - level_w;
        gu.companion_text(&info.level, level_x.max(geom.title[0]), row_y(geom.title), 0, WHITE);
        if geom.one_line {
            return;
        }
        gu.rect(geom.bar[0], geom.bar[1], geom.bar[2], geom.bar[3], [0.12, 0.12, 0.16, 1.0]);
        let fill = geom.bar[2] * (info.hpp.min(100) as f32 / 100.0);
        if fill > 0.5 {
            let ink = if info.hpp > 75 {
                [0.35, 0.75, 0.35, 1.0]
            } else if info.hpp > 25 {
                [0.85, 0.75, 0.25, 1.0]
            } else {
                [0.80, 0.28, 0.22, 1.0]
            };
            gu.rect(geom.bar[0], geom.bar[1], fill, geom.bar[3], ink);
        }
        let hp = fit_label(gu, &format!("{}%", info.hpp), geom.hp[2]);
        gu.companion_text(&hp, geom.hp[0], row_y(geom.hp), 0, WHITE);
        let stats = fit_label(gu, &info.stats, geom.stats[2]);
        gu.companion_text(&stats, geom.stats[0], row_y(geom.stats), 0, WHITE);
        let mut y = geom.drops[1];
        let mut drops = info.drops.clone();
        if let Some(line) = teaches {
            drops.insert(0, super::thor_bestiary::DropLine { name: line, tail: String::new() });
        }
        for line in drops.iter().take(geom.drop_n as usize) {
            if y + 12.0 > geom.drops[1] + geom.drops[3] + 0.5 {
                break;
            }
            if line.tail.is_empty() {
                let text = fit_label(gu, &line.name, geom.drops[2]);
                gu.companion_text(&text, geom.drops[0], y, 0, WHITE);
            } else {
                let tail_w = gu.text_width(&line.tail);
                let room = (geom.drops[2] - tail_w - 6.0).max(0.0);
                let item = fit_label(gu, &line.name, room);
                gu.companion_text(&item, geom.drops[0], y, 0, WHITE);
                let tail_x = geom.drops[0] + geom.drops[2] - tail_w;
                gu.companion_text(&line.tail, tail_x.max(geom.drops[0]), y, 0, WHITE);
            }
            y += geom.drop_h + 2.0;
        }
    }

    /// Lot and Pass above the bar. The body hit is pushed first, so the bubbles win a shared point.
    fn paint_loot_card(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        if !self.loot_show {
            // A finger or a held button hides the card for that hold. The card's own Lot or Pass is
            // not one of those. The lift still lots the item this card drew, so the pick stays until
            // the card is hidden for another reason.
            if !self.finger_down() && self.press.is_none() {
                self.loot_painted = None;
                self.loot_held = false;
            }
            return;
        }
        let Some(world) = w else {
            self.loot_painted = None;
            self.loot_held = false;
            return;
        };
        let Some(pick) = self.card_pick else {
            self.loot_painted = None;
            self.loot_held = false;
            return;
        };
        let n = self.loot_waiting as usize;
        let item = pick.item;
        let name = item_name(world, item);
        let cache = world.item_info.as_deref().map(|c| c as &dyn ItemInfo);
        let bar = self.current_nav(layout);
        let geom = thor_logic::loot_card(layout, bar.pill);
        draw_ffxi_window(gu, geom.card);
        self.hits.push((geom.card, Kind::BubbleOpen));
        self.icon(gu, cache, item, geom.icon[0], geom.icon[1], geom.icon[2].min(geom.icon[3]));
        let mark = super::thor_loot::waiting_mark(n);
        let mark_w = mark.as_ref().map(|m| gu.text_width(m) + 8.0).unwrap_or(0.0);
        let name_room = (geom.name[2] - mark_w).max(1.0);
        let label = fit_label(gu, &name, name_room);
        let y = geom.name[1] + (geom.name[3] - 16.0) * 0.5;
        gu.companion_text(&label, geom.name[0], y, 0, WHITE);
        if let Some(mark) = mark {
            let x = geom.name[0] + geom.name[2] - gu.text_width(&mark);
            gu.companion_text(&mark, x.max(geom.name[0]), y, 0, YELLOW);
        }
        self.paint_loot_bubble(gu, geom.lot, "Lot", Kind::Bubble(0));
        self.paint_loot_bubble(gu, geom.pass, "Pass", Kind::Bubble(1));
        self.loot_painted = Some(pick);
        self.loot_held = false;
    }

    fn paint_loot_bubble(&mut self, gu: &mut GameUi, r: [f32; 4], label: &str, kind: Kind) {
        if r[2] < 1.0 || r[3] < 1.0 {
            return;
        }
        gu.draw_menu_button(r, label, self.press == Some(kind));
        self.hits.push((r, kind));
    }

    /// Vana'diel time in a card, then departures soonest first. Waits are Earth seconds from the
    /// exact timestamp, so the column moves once a real second while this tab is up. The list
    /// scrolls clear of the pill.
    fn time_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let body = layout.body;
        let now = time_now(w);
        let full = now.vana.is_some();
        let chips = super::thor_time::group_chips();
        let labels: Vec<&str> = chips.iter().map(|(_, s)| *s).collect();
        let geom = super::thor_time::time_geom(body, layout.target, &labels, full);
        let card = super::thor_time::clock_card(&now);
        let rows = now.vana.map(|t| super::thor_time::departures(t, self.time_group)).unwrap_or_default();
        let guilds = if full && self.time_group == super::thor_time::GROUP_ALL {
            super::thor_time::guild_rows(&now)
        } else {
            Vec::new()
        };
        self.hits.push((geom.list, Kind::List));
        self.paint_time_card(gu, geom.card);
        self.paint_time_head(gu, &geom, &card, full);
        self.time_chips.clear();
        for (i, &(id, label)) in chips.iter().enumerate() {
            let r = geom.chips[i];
            let on = self.time_group == id;
            self.key_face(gu, r, label, Kind::TimeGroup(id), if on { YELLOW } else { WHITE });
            self.time_chips.push((id, r));
        }
        gu.parts().0.set_clip(Some(geom.list));
        let scroll = self.scroll;
        let row = geom.row_h;
        for (i, row_d) in rows.iter().enumerate() {
            let cy = i as f32 * row;
            if row_in(geom.list, cy, row, scroll) {
                let y = geom.list[1] + cy - scroll + (row - 16.0).max(0.0) / 2.0;
                let ink = if i == 0 { YELLOW } else { WHITE };
                self.paint_departure(gu, &geom, row_d.name, row_d.at, row_d.wait, y, ink);
            }
        }
        if !guilds.is_empty() {
            let origin = super::thor_time::guild_origin(rows.len(), row);
            for (i, line) in guilds.iter().enumerate() {
                let cy = origin + i as f32 * row;
                if row_in(geom.list, cy, row, scroll) {
                    let y = geom.list[1] + cy - scroll + (row - 16.0).max(0.0) / 2.0;
                    self.paint_guild(gu, &geom, line, y);
                }
            }
        }
        gu.parts().0.set_clip(None);
        let content = super::thor_time::list_content_h(rows.len(), guilds.len(), row);
        self.page_max = super::thor_time::time_scroll(content, geom.list[3], self.nav_clear);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    fn paint_time_card(&mut self, gu: &mut GameUi, r: [f32; 4]) {
        let fill = [0.14, 0.16, 0.22, 0.72];
        let edge = [0.72, 0.68, 0.55, 0.9];
        gu.rect(r[0], r[1], r[2].max(1.0), r[3].max(1.0), fill);
        let b = 1.0;
        gu.rect(r[0], r[1], r[2].max(1.0), b, edge);
        gu.rect(r[0], r[1] + r[3] - b, r[2].max(1.0), b, edge);
        gu.rect(r[0], r[1], b, r[3].max(1.0), edge);
        gu.rect(r[0] + r[2] - b, r[1], b, r[3].max(1.0), edge);
    }

    fn paint_time_head(
        &mut self,
        gu: &mut GameUi,
        geom: &super::thor_time::TimeGeom,
        card: &super::thor_time::ClockCard,
        full: bool,
    ) {
        // The waiting line sits in a one-line card. The date uses the larger clock only once the time is in.
        let scale = if full { super::thor_time::WHEN_SCALE } else { 1.0 };
        let room = geom.left[2].max(1.0);
        let wide = gu.text_width(&card.when) * scale;
        let (shown, scale) =
            if wide <= room { (card.when.clone(), scale) } else { (fit_label(gu, &card.when, room), 1.0) };
        let ink = if full { WHITE } else { GREY };
        gu.companion_text_scaled(&shown, geom.left[0], geom.when_y, 0, ink, scale);
        if !card.day.is_empty() {
            let day = fit_label(gu, &card.day, room);
            gu.companion_text(&day, geom.left[0], geom.day_y, 0, card.day_ink);
        }
        let right = geom.right[2].max(1.0);
        for (text, y) in [(&card.moon, geom.moon_y), (&card.weather, geom.weather_y), (&card.local, geom.local_y)] {
            if text.is_empty() {
                continue;
            }
            let label = fit_label(gu, text, right);
            gu.companion_text(&label, geom.right[0], y, 0, WHITE);
        }
    }

    /// Place on the left, status on the right. Only the place is shortened. The status stays whole,
    /// and a holiday line drops "today  opens" when the long form does not fit.
    fn paint_guild(
        &mut self,
        gu: &mut GameUi,
        geom: &super::thor_time::TimeGeom,
        row: &super::thor_time::GuildRow,
        y: f32,
    ) {
        let room = super::thor_time::guild_room(geom.list[2]);
        if row.heading {
            let label = fit_label(gu, &row.status, room);
            gu.companion_text(&label, geom.list[0] + 4.0, y, 0, row.ink);
            return;
        }
        let status = super::thor_time::guild_label(row, room, |s| gu.text_width(s)).to_string();
        let sw = gu.text_width(&status);
        let place_room = (room - 4.0 - sw).max(0.0);
        let place = fit_label(gu, row.place, place_room);
        if !place.is_empty() {
            gu.companion_text(&place, geom.list[0] + 4.0, y, 0, row.ink);
        }
        // Right edge of the list. A status wider than the row hangs left, so the countdown stays inside the clip.
        let tx = geom.list[0] + geom.list[2] - sw - 4.0;
        gu.companion_text(&status, tx, y, 0, row.ink);
    }

    fn paint_departure(
        &mut self,
        gu: &mut GameUi,
        geom: &super::thor_time::TimeGeom,
        name: &str,
        at: u16,
        wait: u32,
        y: f32,
        ink: [u8; 4],
    ) {
        let name = fit_label(gu, name, geom.name_w);
        gu.companion_text(&name, geom.name_x, y, 0, ink);
        let room = super::thor_time::depart_room(geom.time_w);
        let when = super::thor_time::depart_label(at, wait, room, |s| gu.text_width(s));
        let tw = gu.text_width(&when);
        // The column is the right edge of the list. Hanging a too-wide label to the left keeps the
        // countdown inside the clip; clamping it would cut the digits off the right.
        let tx = geom.time_x + geom.time_w - tw - 4.0;
        gu.companion_text(&when, tx, y, 0, ink);
    }

    /// How far pad focus stops above the nav. Scrolling tabs stop at the strip. A footer that
    /// sits under the strip is left alone, or the lot row and Find would drop out of focus.
    fn note_focus_pad(&self, layout: &thor_logic::ScreenLayout, page: &mut super::thor_focus::FocusIn) {
        page.target_pad = 0.0;
        if page.tab == 0 || self.strip_lifts_footer() {
            return;
        }
        let Some(g) = self.drawn_strip(layout) else { return };
        if thor_logic::reserves_bar(page.tab) {
            page.target_pad = self.target_extra(layout);
            return;
        }
        let scrolling = matches!(
            page.tab,
            3 | super::thor_logic::TIME_TAB
                | super::thor_logic::PROGRESS_TAB
                | super::thor_logic::CROSSBAR_TAB
                | super::thor_logic::PETS_TAB
                | super::thor_logic::BLUE_TAB
        );
        if !scrolling {
            return;
        }
        let base = super::thor_focus::page_stop(layout, page);
        page.target_pad = (base - g.card[1]).max(0.0);
    }

    fn page_widgets(
        &self,
        layout: &thor_logic::ScreenLayout,
        page: &super::thor_focus::FocusIn,
        spots: &[super::thor_page::SpotHit],
    ) -> Vec<super::thor_focus::Widget> {
        let mut page = *page;
        self.note_focus_pad(layout, &mut page);
        let strip_top = self.drawn_strip(layout).map(|g| g.card[1]);
        if page.tab == super::thor_logic::CHAT_TAB
            && let Some(stop) = strip_top
        {
            page.chat_stop = stop;
        }
        if page.tab == 1
            && let Some(stop) = strip_top
        {
            page.gear_stop = stop;
        }
        let mut ws = super::thor_focus::widgets_at(layout, &page, spots);
        // A server prompt, the help card, or the collapsed Menu returns before the page's list.
        // Buttons from the page underneath would take the tap and the pad.
        let page_open = ws.iter().any(|w| w.id == super::thor_focus::Wid::List);
        if page.tab == super::thor_logic::TIME_TAB && page_open {
            for &(id, rect) in &self.time_chips {
                let rect = match strip_top {
                    Some(stop) => super::thor_focus::clip_above(rect, stop),
                    None => rect,
                };
                if rect[2] > 1.0 && rect[3] > 1.0 {
                    ws.push(super::thor_focus::Widget { id: super::thor_focus::Wid::Time(id), rect });
                }
            }
        }
        if page.tab == super::thor_logic::PROGRESS_TAB && page_open {
            let sec = self.open_section();
            let stop = super::thor_focus::page_stop(layout, &page);
            // The list rect is the whole page, so a pad step from it can never enter a button inside it.
            // Real buttons replace it. A tap that misses them still scrolls, in fresh_hit.
            let added = {
                let mut n = 0usize;
                {
                    let mut push = |id, rect: [f32; 4]| {
                        let rect = super::thor_focus::clip_above(rect, stop);
                        if rect[2] > 1.0 && rect[3] > 1.0 {
                            ws.push(super::thor_focus::Widget { id, rect });
                            n += 1;
                        }
                    };
                    if sec == 2 {
                        for &(id, rect) in &self.warp_chips {
                            push(super::thor_focus::Wid::Warp(id), rect);
                        }
                        // Stars and Travel belong to Home Points and Survival Guides. A leftover button
                        // from those lists must not take the pad on another group.
                        if matches!(self.warp_group, 0 | 1) {
                            for &(id, sub, rect) in &self.guide_btns {
                                push(super::thor_focus::Wid::Guide(id, sub), rect);
                            }
                        }
                    }
                    if sec == 1 {
                        for &(id, sub, rect) in &self.quest_btns {
                            push(super::thor_focus::Wid::QuestStep(id, sub), rect);
                        }
                    }
                    for &(sub, rect) in &self.list_btns {
                        push(super::thor_focus::Wid::Prog(sub), rect);
                    }
                }
                n
            };
            if added > 0 {
                ws.retain(|w| w.id != super::thor_focus::Wid::List);
            }
        }
        if page.tab == super::thor_logic::TREASURE_TAB && page_open {
            // The sheet and the pool are not on screen together. A row from the other one would
            // take a second tap in this batch.
            if !page.rules_open {
                // The list rect contains the rows, so the pad would land on it and never on a bubble.
                if !self.pool_rows.is_empty() {
                    ws.retain(|w| w.id != super::thor_focus::Wid::List);
                }
                for row in &self.pool_rows {
                    super::thor_focus::push_pool_row(&mut ws, row.slot, row.body, row.lot, row.pass);
                }
            }
            if page.rules_open {
                for &(id, rect) in &self.rule_rows {
                    if rect[2] > 1.0 && rect[3] > 1.0 {
                        ws.push(super::thor_focus::Widget { id: super::thor_focus::Wid::Rule(id), rect });
                    }
                }
            }
        }
        if page.tab == super::thor_logic::CROSSBAR_TAB && page_open {
            let keep = |rect: [f32; 4]| {
                let rect = match strip_top {
                    Some(stop) => super::thor_focus::clip_above(rect, stop),
                    None => rect,
                };
                (rect[2] > 1.0 && rect[3] > 1.0).then_some(rect)
            };
            for &(index, rect) in &self.cross_cells {
                if let Some(rect) = keep(rect) {
                    ws.push(super::thor_focus::Widget { id: super::thor_focus::Wid::Cross(index), rect });
                }
            }
            for &(index, rect) in &self.cross_rows {
                if let Some(rect) = keep(rect) {
                    ws.push(super::thor_focus::Widget { id: super::thor_focus::Wid::CrossRow(index), rect });
                }
            }
            for &(id, rect) in &self.cross_bars {
                if let Some(rect) = keep(rect) {
                    ws.push(super::thor_focus::Widget { id: super::thor_focus::Wid::CrossBar(id), rect });
                }
            }
        }
        ws
    }

    /// Region and map tables live on the menu UI, which the world hash cannot see. Recorded before
    /// the dirty hash so a table that finishes loading wakes the Progress tab.
    pub(super) fn note_region_tables(&mut self, groups: usize, maps: usize) {
        self.guide_meta = groups as u64 ^ (maps as u64) << 16;
    }

    /// What the Progress tab is showing, besides the cached rows. The dirty hash uses this.
    /// A checklist does not follow where you stand, so walking does not redraw it.
    /// Home points and survival guides do: the nearest unlocked point is in this zone.
    pub(super) fn progress_wake(&self, w: &super::World) -> u64 {
        let sec = self.open_section();
        let extra = if sec == 1 {
            self.quest_wake(w)
        } else if sec == 2 {
            self.warp_wake(w)
        } else {
            list_bits(w)
        };
        progress_hash(self.guide_meta, sec, self.list_missing, w.names.is_some(), w.item_info.is_some(), extra)
    }

    /// Home points and guides follow where you stand. Outposts do not: the client has no unlock bit to move.
    /// Telepoints and waypoints follow their masks, not where you stand. `loaded` stays out of this hash:
    /// [`progress_hash`] already mixes it, and a second mix cancels both bits.
    fn warp_wake(&self, w: &super::World) -> u64 {
        let group = self.warp_group as u64;
        let part = match self.warp_group {
            1 => point_wake(w, &self.guides, &self.guide_favs, super::thor_guides::KIND),
            2 => 0,
            3 => plain_wake(w, &self.telepoints, super::thor_guides::KIND_TELE),
            4 => plain_wake(w, &self.waypoints, super::thor_guides::KIND_WAY),
            _ => point_wake(w, &self.homes, &self.home_favs, super::thor_guides::KIND_HOME),
        };
        part ^ group << 40
    }

    fn toggle_guide(&mut self, id: u16) {
        self.load_guide_favs();
        if !self.guide_favs.remove(&id) {
            if self.guide_favs.len() >= super::thor_guides::FAV_CAP {
                return;
            }
            self.guide_favs.insert(id);
        }
        self.store_guide_favs();
        self.guide_key = 0;
        self.hits_stale = true;
    }

    fn toggle_home(&mut self, id: u16) {
        self.load_home_favs();
        if !self.home_favs.remove(&id) {
            if self.home_favs.len() >= super::thor_guides::FAV_CAP {
                return;
            }
            self.home_favs.insert(id);
        }
        self.store_home_favs();
        self.guide_key = 0;
        self.hits_stale = true;
    }

    /// The section on screen. A saved Guides (0) or Maps (5) index is Warps.
    fn open_section(&self) -> u8 {
        progress_section(self.list_sec)
    }

    /// Writes [`Self::open_section`] back, so a saved Maps index does not stay selected.
    fn settle_list_sec(&mut self) {
        self.list_sec = self.open_section();
    }

    /// Warps, then quests, then the checklists. Rows are rebuilt when their key changes, then drawn as-is.
    fn progress_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        self.settle_list_sec();
        let body = layout.body;
        let t = layout.target;
        let row = (t * 0.72).max(16.0);
        self.list_btns.clear();
        self.quest_btns.clear();
        self.warp_chips.clear();
        let mut y = self.list_bar(gu, body, body[1], row);
        if self.list_sec == 1 {
            y = self.quest_bar(gu, body, y + 2.0, row);
        } else if self.list_sec == 2 {
            y = self.warp_bar(gu, body, y + 2.0, row);
        } else {
            y = self.list_filter(gu, body, y + 2.0, row);
        }
        let top = (y + 4.0).min(body[1] + body[3]);
        let list = [body[0], top, body[2], (body[1] + body[3] - top).max(0.0)];
        self.hits.push((list, Kind::List));
        self.ensure_guides(w);
        self.guide_meta = gu.region_groups().len() as u64 ^ (gu.map_regions().len() as u64) << 16;
        if self.list_sec == 2 {
            let key = self.warp_key(w);
            if self.guide_rows.is_empty() || self.guide_key != key {
                self.guide_key = key;
                self.guide_rows = self.warp_rows(w, gu);
            }
        } else if self.list_sec != 1 {
            let key = self.check_cache_key(w);
            if self.check_rows.is_empty() || self.check_key != key {
                self.check_key = key;
                self.check_rows = check_rows(self.list_sec, self.list_missing, w);
            }
        }
        if self.list_sec == 1 {
            self.paint_quests(gu, w, list, row);
            return;
        }
        gu.parts().0.set_clip(Some(list));
        let scroll = self.scroll;
        let star = row.min(t);
        let warps = self.list_sec == 2;
        let mut cy = 0.0_f32;
        let mut paints = std::mem::take(&mut self.guide_paint);
        paints.clear();
        let n = if warps { self.guide_rows.len() } else { self.check_rows.len() };
        for i in 0..n {
            let line = if warps { &self.guide_rows[i] } else { &self.check_rows[i] };
            if row_in(list, cy, row, scroll) {
                let y = list[1] + cy - scroll;
                let mut x = list[0] + 4.0;
                if let Some(id) = line.star {
                    let on =
                        if self.warp_group == 1 { self.guide_favs.contains(&id) } else { self.home_favs.contains(&id) };
                    let r = [x, y, star, row.min(list[3])];
                    paints.push((id, 0, r, on));
                    x += star + 4.0;
                }
                if let Some(id) = line.go {
                    let go_w = (star * 1.6).min(list[2] * 0.25);
                    let r = [list[0] + list[2] - go_w - 4.0, y, go_w, row.min(list[3])];
                    paints.push((id, 1, r, false));
                }
                let ty = y + (row - 16.0).max(0.0) / 2.0;
                gu.companion_text(&line.text, x, ty, 0, line.ink);
            }
            cy += row;
        }
        let page_max = (cy + self.nav_clear - list[3]).max(0.0);
        self.guide_btns.clear();
        for &(id, sub, r, on) in &paints {
            let (label, kind) =
                if sub == 0 { (star_glyph(on), Kind::GuideStar(id)) } else { ("Go", Kind::GuideGo(id)) };
            self.key_face(gu, r, label, kind, YELLOW);
            self.guide_btns.push((id, sub, r));
        }
        self.guide_paint = paints;
        gu.parts().0.set_clip(None);
        self.page_max = page_max;
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    /// The section buttons. They stay put while the list below them scrolls.
    fn list_bar(&mut self, gu: &mut GameUi, body: [f32; 4], y0: f32, row: f32) -> f32 {
        let mut x = body[0];
        let mut y = y0;
        let gap = 4.0;
        for &(id, label) in &PROGRESS_SECTIONS {
            let w = button_w(label, body[2]);
            if x > body[0] && x + w > body[0] + body[2] {
                x = body[0];
                y += row + 2.0;
            }
            let r = [x, y, w, row];
            let ink = if self.list_sec == id { YELLOW } else { WHITE };
            let shown = fit_label(gu, label, (w - 8.0).max(1.0));
            self.key_face(gu, r, &shown, Kind::ListSec(id), ink);
            self.list_btns.push((id, r));
            x += w + gap;
        }
        y + row
    }

    fn list_filter(&mut self, gu: &mut GameUi, body: [f32; 4], y: f32, row: f32) -> f32 {
        let mut x = body[0];
        let mut y = y;
        for (label, sub) in [("All", 8u8), ("Missing", 9u8)] {
            let w = button_w(label, body[2]);
            if x > body[0] && x + w > body[0] + body[2] {
                x = body[0];
                y += row + 2.0;
            }
            let r = [x, y, w, row];
            let on = if sub == 8 { !self.list_missing } else { self.list_missing };
            let show = if sub == 8 { 0 } else { 1 };
            self.key_face(gu, r, label, Kind::ListShow(show), if on { YELLOW } else { WHITE });
            self.list_btns.push((sub, r));
            x += w + 4.0;
        }
        y + row
    }

    fn warp_bar(&mut self, gu: &mut GameUi, body: [f32; 4], y0: f32, row: f32) -> f32 {
        let mut x = body[0];
        let mut y = y0;
        for &(id, label) in &WARP_GROUPS {
            let w = button_w(label, body[2]);
            if x > body[0] && x + w > body[0] + body[2] {
                x = body[0];
                y += row + 2.0;
            }
            let r = [x, y, w, row];
            let on = self.warp_group == id;
            let shown = fit_label(gu, label, (w - 8.0).max(1.0));
            self.key_face(gu, r, &shown, Kind::WarpGroup(id), if on { YELLOW } else { WHITE });
            self.warp_chips.push((id, r));
            x += w + 4.0;
        }
        let bottom = y + row;
        if warp_unlocks(self.warp_group) { self.list_filter(gu, body, bottom + 2.0, row) } else { bottom }
    }

    fn ensure_guides(&mut self, w: Option<&super::World>) {
        if self.guides_ready {
            return;
        }
        let Some(info) = w.and_then(|w| w.item_info.as_ref()) else { return };
        let points = info.points();
        self.guides = super::thor_guides::from_kind(&points, super::thor_guides::KIND);
        self.homes = super::thor_guides::from_kind(&points, super::thor_guides::KIND_HOME);
        self.telepoints = super::thor_guides::from_kind(&points, super::thor_guides::KIND_TELE);
        self.waypoints = super::thor_guides::from_kind(&points, super::thor_guides::KIND_WAY);
        self.guides_ready = true;
    }

    fn warp_rows(&self, w: Option<&super::World>, gu: &GameUi) -> Vec<GRow> {
        let missing = self.list_missing && warp_unlocks(self.warp_group);
        match self.warp_group {
            1 => point_rows(
                w,
                gu,
                &self.guides,
                self.guides_ready,
                &self.guide_favs,
                super::thor_guides::KIND,
                "Survival guides",
                "guide",
                "survival guides",
                true,
                missing,
            ),
            2 => outpost_rows(|id| region_label(gu, id)),
            3 => point_rows(
                w,
                gu,
                &self.telepoints,
                self.guides_ready,
                &self.home_favs,
                super::thor_guides::KIND_TELE,
                "Telepoints",
                "telepoint",
                "telepoints",
                false,
                missing,
            ),
            4 => point_rows(
                w,
                gu,
                &self.waypoints,
                self.guides_ready,
                &self.home_favs,
                super::thor_guides::KIND_WAY,
                "Waypoints",
                "waypoint",
                "waypoints",
                false,
                missing,
            ),
            _ => point_rows(
                w,
                gu,
                &self.homes,
                self.guides_ready,
                &self.home_favs,
                super::thor_guides::KIND_HOME,
                "Home points",
                "home point",
                "home points",
                true,
                missing,
            ),
        }
    }

    fn warp_key(&mut self, w: Option<&super::World>) -> u64 {
        self.load_guide_favs();
        self.load_home_favs();
        let group = self.warp_group as u64;
        let filter = u64::from(self.list_missing) << 56;
        let fav = match self.warp_group {
            1 => super::thor_guides::fav_key(&self.guide_favs),
            0 => super::thor_guides::fav_key(&self.home_favs),
            _ => 0,
        };
        let Some(world) = w else {
            return self.guide_meta ^ fav ^ group << 40 ^ filter;
        };
        // `loaded` is mixed once, here. progress_wake mixes it on its own, so the point hash must not.
        let body = match self.warp_group {
            1 => point_wake(world, &self.guides, &self.guide_favs, super::thor_guides::KIND),
            2 => 0,
            3 => plain_wake(world, &self.telepoints, super::thor_guides::KIND_TELE),
            4 => plain_wake(world, &self.waypoints, super::thor_guides::KIND_WAY),
            _ => point_wake(world, &self.homes, &self.home_favs, super::thor_guides::KIND_HOME),
        };
        body.wrapping_add(self.guide_meta) ^ group << 40 ^ loaded(world) ^ filter
    }

    /// Checklists ignore where you stand. A new spell or key item changes this. Walking does not.
    fn check_cache_key(&self, w: Option<&super::World>) -> u64 {
        let view = list_view(self.open_section(), self.list_missing) ^ self.guide_meta;
        let Some(world) = w else { return view };
        view ^ list_bits(world) ^ loaded(world)
    }

    /// Journal, bags and, while a quest is open, where you stand. The list itself does not follow you.
    fn quest_wake(&self, w: &super::World) -> u64 {
        let mut h =
            super::thor_quests::book_stamp() ^ super::thor_quests::pin_stamp() ^ super::thor_quests::state_bits(w);
        h ^= self.quest_view as u64;
        h ^= self.quest_open.map(|i| (i as u64).wrapping_add(1)).unwrap_or(0) << 8;
        h ^= u64::from(self.quest_fold) << 24;
        if self.quest_open.is_some() {
            h ^= (w.pos.x.round() as i32 as u32 as u64) << 1;
            h ^= (w.pos.z.round() as i32 as u32 as u64) << 32;
        }
        h
    }

    fn quest_cache_key(&self, w: Option<&super::World>) -> u64 {
        match w {
            Some(world) => self.quest_wake(world) ^ self.guide_meta,
            None => {
                super::thor_quests::book_stamp()
                    ^ self.quest_view as u64
                    ^ self.quest_open.unwrap_or(u16::MAX) as u64
                    ^ u64::from(self.quest_fold) << 24
                    ^ self.guide_meta
            }
        }
    }

    fn quest_bar(&mut self, gu: &mut GameUi, body: [f32; 4], y0: f32, row: f32) -> f32 {
        let unpin = self.quest_open_pin.is_some() && self.quest_open_pin == super::thor_quests::current_pin();
        let pin = if unpin { "Unpin" } else { "Pin" };
        let chips: [(&str, u8, bool); 3] = if self.quest_open.is_some() {
            [("Back", 13, false), (pin, 14, unpin), ("", 0, false)]
        } else {
            [
                ("Current", 10, self.quest_view == 0),
                ("Missions", 11, self.quest_view == 1),
                ("Completed", 12, self.quest_view == 2),
            ]
        };
        let mut x = body[0];
        let mut y = y0;
        for (label, sub, on) in chips {
            if label.is_empty() {
                continue;
            }
            let w = button_w(label, body[2]);
            if x > body[0] && x + w > body[0] + body[2] {
                x = body[0];
                y += row + 2.0;
            }
            let r = [x, y, w, row];
            self.key_face(gu, r, label, Kind::QuestBar(sub.saturating_sub(10)), if on { YELLOW } else { WHITE });
            self.list_btns.push((sub, r));
            x += w + 4.0;
        }
        y + row
    }

    fn quest_bar_press(&mut self, i: u8) {
        match i {
            0..=2 => {
                if self.quest_view != i || self.quest_open.is_some() {
                    self.quest_view = i;
                    self.quest_open = None;
                    self.quest_open_pin = None;
                    self.scroll = 0.0;
                    self.hits_stale = true;
                }
            }
            3 => {
                self.quest_open = None;
                self.quest_open_pin = None;
                self.scroll = 0.0;
                self.hits_stale = true;
            }
            4 => self.toggle_quest_pin(),
            5 => {
                self.quest_fold = !self.quest_fold;
                self.scroll = 0.0;
                self.hits_stale = true;
            }
            _ => {}
        }
    }

    fn toggle_quest_pin(&mut self) {
        let Some(pin) = self.quest_open_pin else { return };
        let next = if super::thor_quests::current_pin() == Some(pin) { None } else { Some(pin) };
        super::thor_quests::set_pin(next);
        #[cfg(not(test))]
        {
            let _ = super::thor_quests::save_pin(&super::thor_quests::pin_path(), next);
        }
        self.hits_stale = true;
    }

    /// The guide line only starts in the NPC's zone. Leaving the zone clears it.
    fn aim_quest(&mut self, world: Option<&super::World>, i: u16) {
        let Some(world) = world else { return };
        let Some(&(zone, x, z)) = self.quest_go.get(i as usize) else { return };
        if world.pos_zone != zone {
            return;
        }
        self.guide = Some((x, z));
        self.guide_follow = false;
        self.guide_dist = -1;
        self.guide_bear = "";
        self.guide_text.clear();
        self.guide_path.clear();
        self.guide_search = None;
        self.guide_anchor = None;
        self.guide_target = None;
        self.guide_straight = false;
        self.guide_said = false;
    }

    fn quest_lines(&self, w: Option<&super::World>, gu: &GameUi) -> Vec<super::thor_quests::ViewRow> {
        let Some(book) = super::thor_quests::book() else {
            return vec![super::thor_quests::ViewRow {
                text: "quest data not found, see README".into(),
                tone: 2,
                act: super::thor_quests::RowAct::None,
            }];
        };
        let seen = w.map(super::thor_quests::Seen::from_world).unwrap_or_default();
        if let Some(index) = self.quest_open {
            let (zone, pos) = w.map(|world| (world.pos_zone, (world.pos.x, world.pos.z))).unwrap_or((0, (0.0, 0.0)));
            return super::thor_quests::detail_rows(&book, &seen, index, zone, pos, gu.map_regions());
        }
        super::thor_quests::list_rows(&book, &seen, self.quest_view, self.quest_fold)
    }

    fn note_quest_book(&mut self) {
        let stamp = super::thor_quests::book_stamp();
        if self.quest_book.is_some() && self.quest_book != Some(stamp) {
            self.quest_open = None;
            self.quest_open_pin = None;
            self.scroll = 0.0;
            self.hits_stale = true;
        }
        self.quest_book = Some(stamp);
    }

    fn paint_quests(&mut self, gu: &mut GameUi, w: Option<&super::World>, list: [f32; 4], row: f32) {
        // The press reads the indices from the previous paint. Clear here, after that press, so the vec stays bounded.
        self.quest_go.clear();
        self.note_quest_book();
        let key = self.quest_cache_key(w);
        if !self.quest_built || self.quest_key != key {
            self.quest_built = true;
            self.quest_key = key;
            self.quest_rows = self.quest_lines(w, gu);
        }
        gu.parts().0.set_clip(Some(list));
        let scroll = self.scroll;
        let mut paints = std::mem::take(&mut self.quest_paint);
        paints.clear();
        let mut cy = 0.0_f32;
        let go_w = (row * 3.4).min((list[2] * 0.34).max(0.0));
        for i in 0..self.quest_rows.len() {
            let act = self.quest_rows[i].act;
            let ink = match self.quest_rows[i].tone {
                1 => YELLOW,
                2 => GREY,
                _ => WHITE,
            };
            if row_in(list, cy, row, scroll) {
                let y = list[1] + cy - scroll;
                let ty = y + (row - 16.0).max(0.0) / 2.0;
                gu.companion_text(&self.quest_rows[i].text, list[0] + 4.0, ty, 0, ink);
                let rect = [list[0], y, list[2], row.min(list[3])];
                match act {
                    super::thor_quests::RowAct::Guide(_, _, _) if go_w > 1.0 => {
                        paints.push((act, [list[0] + list[2] - go_w - 4.0, y, go_w, row.min(list[3])]));
                    }
                    super::thor_quests::RowAct::None => {}
                    other => paints.push((other, rect)),
                }
            }
            cy += row;
        }
        let page_max = (cy + self.nav_clear - list[3]).max(0.0);
        for (act, rect) in &paints {
            match *act {
                super::thor_quests::RowAct::Open(i) => {
                    self.hits.push((*rect, Kind::QuestOpen(i)));
                    self.quest_btns.push((i, 0, *rect));
                }
                super::thor_quests::RowAct::Fold => {
                    self.hits.push((*rect, Kind::QuestBar(5)));
                    self.list_btns.push((15, *rect));
                }
                super::thor_quests::RowAct::Guide(zone, x, z) => {
                    let n = self.quest_go.len() as u16;
                    self.quest_go.push((zone, x as f32, z as f32));
                    self.key_face(gu, *rect, "Guide", Kind::QuestGuide(n), YELLOW);
                    self.quest_btns.push((n, 1, *rect));
                }
                super::thor_quests::RowAct::None => {}
            }
        }
        self.quest_paint = paints;
        gu.parts().0.set_clip(None);
        self.page_max = page_max;
        self.scroll = self.scroll.clamp(0.0, self.page_max);
    }

    /// The favourites file sits beside the config. Tests do not touch that folder.
    fn load_guide_favs(&mut self) {
        if self.guide_favs_loaded {
            return;
        }
        self.guide_favs_loaded = true;
        #[cfg(not(test))]
        {
            self.guide_favs = super::thor_guides::load_favs(&super::thor_guides::fav_path());
        }
    }

    fn store_guide_favs(&self) {
        #[cfg(not(test))]
        {
            let _ = super::thor_guides::save_favs(&super::thor_guides::fav_path(), &self.guide_favs);
        }
    }

    fn load_home_favs(&mut self) {
        if self.home_favs_loaded {
            return;
        }
        self.home_favs_loaded = true;
        #[cfg(not(test))]
        {
            self.home_favs = super::thor_guides::load_favs(&super::thor_guides::home_fav_path());
        }
    }

    fn store_home_favs(&self) {
        #[cfg(not(test))]
        {
            let _ = super::thor_guides::save_favs(&super::thor_guides::home_fav_path(), &self.home_favs);
        }
    }

    fn draw_hand(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout) {
        let spots = self.spot_hits();
        let ws = self.page_widgets(layout, &self.focus_in(), &spots);
        self.place_hand(&ws);
        if let Some(id) = self.focus
            && let Some(w) = ws.iter().find(|w| w.id == id)
        {
            gu.cursor(w.rect[0] + 2.0, w.rect[1] + w.rect[3] * 0.5);
        }
    }

    /// Keep the pad on a control that is still drawn. A row Lot or Pass that has gone moves to
    /// that row, or to the next row's Lot.
    fn place_hand(&mut self, ws: &[super::thor_focus::Widget]) {
        let known = self.focus.is_some_and(|id| ws.iter().any(|w| w.id == id));
        if known {
            return;
        }
        let landed = self.focus.and_then(|id| next_row_focus(id, ws));
        self.focus = landed.or_else(|| ws.first().map(|w| w.id));
    }

    /// The floating bar. Labels are static strings. Widths use the glyph model, so the measure
    /// does not allocate.
    fn draw_bar(&mut self, gu: &mut GameUi, bar: &thor_logic::NavGeom) {
        if bar.shrunk {
            paint_nav_shell(gu, bar.pill);
            paint_menu_mark(gu, bar.pill);
            let label = thor_logic::tab_name(self.tab);
            let x = bar.pill[0] + bar.pill[3] * 0.72;
            let y = bar.pill[1] + (bar.pill[3] - 16.0) * 0.5;
            self.bar_label(gu, label, x, y, 0, YELLOW, bar, (bar.pill[2] - bar.pill[3] * 0.7).max(8.0));
            self.hits.push((bar.pill, Kind::NavShrink));
            self.paint_nav_note(gu, bar.pill[1]);
            return;
        }
        paint_nav_shell(gu, bar.pill);
        self.hits.push((bar.pill, Kind::NavGrab));
        for (id, r) in bar.pins.iter().take(bar.pin_n as usize) {
            let on = self.tab == *id;
            if on {
                let inset = 3.0;
                paint_pill(
                    gu,
                    [r[0] + inset, r[1] + inset, (r[2] - inset * 2.0).max(1.0), (r[3] - inset * 2.0).max(1.0)],
                    [0.78, 0.66, 0.38, 0.22],
                );
            }
            let y = r[1] + (r[3] - 16.0) * 0.5;
            self.bar_label(
                gu,
                thor_logic::tab_name(*id),
                r[0] + r[2] * 0.5,
                y,
                1,
                if on { YELLOW } else { WHITE },
                bar,
                r[2] - 8.0,
            );
            self.hits.push((*r, Kind::Tab(*id)));
        }
        paint_grid(gu, bar.more);
        self.hits.push((bar.more, Kind::NavMore));
        gu.rect(
            bar.divider[0],
            bar.divider[1],
            bar.divider[2].max(1.0),
            bar.divider[3].max(1.0),
            [0.78, 0.66, 0.38, 0.85],
        );
        paint_chevron(gu, bar.shrink);
        self.hits.push((bar.shrink, Kind::NavShrink));
        self.paint_nav_note(gu, bar.pill[1]);
    }

    fn bar_label(
        &self,
        gu: &mut GameUi,
        label: &str,
        x: f32,
        y: f32,
        align: u8,
        ink: [u8; 4],
        bar: &thor_logic::NavGeom,
        room: f32,
    ) {
        // The slot is already sized at `label_scale`. Scaling by the fit again would square it.
        // A slot that is still narrower than the floor clips the glyphs instead.
        let scale = bar.label_scale.clamp(thor_logic::LABEL_SCALE_FLOOR, 1.0);
        let glyphs = thor_logic::label_width(label) * scale;
        let clip = glyphs > room + 0.5;
        if clip {
            let rect = if align == 1 { [x - room * 0.5, y - 1.0, room, 18.0] } else { [x, y - 1.0, room, 18.0] };
            gu.clip(Some(rect));
        }
        gu.companion_text_scaled(label, x, y, align, ink, scale);
        if clip {
            gu.clip(None);
        }
    }

    fn draw_sheet(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout) {
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        draw_popup_scrim(gu, lw, lh);
        // The dim closes the sheet. The panel, pushed after, keeps a tap on the sheet itself.
        self.hits.push(([0.0, 0.0, lw, lh], Kind::SheetClose));
        let shown = self.shown();
        let (ids, n) = thor_logic::sheet_ids(shown, &self.nav_pins, self.nav_n);
        let sheet = thor_logic::nav_sheet(layout, &ids, n);
        draw_ffxi_window(gu, sheet.panel);
        self.hits.push((sheet.panel, Kind::NavGrab));
        let title_x = sheet.panel[0] + thor_logic::SHEET_RADIUS + 4.0;
        let title_y = sheet.panel[1] + (sheet.close[3] - 16.0).max(0.0) * 0.5 + 4.0;
        let sq = thor_logic::sheet_x(sheet.panel, sheet.close);
        let title = fit_label(gu, "All tabs", (sq[0] - title_x - 4.0).max(1.0));
        gu.companion_text(&title, title_x, title_y, 0, WHITE);
        self.paint_close_x(gu, sheet.panel, sheet.close, Kind::SheetClose);
        let pinned = &self.nav_pins[..self.nav_n as usize];
        for (id, r) in sheet.cells.iter().take(sheet.n as usize) {
            let on = self.tab == *id;
            let live = thor_logic::tab_visible(*id, shown);
            if on && live {
                paint_pill(gu, *r, [0.78, 0.66, 0.38, 0.22]);
            }
            let y = r[1] + (r[3] - 16.0) * 0.5;
            let ink = if !live {
                GREY
            } else if on {
                YELLOW
            } else {
                WHITE
            };
            gu.companion_text(thor_logic::tab_name(*id), r[0] + r[2] * 0.5, y, 1, ink);
            if pinned.contains(id) {
                let s = (r[3] * 0.12).max(3.0);
                gu.rect(r[0] + r[2] - s - 4.0, r[1] + 4.0, s, s, [0.86, 0.72, 0.34, 1.0]);
            }
            self.hits.push((*r, Kind::SheetTab(*id)));
        }
        self.paint_nav_note(gu, sheet.panel[1]);
    }

    fn paint_nav_note(&self, gu: &mut GameUi, above: f32) {
        if !self.nav_note_up() {
            return;
        }
        let y = (above - 18.0).max(2.0);
        gu.companion_text(thor_logic::NAV_PIN_FULL, self.layout_size[0] * 0.5, y, 1, YELLOW);
    }

    /// Draw mode, and the finger is on the map rather than a button.
    fn inking(&self) -> bool {
        self.draw_on && self.tab == 0 && self.press.is_none() && self.pinch.is_none()
    }

    fn in_map(&self, p: [f32; 2]) -> bool {
        let a = self.map_area;
        a[2] > 1.0 && p[0] >= a[0] && p[1] >= a[1] && p[0] < a[0] + a[2] && p[1] < a[1] + a[3]
    }

    fn in_pins(&self, p: [f32; 2]) -> bool {
        self.pins_open && in_rect(p, self.pins_panel)
    }

    /// A still finger on the map for half a second drops a pin. A drag stays a pan.
    fn maybe_pin(&mut self, now: std::time::Instant) {
        // The sheet covers the picture. A hold on the card must not drop a pin under it.
        if self.map_tools
            || self.long_armed
            || self.draw_on
            || self.tab != 0
            || self.press.is_some()
            || self.help.is_some()
            || self.menu_open
        {
            return;
        }
        let Some(id) = self.primary else { return };
        if self.contacts.get(&id).is_some_and(|c| c.moved) || !self.in_map(self.finger) || self.in_pins(self.finger) {
            return;
        }
        let Some(start) = self.down_at else { return };
        if now.saturating_duration_since(start) < std::time::Duration::from_millis(thor_logic::CHIP_HOLD_MS) {
            return;
        }
        let Some(xf) = self.map_xf else { return };
        let (x, z) = xf.ground(self.finger);
        self.drop_pin(x, z);
        self.long_armed = true;
        self.long_sent = true;
    }

    fn drop_pin(&mut self, x: f32, z: f32) {
        if self.map_pins.len() >= super::thor_map::PIN_CAP {
            self.map_note = "The pin list is full.".into();
            self.map_note_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            return;
        }
        let n = self.map_pins.len() + 1;
        let colour = (n % super::thor_map::PALETTE.len()) as u8;
        self.map_pins.push(super::thor_map::Pin { x, z, colour, name: format!("Pin {n}") });
        self.store_marks();
    }

    fn ensure_marks(&mut self, zone: u16) {
        if self.marks_loaded && self.pins_zone == zone {
            return;
        }
        if self.marks_loaded {
            self.save_habitats();
        }
        if self.stroke_open {
            self.finish_stroke();
        }
        self.pin_edit = None;
        self.pins_zone = zone;
        self.marks_loaded = true;
        self.habitat_focus = None;
        // Tests must not read or write the owner's config folder.
        if cfg!(test) {
            self.map_pins.clear();
            self.strokes.clear();
            self.habitats.clear();
            self.habitat_dirty = false;
            self.publish_mini();
            return;
        }
        let dir = super::thor_map::marks_dir();
        self.map_pins = super::thor_map::load_pins(&dir, zone);
        self.strokes = super::thor_map::load_strokes(&dir, zone);
        self.habitats = super::thor_map::load_habitat(&dir, zone);
        self.habitat_dirty = false;
        self.publish_mini();
    }

    fn save_habitats(&mut self) {
        if !self.habitat_dirty || cfg!(test) {
            self.habitat_dirty = false;
            return;
        }
        self.habitat_dirty = false;
        self.habitat_at = None;
        if !super::thor_map::save_habitat(&super::thor_map::marks_dir(), self.pins_zone, &self.habitats) {
            log::warn!("thor map: could not save habitats");
            self.habitat_dirty = true;
        }
    }

    fn record_habitats(&mut self) {
        let mut spots = Vec::new();
        for s in &self.seen {
            if s.monster && !s.name.is_empty() {
                spots.push((s.name.as_str(), s.x, s.z));
            }
        }
        if super::thor_map::note_habitats(&mut self.habitats, &spots) {
            self.habitat_dirty = true;
        }
    }

    /// Writes habitats at most once a minute. Zone changes and exit call [`Self::save_habitats`] themselves.
    fn flush_habitats_later(&mut self, now: std::time::Instant) {
        if !self.habitat_dirty {
            return;
        }
        match self.habitat_at {
            None => self.habitat_at = Some(now),
            Some(t) if now.saturating_duration_since(t) >= std::time::Duration::from_secs(60) => {
                self.save_habitats();
                self.habitat_at = Some(now);
            }
            _ => {}
        }
    }

    fn draw_habitats(&mut self, gu: &mut GameUi, xf: &super::thor_map::Xform) {
        for i in 0..self.habitats.len() {
            if self.habitat_focus.as_ref().is_some_and(|n| n != &self.habitats[i].name) {
                continue;
            }
            let rgba = super::thor_map::dot_rgba(&self.habitats[i].name);
            let n = self.habitats[i].hull.len();
            self.hab_screen.clear();
            for k in 0..n {
                let (x, z) = self.habitats[i].hull[k];
                self.hab_screen.push(xf.world(x, z));
            }
            let edge = [rgba[0], rgba[1], rgba[2], 0.9];
            if self.hab_screen.len() == 1 {
                disc(gu, self.hab_screen[0], 6.0, edge);
                continue;
            }
            let count = self.hab_screen.len();
            let segs = if count == 2 { 1 } else { count };
            for a in 0..segs {
                let b = (a + 1) % count;
                trail_segment(gu, self.hab_screen[a], self.hab_screen[b], edge, edge, 1.4);
            }
        }
    }

    fn clear_guide(&mut self) {
        self.guide = None;
        self.guide_follow = false;
        self.guide_dist = -1;
        self.guide_bear = "";
        self.guide_text.clear();
        self.guide_path.clear();
        self.guide_search = None;
        self.guide_anchor = None;
        self.guide_target = None;
        self.guide_straight = false;
        self.guide_said = false;
    }

    /// The line goes to this popup. A tracked target keeps moving; a pin stays put.
    fn arm_guide(&mut self) {
        let Some((x, z, follow)) = self.popup.as_ref().map(|p| {
            let follow =
                self.track.as_ref().is_some_and(|t| t.known && ((p.id != 0 && t.id == p.id) || t.name == p.name));
            (p.x, p.z, follow)
        }) else {
            return;
        };
        self.guide = Some((x, z));
        self.guide_follow = follow;
        self.guide_dist = -1;
        self.guide_bear = "";
        self.guide_path.clear();
        self.guide_search = None;
        self.guide_anchor = None;
        self.guide_target = None;
        self.guide_straight = false;
        self.guide_said = false;
    }

    fn refresh_guide(&mut self, me: (f32, f32)) {
        if self.guide_follow
            && let Some((x, z)) = self.track.as_ref().filter(|t| t.known).map(|t| (t.x, t.z))
        {
            self.guide = Some((x, z));
        }
        let Some((x, z)) = self.guide else { return };
        let dist = super::thor_map::yalms(me, (x, z));
        if dist < 3.0 {
            self.clear_guide();
            return;
        }
        let whole = dist.round() as i32;
        let bear = super::thor_map::bearing(x - me.0, z - me.1);
        let said = self.guide_text.ends_with("no path");
        if whole != self.guide_dist || bear != self.guide_bear || said != self.guide_said {
            self.guide_dist = whole;
            self.guide_bear = bear;
            self.guide_text =
                if self.guide_said { format!("{whole} {bear}, no path") } else { format!("{whole} {bear}") };
        }
    }

    fn draw_guide(&self, gu: &mut GameUi, xf: &super::thor_map::Xform, area: [f32; 4]) {
        if !self.show_guide {
            return;
        }
        let Some((x, z)) = self.guide else { return };
        let from = [area[0] + area[2] * 0.5 - self.map_pan[0], area[1] + area[3] * 0.5 - self.map_pan[1]];
        let ink = [0.95, 0.78, 0.25, 0.9];
        if self.guide_path.len() >= 2 && !self.guide_straight {
            let mut prev: Option<[f32; 2]> = None;
            for &(px, pz) in &self.guide_path {
                let at = xf.world(px, pz);
                if let Some(a) = prev {
                    trail_segment(gu, a, at, ink, ink, 1.4);
                }
                prev = Some(at);
            }
        } else {
            let to = xf.world(x, z);
            let spot = super::thor_map::track_spot(from, to, area, 0.0);
            let end = spot.at.or(spot.edge).unwrap_or(to);
            trail_segment(gu, from, end, ink, ink, 1.4);
        }
        if !self.guide_text.is_empty() {
            map_chip(gu, &self.guide_text, from[0] + 12.0, from[1] - 16.0, super::thor_map::MAP_INK);
        }
    }

    fn toggle_habitat(&mut self) {
        let Some(name) = self.popup.as_ref().filter(|p| p.monster && !p.name.is_empty()).map(|p| p.name.clone()) else {
            return;
        };
        if self.habitat_focus.as_deref() == Some(name.as_str()) {
            self.habitat_focus = None;
            return;
        }
        self.habitat_focus = Some(name);
        if !self.show_habitats {
            self.show_habitats = true;
            self.habitats_tapped = true;
        }
    }

    fn store_marks(&mut self) {
        self.stroke_n = self.stroke_n.wrapping_add(1);
        self.publish_mini();
        if cfg!(test) {
            return;
        }
        let dir = super::thor_map::marks_dir();
        if !super::thor_map::save_pins(&dir, self.pins_zone, &self.map_pins)
            || !super::thor_map::save_strokes(&dir, self.pins_zone, &self.strokes)
        {
            log::warn!("thor map: could not save pins or lines");
        }
    }

    fn stroke_to(&mut self, at: [f32; 2]) {
        if !self.in_map(at) || self.in_pins(at) {
            return;
        }
        let Some(xf) = self.map_xf else { return };
        let (x, z) = xf.ground(at);
        if !self.stroke_open {
            if self.strokes.len() >= super::thor_map::STROKE_CAP {
                self.strokes.remove(0);
            }
            self.strokes.push(super::thor_map::Stroke { colour: self.draw_ink, pts: Vec::new() });
            self.stroke_open = true;
            self.draw_ink = (self.draw_ink as usize + 1) as u8 % super::thor_map::PALETTE.len() as u8;
        }
        let total: usize = self.strokes.iter().map(|s| s.pts.len()).sum();
        if total >= super::thor_map::POINT_CAP {
            return;
        }
        let Some(stroke) = self.strokes.last_mut() else { return };
        if let Some(prev) = stroke.pts.last()
            && (prev[0] - x).hypot(prev[1] - z) < 0.4
        {
            return;
        }
        stroke.pts.push([x, z]);
        self.stroke_n = self.stroke_n.wrapping_add(1);
    }

    fn finish_stroke(&mut self) {
        if !self.stroke_open {
            return;
        }
        self.stroke_open = false;
        if self.strokes.last().is_some_and(|s| s.pts.len() < 2) {
            self.strokes.pop();
        }
        self.store_marks();
    }

    fn push_pin_char(&mut self, ch: char) {
        if ch.is_control() || self.pin_name.chars().count() >= super::thor_map::PIN_NAME {
            return;
        }
        self.pin_name.push(ch);
    }

    fn commit_pin_name(&mut self) {
        let Some(i) = self.pin_edit.take() else { return };
        if let Some(p) = self.map_pins.get_mut(i as usize) {
            p.name = super::thor_map::pin_name(&self.pin_name);
            self.store_marks();
        }
    }

    fn draw_strokes(&self, gu: &mut GameUi, xf: &super::thor_map::Xform) {
        for s in &self.strokes {
            let rgba = super::thor_map::PALETTE[s.colour as usize % super::thor_map::PALETTE.len()];
            let mut prev = None;
            for p in &s.pts {
                let at = xf.world(p[0], p[1]);
                if let Some(a) = prev {
                    trail_segment(gu, a, at, rgba, rgba, 2.4);
                }
                prev = Some(at);
            }
        }
    }

    fn draw_map_pins(&self, gu: &mut GameUi, xf: &super::thor_map::Xform) {
        let area = self.map_area;
        for p in &self.map_pins {
            let at = xf.world(p.x, p.z);
            if at[0] < area[0] - 8.0
                || at[1] < area[1] - 8.0
                || at[0] > area[0] + area[2] + 8.0
                || at[1] > area[1] + area[3] + 8.0
            {
                continue;
            }
            let rgba = super::thor_map::PALETTE[p.colour as usize % super::thor_map::PALETTE.len()];
            diamond(gu, at[0], at[1], 6.0, rgba, [0.05, 0.04, 0.03, 1.0]);
            map_chip(gu, &p.name, at[0] + 8.0, at[1] - 14.0, super::thor_map::ink_rgba(rgba));
        }
    }

    /// The list over the map: rename, recolour, delete. Rename types into `pin_name` with the letters below.
    fn draw_pin_panel(&mut self, gu: &mut GameUi, area: [f32; 4], below: f32, floor: f32) {
        if !self.pins_open {
            self.pins_panel = [0.0; 4];
            return;
        }
        let panel = super::thor_map::pin_panel_rect(area, below, floor);
        self.pins_panel = panel;
        gu.rect(panel[0], panel[1], panel[2], panel[3], super::thor_map::card(0.96));
        self.hits.push((panel, Kind::MapPinList));
        let editing = self.pin_edit.is_some();
        let keys_h = if editing { 88.0 } else { 0.0 };
        // Draw and Clear live here as well as on the rail, so a short page that has no room for those
        // buttons can still reach them. The × closes the list; it does not cover the Pins button.
        let close_s = 20.0;
        let close = [panel[0] + panel[2] - close_s - 2.0, panel[1] + 2.0, close_s, close_s];
        self.key_face(gu, close, "×", Kind::MapPins, WHITE);
        let half = ((panel[2] - close_s - 10.0) / 2.0).max(8.0);
        self.key_face(
            gu,
            [panel[0] + 2.0, panel[1] + 2.0, half, 20.0],
            "Draw",
            Kind::MapDraw,
            if self.draw_on { YELLOW } else { WHITE },
        );
        self.key_face(gu, [panel[0] + 4.0 + half, panel[1] + 2.0, half, 20.0], "Clear", Kind::MapClear, WHITE);
        let list_top = panel[1] + 24.0;
        let list_h = (panel[3] - keys_h - 26.0).max(1.0);
        let row_h = 22.0;
        let pins_n = self.map_pins.len();
        let kinds_n = self.zone_kinds.len();
        let n = pins_n + kinds_n;
        self.pins_max = (n as f32 * row_h - list_h).max(0.0);
        self.pins_scroll = self.pins_scroll.clamp(0.0, self.pins_max);
        if n == 0 {
            gu.companion_text_ink(
                "Long-press the map to drop a pin.",
                panel[0] + 4.0,
                list_top,
                0,
                super::thor_map::MAP_INK,
            );
        }
        let list = [panel[0], list_top, panel[2], list_h];
        gu.parts().0.set_clip(Some(list));
        for i in 0..n {
            let y = list_top + i as f32 * row_h - self.pins_scroll;
            if y + row_h < list_top || y > list_top + list_h {
                continue;
            }
            if i < pins_n {
                let p = &self.map_pins[i];
                let del = [panel[0] + panel[2] - 40.0, y, 36.0, 20.0];
                let swatch = [del[0] - 24.0, y, 20.0, 20.0];
                let name_w = (swatch[0] - panel[0] - 8.0).max(8.0);
                let name_r = [panel[0] + 2.0, y, name_w, 20.0];
                gu.companion_text_ink(&p.name, name_r[0], name_r[1], 0, super::thor_map::MAP_INK);
                let rgba = super::thor_map::PALETTE[p.colour as usize % super::thor_map::PALETTE.len()];
                gu.rect(swatch[0], swatch[1] + 2.0, swatch[2], swatch[3] - 4.0, rgba);
                gu.companion_text_ink("Del", del[0], del[1], 0, super::thor_map::MAP_INK);
                if let Some(pi) = u8::try_from(i).ok() {
                    if let Some(r) = menu_hit(list, name_r) {
                        self.hits.push((r, Kind::MapPin(pi, 0)));
                    }
                    if let Some(r) = menu_hit(list, swatch) {
                        self.hits.push((r, Kind::MapPin(pi, 1)));
                    }
                    if let Some(r) = menu_hit(list, del) {
                        self.hits.push((r, Kind::MapPin(pi, 2)));
                    }
                }
            } else if let Some(ki) = u8::try_from(i - pins_n).ok() {
                let k = &self.zone_kinds[i - pins_n];
                let mut tx = panel[0] + 4.0;
                if k.nm {
                    gu.companion_text_ink("NM", tx, y, 0, super::thor_map::NM_INK);
                    tx += gu.text_width("NM") + 4.0;
                }
                gu.companion_text_ink(&k.name, tx, y, 0, super::thor_map::MAP_INK);
                let row = [panel[0] + 2.0, y, panel[2] - 4.0, 20.0];
                if let Some(r) = menu_hit(list, row) {
                    self.hits.push((r, Kind::MapSeen(ki)));
                }
            }
        }
        if let Some(i) = self.pin_edit {
            let y = list_top + i as f32 * row_h - self.pins_scroll;
            if y + row_h >= list_top && y <= list_top + list_h {
                gu.rect(panel[0] + 2.0, y, (panel[2] - 70.0).max(8.0), 20.0, [0.99, 0.98, 0.94, 1.0]);
                gu.companion_text_ink(&self.pin_name, panel[0] + 2.0, y, 0, super::thor_map::MAP_INK);
            }
        }
        gu.parts().0.set_clip(None);
        if editing {
            self.draw_pin_keys(gu, [panel[0], panel[1] + panel[3] - keys_h, panel[2], keys_h]);
        }
    }

    fn draw_pin_keys(&mut self, gu: &mut GameUi, band: [f32; 4]) {
        const ABC: [&str; 26] = [
            "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u",
            "v", "w", "x", "y", "z",
        ];
        let cols = 9.0;
        let cw = band[2] / cols;
        let rh = 22.0;
        for (i, label) in ABC.iter().enumerate() {
            let col = i % 9;
            let row = i / 9;
            let r = [band[0] + col as f32 * cw, band[1] + row as f32 * rh, cw - 1.0, rh - 1.0];
            let ch = label.chars().next().unwrap_or('a');
            self.key_face(gu, r, label, Kind::Char(ch), WHITE);
        }
        let y = band[1] + 3.0 * rh;
        let third = band[2] / 3.0;
        self.key_face(gu, [band[0], y, third - 1.0, rh - 1.0], "Space", Kind::Space, WHITE);
        self.key_face(gu, [band[0] + third, y, third - 1.0, rh - 1.0], "Back", Kind::Back, WHITE);
        self.key_face(gu, [band[0] + third * 2.0, y, third - 1.0, rh - 1.0], "OK", Kind::MapPinDone, YELLOW);
    }

    fn draw_map_note(&mut self, gu: &mut GameUi, area: [f32; 4], y: f32) {
        let Some(until) = self.map_note_until else { return };
        if std::time::Instant::now() >= until {
            self.map_note_until = None;
            self.map_note.clear();
            return;
        }
        if self.map_note.is_empty() || self.map_tools || !super::thor_logic::map_foot_shown(self.loot_reserve) {
            return;
        }
        let y = y.max(area[1] + 2.0);
        gu.rect(area[0], y - 2.0, area[2], thor_logic::MAP_NOTE_H, [0.0, 0.0, 0.0, 0.7]);
        gu.companion_text(&self.map_note, area[0] + 4.0, y, 0, YELLOW);
    }

    fn map_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        span: f32,
        map: Option<MapIn<'_>>,
    ) {
        let placed = thor_logic::map_layout(layout);
        let area = placed.map;
        let note_y = self.bar_note_y(layout);
        let msg_y = (area[1] + thor_logic::LEGEND_ROW_H + 8.0).min(note_y);
        if w.is_none() {
            self.clear_unmapped();
            self.watch_map(gu, "");
            gu.companion_text("The map is here once you are in game.", area[0] + 4.0, msg_y, 0, WHITE);
            self.map_chrome(gu, layout, &placed, span, note_y);
            return;
        }
        let Some(map) = map else {
            self.clear_unmapped();
            self.watch_map(gu, "");
            gu.companion_text("No map for this area.", area[0] + 4.0, msg_y, 0, WHITE);
            self.map_chrome(gu, layout, &placed, span, note_y);
            return;
        };
        self.watch_map(gu, map.name);
        if !gu.has_image(map.name) {
            gu.image(map.name, map.size[0] as u32, map.size[1] as u32, map.rgba.to_vec());
        }
        {
            let (b, _, _, _) = gu.parts();
            b.set_clip(Some(area));
            b.push_rect(area[0], area[1], area[2], area[3], [0.09, 0.08, 0.06, 1.0]);
        }
        let xf = super::thor_map::xform(&map.region, area, span, self.map_pan, map.pos);
        self.map_area = area;
        self.map_xf = Some(xf);
        if let Some(world) = w {
            self.ensure_marks(world.pos_zone);
        }
        let z = xf.z;
        let (cx, cy) = (area[0] + area[2] / 2.0, area[1] + area[3] / 2.0);
        // `modern_image` is the sharpest source the overlay has (an HD pack replaces the DAT). Nearest
        // sampling keeps a 512 map from smearing when the panel shows it larger than a texel.
        gu.image_rect_sharp(map.name, xf.origin[0], xf.origin[1], 512.0 * z, 512.0 * z, [1.0; 4]);
        // Camp circles sit under the dots and the NM names, so a label is never covered by a radius.
        if let Some(world) = w {
            self.draw_camp_circles(gu, world.pos_zone, map.pos, &map.region, area, span);
        }
        self.draw_strokes(gu, &xf);
        // The arrow is under the dots. Standing on a mob used to paint the arrow over her mark and the
        // start of her name, so a fight on top of an NM looked like she was not on the map.
        let (fx, fz) = (map.facing.cos(), -map.facing.sin());
        let dir = [fx, -fz];
        let side_v = [-dir[1], dir[0]];
        let (ax, ay) = (cx - self.map_pan[0], cy - self.map_pan[1]);
        let tip = [ax + dir[0] * 10.0, ay + dir[1] * 10.0];
        let left = [ax - dir[0] * 5.0 + side_v[0] * 5.0, ay - dir[1] * 5.0 + side_v[1] * 5.0];
        let right = [ax - dir[0] * 5.0 - side_v[0] * 5.0, ay - dir[1] * 5.0 - side_v[1] * 5.0];
        let orange = [0.86, 0.43, 0.16, 1.0];
        {
            let (b, _, _, _) = gu.parts();
            b.push_corners([tip, left, right, right], [orange; 4]);
        }
        let mut labels = Vec::new();
        for s in &mut self.seen {
            s.live = false;
        }
        self.index_seen();
        for d in map.dots {
            if !dot_shown(d.kind, d.nm.is_some(), self.filters) {
                continue;
            }
            let at = xf.world(d.x, d.z);
            if at[0] < area[0] - 8.0
                || at[1] < area[1] - 8.0
                || at[0] > area[0] + area[2] + 8.0
                || at[1] > area[1] + area[3] + 8.0
            {
                continue;
            }
            let name = dot_name(w, d);
            let dist = (d.x - map.pos.0).hypot(d.z - map.pos.1);
            let monster = matches!(d.kind, Mark::Mob | Mark::Ours | Mark::Allied | Mark::Other | Mark::Aggro);
            let nm = d.nm.is_some();
            let claimed = matches!(d.kind, Mark::Ours | Mark::Allied | Mark::Other);
            let aggro = d.kind == Mark::Aggro;
            let tint = (monster && !nm && !name.is_empty()).then(|| super::thor_map::dot_rgba(name));
            if d.scan {
                draw_scan_mark(gu, at);
            } else {
                draw_mark(gu, at, d.kind, d.target, nm, tint);
            }
            self.note_seen(d.id, name, dist, at, d.x, d.z, monster, nm, claimed, aggro);
            if self.show_names
                && let Some(nm_name) = d.nm
            {
                // Wide Scan's distance: flat (x / z), whole yalms, from where we stand now.
                let text = thor_logic::nm_label(nm_name, dist);
                labels.push((at[0], at[1], dist, gu.text_width(&text), text, d.scan));
            }
        }
        self.seen.retain(|s| s.live);
        self.index_seen();
        // The toggle only hides the shade. Marks are kept either way, with the same cap.
        self.record_habitats();
        if self.show_names {
            super::thor_map::nearest_monsters(
                &self.seen,
                super::thor_map::KIND_CAP,
                &mut self.kind_order,
                &mut self.kind_pick,
            );
            super::thor_map::assign_kinds(&self.seen, &self.kind_pick, &mut self.kinds);
        } else {
            self.kinds.clear();
        }
        // Notable names first, then one name per kind, on one occupied list. A kind with no free
        // spot is not drawn; its dot was already painted. A free kind keeps its old offset.
        let bar = self.current_nav(layout).pill;
        if self.show_names {
            let line_h = super::thor_map::NM_ROW;
            let mut occupied = thor_logic::map_label_blocks(&placed, bar);
            if self.draw_on {
                occupied.push(placed.done);
            }
            let nm_dots: Vec<(f32, f32, f32, f32)> =
                labels.iter().map(|(x, y, dist, w, _, _)| (*x, *y, *dist, *w)).collect();
            let label_at = thor_logic::place_labels_into(&nm_dots, line_h, &mut occupied, area, None);
            for (i, (_, _, _, _, text, scan)) in labels.iter().enumerate() {
                if let Some((x, y)) = label_at.get(i).copied().flatten() {
                    nm_chip(gu, text, x, y, *scan);
                }
            }
            // Rank, not distance. `nearest_monsters` already ordered a call for help, then a claim, then the
            // nearest. A close plain kind must not take the chip from one of those when the names collide.
            let kind_dots: Vec<(f32, f32, f32, f32)> = self
                .kinds
                .iter()
                .enumerate()
                .map(|(i, slot)| (slot.at[0], slot.at[1], i as f32, gu.text_width(&slot.name)))
                .collect();
            let kind_at = thor_logic::place_labels_into(
                &kind_dots,
                line_h,
                &mut occupied,
                area,
                Some(thor_logic::KIND_LABEL_HOME),
            );
            for (slot, at) in self.kinds.iter().zip(&kind_at) {
                if let Some((x, y)) = *at {
                    map_chip(gu, &slot.name, x, y, super::thor_map::label_ink(&slot.name));
                }
            }
        }
        if self.show_habitats {
            self.draw_habitats(gu, &xf);
        }
        self.draw_map_pins(gu, &xf);
        self.refresh_track(w, map.pos);
        self.draw_track(gu, &xf, area, map.pos);
        self.refresh_guide(map.pos);
        self.draw_guide(gu, &xf, area);
        self.draw_party(gu, w, &xf, area);
        self.draw_grid(gu, w, &map.region, &xf, area);
        {
            let (b, _, _, _) = gu.parts();
            b.set_clip(None);
        }
        let ceiling = bar[1];
        self.draw_popup(gu, area, ceiling);
        self.map_chrome(gu, layout, &placed, span, note_y);
        // Under the tools row, so the Done plate stays clear of the list.
        let pins_top = placed.tools[1] + placed.tools[3] + 4.0;
        self.draw_pin_panel(gu, area, pins_top, ceiling);
        self.draw_map_note(gu, area, note_y);
    }

    /// Keeps the name string for a dot that is still on screen. A new id allocates once.
    fn note_seen(
        &mut self,
        id: u32,
        name: &str,
        dist: f32,
        at: [f32; 2],
        x: f32,
        z: f32,
        monster: bool,
        nm: bool,
        claimed: bool,
        aggro: bool,
    ) {
        if name.is_empty() {
            return;
        }
        let found = self.seen_ix.get(&(id, nm)).copied();
        if let Some(i) = found {
            let s = &mut self.seen[i];
            s.live = true;
            s.dist = dist;
            s.at = at;
            s.x = x;
            s.z = z;
            s.monster = monster;
            s.claimed = claimed;
            s.aggro = aggro;
            if s.name != name {
                s.name = name.to_string();
            }
        }
        self.remember_kind(name, nm, monster, x, z);
        if found.is_some() {
            return;
        }
        let i = self.seen.len();
        self.seen.push(super::thor_map::DotSeen {
            id,
            name: name.to_string(),
            dist,
            at,
            x,
            z,
            monster,
            nm,
            live: true,
            claimed,
            aggro,
        });
        self.seen_ix.insert((id, nm), i);
    }

    /// First `(id, nm)` wins, matching the old linear search.
    fn index_seen(&mut self) {
        self.seen_ix.clear();
        for (i, s) in self.seen.iter().enumerate() {
            self.seen_ix.entry((s.id, s.nm)).or_insert(i);
        }
    }

    /// A short tap on the map picture, not on a button. The nearest dot within a finger's width opens its card.
    fn tap_map(&mut self, p: [f32; 2], w: Option<&super::World>) {
        // The last paint's dots are in layout pixels, which is what `p` is.
        const REACH: f32 = 22.0;
        let best = self
            .seen
            .iter()
            .filter(|s| (s.at[0] - p[0]).hypot(s.at[1] - p[1]) <= REACH)
            .min_by(|a, b| (a.at[0] - p[0]).hypot(a.at[1] - p[1]).total_cmp(&(b.at[0] - p[0]).hypot(b.at[1] - p[1])))
            .map(|s| (s.name.clone(), s.at, s.id, s.monster, s.nm, s.x, s.z));
        let Some((name, at, id, monster, nm, x, z)) = best else {
            self.popup = self.pin_popup(p);
            if self.popup.is_none() {
                self.clear_guide();
            }
            return;
        };
        let extra = w
            .and_then(|world| super::gmdata::catalog().and_then(|c| c.levels(world.pos_zone, &name)))
            .map(|(lo, hi)| format!("Lv {}", super::gmdata::level_span(lo, hi)))
            .unwrap_or_default();
        self.popup = Some(MapPopup { name, extra, at, id, monster, nm, x, z });
    }

    /// A pin under the finger, when no monster dot was closer.
    fn pin_popup(&self, p: [f32; 2]) -> Option<MapPopup> {
        let xf = self.map_xf?;
        const REACH: f32 = 22.0;
        let (name, at, x, z) = self
            .map_pins
            .iter()
            .filter_map(|pin| {
                let at = xf.world(pin.x, pin.z);
                let d = (at[0] - p[0]).hypot(at[1] - p[1]);
                (d <= REACH).then_some((d, pin.name.clone(), at, pin.x, pin.z))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name, at, x, z)| (name, at, x, z))?;
        Some(MapPopup { name, extra: String::new(), at, id: 0, monster: false, nm: false, x, z })
    }

    fn draw_popup(&mut self, gu: &mut GameUi, area: [f32; 4], ceiling: f32) {
        let hab_on = match (&self.habitat_focus, &self.popup) {
            (Some(n), Some(p)) => p.monster && n == &p.name,
            _ => false,
        };
        let Some(pop) = &self.popup else { return };
        let kind_ok = pop.monster && !pop.nm;
        let hab = pop.monster && !pop.name.is_empty();
        let stop = self.track.is_some();
        let tw =
            gu.text_width(&pop.name).max(if pop.extra.is_empty() { 0.0 } else { gu.text_width(&pop.extra) }).max(96.0);
        let text_h = if pop.extra.is_empty() { 18.0 } else { 34.0 };
        let h = text_h + 22.0 + if hab { 22.0 } else { 0.0 };
        // Stop sits to the right of the name, not on top of it.
        let w = tw + 10.0 + if stop { 40.0 } else { 0.0 };
        let mut x = pop.at[0] + 10.0;
        let mut y = pop.at[1] - h - 4.0;
        if x + w > area[0] + area[2] {
            x = pop.at[0] - w - 6.0;
        }
        x = x.clamp(area[0] + 2.0, (area[0] + area[2] - w - 2.0).max(area[0] + 2.0));
        let bottom = ceiling.min(area[1] + area[3]);
        y = y.clamp(area[1] + 2.0, (bottom - h - 2.0).max(area[1] + 2.0));
        let name_ink = if pop.nm {
            nm_ink(false)
        } else if pop.monster {
            super::thor_map::label_ink(&pop.name)
        } else {
            super::thor_map::MAP_INK
        };
        let ink = super::thor_map::MAP_INK;
        gu.rect(x, y, w, h, super::thor_map::card(0.96));
        gu.companion_text_ink(&pop.name, x + 4.0, y + 1.0, 0, name_ink);
        if !pop.extra.is_empty() {
            gu.companion_text_ink(&pop.extra, x + 4.0, y + 16.0, 0, ink);
        }
        let by = y + text_h;
        let bw = (w - 8.0) / 2.0;
        self.hits.push(([x + 4.0, by, bw, 20.0], Kind::MapTrack(0)));
        gu.companion_text_ink("Track", x + 6.0, by, 0, ink);
        if kind_ok {
            self.hits.push(([x + 6.0 + bw, by, bw, 20.0], Kind::MapTrack(1)));
            gu.companion_text_ink("Kind", x + 8.0 + bw, by, 0, ink);
        } else {
            self.hits.push(([x + 6.0 + bw, by, bw, 20.0], Kind::MapGuide));
            gu.companion_text_ink("Guide", x + 8.0 + bw, by, 0, ink);
        }
        if stop {
            let stop_r = [x + w - 38.0, y + 1.0, 34.0, 16.0];
            self.hits.push((stop_r, Kind::MapTrack(2)));
            gu.companion_text_ink("Stop", stop_r[0], stop_r[1], 0, ink);
        }
        if hab {
            let hy = by + 22.0;
            let hw = if kind_ok { bw } else { w - 8.0 };
            self.hits.push(([x + 4.0, hy, hw.max(20.0), 20.0], Kind::MapHabitat));
            gu.companion_text_ink(if hab_on { "Habitat on" } else { "Habitat" }, x + 6.0, hy, 0, ink);
            if kind_ok {
                self.hits.push(([x + 6.0 + bw, hy, bw, 20.0], Kind::MapGuide));
                gu.companion_text_ink("Guide", x + 8.0 + bw, hy, 0, ink);
            }
        }
    }

    /// What is tracked, so an off-screen monster still dirties the map.
    pub(super) fn track_wake(&self) -> Option<(u8, u32, &str)> {
        self.track.as_ref().map(|t| (t.how, t.id, t.name.as_str()))
    }

    fn publish_mini(&self) {
        super::thor_map::publish_marks(self.pins_zone, &self.map_pins, self.track_world());
    }

    fn track_world(&self) -> Option<(f32, f32)> {
        self.track.as_ref().filter(|t| t.known).map(|t| (t.x, t.z))
    }

    /// Where the tracked thing stands, from the dots on screen.
    fn located(&self) -> Option<(f32, f32)> {
        let t = self.track.as_ref()?;
        match t.how {
            1 => self.seen.iter().find(|s| !s.nm && s.id == t.id).map(|s| (s.x, s.z)),
            2 => self
                .seen
                .iter()
                .filter(|s| s.monster && !s.nm && s.name == t.name)
                .min_by(|a, b| a.dist.total_cmp(&b.dist))
                .map(|s| (s.x, s.z)),
            3 => self.seen.iter().find(|s| s.nm && s.name == t.name).map(|s| (s.x, s.z)),
            4 => t.known.then_some((t.x, t.z)),
            _ => None,
        }
    }

    /// The entity list still has a monster the map window has panned off.
    fn entity_at(&self, w: Option<&super::World>, me: (f32, f32)) -> Option<(f32, f32)> {
        let (world, t) = (w?, self.track.as_ref()?);
        match t.how {
            1 => world.entities.get(&t.id).map(|e| (e.pos.x, e.pos.z)),
            2 | 3 => world
                .entities
                .values()
                .filter(|e| e.name == t.name)
                .min_by(|a, b| {
                    let da = (a.pos.x - me.0).hypot(a.pos.z - me.1);
                    let db = (b.pos.x - me.0).hypot(b.pos.z - me.1);
                    da.total_cmp(&db)
                })
                .map(|e| (e.pos.x, e.pos.z)),
            _ => None,
        }
    }

    fn refresh_track(&mut self, w: Option<&super::World>, me: (f32, f32)) {
        let found = self.located().or_else(|| self.entity_at(w, me)).or_else(|| self.scan_at(w));
        let moved = if let Some((x, z)) = found {
            let Some(t) = self.track.as_mut() else { return };
            let moved = !t.known || (t.x - x).hypot(t.z - z) > 0.4;
            t.x = x;
            t.z = z;
            t.known = true;
            moved
        } else {
            false
        };
        if moved {
            self.publish_mini();
        }
        self.notice_nm(w);
    }

    fn scan_at(&self, w: Option<&super::World>) -> Option<(f32, f32)> {
        let world = w?;
        let t = self.track.as_ref().filter(|t| t.how == 3)?;
        world
            .scan
            .entries
            .values()
            .find(|e| e.name.eq_ignore_ascii_case(&t.name))
            .map(|e| (world.scan.origin.0 + e.dx as f32, world.scan.origin.1 + e.dz as f32))
    }

    fn notice_nm(&mut self, w: Option<&super::World>) {
        let Some(world) = w else { return };
        let Some(t) = self.track.as_ref() else { return };
        if t.how != 3 || self.track_gen == world.scan.generation {
            return;
        }
        let name = t.name.clone();
        self.track_gen = world.scan.generation;
        if world.scan.entries.values().any(|e| e.name.eq_ignore_ascii_case(&name)) {
            self.map_note = format!("{name} is on Wide Scan.");
            self.map_note_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(4));
        }
    }

    fn arm_track(&mut self, kind: bool) {
        let Some(pop) = self.popup.as_ref() else { return };
        let how = if kind && pop.monster && !pop.nm {
            2
        } else if pop.nm {
            3
        } else if pop.monster {
            1
        } else {
            4
        };
        self.track = Some(Tracked { how, id: pop.id, name: pop.name.clone(), x: pop.x, z: pop.z, known: true });
        self.track_dist = -1;
        self.track_gen = u64::MAX;
        self.publish_mini();
    }

    fn stop_track(&mut self) {
        self.track = None;
        self.track_label.clear();
        self.track_dist = -1;
        self.publish_mini();
    }

    /// Tracks a kind or notable monster from the zone list.
    fn track_listed(&mut self, i: u8) {
        let Some(k) = self.zone_kinds.get(i as usize) else { return };
        self.track =
            Some(Tracked { how: if k.nm { 3 } else { 2 }, id: 0, name: k.name.clone(), x: k.x, z: k.z, known: true });
        self.track_dist = -1;
        self.track_gen = u64::MAX;
        self.publish_mini();
    }

    fn remember_kind(&mut self, name: &str, nm: bool, monster: bool, x: f32, z: f32) {
        if name.is_empty() || !(monster || nm) {
            return;
        }
        if let Some(k) = self.zone_kinds.iter_mut().find(|k| k.nm == nm && k.name == name) {
            k.x = x;
            k.z = z;
            return;
        }
        if self.zone_kinds.len() >= 32 {
            self.zone_kinds.remove(0);
        }
        self.zone_kinds.push(ZoneKind { name: name.to_string(), nm, x, z });
    }

    fn expire_note(&mut self, now: std::time::Instant) {
        if self.map_note_until.is_some_and(|t| now >= t) {
            self.map_note_until = None;
            self.map_note.clear();
        }
    }

    /// Zone, party and character changes, the guide search, and the habitat timer. Not the paint.
    fn note_world(&mut self, world: Option<&super::World>, now: std::time::Instant) {
        let Some(world) = world else {
            if self.world_zone != u16::MAX {
                self.left_zone();
                self.world_zone = u16::MAX;
                self.world_char = 0;
            }
            return;
        };
        if self.world_char != 0 && world.my_id != 0 && self.world_char != world.my_id {
            self.left_zone();
        }
        if world.my_id != 0 {
            self.world_char = world.my_id;
        }
        if self.world_zone != u16::MAX && self.world_zone != world.pos_zone {
            self.left_zone();
        }
        self.world_zone = world.pos_zone;
        let mut live = [(0u32, 0u16); 18];
        let mut n = 0usize;
        for m in world.party.members() {
            if n >= live.len() {
                break;
            }
            live[n] = (m.id, m.zone);
            n += 1;
        }
        super::thor_map::prune_party(&live[..n]);
        self.step_guide(world);
        self.flush_habitats_later(now);
    }

    /// Drops tracking, the guide, the popup and the notice, and forgets party positions.
    fn left_zone(&mut self) {
        self.save_habitats();
        self.stop_track();
        self.clear_guide();
        self.popup = None;
        self.seen.clear();
        self.seen_ix.clear();
        self.zone_kinds.clear();
        self.map_note.clear();
        self.map_note_until = None;
        self.map_xf = None;
        self.map_area = [0.0; 4];
        self.habitat_focus = None;
        super::thor_map::clear_party();
    }

    /// A room or an unmapped zone must not keep the previous picture's dots or pins.
    fn clear_unmapped(&mut self) {
        self.map_xf = None;
        self.map_area = [0.0; 4];
        self.seen.clear();
        self.seen_ix.clear();
        self.popup = None;
    }

    /// One slice of the walk search. The paint only draws whatever this has already cached.
    fn step_guide(&mut self, world: &super::World) {
        if !self.show_guide || self.guide.is_none() {
            self.guide_search = None;
            return;
        }
        let (tx, tz) = self.guide.unwrap();
        let me = (world.pos.x, world.pos.z);
        let moved = self.guide_anchor.is_none_or(|p| super::thor_map::yalms(p, me) > super::thor_map::GUIDE_MOVE);
        let target_moved =
            self.guide_target.is_none_or(|p| super::thor_map::yalms(p, (tx, tz)) > super::thor_map::GUIDE_MOVE);
        let fresh = self.guide_search.is_none() && self.guide_path.is_empty() && !self.guide_straight;
        if moved || target_moved || fresh {
            self.guide_anchor = Some(me);
            self.guide_target = Some((tx, tz));
            self.guide_said = false;
            if world.ground.is_none() {
                self.guide_search = None;
                self.guide_path.clear();
                self.guide_straight = true;
                self.guide_said = true;
            } else {
                let from = [world.pos.x, world.pos.y, world.pos.z];
                self.guide_search =
                    Some(super::thor_map::WalkSearch::begin(from, [tx, tz], super::thor_map::GUIDE_NODE_CAP));
            }
        }
        let Some(ground) = world.ground.as_ref() else { return };
        let end = {
            let Some(search) = self.guide_search.as_mut() else { return };
            search.step(super::thor_map::GUIDE_STEP_NODES, super::thor_map::GUIDE_STEP_MS, &mut |a, b| {
                let got = ground.walk(glam::Vec3::new(a[0], a[1], a[2]), glam::Vec3::new(b[0], b[1], b[2]), 1.2);
                [got.x, got.y, got.z]
            })
        };
        match end {
            super::thor_map::PathEnd::Working => self.guide_steps = self.guide_steps.wrapping_add(1),
            super::thor_map::PathEnd::Found => {
                let path = self.guide_search.take().map(|s| s.path().to_vec()).unwrap_or_default();
                self.guide_straight = path.len() < 2;
                self.guide_said = self.guide_straight;
                self.guide_path = path;
            }
            super::thor_map::PathEnd::Blocked | super::thor_map::PathEnd::Capped => {
                self.guide_path.clear();
                self.guide_straight = true;
                self.guide_said = true;
                self.guide_search = None;
            }
        }
    }

    fn sync_party(&mut self, world: &super::World) {
        let mut sig = world.pos_zone as u64;
        for m in world.party.members() {
            if m.id == 0 || m.id == world.my_id {
                continue;
            }
            sig = sig.wrapping_mul(0x9E37).wrapping_add(m.id as u64 ^ (m.zone as u64) << 32 ^ (m.away as u64) << 48);
            for b in m.name.bytes() {
                sig = sig.wrapping_mul(0x9E37).wrapping_add(b as u64);
            }
        }
        if sig == self.party_sig {
            return;
        }
        self.party_sig = sig;
        self.party_away.clear();
        for m in world.party.members() {
            if m.id == 0 || m.id == world.my_id || (m.away == 0 && m.zone == world.pos_zone) {
                continue;
            }
            let zone = world
                .names
                .as_deref()
                .and_then(|n| crate::dat::names::NameSource::place(n, m.zone as u32))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| m.zone.to_string());
            let name = if m.name.is_empty() { format!("{:#x}", m.id) } else { m.name.clone() };
            self.party_away.push(format!("{name}  {zone}"));
        }
    }

    fn draw_party(&mut self, gu: &mut GameUi, w: Option<&super::World>, xf: &super::thor_map::Xform, area: [f32; 4]) {
        let Some(world) = w else { return };
        self.sync_party(world);
        let own = world.party.own_flags;
        for m in world.party.members() {
            if m.id == 0 || m.id == world.my_id || m.away != 0 || m.zone != world.pos_zone {
                continue;
            }
            let pos = world
                .entities
                .get(&m.id)
                .map(|e| (e.pos.x, e.pos.z))
                .or_else(|| super::thor_map::party_at(m.id, world.pos_zone));
            let Some((x, z)) = pos else { continue };
            let at = xf.world(x, z);
            if at[0] < area[0] - 8.0
                || at[1] < area[1] - 8.0
                || at[0] > area[0] + area[2] + 8.0
                || at[1] > area[1] + area[3] + 8.0
            {
                continue;
            }
            let alliance = (m.flags ^ own) & 3 != 0;
            let rgba = if alliance { super::thor_map::ALLIANCE_DOT_RGBA } else { super::thor_map::PARTY_DOT_RGBA };
            diamond(gu, at[0], at[1], 5.5, rgba, [0.05, 0.04, 0.03, 1.0]);
            if !m.name.is_empty() {
                map_chip(gu, &m.name, at[0] + 8.0, at[1] - 14.0, super::thor_map::ink_rgba(rgba));
            }
        }
        for (i, line) in self.party_away.iter().enumerate() {
            let y = area[1] + 36.0 + i as f32 * 16.0;
            if y > area[1] + area[3] - 18.0 {
                break;
            }
            let tw = gu.text_width(line);
            let x = area[0] + area[2] - tw - 4.0;
            gu.rect(x - 2.0, y - 1.0, tw + 4.0, super::thor_map::CHIP_H, super::thor_map::paper(1.0));
            gu.companion_text_ink(line, x, y, 0, super::thor_map::MAP_INK);
        }
    }

    fn draw_track(&mut self, gu: &mut GameUi, xf: &super::thor_map::Xform, area: [f32; 4], me: (f32, f32)) {
        let (x, z, known) = {
            let Some(t) = self.track.as_ref() else { return };
            (t.x, t.z, t.known)
        };
        if !known {
            return;
        }
        let dist = super::thor_map::yalms(me, (x, z));
        let whole = dist.round() as i32;
        if whole != self.track_dist {
            self.track_dist = whole;
            self.track_label = format!("{whole}");
        }
        let to = xf.world(x, z);
        let from = [area[0] + area[2] * 0.5 - self.map_pan[0], area[1] + area[3] * 0.5 - self.map_pan[1]];
        let spot = super::thor_map::track_spot(from, to, area, dist);
        let gold = [0.95, 0.78, 0.25, 1.0];
        if let Some(at) = spot.at {
            ring(gu, at, 11.0, 1.6, gold);
            map_chip(gu, &self.track_label, at[0] + 12.0, at[1] - 16.0, super::thor_map::MAP_INK);
            self.hits.push(([at[0] - 14.0, at[1] - 14.0, 28.0, 28.0], Kind::MapTrack(2)));
        }
        if let Some(edge) = spot.edge {
            self.hits.push(([edge[0] - 14.0, edge[1] - 14.0, 28.0, 28.0], Kind::MapTrack(2)));
            let dir = spot.dir;
            let tip = [edge[0] + dir[0] * 9.0, edge[1] + dir[1] * 9.0];
            let left = [edge[0] - dir[0] * 4.0 + dir[1] * 5.0, edge[1] - dir[1] * 4.0 - dir[0] * 5.0];
            let right = [edge[0] - dir[0] * 4.0 - dir[1] * 5.0, edge[1] - dir[1] * 4.0 + dir[0] * 5.0];
            gu.quad([tip, left, right, right], [gold; 4]);
            map_chip(gu, &self.track_label, edge[0] + 8.0, edge[1] - 14.0, super::thor_map::MAP_INK);
        }
    }

    /// Column letters on the top edge, row numbers on the left, and the current square in the top-right.
    /// The cell is `Region::grid`'s. The strings are the static letters and a cached square. A letter
    /// that would cover the square chip is not drawn.
    fn draw_grid(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        shown: &super::map::Region,
        xf: &super::thor_map::Xform,
        area: [f32; 4],
    ) {
        let show = w.is_some_and(|world| world.ground.is_some() && !world.room_flag);
        let key = match w {
            Some(world) => {
                let show = world.ground.is_some() && !world.room_flag;
                let exact = world.ground.as_ref().and_then(|g| {
                    super::map::Region::find_key(&world.map_regions, world.pos_zone, g.map_key(world.pos))
                        .filter(|r| r.need() != super::map::Need::Nothing)
                });
                super::thor_map::square(show, exact, world.pos.x, world.pos.z)
            }
            None => super::thor_map::Square::Hidden,
        };
        if key != self.grid_key {
            self.grid_text = key.text();
            self.grid_key = key;
        }
        let square = if self.grid_text.is_empty() {
            [0.0; 4]
        } else {
            let tw = gu.text_width(&self.grid_text);
            let at = super::thor_map::square_at(area, tw);
            [at[0] - 3.0, at[1] - 1.0, tw + 6.0, 16.0]
        };
        super::thor_map::place_axes(shown, xf, area, show, square, &mut self.axis);
        let chip = super::thor_map::paper(1.0);
        for label in &self.axis {
            let w = gu.text_width(label.text);
            let (x, y) =
                if label.column { (label.at[0] - w * 0.5, label.at[1]) } else { (label.at[0], label.at[1] - 8.0) };
            gu.rect(x - 1.0, y - 1.0, w + 2.0, super::thor_map::CHIP_H, chip);
            gu.companion_text_ink(label.text, x, y, 0, super::thor_map::MAP_INK);
        }
        if self.grid_text.is_empty() {
            return;
        }
        gu.rect(square[0], square[1], square[2], square[3], super::thor_map::paper(1.0));
        gu.companion_text_ink(&self.grid_text, square[0] + 3.0, square[1] + 1.0, 0, super::thor_map::MAP_INK);
    }

    /// The tools plate (or Done, while drawing), the zoom factor, and the sheet when it is open.
    fn map_chrome(
        &mut self,
        gu: &mut GameUi,
        layout: &thor_logic::ScreenLayout,
        placed: &thor_logic::MapLayout,
        span: f32,
        note_y: f32,
    ) {
        if self.draw_on {
            let label = fit_label(gu, thor_logic::DRAW_DONE, (placed.done[2] - 8.0).max(1.0));
            self.key_face(gu, placed.done, &label, Kind::MapDraw, YELLOW);
        } else if !self.map_tools {
            self.key_face(gu, placed.tools, "", Kind::MapTools, WHITE);
            paint_gear(gu, placed.tools);
        }
        if super::thor_logic::map_foot_shown(self.loot_reserve)
            && let Some(label) = thor_logic::zoom_caption(span)
        {
            light_chip(gu, placed.level, &label);
        }
        // On a short panel this strip sits on the sheet's last row. Leave it off while the sheet is open,
        // and while the loot card is using the same strip.
        if self.scan_note.is_some() && !self.map_tools && super::thor_logic::map_foot_shown(self.loot_reserve) {
            let map = placed.map;
            let text = fit_label(gu, thor_logic::AUTO_SCAN_WARNING, map[2] - 8.0);
            let y = note_y.max(map[1] + 2.0);
            gu.rect(map[0], y - 2.0, map[2], thor_logic::MAP_NOTE_H, [0.0, 0.0, 0.0, 0.7]);
            gu.companion_text(&text, map[0] + 4.0, y, 0, YELLOW);
        }
        if self.map_tools {
            self.draw_map_tools(gu, layout);
        }
    }

    /// Opaque card over the map. A tap on the dimmed map closes it; a tap on the card does not.
    fn draw_map_tools(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout) {
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        draw_popup_scrim(gu, lw, lh);
        self.hits.push(([0.0, 0.0, lw, lh], Kind::MapToolsClose));
        let tools = thor_logic::map_tools(layout);
        draw_ffxi_window(gu, tools.card);
        self.hits.push((tools.card, Kind::MapToolsGrab));
        let title_x = tools.card[0] + thor_logic::SHEET_RADIUS + 4.0;
        let title_y = tools.close[1] + (tools.close[3] - 16.0).max(0.0) * 0.5;
        let sq = thor_logic::sheet_x(tools.card, tools.close);
        let title = fit_label(gu, "Map", (sq[0] - title_x - 4.0).max(1.0));
        gu.companion_text(&title, title_x, title_y, 0, WHITE);
        self.paint_close_x(gu, tools.card, tools.close, Kind::MapToolsClose);
        self.chip_hit(gu, tools.zoom[0], "−", Kind::Zoom(-1), false);
        self.chip_hit(gu, tools.zoom[1], "+", Kind::Zoom(1), false);
        for (i, r) in tools.filters.iter().enumerate() {
            let on = self.filters & (1 << i) != 0;
            let label = fit_label(gu, FILTERS[i], (r[2] - 8.0).max(1.0));
            self.chip_hit(gu, *r, &label, Kind::Filter(i as u8), on);
        }
        let on = thor_logic::auto_scan_every(self.auto_scan).is_some();
        let scan = fit_label(gu, &thor_logic::auto_scan_label(self.auto_scan), (tools.scan[2] - 8.0).max(1.0));
        self.key_face(gu, tools.scan, &scan, Kind::AutoScan, if on { YELLOW } else { GREY });
        let faces = [
            (tools.names, "Names", Kind::MapNames, if self.show_names { YELLOW } else { GREY }),
            (tools.pins, "Pins", Kind::MapPins, if self.pins_open { YELLOW } else { GREY }),
            (tools.draw, "Draw", Kind::MapDraw, if self.draw_on { YELLOW } else { GREY }),
            (tools.clear, "Clear", Kind::MapClear, WHITE),
        ];
        for (r, text, kind, ink) in faces {
            let label = fit_label(gu, text, (r[2] - 8.0).max(1.0));
            self.key_face(gu, r, &label, kind, ink);
        }
    }

    fn watch_map(&mut self, gu: &mut GameUi, name: &str) {
        if self.map_tex == name {
            return;
        }
        if !self.map_tex.is_empty() {
            gu.release_image(&self.map_tex);
        }
        self.map_tex = name.to_string();
    }

    fn gear_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        screen: &thor_logic::ScreenLayout,
        layout: &thor_logic::ScreenLayout,
        set_name: Option<&str>,
    ) {
        let placed = thor_logic::gear_layout(layout);
        let Some(world) = w else {
            gu.companion_text("Equipment is here once you are in game.", placed.name[0], placed.name[1], 0, WHITE);
            return;
        };
        if self.gear_upgrades() {
            self.sync_upgrades(world);
            let stop = self.drawn_strip(screen).map(|g| g.card[1]);
            self.paint_upgrades(gu, layout, &placed, stop);
            return;
        }
        let label = set_name.unwrap_or("No equip set matches");
        self.paint_gear_chips(gu, placed.name, label, if set_name.is_some() { YELLOW } else { GREY });
        self.gear_max = placed.max_scroll;
        self.gear_scroll = self.gear_scroll.clamp(0.0, self.gear_max);
        for (slot, r) in placed.visible(self.gear_scroll) {
            gu.equip_slot(r[0], r[1], r[2], slot);
            if self.gear == Some(slot as u8) {
                let c = [0.95, 0.78, 0.25, 1.0];
                gu.rect(r[0], r[1], r[2], 2.0, c);
                gu.rect(r[0], r[1] + r[3] - 2.0, r[2], 2.0, c);
                gu.rect(r[0], r[1], 2.0, r[3], c);
                gu.rect(r[0] + r[2] - 2.0, r[1], 2.0, r[3], c);
            }
            if let Some(id) = worn(world, slot) {
                let icon = (r[2] * 0.62).min(32.0);
                self.icon(
                    gu,
                    world.item_info.as_deref().map(|c| c as &dyn ItemInfo),
                    id,
                    r[0] + (r[2] - icon) / 2.0,
                    r[1] + (r[3] - icon) / 2.0,
                    icon,
                );
            }
            self.hits.push((r, Kind::Gear(slot as u8)));
        }
        self.status(gu, world, placed.status, placed.stat_cols);
        self.draw_levels(gu, world, placed.levels);
        if let Some(slot) = self.gear {
            self.help = worn(world, slot as usize).and_then(|id| {
                let (c, i) = world.inv.equip.get(slot as usize).copied().flatten()?;
                Some((id, c, i, true))
            });
        }
    }

    /// Equipped | Upgrades, and the label to their right. The grid under the name row is unchanged.
    fn paint_gear_chips(&mut self, gu: &mut GameUi, name: [f32; 4], label: &str, label_ink: [u8; 4]) {
        let (chips, rest) = super::thor_upgrades::chip_band(name);
        let y = name[1] + (name[3] - 16.0).max(0.0) / 2.0;
        let titles = ["Equipped", "Upgrades"];
        for (i, rect) in chips.iter().enumerate() {
            let on = super::thor_upgrades::view_id(self.gear_view) == i as u8;
            let text = fit_label(gu, titles[i], (rect[2] - 4.0).max(1.0));
            gu.companion_text(&text, rect[0], y, 0, if on { YELLOW } else { WHITE });
            self.hits.push((*rect, Kind::JobChip(i as u8)));
        }
        if !label.is_empty() {
            let text = fit_label(gu, label, (rest[2] - 4.0).max(1.0));
            gu.companion_text(&text, rest[0], y, 0, label_ink);
        }
    }

    fn gear_chip_tap(&mut self, i: u8) {
        let next = super::thor_upgrades::view_id(i);
        // Clear before the same-chip return. A second tap on the open chip was leaving the card up.
        self.help = None;
        self.gear = None;
        self.help_page = 0;
        self.close_upgrade();
        if self.gear_view == next {
            self.hits_stale = true;
            return;
        }
        self.gear_view = next;
        self.gear_view_tapped = true;
        self.upgrade_list = 0.0;
        self.hits_stale = true;
    }

    fn note_upgrade_step(&mut self, layout: &thor_logic::ScreenLayout) {
        let bar = self.current_nav(layout);
        let help = thor_logic::help_page(layout, bar.occlude);
        self.upgrade_step = super::thor_blue::card_step(help.target);
    }

    fn sync_upgrades(&mut self, world: &super::World) {
        let wake = super::thor_upgrades::wake_of(world);
        let key = super::thor_upgrades::wake_hash(true, &wake);
        let ready = self.upgrade_cached.as_ref().map(|p| p.list_ready);
        if super::thor_upgrades::needs_rebuild(ready, self.upgrade_key, key) {
            let page = super::thor_upgrades::open_page(world);
            // An empty equipment list is not finished. The next paint tries the files again.
            self.upgrade_key = super::thor_upgrades::kept_key(key, page.list_ready);
            self.upgrade_cached = Some(page);
        }
        if let Some(slot) = self.upgrade_card
            && self.upgrade_cached.as_ref().and_then(|p| p.rows.get(slot as usize)).is_none()
        {
            self.upgrade_card = None;
            self.upgrade_from = None;
        }
    }

    fn open_upgrade(&mut self, index: u16) {
        let Ok(slot) = u8::try_from(index) else { return };
        let Some(row) = self.upgrade_cached.as_ref().and_then(|p| p.rows.get(slot as usize)) else { return };
        self.upgrade_from = Some(slot);
        self.upgrade_card = Some(slot);
        self.upgrade_scroll = 0.0;
        self.upgrade_lines = super::thor_upgrades::path_plate_rows(row.lines.len(), self.upgrade_step);
        self.hits_stale = true;
    }

    fn close_upgrade(&mut self) {
        let opened = self.upgrade_from.take();
        let was = self.upgrade_card.take().is_some();
        self.upgrade_scroll = 0.0;
        if was && let Some(slot) = opened {
            self.focus = Some(super::thor_focus::Wid::JobRow(slot as u16));
        }
    }

    /// One row per slot. Built when the bags, the job, the names, or the data file change. Sends nothing.
    fn paint_upgrades(
        &mut self,
        gu: &mut GameUi,
        layout: &thor_logic::ScreenLayout,
        placed: &thor_logic::GearLayout,
        strip_top: Option<f32>,
    ) {
        let job = self.upgrade_cached.as_ref().map(|p| p.job_label.clone()).unwrap_or_default();
        self.paint_gear_chips(gu, placed.name, &job, WHITE);
        let Some(page) = self.upgrade_cached.clone() else { return };
        let area = super::thor_upgrades::list_area(layout.body, placed.name, strip_top);
        let compact = super::thor_upgrades::compact_panel(layout.size);
        let geom = super::thor_upgrades::list_layout(area, layout.target, page.rows.len(), self.upgrade_list, 0.0);
        self.upgrade_list_max = geom.max_scroll;
        self.upgrade_list = self.upgrade_list.clamp(0.0, self.upgrade_list_max);
        gu.parts().0.set_clip(Some(geom.list));
        let floor = geom.list[1] + geom.list[3];
        for placed_row in &geom.rows {
            let Some(row) = page.rows.get(placed_row.index) else { continue };
            self.paint_upgrade_row(gu, placed_row.rect, placed_row.text_y, row, compact);
            let hit = super::thor_focus::clip_above(placed_row.rect, floor);
            if hit[3] > 1.0 {
                self.hits.push((hit, Kind::JobRow(row.slot as u16)));
            }
        }
        gu.parts().0.set_clip(None);
        if let Some(slot) = self.upgrade_card
            && let Some(row) = page.rows.get(slot as usize)
        {
            self.paint_upgrade_card(gu, layout, &row.lines);
        }
    }

    fn paint_upgrade_row(
        &mut self,
        gu: &mut GameUi,
        rect: [f32; 4],
        y: f32,
        row: &super::thor_upgrades::Row,
        compact: bool,
    ) {
        let x = rect[0] + 4.0;
        let w = (rect[2] - 8.0).max(1.0);
        let ink = super::thor_upgrades::tone_ink(row.tone);
        if row.name.is_empty() {
            let text = fit_label(gu, &row.mark, w);
            gu.companion_text(&text, x, y, 0, ink);
            return;
        }
        if compact {
            let [slot_w, name_w, mark_w] = super::thor_upgrades::compact_widths(w);
            gu.companion_text(&fit_label(gu, &row.slot_name, (slot_w - 2.0).max(1.0)), x, y, 0, GREY);
            gu.companion_text(&fit_label(gu, &row.name, (name_w - 2.0).max(1.0)), x + slot_w, y, 0, ink);
            gu.companion_text(&fit_label(gu, &row.short_mark, mark_w.max(1.0)), x + slot_w + name_w, y, 0, WHITE);
            return;
        }
        let slot_w = (w * 0.12).max(40.0);
        let bag_w = (w * 0.16).max(48.0);
        let mark_w = (w * 0.40).max(80.0);
        let name_w = (w - slot_w - bag_w - mark_w).max(40.0);
        gu.companion_text(&fit_label(gu, &row.slot_name, slot_w - 4.0), x, y, 0, GREY);
        gu.companion_text(&fit_label(gu, &row.name, name_w - 4.0), x + slot_w, y, 0, ink);
        gu.companion_text(&fit_label(gu, &row.bag, bag_w - 4.0), x + slot_w + name_w, y, 0, GREY);
        gu.companion_text(&fit_label(gu, &row.mark, mark_w), x + slot_w + name_w + bag_w, y, 0, WHITE);
    }

    /// The path from this piece, and what is still missing. Same plate as a Bestiary card. Sends nothing.
    fn paint_upgrade_card(
        &mut self,
        gu: &mut GameUi,
        layout: &thor_logic::ScreenLayout,
        lines: &[super::thor_upgrades::CardLine],
    ) {
        let bar = self.current_nav(layout);
        let help = thor_logic::help_page(layout, bar.occlude);
        let step = super::thor_blue::card_step(help.target);
        self.upgrade_step = step;
        // Same count `open_upgrade` stored: one extra row keeps the text under the X.
        self.upgrade_lines = super::thor_upgrades::path_plate_rows(lines.len(), step);
        let plate = super::thor_bestiary::card_plate(help.body, help.target, self.upgrade_lines);
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        draw_popup_scrim(gu, lw, lh);
        self.hits.push((layout.body, Kind::Close));
        self.hits.push((plate, Kind::List));
        draw_ffxi_window(gu, plate);
        let close = super::thor_bestiary::close_at(plate, help.target);
        let body_top = super::thor_blue::card_text_top(plate, close);
        let clip_top = plate[1] + 8.0;
        let clip_h = (plate[1] + plate[3] - 8.0 - clip_top).max(step);
        let visible = (plate[1] + plate[3] - 8.0 - body_top).max(step);
        self.upgrade_max = (lines.len() as f32 * step - visible).max(0.0);
        self.upgrade_scroll = self.upgrade_scroll.clamp(0.0, self.upgrade_max);
        let clip = [plate[0] + 8.0, clip_top, (plate[2] - 16.0).max(1.0), clip_h];
        gu.parts().0.set_clip(Some(clip));
        let mut y = body_top - self.upgrade_scroll;
        for line in lines {
            if y + step > clip[1] && y < clip[1] + clip[3] && !line.text.is_empty() {
                let ink = if line.complete { [0x40, 0x80, 0x40, 0x80] } else { WHITE };
                let room = super::thor_upgrades::line_room(clip[0], clip[2], close, y, step);
                gu.companion_text(&fit_label(gu, &line.text, room), clip[0], y, 0, ink);
            }
            y += step;
        }
        gu.parts().0.set_clip(None);
        self.paint_close_x(gu, plate, close, Kind::Close);
    }

    fn status(&mut self, gu: &mut GameUi, w: &super::World, area: [f32; 4], cols: u32) {
        let laid = thor_logic::status_layout(area, cols);
        self.status_max = laid.max_scroll;
        self.status_scroll = self.status_scroll.clamp(0.0, self.status_max);
        let scroll = self.status_scroll;
        gu.plain_frame(area[0], area[1], area[2], area[3]);
        gu.parts().0.set_clip(Some(area));
        let p = super::items::persona(w);
        let step = thor_logic::STATUS_LINE;
        let y_of = |row: u32| area[1] + row as f32 * step - scroll;
        let x = area[0] + 6.0;
        let col_w = if cols >= 2 { area[2] / 2.0 } else { area[2] };
        let mut row = 0u32;
        gu.companion_text(&p.name, x, y_of(row), 0, WHITE);
        row += 1;
        if !p.ready {
            gu.parts().0.set_clip(None);
            self.hits.push((area, Kind::Status));
            return;
        }
        let job = |slot: &Option<(String, u8)>| {
            slot.as_ref().map(|(lv, j)| {
                let name = super::items::JOBS.get(*j as usize).copied().unwrap_or("");
                format!("{lv}{name}")
            })
        };
        let line = match (job(&p.main), job(&p.sub)) {
            (Some(m), Some(s)) => format!("{m} / {s}"),
            (Some(m), None) => m,
            _ => String::new(),
        };
        let ink = if p.main_blue { [0xa0, 0x60, 0x20, 0x80] } else { WHITE };
        gu.companion_text(&line, x, y_of(row), 0, ink);
        row += 1;
        let hp = format!("HP {}{}", p.hp.0, p.hp.1);
        gu.companion_text(&hp, x, y_of(row), 0, WHITE);
        // Beside the numbers when the column has room, else on its own row: never over the digits.
        const GAUGE_W: f32 = 100.0;
        let right = area[0] + area[2] - 4.0;
        let hp_x = x + gu.text_width(&hp) + 8.0;
        if hp_x + GAUGE_W > right {
            row += 1;
            gu.retail_gauge(x, y_of(row), frac(&p.hp.0, &p.hp.1));
        } else {
            gu.retail_gauge(hp_x, y_of(row), frac(&p.hp.0, &p.hp.1));
        }
        row += 1;
        let mp = format!("MP {}{}", p.mp.0, p.mp.1);
        gu.companion_text(&mp, x, y_of(row), 0, WHITE);
        let mp_x = x + gu.text_width(&mp) + 8.0;
        if mp_x + GAUGE_W > right {
            row += 1;
            gu.retail_gauge(x, y_of(row), frac(&p.mp.0, &p.mp.1));
        } else {
            gu.retail_gauge(mp_x, y_of(row), frac(&p.mp.0, &p.mp.1));
        }
        row += 1;
        gu.companion_text(&format!("TP {}", p.tp.trim()), x, y_of(row), 0, WHITE);
        row += 1;
        let stat_rows = if cols >= 2 { 4 } else { 7 };
        for (i, (base, bonus)) in p.stats.iter().enumerate() {
            let col = if cols >= 2 { i % 2 } else { 0 };
            let line_i = if cols >= 2 { i / 2 } else { i };
            let sx = x + col as f32 * col_w;
            let sy = y_of(row + line_i as u32);
            gu.companion_text(STATS[i], sx, sy, 0, WHITE);
            gu.companion_text(base.trim(), sx + 36.0, sy, 0, WHITE);
            if let Some((s, tint)) = bonus {
                gu.companion_text(s.trim(), sx + 64.0, sy, 0, tint.to_le_bytes());
            }
        }
        row += stat_rows as u32;
        if let Some(st) = w.stats.as_ref() {
            gu.companion_text(&format!("Atk {}", st.atk), x, y_of(row), 0, WHITE);
            if cols >= 2 {
                gu.companion_text(&format!("Def {}", st.def), x + col_w, y_of(row), 0, WHITE);
                row += 1;
            } else {
                row += 1;
                gu.companion_text(&format!("Def {}", st.def), x, y_of(row), 0, WHITE);
                row += 1;
            }
            let elem_cols = cols.max(1);
            for (i, name) in ELEMS.iter().enumerate() {
                let col = i % elem_cols as usize;
                let line_i = i / elem_cols as usize;
                gu.companion_text(
                    &format!("{name} {}", st.elem[i]),
                    x + col as f32 * col_w,
                    y_of(row + line_i as u32),
                    0,
                    WHITE,
                );
            }
        }
        gu.parts().0.set_clip(None);
        self.hits.push((area, Kind::Status));
    }

    /// Job levels and crafts in `area`. Rows that do not fit scroll. A row that overlaps the
    /// band is drawn; the clip cuts whatever hangs out, so a short band does not go blank mid-scroll.
    fn draw_levels(&mut self, gu: &mut GameUi, w: &super::World, area: [f32; 4]) {
        if area[2] < 8.0 || area[3] < thor_logic::STATUS_LINE {
            self.levels_max = 0.0;
            self.levels_scroll = 0.0;
            return;
        }
        let view = gear_level_view(w);
        let rows = thor_logic::level_rows(&view, area[2]);
        self.levels_max = thor_logic::levels_max_scroll(rows.len(), area[3]);
        self.levels_scroll = self.levels_scroll.clamp(0.0, self.levels_max);
        let scroll = self.levels_scroll;
        let room = (area[2] - 8.0).max(1.0);
        gu.parts().0.set_clip(Some(area));
        for (i, row) in rows.iter().enumerate() {
            if !thor_logic::level_row_overlaps(i, scroll, area[3]) {
                continue;
            }
            let y = area[1] + i as f32 * thor_logic::STATUS_LINE - scroll;
            match row {
                thor_logic::LevelRow::Head(text) => {
                    let shown = fit_label(gu, text, room);
                    if !shown.is_empty() {
                        gu.companion_text(&shown, area[0] + 4.0, y, 0, GREY);
                    }
                }
                thor_logic::LevelRow::Dash => {
                    gu.companion_text("-", area[0] + 4.0, y, 0, GREY);
                }
                thor_logic::LevelRow::Jobs(left, right) => {
                    let cols = if right.is_some() { 2.0 } else { 1.0 };
                    let col_w = area[2] / cols;
                    paint_job(gu, left, area[0] + 4.0, y, (col_w - 8.0).max(1.0));
                    if let Some(right) = right {
                        paint_job(gu, right, area[0] + col_w + 4.0, y, (col_w - 8.0).max(1.0));
                    }
                }
                thor_logic::LevelRow::Craft(cell) => {
                    let text = thor_logic::craft_label(cell, room, |s| gu.text_width(s));
                    let shown = fit_label(gu, &text, room);
                    if !shown.is_empty() {
                        gu.companion_text(&shown, area[0] + 4.0, y, 0, WHITE);
                    }
                }
            }
        }
        gu.parts().0.set_clip(None);
        self.hits.push((area, Kind::Levels));
    }

    fn party_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, body: [f32; 4]) {
        gu.parts().0.set_clip(Some(body));
        let Some(world) = w else {
            gu.companion_text("Party and status are here once you are in game.", body[0], body[1], 0, WHITE);
            gu.parts().0.set_clip(None);
            return;
        };
        let wide = body[2] >= 280.0;
        let step = thor_logic::party_step(body[2]);
        if let Some((name, hpp)) = world.target.and_then(|id| world.entities.get(&id).map(|e| (e.name.clone(), e.hpp)))
        {
            let shown = if name.is_empty() { format!("{hpp}%") } else { format!("{name}  {hpp}%") };
            let line = fit_label(gu, &format!("Target  {shown}"), body[2] - 8.0);
            gu.companion_text(&line, body[0] + 4.0, body[1], 0, YELLOW);
        } else {
            gu.companion_text("No target", body[0] + 4.0, body[1], 0, GREY);
        }
        let rows = thor_logic::party_rows_clip(body);
        let members: Vec<_> = world.party.party().take(6).collect();
        self.party_n = members.len();
        if members.is_empty() {
            gu.companion_text("No party", body[0] + 4.0, body[1] + 18.0, 0, GREY);
            gu.parts().0.set_clip(None);
            return;
        }
        self.party_max = thor_logic::party_max_scroll_pad(body, members.len(), self.nav_clear);
        self.party_scroll = self.party_scroll.clamp(0.0, self.party_max);
        let zone = world.pos_zone;
        gu.parts().0.set_clip(Some(rows));
        for (i, m) in members.iter().enumerate() {
            let y = thor_logic::party_member_y(body, i, self.party_scroll);
            if y + step <= rows[1] + 0.4 || y >= rows[1] + rows[3] - 0.4 {
                continue;
            }
            let away = m.away != 0 || m.zone != zone;
            let ink = if away { GREY } else { WHITE };
            let name = if m.name.is_empty() { format!("{:#x}", m.id) } else { m.name.clone() };
            let hp = format!("HP {:>3}%", m.hpp);
            let mp = format!("MP {:>3}%  TP {:>4}", m.mpp, m.tp);
            let right = body[0] + body[2] - 4.0;
            let hp_w = gu.text_width(&hp);
            let mp_w = gu.text_width(&mp);
            if wide {
                let mp_x = (right - mp_w).max(body[0] + 4.0);
                let gauge_x = mp_x - 56.0;
                let hp_x = gauge_x - 4.0 - hp_w;
                let name_w = (hp_x - body[0] - 8.0).max(8.0);
                gu.companion_text(&fit_label(gu, &name, name_w), body[0] + 4.0, y, 0, ink);
                if hp_x >= body[0] {
                    gu.companion_text(&hp, hp_x, y, 0, WHITE);
                }
                if gauge_x >= body[0] {
                    gu.retail_gauge(gauge_x, y + 2.0, m.hpp as f32 / 100.0);
                }
                gu.companion_text(&mp, mp_x, y, 0, ink);
            } else {
                let hp_x = (right - hp_w).max(body[0] + 4.0);
                let name_w = (hp_x - body[0] - 8.0).max(8.0);
                gu.companion_text(&fit_label(gu, &name, name_w), body[0] + 4.0, y, 0, ink);
                gu.companion_text(&hp, hp_x, y, 0, WHITE);
                let mp_x = (right - mp_w).max(body[0] + 4.0);
                let gauge_x = mp_x - 56.0;
                if gauge_x >= body[0] {
                    gu.retail_gauge(gauge_x, y + 18.0, m.hpp as f32 / 100.0);
                }
                gu.companion_text(&mp, mp_x, y + 16.0, 0, ink);
            }
        }
        gu.parts().0.set_clip(None);
        // The page itself is the drag target. A tap does nothing; the list scrolls.
        self.hits.push((body, Kind::List));
    }

    fn items_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let Some(world) = w else {
            gu.companion_text("Items are here once you are in game.", layout.body[0], layout.body[1], 0, WHITE);
            return;
        };
        let bags = thor_logic::open_bags(&world.inv.sizes, world.inv.sizes2[4] != 0, world.mh_floors);
        self.bag_n = bags.len().max(1);
        self.bag_ids = bags.iter().map(|b| b.container).collect();
        if !bags.iter().any(|b| b.container == self.bag) {
            self.bag = bags.first().map(|b| b.container).unwrap_or(0);
        }
        let placed = thor_logic::items_layout(layout, bags.len());
        self.bag_rail = placed.rail;
        self.bag_max = placed.bag_max;
        self.bag_scroll = self.bag_scroll.clamp(0.0, self.bag_max);
        let used = used_of(&world.inv, self.bag);
        let max = world.inv.sizes.get(self.bag as usize).copied().unwrap_or(0).saturating_sub(1);
        let count = format!("{used}/{max}");
        let gil = inventory::gil_text(world.inv.gil() as i64);
        let mid = |r: [f32; 4]| r[1] + (r[3] - 16.0) / 2.0;
        gu.companion_text(&count, placed.count[0] + 4.0, mid(placed.count), 0, WHITE);
        gu.companion_text(&gil, placed.gil[0] + placed.gil[2] - gu.text_width(&gil) - 4.0, mid(placed.gil), 0, YELLOW);
        let sort = if self.sort_name { "By name" } else { "As stored" };
        self.button(gu, placed.sort, sort, Kind::Sort);
        let gate = pack_gate(world, self.bag);
        let ready = gate == thor_logic::SortGate::Ready;
        self.key_face(gu, placed.pack, "Sort", Kind::Pack, if ready { WHITE } else { GREY });
        // The hint stays while Sort is off. A tap on it also shows it on a short page with no room beside it.
        let hint = if ready { self.pack_note.map(|n| n.0) } else { Some(gate.hint()) };
        let mut foot = None;
        if let Some(hint) = hint.filter(|h| !h.is_empty()) {
            let x = placed.pack[0] + placed.pack[2] + 6.0;
            let room = layout.body[0] + layout.body[2] - x - 4.0;
            let shown = (room >= 24.0).then(|| fit_label(gu, hint, room)).filter(|t| !t.is_empty());
            if let Some(text) = shown {
                gu.companion_text(&text, x, mid(placed.pack), 0, GREY);
            } else if self.pack_note.is_some() {
                foot = Some(hint);
            }
        }
        for (i, r) in placed.visible_bags(self.bag_scroll) {
            let Some(b) = bags.get(i) else { continue };
            let ink = if b.container == self.bag { YELLOW } else { WHITE };
            self.key_face(gu, r, b.name, Kind::Bag(b.container), ink);
        }
        self.item_list(gu, world, &bags, placed.list);
        // No room beside the button: over the list's foot, after the rows and on its own backing, so it stays legible.
        if let Some(hint) = foot {
            let r = self.pack_foot_hit(placed.list);
            gu.rect(r[0], r[1], r[2].max(1.0), r[3].max(1.0), [0.10, 0.12, 0.18, 0.94]);
            gu.companion_text(&fit_label(gu, hint, r[2] - 8.0), r[0] + 4.0, r[1] + (r[3] - 16.0) / 2.0, 0, GREY);
        }
    }

    /// The Sort hint's strip over the list's foot, with a hit of its own over the rows' (a tap on the hint does not
    /// open the item beneath it; a drag from it still scrolls the list).
    fn pack_foot_hit(&mut self, list: [f32; 4]) -> [f32; 4] {
        let r = thor_logic::pack_hint_foot(list);
        self.hits.push((r, Kind::List));
        r
    }

    fn item_list(&mut self, gu: &mut GameUi, w: &super::World, bags: &[Bag], area: [f32; 4]) {
        let mut rows = w.inv.viewed(self.bag);
        if self.bag == 0 {
            rows.retain(|s| s.index != 0);
        }
        if self.sort_name {
            rows.sort_by(|a, b| item_name(w, a.id).cmp(&item_name(w, b.id)));
        }
        // Pixel scroll: `scroll` is in rows with a fraction, and the rows cut by the edges are clipped. The end
        // stops with the last row's bottom on the list's bottom.
        let view_h = (area[3] - self.nav_clear).max(self.row_h);
        self.list_rows = (view_h / self.row_h.max(1.0)).max(1.0);
        self.list_len = rows.len();
        let max = (self.list_len as f32 - self.list_rows).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
        let start = self.scroll.floor() as usize;
        self.hits.push((area, Kind::List));
        if rows.is_empty() {
            gu.companion_text("Empty", area[0], area[1], 0, GREY);
            return;
        }
        let bottom = area[1] + area[3];
        let mut y = area[1] - self.scroll.fract() * self.row_h;
        gu.clip(Some(area));
        for slot in rows.iter().skip(start) {
            if y >= bottom {
                break;
            }
            let r = [area[0], y, area[2], self.row_h - 1.0];
            let icon = (self.row_h * 0.7).min(24.0);
            self.icon(gu, w.item_info.as_deref().map(|c| c as &dyn ItemInfo), slot.id, r[0], r[1], icon);
            let name = item_name(w, slot.id);
            gu.companion_text(
                &name,
                r[0] + icon + 4.0,
                r[1] + (self.row_h - 16.0).max(1.0) / 2.0,
                0,
                if slot.equipped { YELLOW } else { WHITE },
            );
            if slot.count > 1 {
                let c = slot.count.to_string();
                gu.companion_text(&c, r[0] + r[2] - gu.text_width(&c) - 4.0, r[1] + 2.0, 0, WHITE);
            }
            // Only the part on screen is a hit: the header above the list keeps its own taps.
            let top = r[1].max(area[1]);
            let hit = [r[0], top, r[2], (r[1] + r[3]).min(bottom) - top];
            if hit[3] > 1.0 {
                self.hits.push((hit, Kind::Item(self.bag, slot.index)));
            }
            y += self.row_h;
        }
        gu.clip(None);
        let _ = bags;
    }

    fn keyboard_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        self.ime_rect = [0.0; 4];
        let area = layout.body;
        if self.picker_open() {
            let split = thor_logic::picker_split(area, layout.target, layout.gap, self.show_zone_button());
            self.paint_picker(gu, w, layout, &split);
            self.keys_page(gu, w, layout, split.keys, true);
        } else if self.android_kb && self.ask.is_none() {
            // A GM/Camps prompt (name, id, camp name) is typed on the companion keys: the Android box
            // only ever feeds the chat line.
            self.android_page(gu, w, layout, area);
        } else {
            self.keys_page(gu, w, layout, area, false);
        }
    }

    /// Config Keyboard → Android: the preview line, the channel buttons, then a box that Java covers with an
    /// `EditText`.
    fn android_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        area: [f32; 4],
    ) {
        let placed = thor_logic::ime_page(layout, area);
        if placed.preview[3] > 0.0 {
            let preview = self.ime_preview(w);
            gu.plain_frame(placed.preview[0], placed.preview[1], placed.preview[2], placed.preview[3]);
            let shown = tail(gu, &preview, placed.preview[2] - 12.0);
            let py = placed.preview[1] + (placed.preview[3] - 16.0) / 2.0;
            gu.companion_text(&shown, placed.preview[0] + 4.0, py, 0, WHITE);
        }
        for (i, r) in placed.channels.iter().enumerate() {
            let ink = if self.channel == i as u8 { YELLOW } else { WHITE };
            self.key_face(gu, *r, CHANNELS[i], Kind::Channel(i as u8), ink);
        }
        let f = placed.field;
        self.ime_rect = f;
        gu.plain_frame(f[0], f[1], f[2], f[3]);
        let bottom = area[1] + area[3];
        if placed.note_y + 36.0 <= bottom {
            let first = if self.channel == 5 {
                "Tell: the first word is the name. Tap Tell for a new name."
            } else {
                "Tap the box for Android's keyboard. Enter sends."
            };
            gu.companion_text(first, area[0] + 4.0, placed.note_y, 0, GREY);
            gu.companion_text("Config → Keyboard switches back.", area[0] + 4.0, placed.note_y + 18.0, 0, GREY);
        }
    }

    /// The preview line in Android mode: the channel lines will go to, and the line so far.
    fn ime_preview(&self, w: Option<&super::World>) -> String {
        let note = if self.ime_note.is_empty() { String::new() } else { format!("  {}", self.ime_note) };
        if self.ime_asks_name() {
            return format!("Tell: who to?{note}");
        }
        let body = w.map(|world| preview_body(&world.chat_input).to_string()).unwrap_or_default();
        let channel = match (self.channel, self.ime_tell_to.as_deref()) {
            (5, Some(n)) => format!("Tell {n}"),
            (c, _) => CHANNELS.get(c as usize).copied().unwrap_or("Say").to_string(),
        };
        format!("{channel}: {body}{note}")
    }

    fn draw_trail(&self, gu: &mut GameUi) {
        // Retail gold: the command-hint pick, font bytes (B, G, R) = (0x40, 0x70, 0x80) at 0x80 = 1.
        const GOLD: [f32; 3] = [1.0, 0.875, 0.5];
        const WIDE: f32 = 4.0;
        let at = std::time::Instant::now();
        let color = |age: std::time::Duration| {
            let a = (1.0 - age.as_secs_f32() / 0.600).clamp(0.0, 1.0);
            [GOLD[0], GOLD[1], GOLD[2], a]
        };
        let age_of = |i: usize| self.trail_at.get(i).map(|t| at.saturating_duration_since(*t)).unwrap_or_default();
        if self.trail.len() == 1 {
            let c = color(age_of(0));
            if c[3] > 0.04 {
                let p = self.trail[0];
                gu.rect(p[0] - WIDE / 2.0, p[1] - WIDE / 2.0, WIDE, WIDE, c);
            }
            return;
        }
        for i in 0..self.trail.len().saturating_sub(1) {
            let ca = color(age_of(i));
            let cb = color(age_of(i + 1));
            if ca[3] <= 0.04 && cb[3] <= 0.04 {
                continue;
            }
            trail_segment(gu, self.trail[i], self.trail[i + 1], ca, cb, WIDE);
        }
        if let Some(p) = self.trail.last() {
            let c = color(age_of(self.trail.len() - 1));
            if c[3] > 0.04 {
                gu.rect(p[0] - WIDE / 2.0, p[1] - WIDE / 2.0, WIDE, WIDE, c);
            }
        }
    }

    fn chat_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let full = layout.body;
        let body = if self.chat.find {
            let band = super::thor_chat::find_keys(full, layout.target);
            [full[0], full[1], full[2], (band[1] - full[1]).max(1.0)]
        } else {
            full
        };
        let mut chrome = self.chat_chrome(layout, body);
        self.lift_chat(layout, &mut chrome);
        self.chat.reveal_tab(&chrome);
        self.chat.note_chrome(&chrome);
        let Some(world) = w else {
            // No rows yet, and the placeholder sits under the pill rather than on top of it.
            self.hits.push((chrome.log, Kind::List));
            self.paint_chat_emotes(gu, &chrome);
            self.paint_chat_chrome(gu, &chrome, &[0; super::thor_chat::N]);
            let y = chrome.log[1] + chrome.under + 4.0;
            gu.companion_text("Chat is here once you are in game.", chrome.log[0] + 4.0, y, 0, WHITE);
            if self.chat.find {
                self.keys_page(gu, None, layout, super::thor_chat::find_keys(full, layout.target), true);
            }
            return;
        };
        let width = (chrome.log[2] - 8.0).max(8.0);
        {
            let rows = super::thor_chat::visible_rows(chrome.log[3]);
            let stamps = (world.game.get(0xb5), world.stamp_all_lines);
            let mut measure = |s: &str| gu.text_width(s);
            self.chat.sync(&world.chat, stamps, width, rows, &mut measure);
            self.follow_chat_focus();
        }
        chrome = self.chat_chrome(layout, body);
        self.lift_chat(layout, &mut chrome);
        self.chat.reveal_tab(&chrome);
        self.chat.note_chrome(&chrome);
        self.chat.set_visible(super::thor_chat::visible_rows(chrome.log[3]));
        let badges = self.chat.badges(world.chat.modes(), world.chat.start(), world.chat.len());
        self.paint_chat_rows(gu, &chrome);
        self.paint_chat_emotes(gu, &chrome);
        self.paint_chat_chrome(gu, &chrome, &badges);
        if self.chat.find {
            self.keys_page(gu, Some(world), layout, super::thor_chat::find_keys(full, layout.target), true);
        }
    }

    fn chat_body(&self, layout: &thor_logic::ScreenLayout) -> [f32; 4] {
        let full = layout.body;
        if !self.chat.find {
            return full;
        }
        let band = super::thor_chat::find_keys(full, layout.target);
        [full[0], full[1], full[2], (band[1] - full[1]).max(1.0)]
    }

    fn chat_chrome_in(&self, layout: &thor_logic::ScreenLayout) -> super::thor_chat::Chrome {
        let mut chrome = self.chat_chrome(layout, self.chat_body(layout));
        self.lift_chat(layout, &mut chrome);
        chrome
    }

    /// The list stops at the strip. Lot, Pass, and Loot Rules stay on the footer below it.
    fn lift_pool(&self, layout: &thor_logic::ScreenLayout, chrome: &mut super::thor_loot::PoolChrome) {
        if !self.strip_lifts_footer() {
            return;
        }
        let Some(g) = self.drawn_strip(layout) else { return };
        chrome.list = end_at(chrome.list, g.card[1]);
    }

    /// The log and the emote grid stop at the strip. Find and Reply stay below it.
    /// The emote scroll range grows with the rows the strip covers.
    fn lift_chat(&self, layout: &thor_logic::ScreenLayout, chrome: &mut super::thor_chat::Chrome) {
        if !self.strip_lifts_footer() {
            return;
        }
        let Some(g) = self.drawn_strip(layout) else { return };
        super::thor_chat::lift_chrome(chrome, g.card[1]);
    }

    fn chat_chrome(&self, layout: &thor_logic::ScreenLayout, body: [f32; 4]) -> super::thor_chat::Chrome {
        let offer = self.chat.offer && self.chat.selected().is_some_and(|r| r.reply.is_some());
        let jump = self.chat.follow.fresh > 0;
        let emotes = self.chat.tab == super::thor_chat::EMOTE;
        super::thor_chat::chat_layout(layout, body, offer, jump, emotes)
    }

    fn paint_chat_chrome(
        &mut self,
        gu: &mut GameUi,
        chrome: &super::thor_chat::Chrome,
        badges: &[u32; super::thor_chat::N],
    ) {
        paint_nav_shell(gu, chrome.pill);
        self.hits.push((chrome.pill, Kind::ChatPill));
        gu.parts().0.set_clip(Some(chrome.tab_clip));
        for (id, r) in super::thor_chat::visible_tabs(chrome, self.chat.tab_scroll) {
            let on = self.chat.tab == id;
            if on {
                let inset = 3.0;
                gu.rect(
                    r[0] + inset,
                    r[1] + inset,
                    (r[2] - inset * 2.0).max(1.0),
                    (r[3] - inset * 2.0).max(1.0),
                    [GOLD[0], GOLD[1], GOLD[2], 0.38],
                );
            }
            let ink = if on { YELLOW } else { WHITE };
            let label = self.chat.label(id as usize);
            let y = r[1] + (r[3] - 16.0) * 0.5;
            let room = (r[2] - 10.0).max(1.0);
            let tw = gu.text_width(&label);
            let scale = if tw > room && tw > 1.0 { (room / tw).clamp(0.55, 1.0) } else { 1.0 };
            gu.companion_text_scaled(&label, r[0] + r[2] * 0.5, y, 1, ink, scale);
            self.hits.push((r, Kind::ChatTab(id)));
            if let Some(n) = badges.get(id as usize).copied().and_then(super::thor_chat::badge_text) {
                paint_chat_badge(gu, r, &n);
            }
        }
        gu.parts().0.set_clip(None);
        let find = if self.chat.query.is_empty() { "Find".to_string() } else { format!("Find: {}", self.chat.query) };
        let ink = if self.chat.find { YELLOW } else { WHITE };
        self.key_face(gu, chrome.find, &find, Kind::Search, ink);
        if chrome.jump[3] > 1.0 {
            let label = if self.chat.follow.fresh > 99 {
                "99+ new".to_string()
            } else {
                format!("{} new", self.chat.follow.fresh)
            };
            self.key_face(gu, chrome.jump, &label, Kind::ChatJump, YELLOW);
        }
        if chrome.reply[3] > 1.0 {
            self.key_face(gu, chrome.reply, "Reply", Kind::ChatReply, YELLOW);
        }
    }

    fn paint_chat_rows(&mut self, gu: &mut GameUi, chrome: &super::thor_chat::Chrome) {
        let (first, n) = self.chat.window();
        gu.parts().0.set_clip(Some(chrome.log));
        self.hits.push((chrome.log, Kind::List));
        if n == 0 {
            gu.companion_text("No lines", chrome.log[0] + 4.0, chrome.log[1] + chrome.under + 4.0, 0, GREY);
            gu.parts().0.set_clip(None);
            return;
        }
        let shift = self.chat.clear_rows() as f32 * super::thor_chat::LINE;
        let mut y = chrome.log[1] + chrome.log[3] - n as f32 * super::thor_chat::LINE + shift;
        if y < chrome.log[1] {
            y = chrome.log[1];
        }
        let clear_top = chrome.log[1] + chrome.under;
        for i in 0..n {
            let idx = first + i;
            let Some((text, colour)) = self.chat.row(idx).map(|row| (row.text.clone(), row.colour)) else {
                break;
            };
            let h = (super::thor_chat::LINE - 1.0).max(1.0);
            let rect = [chrome.log[0], y, chrome.log[2], h];
            if self.chat.cursor == Some(idx) {
                gu.rect(rect[0], rect[1], rect[2], rect[3], [1.0, 0.92, 0.55, 0.22]);
            }
            gu.companion_text(&text, rect[0] + 4.0, rect[1], 0, colour);
            if let Ok(id) = u16::try_from(idx)
                && rect[1] + rect[3] > clear_top
                && rect[1] < chrome.log[1] + chrome.log[3]
            {
                self.hits.push((rect, Kind::ChatLine(id)));
            }
            y += super::thor_chat::LINE;
        }
        gu.parts().0.set_clip(None);
    }

    fn paint_chat_emotes(&mut self, gu: &mut GameUi, chrome: &super::thor_chat::Chrome) {
        if chrome.motion[3] > 1.0 {
            let on = self.chat.motion;
            let ink = if on { YELLOW } else { WHITE };
            self.key_face(gu, chrome.motion, "Motion only", Kind::EmoteMotion, ink);
        }
        if chrome.emote_clip[3] <= 1.0 {
            return;
        }
        self.hits.push((chrome.emote_clip, Kind::EmoteGrid));
        gu.parts().0.set_clip(Some(chrome.emote_clip));
        for (id, r) in super::thor_chat::visible_emotes(chrome, self.chat.emote_scroll) {
            let label = super::thor_chat::EMOTES.get(id as usize).map(|e| e.0).unwrap_or("");
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            let rad = r[2].min(r[3]) * 0.5;
            disc(gu, c, rad, [0.10, 0.12, 0.18, 0.94]);
            ring(gu, c, rad - 1.0, 1.4, GOLD);
            if self.press == Some(Kind::Emote(id)) {
                disc(gu, c, rad - 3.0, [1.0, 0.92, 0.55, 0.28]);
            }
            let room = (r[2] - 8.0).max(1.0);
            let tw = gu.text_width(label);
            let scale = if tw > room && tw > 1.0 { (room / tw).clamp(0.45, 1.0) } else { 1.0 };
            let y = r[1] + (r[3] - 16.0 * scale) * 0.5;
            gu.companion_text_scaled(label, c[0], y, 1, WHITE, scale);
            self.hits.push((r, Kind::Emote(id)));
        }
        gu.parts().0.set_clip(None);
    }

    fn keys_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        area: [f32; 4],
        search: bool,
    ) {
        // Pins are capped at 16 and recents at 8. Both get a chip; a short page scrolls them.
        let chips = if search { 0 } else { self.pins.len() + self.recent.len() };
        let placed = thor_logic::keys_layout(layout, area, search, self.sym, chips);
        self.note_swipe_anchors(&placed);
        let suggestions = if self.swipe && !self.sym {
            thor_logic::swipe_chip_rects(placed.preview, self.swipe_alts.len())
        } else {
            Vec::new()
        };
        let text_room =
            suggestions.first().map(|r| (r[0] - placed.preview[0] - 8.0).max(12.0)).unwrap_or(placed.preview[2] - 12.0);
        let preview = self.preview_line(w, search);
        gu.plain_frame(placed.preview[0], placed.preview[1], placed.preview[2], placed.preview[3]);
        let (shown, ink) = if self.chip_status.is_empty() {
            (tail(gu, &preview, text_room), WHITE)
        } else {
            (tail(gu, &self.chip_status, text_room), YELLOW)
        };
        let py = placed.preview[1] + (placed.preview[3] - 16.0) / 2.0;
        gu.companion_text(&shown, placed.preview[0] + 4.0, py, 0, ink);
        for (i, r) in suggestions.iter().enumerate() {
            let label = self.swipe_alts.get(i).map(|s| fit_label(gu, s, r[2] - 6.0)).unwrap_or_default();
            self.key_face(gu, *r, &label, Kind::Swipe(i as u8), YELLOW);
        }
        if caret_on() {
            let right = suggestions.first().map(|r| r[0] - 4.0).unwrap_or(placed.preview[0] + placed.preview[2] - 6.0);
            let cx = (placed.preview[0] + 4.0 + gu.text_width(&shown)).min(right);
            gu.rect(cx, py, 2.0, 14.0, [0.95, 0.9, 0.75, 1.0]);
        }
        self.key_max = placed.max_scroll;
        self.keys_overflow = placed.max_scroll > 0.5;
        self.key_scroll = self.key_scroll.clamp(0.0, self.key_max);
        let scroll = self.key_scroll;
        for (i, r) in placed.visible_channels(scroll) {
            let ink = if self.channel == i as u8 { YELLOW } else { WHITE };
            self.key_face(gu, r, CHANNELS[i], Kind::Channel(i as u8), ink);
        }
        for (id, r) in placed.visible(scroll) {
            let kind = key_kind(id, self.shift || self.caps);
            let label = key_label(id, self.shift || self.caps, self.sym);
            let ink = match kind {
                Kind::Shift if self.shift => YELLOW,
                Kind::Caps if self.caps => YELLOW,
                Kind::Sym if self.sym => YELLOW,
                _ => WHITE,
            };
            self.key_face(gu, r, &label, kind, ink);
        }
        let pins = self.pins.clone();
        let recent = self.recent.clone();
        for (i, r) in placed.visible_chips(scroll) {
            let room = (r[2] - 8.0).max(1.0);
            if i < pins.len() {
                let cmd = pins[i].clone();
                self.chip_paint.push((Kind::Pin(i as u8), cmd.clone()));
                let label = ellipsize(&cmd, room, |t| gu.text_width(t));
                self.key_face(gu, r, &label, Kind::Pin(i as u8), YELLOW);
            } else {
                let j = i - pins.len();
                if j < recent.len() {
                    let cmd = recent[j].clone();
                    self.chip_paint.push((Kind::Recent(j as u8), cmd.clone()));
                    let label = ellipsize(&cmd, room, |t| gu.text_width(t));
                    self.key_face(gu, r, &label, Kind::Recent(j as u8), WHITE);
                }
            }
        }
        // On top of the keys. Only while the finger is down: the lift clears the points, and the
        // companion already repaints then (a finger down holds the active pace). The fade does not
        // keep the panel hot after the finger lifts.
        if self.swiping {
            self.draw_trail(gu);
        }
        self.draw_chip_row(gu);
    }

    fn draw_chip_row(&mut self, gu: &mut GameUi) {
        let Some(action) = self.chip_action.clone() else { return };
        if self.chip_buttons.is_empty() {
            self.layout_chip_buttons();
        }
        let buttons = self.chip_buttons.clone();
        for (r, kind) in buttons {
            self.key_face(gu, r, chip_button_label(kind, action.from_pin), kind, WHITE);
        }
    }

    fn preview_line(&self, w: Option<&super::World>, search: bool) -> String {
        if let Some(ask) = self.ask {
            return format!("{}{}", super::thor_page::ask_label(ask), self.ask_text);
        }
        if let Some(name) = self.tell.as_deref() {
            return format!("Tell: {name}");
        }
        if search {
            if self.finding() {
                return format!("Find: {}", self.chat.query);
            }
            return format!("Search: {}", self.search);
        }
        let body = w.map(|world| preview_body(&world.chat_input).to_string()).unwrap_or_default();
        let channel = CHANNELS.get(self.channel as usize).copied().unwrap_or("Say");
        format!("{channel}: {body}")
    }

    fn wiki_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        external: bool,
    ) {
        self.links = quest_titles(w);
        let placed = thor_logic::wiki_layout(layout, self.links.len(), self.search_on, external);
        let mid = |r: [f32; 4]| r[1] + (r[3] - 16.0) / 2.0;
        if placed.search[3] >= 1.0 {
            gu.plain_frame(placed.search[0], placed.search[1], placed.search[2], placed.search[3]);
            let shown = if self.search.is_empty() { "Search".to_string() } else { self.search.clone() };
            let room = match placed.banner {
                Some(b) if (b[1] - placed.search[1]).abs() < 1.0 => (b[0] - placed.search[0] - 8.0).max(4.0),
                _ => placed.search[2] - 12.0,
            };
            gu.companion_text(
                &tail(gu, &shown, room),
                placed.search[0] + 6.0,
                mid(placed.search),
                0,
                if self.search.is_empty() { GREY } else { WHITE },
            );
            self.hits.push((placed.search, Kind::Search));
        }
        if placed.back[3] >= 1.0 {
            self.button(gu, placed.back, "<", Kind::WikiBack);
            self.button(gu, placed.forward, ">", Kind::WikiFwd);
            self.button(gu, placed.home, "Home", Kind::WikiHome);
            self.button(gu, placed.go, "Go", Kind::WikiGo);
        }
        for (i, r) in placed.links.iter().enumerate() {
            if i >= self.links.len() {
                break;
            }
            let label = fit_label(gu, &self.links[i], r[2] - 8.0);
            self.key_face(gu, *r, &label, Kind::Quest(i as u8), YELLOW);
        }
        self.web = placed.web;
        if let Some(band) = placed.keys {
            self.keys_page(gu, w, layout, band, true);
        }
        if let Some(b) = placed.banner {
            // Android: the WebView is showing some other site. Desktop has no WebView; the page opens in the browser.
            let banner = if cfg!(target_os = "android") { "External site" } else { "opens in your browser" };
            gu.companion_text(banner, b[0] + 4.0, mid(b), 0, YELLOW);
        }
    }

    fn help_window(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let Some(world) = w else { return };
        let Some((mut id, c, i, equipped)) = self.help else { return };
        if id == 0 {
            id = world.inv.slots.get(&(c, i)).map(|s| s.0).unwrap_or(0);
            if id == 0 {
                self.help = None;
                return;
            }
            self.help = Some((id, c, i, equipped));
        }
        let Some(cache) = world.item_info.as_ref() else { return };
        let Some(it) = cache.item(id) else { return };
        let ext = world.inv.ext.get(&(c, i)).copied();
        let cx = Ctx {
            now: super::vana_now(world) as u32,
            equipped,
            shop: false,
            container: Some(c),
            flags: 0,
            voucher: super::maze::tabula_voucher(world, &it, ext.as_ref()),
        };
        let info = {
            let aug = gu.aug_ctx();
            iteminfo::build(&it, ext.as_ref(), &cx, &|g, k| gu.item_msg(g, k), &|s| gu.text_width(s), aug.as_ref())
        };
        let pages = info.pages.len().max(1);
        self.help_page = self.help_page.min(pages - 1);
        let rows = iteminfo::rows(&info, self.help_page);
        self.help_rows = rows.max(1);
        self.help_pages = pages;
        let card = thor_logic::help_frame(layout.body, layout.target, rows);
        let [x, y, _, _] = card;
        // The dim is behind the card. A tap on the pool page, outside the card, still closes it.
        // The card's own hits are pushed after the dim, so they win a shared point.
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        draw_popup_scrim(gu, lw, lh);
        if self.tab == super::thor_logic::TREASURE_TAB {
            self.hits.push((layout.body, Kind::Close));
        }
        // The card is drawn last. This hit sits under Close and the page buttons, and above the tab bar.
        self.hits.push((card, Kind::List));
        draw_ffxi_window(gu, card);
        gu.parts().0.set_clip(Some(card));
        let icon = self.cache_icon(gu, Some(cache.as_ref() as &dyn ItemInfo), id);
        iteminfo::draw(gu, &info, self.help_page, icon.as_deref(), x, y);
        gu.parts().0.set_clip(None);
        let close = thor_logic::help_close(card, layout.target);
        let (bw, close_h) = (close[2], close[3]);
        let bh = layout.target.min(card[3]).max(1.0);
        // After the clip, so the corner of the frame cannot cut the X.
        self.paint_close_x(gu, card, close, Kind::Close);
        if pages > 1 {
            let by = (card[1] + card[3] - bh).max(card[1]);
            self.button(gu, [card[0] + 4.0, by, bw, close_h], "<", Kind::Page(-1));
            let next_x = card[0] + bw + 8.0;
            if next_x + bw <= card[0] + card[2] + 0.4 {
                self.button(gu, [next_x, by, bw, close_h], ">", Kind::Page(1));
            }
        }
    }

    fn button(&mut self, gu: &mut GameUi, r: [f32; 4], label: &str, kind: Kind) {
        self.key_face(gu, r, label, kind, WHITE);
    }

    /// A square X in the top-right of a card. The hit is the old plate, so it stays at least that large.
    /// The mark itself is the square, drawn after the frame so the corner does not cover it.
    fn paint_close_x(&mut self, gu: &mut GameUi, card: [f32; 4], plate: [f32; 4], kind: Kind) {
        let sq = thor_logic::sheet_x(card, plate);
        let fill = [0.10, 0.12, 0.18, 0.94];
        let edge = [0.72, 0.68, 0.55, 1.0];
        let (x, y, w, h) = (sq[0], sq[1], sq[2].max(1.0), sq[3].max(1.0));
        gu.rect(x, y, w, h, fill);
        let b = 1.0;
        gu.rect(x, y, w, b, edge);
        gu.rect(x, y + h - b, w, b, edge);
        gu.rect(x, y, b, h, edge);
        gu.rect(x + w - b, y, b, h, edge);
        let hot = if self.swiping { self.under == Some(kind) } else { self.press == Some(kind) };
        if hot {
            gu.rect(x + 2.0, y + 2.0, (w - 4.0).max(1.0), (h - 4.0).max(1.0), [1.0, 0.92, 0.55, 0.28]);
        }
        paint_x(gu, sq);
        self.hits.push((plate, kind));
    }

    /// A round-ended chip. `on` is the gold one; off is a light chip with dark text.
    fn chip_hit(&mut self, gu: &mut GameUi, r: [f32; 4], label: &str, kind: Kind, on: bool) {
        if r[2] < 1.0 || r[3] < 1.0 {
            return;
        }
        let edge = [0.55, 0.46, 0.28, 1.0];
        let fill = if on { [0.28, 0.24, 0.12, 0.94] } else { [0.93, 0.91, 0.84, 0.94] };
        paint_pill(gu, r, edge);
        paint_pill(gu, inset_rect(r, 1.5), fill);
        let y = r[1] + (r[3] - 16.0) * 0.5;
        let ink = if on { YELLOW } else { super::thor_map::MAP_INK };
        gu.companion_text_ink(label, r[0] + r[2] * 0.5, y, 1, ink);
        self.hits.push((r, kind));
    }

    fn key_face(&mut self, gu: &mut GameUi, r: [f32; 4], label: &str, kind: Kind, ink: [u8; 4]) {
        // A plain retail-coloured box. The 9-slice frame's edge pieces are a fixed 24 units wide,
        // so on a key they draw as short dashes above and below the label.
        let fill = [0.10, 0.12, 0.18, 0.94];
        let edge = [0.72, 0.68, 0.55, 1.0];
        gu.rect(r[0], r[1], r[2].max(1.0), r[3].max(1.0), fill);
        let b = 1.0;
        gu.rect(r[0], r[1], r[2].max(1.0), b, edge);
        gu.rect(r[0], r[1] + r[3] - b, r[2].max(1.0), b, edge);
        gu.rect(r[0], r[1], b, r[3].max(1.0), edge);
        gu.rect(r[0] + r[2] - b, r[1], b, r[3].max(1.0), edge);
        // While swiping, the key under the finger. Otherwise the key that is held.
        let hot = if self.swiping { self.under == Some(kind) } else { self.press == Some(kind) };
        if hot {
            gu.rect(r[0] + 2.0, r[1] + 2.0, (r[2] - 4.0).max(1.0), (r[3] - 4.0).max(1.0), [1.0, 0.92, 0.55, 0.28]);
        }
        let y = r[1] + (r[3] - 16.0) / 2.0;
        let room = (r[2] - 8.0).max(1.0);
        let tw = gu.text_width(label);
        let scale = if tw > room && tw > 1.0 { (room / tw).clamp(0.5, 1.0) } else { 1.0 };
        gu.companion_text_scaled(label, r[0] + r[2] / 2.0, y, 1, ink, scale);
        self.hits.push((r, kind));
    }

    fn icon(&mut self, gu: &mut GameUi, cache: Option<&dyn ItemInfo>, id: u16, x: f32, y: f32, size: f32) {
        if let Some(name) = self.cache_icon(gu, cache, id) {
            gu.image_rect(&name, x, y, size, size, [1.0; 4]);
        }
    }

    /// Uploads an item icon once, under a companion name, and drops the oldest past the cap. The main UI's
    /// own icons are left alone.
    fn cache_icon(&mut self, gu: &mut GameUi, cache: Option<&dyn ItemInfo>, id: u16) -> Option<String> {
        const CAP: usize = 128;
        let name = format!("thor-icon {id}");
        if !gu.has_image(&name) {
            let rgba = cache.and_then(|c| c.icon(id))?;
            if rgba.len() != 32 * 32 * 4 {
                return None;
            }
            gu.image(&name, 32, 32, rgba);
        }
        if let Some(i) = self.icons.iter().position(|n| n == &name) {
            let kept = self.icons.remove(i);
            self.icons.push(kept);
        } else {
            while self.icons.len() >= CAP {
                let old = self.icons.remove(0);
                gu.release_image(&old);
            }
            self.icons.push(name.clone());
        }
        Some(name)
    }

    /// The mark steppers open on the character's level, two below and two above.
    pub(super) fn ensure_band(&mut self, w: Option<&super::World>) {
        if self.camp_band {
            return;
        }
        let Some(world) = w else { return };
        // Wait until a level actually arrives. Locking in 1 before the stats packet would stick.
        let level = world
            .stats
            .as_ref()
            .map(|s| s.main.1)
            .filter(|l| *l > 0)
            .or_else(|| world.party.party().find(|m| m.id == world.my_id).map(|m| m.jobs[1]))
            .filter(|l| *l > 0);
        let Some(level) = level else { return };
        (self.camp_lo, self.camp_hi) = super::thor_page::band_for(level);
        self.camp_band = true;
    }

    /// Camp JSON and GM system lines that arrived since the last frame. True when the page changed.
    pub(super) fn pull_inbox(&mut self) -> bool {
        let (camp, gm) = super::thor_page::take_mail();
        let mut changed = false;
        let mut ops = Vec::new();
        for line in camp {
            if super::thor_page::apply_camp(&mut self.camp, &line) {
                changed = true;
                ops.extend(super::thor_page::reply_op(&line));
            }
        }
        if !ops.is_empty() {
            self.fire_refresh(&ops, std::time::Instant::now());
        }
        if !gm.is_empty() {
            self.gm_lines.extend(gm);
            let extra = self.gm_lines.len().saturating_sub(6);
            if extra > 0 {
                self.gm_lines.drain(..extra);
            }
            changed = true;
        }
        changed
    }

    fn name_for(&self, w: Option<&super::World>) -> String {
        if !self.picked.is_empty() {
            return self.picked.clone();
        }
        w.and_then(target_name).unwrap_or_default()
    }

    fn open_ask(&mut self, _w: Option<&mut super::World>, ask: super::thor_page::Ask, prefill: String) {
        // A prompt already open returns to the page the first one was opened from.
        if self.ask.is_none() {
            self.ask_from = self.tab;
        }
        self.close_chip_menu();
        self.ask = Some(ask);
        self.ask_text = prefill;
        if super::thor_page::picker_ask(ask) {
            self.scroll = 0.0;
        }
        self.search_on = false;
        self.tell = None;
        self.discard_swipe();
        self.tab = 4;
        // The page changes: later taps in this batch must not hit the GM/Camps buttons.
        self.hits_stale = true;
    }

    fn keep_ask(&mut self) {
        let Some(ask) = self.ask.take() else { return };
        let text = std::mem::take(&mut self.ask_text);
        if ask == super::thor_page::Ask::CampName {
            self.camp_name = text.split_whitespace().collect::<Vec<_>>().join(" ");
        }
    }

    fn push_ask(&mut self, ch: char) {
        let Some(ask) = self.ask else { return };
        if super::thor_page::id_ask(ask) {
            if ch.is_ascii_digit() && self.ask_text.len() < 10 {
                self.ask_text.push(ch);
            }
            return;
        }
        if ch.is_control() || self.ask_text.chars().count() >= 32 {
            return;
        }
        self.ask_text.push(ch);
        if self.ask.is_some_and(super::thor_page::picker_ask) {
            self.scroll = 0.0;
            self.hits_stale = true;
        }
    }

    fn note_sent_name(&mut self, line: &str) {
        let rest = line.strip_prefix("!goto ").or_else(|| line.strip_prefix("!bring "));
        if let Some(name) = rest {
            let name = name.trim();
            super::thor_page::remember_name(&mut self.gm_names, name);
            self.picked = name.to_string();
        }
    }

    /// An emote goes through textcmd itself, not the say queue, and leaves an open draft alone.
    fn run_emote(&mut self, world: &mut super::World, line: &str) {
        let open = world.typing.then(|| (world.chat_input.clone(), world.chat_caret, world.chat_anchor));
        let mode = (world.chat_prefix.clone(), world.chat_mode, world.chat_prev.clone(), world.tell_name.clone());
        super::textcmd::run(world, line, super::textcmd::Mode::Typed);
        if let Some((input, caret, anchor)) = open {
            (world.chat_input, world.chat_caret, world.chat_anchor) = (input, caret, anchor);
            world.typing = true;
        }
        (world.chat_prefix, world.chat_mode, world.chat_prev, world.tell_name) = mode;
    }

    fn send_lines(&mut self, w: Option<&mut super::World>, lines: &[String], listen: bool) {
        let Some(world) = w else {
            self.camp.status = "Commands send once you are in game.".into();
            if listen {
                self.gm_lines.clear();
                self.gm_lines.push("Commands send once you are in game.".into());
            }
            return;
        };
        self.enqueue(lines, listen);
        self.pump(world, std::time::Instant::now());
    }

    /// Puts commands ahead of a refresh that is already waiting, and does not queue that refresh twice.
    /// The listen flag stays on the command until that line is actually sent.
    fn enqueue(&mut self, lines: &[String], listen: bool) {
        super::thor_page::enqueue_says(&mut self.queued, lines, listen);
    }

    /// One say when the chat gate is free, no sub-target prompt is up and the player isn't typing
    /// (an open chat line holds the queue and the page says so).
    /// What happened comes from textcmd itself (`Said`): sent leaves the queue, a full gate retries
    /// at most three times, a blocked line is dropped at once, a handled one is never sent again.
    fn pump(&mut self, world: &mut super::World, now: std::time::Instant) -> bool {
        if self.say_hold.is_some_and(|t| now < t) {
            return false;
        }
        // Only a line with words in it holds the queue (the player's Enter could lose the gate slot). An open
        // line that is just a channel prefix ('/party ') is put back around the say, chat mode included.
        let holding = world.typing && !preview_body(&world.chat_input).trim().is_empty();
        let open = super::thor_page::pump_open(chat_ready(world, now), super::target::sub_up(world), holding);
        if !self.queued.is_empty() && holding && self.camp.status != WAIT_TYPING {
            // Say why nothing goes out yet; the queue resumes when the line is sent or closed.
            self.camp.status = WAIT_TYPING.to_string();
        }
        if self.queued.is_empty() || !open {
            return false;
        }
        if self.camp.status == WAIT_TYPING {
            self.camp.status.clear();
        }
        let line = self.queued[0].line.clone();
        let listen = self.queued[0].listen;
        let tries = self.queued[0].tries;
        let said = say_through_textcmd(world, &line);
        let step = super::thor_page::on_say(&line, listen, tries, said);
        if step.retry {
            self.queued[0].tries = tries.saturating_add(1);
            self.say_hold = Some(now + std::time::Duration::from_secs(1));
            return false;
        }
        self.queued.remove(0);
        self.say_hold = None;
        if step.give_up {
            let msg = super::thor_page::couldnt_send(&line);
            self.camp.status = msg.clone();
            if listen {
                self.gm_lines.push(msg);
                let extra = self.gm_lines.len().saturating_sub(6);
                if extra > 0 {
                    self.gm_lines.drain(..extra);
                }
            }
            return true;
        }
        self.after_send(&line, step, now);
        true
    }

    /// Bookkeeping once a queued line has left: a sent list replaces the spots and drops any armed
    /// refresh (it is that refresh), a sent camp action waits for its own reply.
    fn after_send(&mut self, line: &str, step: super::thor_page::SayStep, now: std::time::Instant) {
        if step.fresh {
            self.camp.fresh = true;
            self.refresh_wait = None;
        }
        if step.arm {
            self.gm_lines.clear();
            super::thor_page::arm_gm_listen();
        }
        #[cfg(feature = "dev-tools")]
        if step.sent
            && let Some(op) = super::thor_page::camp_action(line)
        {
            self.refresh_wait = Some(super::thor_page::arm_refresh(now, op));
        }
        #[cfg(not(feature = "dev-tools"))]
        let _ = (step.sent, line, now);
    }

    /// Queues the one list refresh when its BC reply has arrived, or when the wait has run out.
    fn fire_refresh(&mut self, reply_ops: &[String], now: std::time::Instant) -> bool {
        if !super::thor_page::take_refresh(&mut self.refresh_wait, reply_ops, now) {
            return false;
        }
        #[cfg(feature = "dev-tools")]
        {
            self.enqueue(&[super::thor_page::REFRESH.to_string()], false);
            return true;
        }
        #[cfg(not(feature = "dev-tools"))]
        false
    }

    /// Sends the next queued line once the chat gate will take it. Called every frame, including idle ones.
    pub(super) fn flush_camp(&mut self, w: Option<&mut super::World>, now: std::time::Instant) -> bool {
        let Some(world) = w else { return false };
        self.fire_refresh(&[], now);
        self.pump(world, now)
    }

    fn press_gm(&mut self, w: Option<&mut super::World>, id: u8) {
        let out = super::thor_page::press_gm(id, self.pending.clone(), self.speed, self.weather);
        self.put_pending(out.pending);
        self.speed = out.speed;
        self.weather = out.weather;
        if let Some(ask) = out.ask {
            if let super::thor_page::Ask::Mobs { spawn } = ask {
                self.mob_spawn = spawn;
                self.zone_for_mob = false;
                if let Some(world) = w.as_deref() {
                    self.mob_zone = world.pos_zone;
                }
            }
            if matches!(ask, super::thor_page::Ask::Zones) {
                self.zone_for_mob = false;
            }
            let prefill = match ask {
                super::thor_page::Ask::CampName => self.camp_name.clone(),
                super::thor_page::Ask::Goto | super::thor_page::Ask::Bring => self.name_for(w.as_deref()),
                _ => String::new(),
            };
            self.open_ask(w, ask, prefill);
            return;
        }
        if let Some(line) = out.line {
            self.note_sent_name(&line);
            self.send_lines(w, &[line], out.listen);
        }
    }

    #[cfg(feature = "dev-tools")]
    fn press_camp(&mut self, w: Option<&mut super::World>, id: u8) {
        let out = super::thor_page::press_camp(id, self.pending.clone(), self.camp_lo, self.camp_hi, &self.camp_name);
        self.camp_lo = out.lo;
        self.camp_hi = out.hi;
        self.put_pending(out.pending);
        if out.ask {
            self.open_ask(w, super::thor_page::Ask::CampName, self.camp_name.clone());
            return;
        }
        if !out.lines.is_empty() {
            self.send_lines(w, &out.lines, false);
        }
    }

    /// A slot a finger or the pad can still press. Its id stays put until that press has happened.
    fn slot_pinned(&self, slot: u8) -> bool {
        if matches!(self.focus, Some(super::thor_focus::Wid::Spot(s, _)) if s == slot) {
            return true;
        }
        self.hits.iter().any(|(_, k)| matches!(k, Kind::Spot(s, _) if *s == slot))
    }

    /// Ids that have left the list free their slots. A slot under a drawn button or the focus stays.
    fn reclaim_slots(&mut self) {
        #[cfg(test)]
        {
            self.reclaim_n = self.reclaim_n.saturating_add(1);
        }
        let live: std::collections::HashSet<String> = self.camp.spots.iter().map(|s| s.id.clone()).collect();
        for i in 0..self.spot_slots.len() {
            let id = self.spot_slots[i].clone();
            let gone = !id.is_empty() && !live.contains(&id);
            let pinned = self.slot_pinned(i as u8);
            if gone && !pinned {
                self.spot_slots[i].clear();
            }
        }
        while self.spot_slots.last().is_some_and(|s| s.is_empty()) {
            self.spot_slots.pop();
        }
    }

    fn slot_for(&mut self, id: &str) -> Option<u8> {
        if let Some(i) = self.spot_slots.iter().position(|s| s == id) {
            return u8::try_from(i).ok();
        }
        if let Some(i) = self.spot_slots.iter().position(|s| s.is_empty()) {
            self.spot_slots[i] = id.to_string();
            return u8::try_from(i).ok();
        }
        if self.spot_slots.len() >= 255 {
            return None;
        }
        self.spot_slots.push(id.to_string());
        u8::try_from(self.spot_slots.len() - 1).ok()
    }

    fn spot_hits(&mut self) -> Vec<super::thor_page::SpotHit> {
        self.reclaim_slots();
        let rows: Vec<(String, bool)> =
            self.camp.spots.iter().take(255).map(|s| (s.id.clone(), s.kind == "gm")).collect();
        let mut out = Vec::new();
        for (id, gm) in rows {
            if let Some(slot) = self.slot_for(&id) {
                out.push(super::thor_page::SpotHit { slot, gm });
            }
        }
        out
    }

    fn spot_labels(&self, spot: &super::thor_page::Spot) -> Vec<(u8, String)> {
        let toggle = if spot.on { "Off" } else { "On" };
        let mut out = vec![(0u8, toggle.to_string())];
        if spot.kind != "gm" {
            return out;
        }
        let remove = if matches!(&self.pending, Some(super::thor_page::Pending::Remove(id)) if id == &spot.id) {
            "Confirm"
        } else {
            "Remove"
        };
        out.push((1, "R−".into()));
        out.push((2, "R+".into()));
        out.push((3, remove.into()));
        out
    }

    #[cfg(feature = "dev-tools")]
    fn press_spot(&mut self, w: Option<&mut super::World>, slot: u8, action: u8) {
        let Some(spot) = super::thor_page::spot_by_slot(&self.spot_slots, &self.camp.spots, slot).cloned() else {
            return;
        };
        if !super::thor_page::spot_command_allowed(&spot.kind, action) {
            return;
        }
        let out = super::thor_page::press_spot(action, &spot, self.pending.clone());
        self.put_pending(out.pending);
        if !out.lines.is_empty() {
            self.send_lines(w, &out.lines, false);
        }
    }

    fn pick_name(&mut self, i: u8) {
        let Some(name) = self.gm_names.get(i as usize).cloned() else { return };
        self.picked = name.clone();
        if matches!(self.pending, Some(super::thor_page::Pending::Bring(_))) {
            self.put_pending(Some(super::thor_page::Pending::Bring(name)));
        }
    }

    fn gm_label(&self, id: u8, plain: &str) -> String {
        let hot = match (id, &self.pending) {
            (5, Some(super::thor_page::Pending::Bring(_))) => true,
            (7, Some(super::thor_page::Pending::Spawn(_))) => true,
            (8, Some(super::thor_page::Pending::Zone(_))) => true,
            (9, Some(super::thor_page::Pending::Maps)) => true,
            (14, Some(super::thor_page::Pending::Weather(n))) if *n == self.weather => true,
            _ => false,
        };
        if hot {
            if matches!(id, 7 | 8) && !self.confirm_label.is_empty() {
                format!("Confirm {}", self.confirm_label)
            } else {
                format!("Confirm {plain}")
            }
        } else {
            plain.to_string()
        }
    }

    fn put_pending(&mut self, pending: Option<super::thor_page::Pending>) {
        self.pending = pending;
        self.confirm_label.clear();
    }

    fn picker_open(&self) -> bool {
        self.ask.is_some_and(super::thor_page::picker_ask)
    }

    fn show_zone_button(&self) -> bool {
        matches!(self.ask, Some(super::thor_page::Ask::Mobs { .. }))
    }

    fn pick_choices(&self, w: Option<&super::World>) -> Vec<PickChoice> {
        let q = self.ask_text.as_str();
        match self.ask {
            Some(super::thor_page::Ask::Zones) => {
                let Some(cat) = super::gmdata::catalog() else { return Vec::new() };
                cat.zones_matching(q)
                    .into_iter()
                    .map(|z| PickChoice { label: z.name.clone(), nm: false, act: PickAct::Zone(z.id) })
                    .collect()
            }
            Some(super::thor_page::Ask::Mobs { spawn }) => {
                let Some(cat) = super::gmdata::catalog() else { return Vec::new() };
                let up = |id: u32| w.is_some_and(|world| world.entities.contains_key(&id));
                cat.mobs_in(self.mob_zone, q)
                    .into_iter()
                    .filter_map(|m| {
                        let id = super::gmdata::pick_id(&m.ids, &up)?;
                        let level = super::gmdata::level_span(m.lo, m.hi);
                        let label =
                            if m.nm { format!("NM  {}  {level}", m.name) } else { format!("{}  {level}", m.name) };
                        Some(PickChoice { label, nm: m.nm, act: PickAct::Mob { spawn, id } })
                    })
                    .collect()
            }
            Some(super::thor_page::Ask::Names { bring }) => {
                let names = w.map(people_here).unwrap_or_default();
                super::gmdata::filter_names(&names, q)
                    .into_iter()
                    .map(|name| PickChoice { label: name.clone(), nm: false, act: PickAct::Name { bring, name } })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn choose_pick(&mut self, mut w: Option<&mut super::World>, index: usize) -> bool {
        // The row is the one that was drawn. Rebuilding the list here would follow someone who walked in since.
        let Some(choice) = self.pick_rows.get(index).cloned() else { return false };
        match choice.act {
            PickAct::Zone(id) => {
                if self.zone_for_mob {
                    self.mob_zone = id;
                    self.zone_for_mob = false;
                    self.ask = Some(super::thor_page::Ask::Mobs { spawn: self.mob_spawn });
                    self.ask_text.clear();
                    self.scroll = 0.0;
                    self.hits_stale = true;
                    self.pick_rows.clear();
                } else {
                    let label = choice.label;
                    self.put_pending(Some(super::thor_page::Pending::Zone(id.to_string())));
                    self.confirm_label = label;
                    self.close_picker();
                }
            }
            PickAct::Mob { spawn, id } => {
                if spawn {
                    let label = choice.label;
                    self.put_pending(Some(super::thor_page::Pending::Spawn(id.to_string())));
                    self.confirm_label = label;
                    self.close_picker();
                } else {
                    let line = super::thor_page::gotoid_command(id);
                    self.close_picker();
                    self.send_lines(w.as_deref_mut(), &[line], true);
                }
            }
            PickAct::Name { bring, name } => {
                if bring {
                    super::thor_page::remember_name(&mut self.gm_names, &name);
                    self.picked = name.clone();
                    self.put_pending(Some(super::thor_page::Pending::Bring(name)));
                    self.close_picker();
                } else {
                    let line = super::thor_page::goto_command(&name);
                    self.close_picker();
                    self.note_sent_name(&line);
                    self.send_lines(w.as_deref_mut(), &[line], true);
                }
            }
        }
        true
    }

    fn close_picker(&mut self) {
        let from = self.ask_from;
        self.ask = None;
        self.ask_text.clear();
        self.zone_for_mob = false;
        self.pick_rows.clear();
        // The GM tab may have been turned off while this picker was up.
        self.tab = if from == super::thor_logic::GM_TAB && !self.gm_tab { 0 } else { from };
        self.scroll = 0.0;
        self.hits_stale = true;
        self.discard_swipe();
    }

    fn picker_back(&mut self) {
        if matches!(self.ask, Some(super::thor_page::Ask::ZoneForMob)) {
            self.ask = Some(super::thor_page::Ask::Zones);
            self.zone_for_mob = true;
            self.ask_text.clear();
            self.scroll = 0.0;
            self.hits_stale = true;
            self.pick_rows.clear();
            return;
        }
        if self.zone_for_mob {
            self.zone_for_mob = false;
            self.ask = Some(super::thor_page::Ask::Mobs { spawn: self.mob_spawn });
            self.ask_text.clear();
            self.scroll = 0.0;
            self.hits_stale = true;
            self.pick_rows.clear();
            return;
        }
        self.close_picker();
    }

    fn open_zone_for_mobs(&mut self) {
        self.zone_for_mob = true;
        self.ask = Some(super::thor_page::Ask::Zones);
        self.ask_text.clear();
        self.scroll = 0.0;
        self.hits_stale = true;
    }

    fn picker_fallback(&mut self) {
        let Some(ask) = self.ask else { return };
        let Some(next) = super::thor_page::picker_fallback(ask, self.zone_for_mob) else { return };
        if !matches!(next, super::thor_page::Ask::ZoneForMob) {
            self.zone_for_mob = false;
        }
        self.ask = Some(next);
        self.ask_text.clear();
        self.scroll = 0.0;
        self.hits_stale = true;
        self.pick_rows.clear();
    }

    fn picker_touch(
        &mut self,
        p: [f32; 2],
        layout: &thor_logic::ScreenLayout,
        w: Option<&super::World>,
    ) -> Option<Kind> {
        let area = layout.body;
        let split = thor_logic::picker_split(area, layout.target, layout.gap, self.show_zone_button());
        if split.zone[3] > 1.0 && in_rect(p, split.zone) {
            return Some(Kind::GmZone);
        }
        if in_rect(p, split.back) {
            return Some(Kind::GmBack);
        }
        if in_rect(p, split.fallback) {
            return Some(Kind::GmFallback);
        }
        if in_rect(p, split.list) {
            // A list change in this batch (a filter key, the zone button) rebuilds before the hit.
            // An empty fresh list is a real empty: the tap must not land on a row that was painted.
            if self.hits_stale && !matches!(self.press, Some(Kind::GmRow(_))) {
                let fresh = self.pick_choices(w);
                if fresh.is_empty() {
                    self.pick_rows.clear();
                } else {
                    self.pick_rows = fresh;
                }
            }
            let n = self.pick_rows.len();
            let row_h = layout.target.max(1.0);
            let start = (self.scroll / row_h).floor() as usize;
            let mut y = split.list[1] - (self.scroll % row_h);
            for i in start..n {
                let r = [split.list[0], y, split.list[2], row_h - 1.0];
                if in_rect(p, r) {
                    return u16::try_from(i).ok().map(Kind::GmRow);
                }
                y += row_h;
                if y > split.list[1] + split.list[3] {
                    break;
                }
            }
            return Some(Kind::List);
        }
        if in_rect(p, split.keys) {
            let placed = thor_logic::keys_layout(layout, split.keys, true, self.sym, 0);
            let scroll = self.key_scroll;
            for (id, r) in placed.visible(scroll) {
                if in_rect(p, r) {
                    return Some(key_kind(id, self.shift || self.caps));
                }
            }
        }
        None
    }

    fn paint_picker(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        split: &thor_logic::PickerSplit,
    ) {
        if !matches!(self.press, Some(Kind::GmRow(_))) {
            self.pick_rows = self.pick_choices(w);
        }
        let choices = self.pick_rows.clone();
        if split.zone[3] > 1.0 {
            let cat = super::gmdata::catalog();
            let name = cat.as_ref().and_then(|c| c.zone_name(self.mob_zone)).unwrap_or("this zone");
            let label = format!("Zone  {name}");
            self.button(gu, split.zone, &fit_label(gu, &label, split.zone[2] - 8.0), Kind::GmZone);
        }
        self.hits.push((split.list, Kind::List));
        gu.parts().0.set_clip(Some(split.list));
        let row_h = layout.target.max(1.0);
        self.page_max = (choices.len() as f32 * row_h - split.list[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        if choices.is_empty() {
            let msg = match self.ask {
                Some(super::thor_page::Ask::Names { .. }) if w.is_none() => "Names are here once you are in game.",
                Some(super::thor_page::Ask::Names { .. }) => "No one in this zone.",
                _ if super::gmdata::catalog().is_none() => super::gmdata::MISSING,
                _ => "No matches.",
            };
            gu.companion_text(msg, split.list[0] + 4.0, split.list[1] + 4.0, 0, GREY);
        } else {
            let start = (self.scroll / row_h).floor() as usize;
            let mut y = split.list[1] - (self.scroll % row_h);
            let bottom = split.list[1] + split.list[3];
            for (i, choice) in choices.iter().enumerate().skip(start) {
                if y >= bottom {
                    break;
                }
                let r = [split.list[0], y, split.list[2], row_h - 1.0];
                let top = r[1].max(split.list[1]);
                let hit = [r[0], top, r[2], (r[1] + r[3]).min(bottom) - top];
                if hit[3] > 1.0 {
                    if let Ok(id) = u16::try_from(i) {
                        self.hits.push((hit, Kind::GmRow(id)));
                    }
                }
                if r[1] + 4.0 < bottom && r[1] + row_h > split.list[1] {
                    let ink = if choice.nm { YELLOW } else { WHITE };
                    let text_y = r[1] + (row_h - 16.0).max(0.0) / 2.0;
                    gu.companion_text(&fit_label(gu, &choice.label, r[2] - 8.0), r[0] + 4.0, text_y, 0, ink);
                }
                y += row_h;
            }
        }
        gu.parts().0.set_clip(None);
        self.button(gu, split.back, "Back", Kind::GmBack);
        let fallback =
            if matches!(self.ask, Some(super::thor_page::Ask::Names { .. })) { "Type a name" } else { "Type an id" };
        self.button(gu, split.fallback, fallback, Kind::GmFallback);
    }

    fn menu_touch(&self, p: [f32; 2], layout: &thor_logic::ScreenLayout, w: Option<&super::World>) -> Option<Kind> {
        if !self.companion_up {
            return None;
        }
        let prompt = w?.gmtell.open.as_ref()?;
        let split = thor_logic::menu_split(layout.body, layout.target, layout.gap, prompt.options.len());
        if in_rect(p, split.back) {
            return Some(Kind::MenuBack);
        }
        for (i, r) in split.rows.iter().enumerate() {
            let Some(hit) = menu_hit(split.list, menu_shown(*r, self.gm_menu_scroll)) else { continue };
            if in_rect(p, hit) {
                return u8::try_from(i).ok().map(Kind::MenuPick);
            }
        }
        if in_rect(p, layout.body) {
            return Some(Kind::List);
        }
        None
    }

    fn paint_gm_menu(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let Some(world) = w else { return };
        let Some(prompt) = world.gmtell.open.as_ref() else { return };
        let title = prompt.question.clone();
        let options = prompt.options.clone();
        let cursor = prompt.cursor.min(options.len().saturating_sub(1));
        let split = thor_logic::menu_split(layout.body, layout.target, layout.gap, options.len());
        let content_bottom = split.rows.last().map(|r| r[1] + r[3]).unwrap_or(split.list[1]);
        let max = (content_bottom - (split.list[1] + split.list[3])).max(0.0);
        self.gm_menu_max = max;
        if self.gm_menu_cursor != cursor {
            self.gm_menu_cursor = cursor;
            if let Some(row) = split.rows.get(cursor) {
                let top = row[1] - split.list[1];
                let bot = top + row[3];
                if top < self.gm_menu_scroll {
                    self.gm_menu_scroll = top;
                } else if bot > self.gm_menu_scroll + split.list[3] {
                    self.gm_menu_scroll = bot - split.list[3];
                }
            }
        }
        self.gm_menu_scroll = self.gm_menu_scroll.clamp(0.0, max);
        if let Ok(id) = u8::try_from(cursor) {
            self.focus = Some(super::thor_focus::Wid::Prompt(id));
        }
        draw_ffxi_window(gu, layout.body);
        gu.companion_text(
            &fit_label(gu, &title, split.title[2] - 8.0),
            split.title[0] + 4.0,
            split.title[1] + 4.0,
            0,
            YELLOW,
        );
        gu.parts().0.set_clip(Some(split.list));
        for (i, (r, label)) in split.rows.iter().zip(options.iter()).enumerate() {
            let shown = menu_shown(*r, self.gm_menu_scroll);
            if menu_hit(split.list, shown).is_none() {
                continue;
            }
            if let Ok(id) = u8::try_from(i) {
                let ink = if i == cursor { YELLOW } else { WHITE };
                self.key_face(gu, shown, &fit_label(gu, label, shown[2] - 8.0), Kind::MenuPick(id), ink);
            }
        }
        gu.parts().0.set_clip(None);
        self.button(gu, split.back, "Back", Kind::MenuBack);
    }

    /// A touch answered the menu. Drop its scroll and the old hit rects before the next prompt arrives.
    fn clear_menu_touch(&mut self) {
        self.server_menu = false;
        self.gm_menu_n = 0;
        self.gm_menu_scroll = 0.0;
        self.gm_menu_max = 0.0;
        self.gm_menu_cursor = usize::MAX;
        self.hits_stale = true;
    }

    /// The companion is showing a server menu. A drag scrolls it; closing the prompt drops the scroll.
    fn note_server_menu(&mut self, w: Option<&super::World>) {
        let n = w.and_then(|world| world.gmtell.open.as_ref().map(|p| p.options.len())).unwrap_or(0);
        let up = self.companion_up && n > 0;
        if !up {
            self.server_menu = false;
            self.gm_menu_n = 0;
            self.gm_menu_scroll = 0.0;
            self.gm_menu_max = 0.0;
            self.gm_menu_cursor = usize::MAX;
            return;
        }
        if self.gm_menu_n != n {
            self.gm_menu_scroll = 0.0;
            self.gm_menu_cursor = usize::MAX;
            self.gm_menu_n = n;
        }
        self.server_menu = true;
        self.web_focus = false;
    }

    /// Pad edges while the server menu covers the page. The same answers as the top-screen window.
    fn menu_pad(&mut self, c: super::thor_focus::Cmd, w: Option<&mut super::World>, dt: f32) {
        use super::thor_focus::{Cmd, Dir};
        match c {
            Cmd::Move(Dir::Up) => self.menu_key(w, egui::Key::ArrowUp),
            Cmd::Move(Dir::Down) => self.menu_key(w, egui::Key::ArrowDown),
            Cmd::Activate | Cmd::Send => self.menu_key(w, egui::Key::Enter),
            Cmd::Back => self.menu_key(w, egui::Key::Escape),
            Cmd::Scroll(_, ry) => {
                let dy = -ry * 180.0 * dt;
                self.gm_menu_scroll = (self.gm_menu_scroll + dy).clamp(0.0, self.gm_menu_max);
            }
            _ => {}
        }
    }

    fn menu_key(&mut self, w: Option<&mut super::World>, key: egui::Key) {
        let Some(world) = w else { return };
        super::gmtell::key(world, key);
        if let Some(p) = world.gmtell.open.as_ref() {
            self.server_menu = true;
            self.gm_menu_n = p.options.len();
            if let Ok(id) = u8::try_from(p.cursor) {
                self.focus = Some(super::thor_focus::Wid::Prompt(id));
            }
        } else {
            self.server_menu = false;
            self.gm_menu_n = 0;
            self.gm_menu_scroll = 0.0;
            self.gm_menu_max = 0.0;
            self.gm_menu_cursor = usize::MAX;
        }
    }

    fn gm_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let body = layout.body;
        let t = layout.target;
        let gap = layout.gap;
        let box_h = (t * 2.4).min(body[3] * 0.4).max(t.min(body[3]));
        let view_h = (body[3] - box_h - gap).max(1.0);
        let view = [body[0], body[1], body[2], view_h];
        let status = [body[0], body[1] + view_h + gap, body[2], (body[3] - view_h - gap).max(1.0)];
        self.hits.push((view, Kind::List));
        gu.parts().0.set_clip(Some(view));
        let scroll = self.scroll;
        let mut cy = 0.0_f32;
        let target = w.and_then(target_name);
        let using = if self.picked.is_empty() { target.clone().unwrap_or_default() } else { self.picked.clone() };
        let head = if using.is_empty() {
            "No name picked".to_string()
        } else if target.as_deref() == Some(using.as_str()) {
            format!("Target  {using}")
        } else {
            format!("Name  {using}")
        };
        if row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
            let ink = if using.is_empty() { GREY } else { YELLOW };
            gu.companion_text(&fit_label(gu, &head, view[2] - 8.0), view[0] + 4.0, y, 0, ink);
        }
        cy += t;
        if !self.gm_names.is_empty() {
            let names = self.gm_names.clone();
            let n = names.len().min(6);
            let bw = ((view[2] - gap * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
            for i in 0..n {
                if row_in(view, cy, t, scroll) {
                    let r = [view[0] + i as f32 * (bw + gap), view[1] + cy - scroll, bw.min(view[2]), t];
                    let label = fit_label(gu, &names[i], r[2] - 6.0);
                    self.key_face(gu, r, &label, Kind::Pick(i as u8), WHITE);
                }
            }
            cy += t + gap;
        }
        let specs = [
            (0u8, "Pos"),
            (1, "Time"),
            (2, "Hide"),
            (3, "God mode"),
            (4, "Goto"),
            (5, "Bring"),
            (6, "Goto id"),
            (7, "Spawn"),
            (8, "Zone"),
            (9, "All maps"),
            (14, "Weather"),
        ];
        let labels: Vec<(u8, String)> = specs.iter().map(|(id, plain)| (*id, self.gm_label(*id, plain))).collect();
        cy = self.flow_gm(gu, view, cy, scroll, t, gap, &labels);
        let speed = super::thor_page::speed_label(self.speed);
        cy = self.step_row(gu, view, cy, scroll, t, gap, "Speed", &speed, 10, 11);
        let sky = self.weather.to_string();
        cy = self.step_row(gu, view, cy, scroll, t, gap, "Sky", &sky, 12, 13);
        self.page_max = (cy - view[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        gu.parts().0.set_clip(None);
        gu.plain_frame(status[0], status[1], status[2], status[3]);
        let shown = self.gm_lines.iter().rev().take(2).cloned().collect::<Vec<_>>();
        if shown.is_empty() {
            gu.companion_text("Server replies show here.", status[0] + 4.0, status[1] + 4.0, 0, GREY);
        } else {
            for (i, line) in shown.iter().rev().enumerate() {
                let yy = status[1] + 4.0 + i as f32 * 16.0;
                if yy + 14.0 <= status[1] + status[3] {
                    gu.companion_text(&fit_label(gu, line, status[2] - 8.0), status[0] + 4.0, yy, 0, WHITE);
                }
            }
        }
    }

    fn flow_gm(
        &mut self,
        gu: &mut GameUi,
        view: [f32; 4],
        mut cy: f32,
        scroll: f32,
        t: f32,
        gap: f32,
        labels: &[(u8, String)],
    ) -> f32 {
        let bw = (t * 2.6).min(view[2]).max(t.min(view[2]));
        let mut x = view[0];
        for (id, label) in labels {
            if x > view[0] + 0.4 && x + bw > view[0] + view[2] + 0.4 {
                x = view[0];
                cy += t + gap;
            }
            if row_in(view, cy, t, scroll) {
                let r = [x, view[1] + cy - scroll, bw, t];
                self.button(gu, r, label, Kind::Gm(*id));
            }
            x += bw + gap;
        }
        cy + t + gap
    }

    fn step_row(
        &mut self,
        gu: &mut GameUi,
        view: [f32; 4],
        cy: f32,
        scroll: f32,
        t: f32,
        gap: f32,
        title: &str,
        value: &str,
        down: u8,
        up: u8,
    ) -> f32 {
        let bw = t.min(view[2]);
        if row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll;
            self.button(gu, [view[0], y, bw, t], "−", Kind::Gm(down));
            let label = format!("{title} {value}");
            gu.companion_text(&label, view[0] + bw + gap, y + (t - 16.0).max(0.0) / 2.0, 0, WHITE);
            let x = (view[0] + view[2] - bw).max(view[0]);
            self.button(gu, [x, y, bw, t], "+", Kind::Gm(up));
        }
        cy + t + gap
    }

    #[cfg(feature = "dev-tools")]
    fn camps_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        self.ensure_band(w);
        let body = layout.body;
        let t = layout.target;
        let gap = layout.gap;
        let status_h = t.min(body[3]);
        let view_h = (body[3] - status_h - gap).max(1.0);
        let view = [body[0], body[1], body[2], view_h];
        let status = [body[0], body[1] + view_h + gap, body[2], (body[3] - view_h - gap).max(1.0)];
        self.hits.push((view, Kind::List));
        gu.parts().0.set_clip(Some(view));
        let scroll = self.scroll;
        let mut cy = 0.0_f32;
        let band = format!("Levels {}-{}", self.camp_lo, self.camp_hi);
        // Camps works only on a server with the lsb-bots module: the note sits beside the band when it fits whole,
        // else on its own row below it (camp_buttons is told, so the buttons' hits move with it).
        let band = fit_label(gu, &band, view[2] - 8.0);
        let needs = super::thor_page::CAMPS_NEEDS;
        let note_x = view[0] + 4.0 + gu.text_width(&band) + 12.0;
        let beside = view[0] + view[2] - 4.0 - note_x >= gu.text_width(needs);
        if self.camp_note_row == beside {
            self.camp_note_row = !beside;
            self.hits_stale = true;
        }
        if row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
            gu.companion_text(&band, view[0] + 4.0, y, 0, YELLOW);
            if beside {
                gu.companion_text(needs, note_x, y, 0, GREY);
            }
        }
        cy += t;
        if !beside {
            if row_in(view, cy, t, scroll) {
                let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
                gu.companion_text(&fit_label(gu, needs, view[2] - 8.0), view[0] + 4.0, y, 0, GREY);
            }
            cy += t;
        }
        let name = if self.camp_name.is_empty() { "Name".to_string() } else { self.camp_name.clone() };
        let header = [
            (0u8, "Refresh".to_string()),
            (1, "Mark here".to_string()),
            (2, "Lo −".to_string()),
            (3, "Lo +".to_string()),
            (4, "Hi −".to_string()),
            (5, "Hi +".to_string()),
            (6, name),
        ];
        cy = self.flow_camp(gu, view, cy, scroll, t, gap, &header);
        let spots = self.camp.spots.clone();
        let wide = view[2] >= t * 4.0 + gap * 3.0;
        self.reclaim_slots();
        for spot in spots.iter().take(255) {
            let Some(slot) = self.slot_for(&spot.id) else { continue };
            let dist = if spot.dist < 0.0 { "other zone".to_string() } else { format!("{:.0}y", spot.dist) };
            let line = format!(
                "{}  {}-{}  r{:.0}  {dist}  {}  {} bots  {}",
                spot.name,
                spot.lo,
                spot.hi,
                spot.r,
                super::thor_page::place(spot),
                spot.bots,
                if spot.on { "on" } else { "off" },
            );
            if row_in(view, cy, t, scroll) {
                let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
                gu.companion_text(&fit_label(gu, &line, view[2] - 8.0), view[0] + 4.0, y, 0, WHITE);
            }
            cy += t;
            let actions = self.spot_labels(spot);
            if wide {
                let bw = ((view[2] - gap * 3.0) / 4.0).max(1.0);
                if row_in(view, cy, t, scroll) {
                    let y = view[1] + cy - scroll;
                    for (n, (action, label)) in actions.iter().enumerate() {
                        let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                        self.button(gu, r, label, Kind::Spot(slot, *action));
                    }
                }
                cy += t + gap;
            } else {
                let bw = ((view[2] - gap) / 2.0).max(1.0);
                for pair in actions.chunks(2) {
                    if row_in(view, cy, t, scroll) {
                        let y = view[1] + cy - scroll;
                        for (n, (action, label)) in pair.iter().enumerate() {
                            let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                            self.button(gu, r, label, Kind::Spot(slot, *action));
                        }
                    }
                    cy += t + gap;
                }
            }
        }
        if spots.is_empty() && row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
            let empty = if w.is_none() { "Camps are here once you are in game." } else { "No spots yet." };
            gu.companion_text(empty, view[0] + 4.0, y, 0, GREY);
            cy += t;
        }
        self.page_max = (cy - view[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        gu.parts().0.set_clip(None);
        let note = if self.camp.status.is_empty() { " " } else { self.camp.status.as_str() };
        gu.companion_text(
            &fit_label(gu, note, status[2] - 8.0),
            status[0] + 4.0,
            status[1] + (status[3] - 16.0).max(0.0) / 2.0,
            0,
            WHITE,
        );
    }

    fn flow_camp(
        &mut self,
        gu: &mut GameUi,
        view: [f32; 4],
        mut cy: f32,
        scroll: f32,
        t: f32,
        gap: f32,
        labels: &[(u8, String)],
    ) -> f32 {
        let bw = (t * 2.6).min(view[2]).max(t.min(view[2]));
        let mut x = view[0];
        for (id, label) in labels {
            if x > view[0] + 0.4 && x + bw > view[0] + view[2] + 0.4 {
                x = view[0];
                cy += t + gap;
            }
            if row_in(view, cy, t, scroll) {
                self.button(gu, [x, view[1] + cy - scroll, bw, t], label, Kind::Camp(*id));
            }
            x += bw + gap;
        }
        cy + t + gap
    }

    fn draw_camp_circles(
        &self,
        gu: &mut GameUi,
        zone: u16,
        pos: (f32, f32),
        region: &super::map::Region,
        area: [f32; 4],
        span: f32,
    ) {
        let s = super::minimap::px_per_unit(region);
        let circles =
            super::thor_page::map_circles(&self.camp.spots, zone, [pos.0, pos.1], s, area, span, self.map_pan);
        for (c, on) in circles {
            let fill = if on { [0.86, 0.68, 0.22, 0.16] } else { [0.55, 0.55, 0.55, 0.14] };
            let edge = if on { [0.92, 0.76, 0.30, 0.55] } else { [0.62, 0.62, 0.62, 0.45] };
            disc(gu, [c[0], c[1]], c[2], fill);
            ring(gu, [c[0], c[1]], c[2], 2.0, edge);
        }
    }
}

/// `textcmd::run` for a queued say, keeping what it decided: a mod's command (`lua.takes`), the typed
/// filters (`lua::filter_typed`), then `run_unfiltered` with the chat gate's answer from textcmd's
/// hook. Same steps and order as `run` in Typed mode. An open chat line (text, caret, typing) is
/// saved first and put back, so a mod reacting to the line cannot clear what the player is writing.
fn say_through_textcmd(world: &mut super::World, line: &str) -> super::thor_page::Said {
    let line = line.trim();
    let open_line = world.typing.then(|| (world.chat_input.clone(), world.chat_caret, world.chat_anchor));
    // textcmd's /say sets the chat mode (set_chat_mode, a one-shot prefix): the player's channel is put back.
    let mode = (world.chat_prefix.clone(), world.chat_mode, world.chat_prev.clone(), world.tell_name.clone());
    let taken = line.starts_with('/') && world.lua.takes(line);
    let said = if taken {
        world.lua.type_line(line);
        super::thor_page::said(true, line, None, None)
    } else {
        let filtered = super::lua::filter_typed(world, line);
        super::thor_page::take_chat_gate();
        if let Some(f) = filtered.as_deref() {
            super::textcmd::run_unfiltered(world, f, super::textcmd::Mode::Typed);
        }
        super::thor_page::said(false, line, filtered.as_deref(), super::thor_page::take_chat_gate())
    };
    if let Some((input, caret, anchor)) = open_line {
        (world.chat_input, world.chat_caret, world.chat_anchor) = (input, caret, anchor);
        world.typing = true;
    }
    (world.chat_prefix, world.chat_mode, world.chat_prev, world.tell_name) = mode;
    said
}

/// True when a say packet will pass the chat gate. Matches `net::gate_open` (more than 1000 ms) and
/// the queue room that gate asks for (20 waiting still fits; 21 or more is refused).
fn chat_ready(w: &super::World, now: std::time::Instant) -> bool {
    let time_ok =
        w.call_gate.get(&super::net::C2S_CHAT).is_none_or(|t| now.saturating_duration_since(*t).as_millis() > 1000);
    let waiting = w.net.stats.waiting.load(std::sync::atomic::Ordering::Relaxed) as usize;
    time_ok && waiting < 21
}

/// Progress section buttons, in pad order. The number is the id `list_sec` and the pad store.
/// 0 was Guides and 5 was Maps. Neither is a button; both open Warps. Key Items stay 6 and
/// Skills stay 7, so All / Missing (8, 9) and the quest bar (10..) stay where they are.
const PROGRESS_SECTIONS: [(u8, &str); 6] =
    [(1, "Quests"), (2, "Warps"), (3, "Spells"), (4, "Trusts"), (6, "Key Items"), (7, "Skills")];

/// Warp group chips, in pad order. 0 is the default.
const WARP_GROUPS: [(u8, &str); 5] =
    [(0, "Home Points"), (1, "Survival Guides"), (2, "Outpost warps"), (3, "Telepoints"), (4, "Waypoints")];

/// A saved group outside the five chips opens Home Points.
fn warp_group_id(id: u8) -> u8 {
    if WARP_GROUPS.iter().any(|&(g, _)| g == id) { id } else { 0 }
}

/// Home points, guides, telepoints and waypoints have an unlock bit. Outpost warps do not.
fn warp_unlocks(group: u8) -> bool {
    group != 2
}

/// The section a saved index opens. Guides (0), Maps (5) and any other unknown index open Warps.
fn progress_section(saved: u8) -> u8 {
    if PROGRESS_SECTIONS.iter().any(|&(id, _)| id == saved) { saved } else { 2 }
}

/// Checklist rows a section id draws. Quests and Warps are not checklists. Maps (5) is not a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Checklist {
    Spells,
    Trusts,
    Keys,
    Skills,
}

fn checklist_for(sec: u8) -> Option<Checklist> {
    match sec {
        3 => Some(Checklist::Spells),
        4 => Some(Checklist::Trusts),
        6 => Some(Checklist::Keys),
        7 => Some(Checklist::Skills),
        _ => None,
    }
}

fn list_view(sec: u8, missing: bool) -> u64 {
    (sec as u64) << 8 ^ (missing as u64) << 3
}

/// Names and the warp/guide table. Both finish loading after the tab can already be open.
fn loaded_bits(names: bool, item_info: bool) -> u64 {
    (names as u64) << 62 ^ (item_info as u64) << 60
}

fn loaded(w: &super::World) -> u64 {
    loaded_bits(w.names.is_some(), w.item_info.is_some())
}

/// What the Progress tab is showing. `loaded` is mixed once, in `view`. The section hash in `extra`
/// must not mix it again: the two cancel, and a page opened before the tables arrive stays on its placeholder.
fn progress_hash(meta: u64, sec: u8, missing: bool, names: bool, item_info: bool, extra: u64) -> u64 {
    let view = meta ^ list_view(sec, missing) ^ loaded_bits(names, item_info);
    view ^ extra
}

/// Label width, never wider than `cap` and never using a floor above `cap`.
/// `f32::clamp` panics when the floor is above the cap, which a zero-width surface would do.
fn button_w(label: &str, cap: f32) -> f32 {
    let cap = if cap.is_finite() { cap.max(0.0) } else { 0.0 };
    let raw = 8.0 * label.len() as f32 + 16.0;
    let floor = 24.0_f32.min(cap);
    raw.min(cap).max(floor)
}

/// Favourite mark. The game font's Shift-JIS has both stars; ASCII is the fallback if a build does not.
fn star_glyph(on: bool) -> &'static str {
    static STARS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let ok = *STARS.get_or_init(|| {
        let star = crate::dat::font::encode_sjis("★");
        let open = crate::dat::font::encode_sjis("☆");
        !star.contains(&b'?') && !open.contains(&b'?')
    });
    if ok {
        if on { "★" } else { "☆" }
    } else if on {
        "*"
    } else {
        "-"
    }
}

/// Spell bits, key-item words and skill slots. Mixed into the Progress dirty hash only.
fn list_bits(w: &super::World) -> u64 {
    let mut h = super::thor_lists::fold(&w.spells_known);
    h ^= super::thor_lists::fold_words(&w.key_items);
    h ^= match w.skill_base {
        None => 1 << 62,
        Some(b) => {
            let mut s = 0u64;
            for (i, v) in b.iter().enumerate() {
                s ^= (*v as u64).wrapping_mul(0x9E37).rotate_left((i as u32) & 15);
            }
            s
        }
    };
    h ^= (w.actions.is_some() as u64) << 61;
    h ^= (w.item_info.is_some() as u64) << 59;
    h ^= w.point_masks.as_ref().map(|m| super::thor_lists::fold(m)).unwrap_or(1 << 58);
    h
}

fn check_head(text: String, ink: [u8; 4]) -> GRow {
    GRow { text, ink, star: None, go: None }
}

fn check_rows(sec: u8, missing: bool, w: Option<&super::World>) -> Vec<GRow> {
    let mut rows = Vec::new();
    let Some(world) = w else {
        rows.push(check_head("Waiting for the game.".into(), GREY));
        return rows;
    };
    match checklist_for(sec) {
        Some(Checklist::Spells) => spell_rows(&mut rows, missing, world, false),
        Some(Checklist::Trusts) => spell_rows(&mut rows, missing, world, true),
        Some(Checklist::Keys) => key_rows(&mut rows, missing, world),
        Some(Checklist::Skills) => skill_list(&mut rows, missing, world),
        None => rows.push(check_head("Nothing in this list.".into(), GREY)),
    }
    rows
}

fn spell_rows(rows: &mut Vec<GRow>, missing: bool, w: &super::World, trust: bool) {
    let title = if trust { "Trusts" } else { "Spells" };
    let word = if trust { "trusts" } else { "spells" };
    let Some(acts) = w.actions.as_ref() else {
        rows.push(check_head("Waiting for the spell table.".into(), GREY));
        return;
    };
    if w.spells_known.is_empty() {
        rows.push(check_head(format!("Waiting for your {word}."), GREY));
        return;
    }
    let mut ids = Vec::new();
    for s in &acts.spells {
        if s.id == 0 || (s.kind == 8) != trust {
            continue;
        }
        // A spell no job can learn stays out. Trust level rows are not that table, so trusts stay.
        if !trust && !super::thor_lists::spell_learnable(&s.levels) {
            continue;
        }
        ids.push(s.id);
    }
    let count = super::thor_lists::bits(&w.spells_known, &ids);
    rows.push(check_head(super::thor_lists::count_text(title, count), YELLOW));
    if ids.is_empty() {
        rows.push(check_head(format!("No {word} in the table."), GREY));
        return;
    }
    let mut shown = 0usize;
    for id in ids {
        let on = super::thor_lists::bit(&w.spells_known, id);
        if missing && on {
            continue;
        }
        shown += 1;
        let name = w
            .names
            .as_ref()
            .and_then(|n| crate::dat::names::NameSource::spell(&**n, id as u32))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Spell {id}"));
        let text = if on || missing { name } else { format!("{name}  missing") };
        rows.push(check_head(text, if on { WHITE } else { GREY }));
    }
    if shown == 0 {
        rows.push(check_head("Nothing missing.".into(), GREY));
    }
}

fn key_rows(rows: &mut Vec<GRow>, missing: bool, w: &super::World) {
    if w.names.is_none() {
        rows.push(check_head("Waiting for the key item names.".into(), GREY));
        return;
    }
    if w.key_items.is_empty() {
        rows.push(check_head("Waiting for your key items.".into(), GREY));
        return;
    }
    let cats = super::keyitems::all(w);
    let mut ids = Vec::new();
    for (_, items) in cats.iter() {
        ids.extend(items.iter().map(|(id, _)| *id).filter(|id| *id != 0));
    }
    let owned = |id: u16| w.has_key_item(id);
    let count = super::thor_lists::keys(&ids, owned);
    rows.push(check_head(super::thor_lists::count_text("Key Items", count), YELLOW));
    let mut shown = 0usize;
    for (title, items) in cats.iter() {
        let mut block = Vec::new();
        for (id, name) in items {
            if *id == 0 {
                continue;
            }
            let on = owned(*id);
            if missing && on {
                continue;
            }
            let text = if on || missing { name.clone() } else { format!("{name}  missing") };
            block.push(check_head(text, if on { WHITE } else { GREY }));
        }
        if block.is_empty() {
            continue;
        }
        let sub_ids: Vec<u16> = items.iter().map(|(id, _)| *id).filter(|id| *id != 0).collect();
        let sub = super::thor_lists::keys(&sub_ids, owned);
        rows.push(check_head(super::thor_lists::count_text(title, sub), YELLOW));
        shown += block.len();
        rows.extend(block);
    }
    if ids.is_empty() {
        rows.push(check_head("No key items in the table.".into(), GREY));
    } else if shown == 0 {
        rows.push(check_head("Nothing missing.".into(), GREY));
    }
}

fn skill_list(rows: &mut Vec<GRow>, missing: bool, w: &super::World) {
    let Some(base) = w.skill_base else {
        rows.push(check_head("Waiting for your skills.".into(), GREY));
        return;
    };
    let count = super::thor_lists::skills(&base);
    rows.push(check_head(super::thor_lists::count_text("Skills", count), YELLOW));
    let mut shown = 0usize;
    for (i, v) in base.iter().enumerate().take(64) {
        if !super::thor_lists::skill_in_list(i, *v) {
            continue;
        }
        let on = v & 0x7fff != 0;
        if missing && on {
            continue;
        }
        shown += 1;
        let label = super::thor_lists::skill_label(i);
        let name = if label == "Skill" { format!("Skill {i}") } else { label.to_string() };
        let num = if i >= 48 { format!("rank {} ({})", v & 0x1f, (v >> 5) & 0x3ff) } else { (v & 0x7fff).to_string() };
        let cap = if v & 0x8000 != 0 { " capped" } else { "" };
        rows.push(check_head(format!("{name}  {num}{cap}"), if on { WHITE } else { GREY }));
    }
    if count.total == 0 {
        rows.push(check_head("No skills in the list.".into(), GREY));
    } else if shown == 0 {
        rows.push(check_head("Nothing missing.".into(), GREY));
    }
}

/// Where you stand, the masks and the open menu. Walking inside one point's area does not change it.
fn point_wake(
    w: &super::World,
    points: &[super::thor_guides::Guide],
    favs: &std::collections::BTreeSet<u16>,
    kind: u16,
) -> u64 {
    super::thor_guides::world_key(
        w.pos_zone,
        w.pos.x,
        w.pos.z,
        points,
        w.point_masks.as_ref(),
        None,
        super::thor_guides::fav_key(favs),
        kind,
    ) ^ (points.len() as u64) << 32
        ^ super::event::open_points_key(w, kind)
}

/// Masks and how many points, for a list that does not follow where you stand. Not [`loaded`]:
/// [`progress_hash`] mixes that once for the whole page.
fn plain_wake(w: &super::World, points: &[super::thor_guides::Guide], kind: u16) -> u64 {
    let mut h = (points.len() as u64) << 32 ^ (kind as u64) << 48;
    if let Some(m) = w.point_masks.as_ref() {
        h ^= 1 << 63;
        h ^= super::thor_lists::fold(m);
    }
    h
}

/// An unlocked point stays off a Missing list. `None` is "not yet", which is still missing.
fn point_kept(open: Option<bool>, missing: bool) -> bool {
    !missing || open != Some(true)
}

/// Each nation's conquest regions. Travel is not offered: the overseer menu is not a teleport-point menu.
fn outpost_rows(name: impl Fn(u8) -> String) -> Vec<GRow> {
    let total = super::thor_lists::OUTPOST_NATIONS.len() * super::thor_lists::OUTPOST_REGIONS.len();
    let mut rows = vec![
        check_head(format!("Outpost warps  {total}"), YELLOW),
        check_head(super::thor_lists::OUTPOST_STATUS.into(), GREY),
    ];
    for &nation in &super::thor_lists::OUTPOST_NATIONS {
        rows.push(check_head(name(nation), YELLOW));
        for &region in &super::thor_lists::OUTPOST_REGIONS {
            rows.push(check_head(name(region), WHITE));
        }
    }
    rows
}

fn point_rows(
    w: Option<&super::World>,
    gu: &GameUi,
    guides: &[super::thor_guides::Guide],
    ready: bool,
    favs: &std::collections::BTreeSet<u16>,
    kind: u16,
    title: &str,
    word: &str,
    plural: &str,
    stars: bool,
    missing: bool,
) -> Vec<GRow> {
    let mut rows = Vec::new();
    let head = |text: String, ink: [u8; 4]| GRow { text, ink, star: None, go: None };
    if !ready {
        rows.push(head(format!("Waiting for the {word} table."), GREY));
        return rows;
    }
    if guides.is_empty() {
        rows.push(head(format!("No {plural} in the table."), GREY));
        return rows;
    }
    let masks = w.and_then(|world| world.point_masks.as_ref());
    if let Some(m) = masks {
        let done = guides.iter().filter(|g| crate::dat::tpoints::registered(m, kind, g.bit)).count();
        rows.push(head(super::thor_lists::count_text(title, super::thor_lists::Count::of(done, guides.len())), YELLOW));
    }
    let keep = |g: &super::thor_guides::Guide| point_kept(super::thor_guides::unlocked(masks, kind, g.bit), missing);
    let offered =
        if stars { w.map(|world| super::event::open_points(world, kind)).unwrap_or_default() } else { Vec::new() };
    if stars {
        if !offered.is_empty() {
            rows.push(head(format!("Tap Go on a {word} this menu lists."), YELLOW));
        } else if masks.is_none() {
            rows.push(head(format!("Waiting for your {word} list."), GREY));
        } else {
            let zone = w.map(|world| world.pos_zone).unwrap_or(0);
            let (x, z) = w.map(|world| (world.pos.x, world.pos.z)).unwrap_or((0.0, 0.0));
            let open = |g: &super::thor_guides::Guide| super::thor_guides::unlocked(masks, kind, g.bit) == Some(true);
            match super::thor_guides::nearest(zone, x, z, guides, open) {
                Some(id) => {
                    let g = guides.iter().find(|g| g.id == id);
                    let place = g.map(|g| zone_label(w, g.zone)).unwrap_or_default();
                    let grid = g.map(|g| guide_grid(gu.map_regions(), g)).unwrap_or_default();
                    rows.push(head(format!("Nearest unlocked: {place} {grid}"), YELLOW));
                }
                None => rows.push(head(format!("No unlocked {word} in this zone."), GREY)),
            }
        }
    } else if masks.is_none() {
        rows.push(head(format!("Waiting for your {word} list."), GREY));
    }
    let status_n = rows.len();
    let groups = gu.region_groups();
    let mut claimed = vec![false; guides.len()];
    if stars {
        let fav_idx: Vec<usize> =
            guides.iter().enumerate().filter(|(_, g)| favs.contains(&g.id)).map(|(i, _)| i).collect();
        for &i in &fav_idx {
            claimed[i] = true;
        }
        let shown: Vec<usize> = fav_idx.into_iter().filter(|&i| keep(&guides[i])).collect();
        if !shown.is_empty() {
            rows.push(head("Favourites".into(), YELLOW));
            let mut last = None;
            for i in shown {
                let zone = guides[i].zone;
                if last != Some(zone) {
                    rows.push(head(zone_label(w, zone), WHITE));
                    last = Some(zone);
                }
                rows.push(guide_line(gu, &guides[i], kind, masks, &offered, true));
            }
        }
    }
    for (name_id, zones) in groups {
        let any = guides.iter().enumerate().any(|(i, g)| !claimed[i] && keep(g) && zones.contains(&g.zone));
        if !any {
            continue;
        }
        rows.push(head(region_label(gu, *name_id), YELLOW));
        for z in zones {
            let mine: Vec<usize> = guides
                .iter()
                .enumerate()
                .filter(|(i, g)| !claimed[*i] && keep(g) && g.zone == *z)
                .map(|(i, _)| i)
                .collect();
            if mine.is_empty() {
                continue;
            }
            rows.push(head(zone_label(w, *z), WHITE));
            for i in mine {
                claimed[i] = true;
                rows.push(guide_line(gu, &guides[i], kind, masks, &offered, stars));
            }
        }
    }
    let rest: Vec<usize> = guides.iter().enumerate().filter(|(i, g)| !claimed[*i] && keep(g)).map(|(i, _)| i).collect();
    if !rest.is_empty() {
        rows.push(head("Other".into(), YELLOW));
        let mut last = None;
        for i in rest {
            let zone = guides[i].zone;
            if last != Some(zone) {
                rows.push(head(zone_label(w, zone), WHITE));
                last = Some(zone);
            }
            rows.push(guide_line(gu, &guides[i], kind, masks, &offered, stars));
        }
    }
    if rows.len() == status_n {
        let text = if missing { "Nothing missing.".into() } else { format!("No {plural} in the table.") };
        rows.push(head(text, GREY));
    }
    rows
}

fn guide_line(
    gu: &GameUi,
    g: &super::thor_guides::Guide,
    kind: u16,
    masks: Option<&[u8; 64]>,
    offered: &[(u32, u16)],
    stars: bool,
) -> GRow {
    let state = match super::thor_guides::unlocked(masks, kind, g.bit) {
        Some(true) => "unlocked",
        Some(false) => "locked",
        None => "not yet",
    };
    let grid = guide_grid(gu.map_regions(), g);
    let text = if grid.is_empty() { state.into() } else { format!("{grid}  {state}") };
    let ink = if state == "unlocked" { WHITE } else { GREY };
    let go = if stars { offered.iter().find(|(_, id)| *id == g.id).map(|_| g.id) } else { None };
    GRow { text, ink, star: stars.then_some(g.id), go }
}

fn zone_label(w: Option<&super::World>, zone: u16) -> String {
    w.and_then(|world| world.names.as_ref())
        .and_then(|n| crate::dat::names::NameSource::place(&**n, zone as u32))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Zone {zone}"))
}

fn region_label(gu: &GameUi, id: u8) -> String {
    gu.item_msg(0x13, id as usize).unwrap_or_else(|| format!("Region {id}"))
}

fn guide_grid(regions: &[super::map::Region], g: &super::thor_guides::Guide) -> String {
    point_grid(regions, g.zone, g.x, g.z)
}

fn point_grid(regions: &[super::map::Region], zone: u16, x: f32, z: f32) -> String {
    let Some(r) = super::map::Region::find(regions, zone) else { return String::new() };
    let (px, py) = r.px(x, z);
    r.grid(px, py)
}

fn time_now(w: Option<&super::World>) -> super::thor_time::Now {
    let (local_hour, local_minute) = super::thor_time::local_hm();
    let Some(w) = w else {
        return super::thor_time::Now { vana: None, local_hour, local_minute, weather: 0 };
    };
    super::thor_time::Now { vana: w.clock.map(|_| super::vana_now(w)), local_hour, local_minute, weather: w.weather }
}

fn row_in(view: [f32; 4], cy: f32, h: f32, scroll: f32) -> bool {
    let y = view[1] + cy - scroll;
    y >= view[1] - 0.4 && y + h <= view[1] + view[3] + 0.4
}

/// The part of `rect` that lies inside the list. A row on the edge must not keep a hit outside it.
fn clip_row(list: [f32; 4], rect: [f32; 4]) -> Option<[f32; 4]> {
    let top = list[1];
    let bot = list[1] + list[3];
    let y0 = rect[1].max(top);
    let y1 = (rect[1] + rect[3]).min(bot);
    let h = y1 - y0;
    (h >= 1.0).then_some([rect[0], y0, rect[2], h])
}

fn loot_who_is(stored: &str, world: &str, name: &str) -> bool {
    let mut parts = stored.split('\n');
    parts.next() == Some(world) && parts.next() == Some(name) && parts.next().is_none()
}

/// Players in the entity list, and party members standing in this zone.
fn people_here(w: &super::World) -> Vec<String> {
    let me = super::monstrosity::my_name(w);
    let mut names = Vec::new();
    for e in w.entities.values() {
        if e.kind == super::net::EntityKind::Player {
            let n = e.name.trim();
            if !n.is_empty() && n != me {
                names.push(n.to_string());
            }
        }
    }
    for m in w.party.members() {
        if m.id != 0 && m.away == 0 && m.zone == w.pos_zone {
            let n = m.name.trim();
            if !n.is_empty() && n != me {
                names.push(n.to_string());
            }
        }
    }
    names.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    names.dedup();
    names
}

fn target_name(w: &super::World) -> Option<String> {
    let name = w.entities.get(&w.target?)?.name.trim();
    if name.is_empty() { None } else { Some(name.to_string()) }
}

fn disc(gu: &mut GameUi, c: [f32; 2], rad: f32, rgba: [f32; 4]) {
    if rad < 1.0 {
        return;
    }
    let n = 24;
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let p0 = [c[0] + a0.cos() * rad, c[1] + a0.sin() * rad];
        let p1 = [c[0] + a1.cos() * rad, c[1] + a1.sin() * rad];
        gu.quad([c, p0, p1, p1], [rgba; 4]);
    }
}

fn ring(gu: &mut GameUi, c: [f32; 2], rad: f32, width: f32, rgba: [f32; 4]) {
    if rad < 1.0 {
        return;
    }
    let n = 24;
    let inner = (rad - width).max(0.0);
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let o0 = [c[0] + a0.cos() * rad, c[1] + a0.sin() * rad];
        let o1 = [c[0] + a1.cos() * rad, c[1] + a1.sin() * rad];
        let i0 = [c[0] + a0.cos() * inner, c[1] + a0.sin() * inner];
        let i1 = [c[0] + a1.cos() * inner, c[1] + a1.sin() * inner];
        gu.quad([o0, o1, i1, i0], [rgba; 4]);
    }
}

fn dot_name<'a>(w: Option<&'a super::World>, d: &'a Dot) -> &'a str {
    if let Some(n) = d.nm {
        return n;
    }
    w.and_then(|world| world.entities.get(&d.id)).map(|e| e.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("")
}

fn draw_mark(gu: &mut GameUi, at: [f32; 2], kind: Mark, target: bool, nm: bool, tint: Option<[f32; 4]>) {
    let [x, y] = at;
    let k = if nm { 1.45 } else { 1.0 };
    let edge = [0.05, 0.04, 0.02, 0.95];
    if target {
        gu.rect(x - 7.0 * k, y - 7.0 * k, 14.0 * k, 14.0 * k, [0.75, 0.12, 0.1, 1.0]);
    }
    if nm {
        gu.rect(x - 6.2 * k, y - 6.2 * k, 12.4 * k, 12.4 * k, [0.95, 0.78, 0.2, 1.0]);
    }
    match kind {
        Mark::Party => diamond(gu, x, y, 5.0 * k, [0.35, 0.9, 1.0, 1.0], edge),
        Mark::Alliance => {
            diamond(gu, x, y, 4.6 * k, [0.45, 0.55, 1.0, 1.0], edge);
            diamond(gu, x, y, 2.0 * k, [0.95, 0.95, 0.95, 1.0], edge);
        }
        Mark::Pc => diamond(gu, x, y, 3.0 * k, [0.95, 0.95, 0.95, 1.0], edge),
        Mark::Npc => triangle(gu, x, y, 4.2 * k, [0.25, 0.82, 0.32, 1.0], edge),
        Mark::Mob => square(gu, x, y, 2.4 * k, tint.unwrap_or([0.93, 0.88, 0.4, 1.0]), edge),
        Mark::Ours => square(gu, x, y, 3.2 * k, tint.unwrap_or(super::thor_map::CLAIM_OURS), edge),
        Mark::Allied => {
            let blend = super::thor_map::claim_rgba(super::thor_map::ClaimTint::Alliance);
            square(gu, x, y, 3.2 * k, tint.unwrap_or(blend), edge)
        }
        Mark::Other => square(gu, x, y, 3.2 * k, tint.unwrap_or(super::thor_map::CLAIM_OTHER), edge),
        Mark::Aggro => triangle(gu, x, y, 5.0 * k, tint.unwrap_or([1.0, 0.52, 0.12, 1.0]), edge),
        Mark::Dead => square(gu, x, y, 1.6, [0.4, 0.4, 0.4, 1.0], edge),
    }
    // A claimed or calling monster keeps a small mark in the claim colour, so the kind colour does not hide it.
    let claim = match kind {
        Mark::Ours => Some(super::thor_map::CLAIM_OURS),
        Mark::Allied => Some(super::thor_map::claim_rgba(super::thor_map::ClaimTint::Alliance)),
        Mark::Other => Some(super::thor_map::CLAIM_OTHER),
        Mark::Aggro => Some([1.0, 0.52, 0.12, 1.0]),
        _ => None,
    };
    if tint.is_some()
        && let Some(c) = claim
    {
        gu.rect(x + 1.0, y - 7.0 * k, 5.0, 2.2, c);
    }
}

/// A Wide Scan NM away from the live entity range: a hollow gold ring at the scan's spot, dimmer than a live one.
fn draw_scan_mark(gu: &mut GameUi, at: [f32; 2]) {
    let [x, y] = at;
    let (s, b) = (6.2 * 1.45, 1.6);
    let gold = [0.95, 0.78, 0.2, 0.6];
    let dark = [0.05, 0.04, 0.02, 0.6];
    // Dark outline first so the ring reads on a bright map.
    gu.rect(x - s - 0.8, y - s - 0.8, (s + 0.8) * 2.0, b + 1.6, dark);
    gu.rect(x - s - 0.8, y + s - b - 0.8, (s + 0.8) * 2.0, b + 1.6, dark);
    gu.rect(x - s - 0.8, y - s - 0.8, b + 1.6, (s + 0.8) * 2.0, dark);
    gu.rect(x + s - b - 0.8, y - s - 0.8, b + 1.6, (s + 0.8) * 2.0, dark);
    gu.rect(x - s, y - s, s * 2.0, b, gold);
    gu.rect(x - s, y + s - b, s * 2.0, b, gold);
    gu.rect(x - s, y - s, b, s * 2.0, gold);
    gu.rect(x + s - b, y - s, b, s * 2.0, gold);
}

/// 1 px dark-red edge on an NM chip. The dot colours are unchanged.
const NM_EDGE: [f32; 4] = [0.42, 0.06, 0.06, 1.0];

/// A short line on the map: an opaque parchment chip, then alpha-blended ink, so it reads on water and on walls.
fn map_chip(gu: &mut GameUi, text: &str, x: f32, y: f32, ink: [u8; 4]) {
    label_chip(gu, text, x, y, ink, super::thor_map::paper(1.0), false);
}

/// An NM name: pale gold, a dark-red edge, then the ink. A swatch-2 kind stays on plain parchment.
fn nm_chip(gu: &mut GameUi, text: &str, x: f32, y: f32, scan: bool) {
    label_chip(gu, text, x, y, nm_ink(scan), super::thor_map::nm_paper(), true);
}

fn label_chip(gu: &mut GameUi, text: &str, x: f32, y: f32, ink: [u8; 4], fill: [f32; 4], nm_edge: bool) {
    if text.is_empty() {
        return;
    }
    let tw = gu.text_width(text);
    let h = super::thor_map::CHIP_H;
    if nm_edge {
        gu.rect(x - 2.0, y - 2.0, tw + 4.0, h + 2.0, NM_EDGE);
    }
    gu.rect(x - 1.0, y - 1.0, tw + 2.0, h, fill);
    gu.companion_text_ink(text, x, y, 0, ink);
}

/// NM label ink: the strong red for a live NM, the quieter red for a Wide Scan position.
fn nm_ink(scan: bool) -> [u8; 4] {
    if scan { super::thor_map::NM_SCAN_INK } else { super::thor_map::NM_INK }
}

fn square(gu: &mut GameUi, x: f32, y: f32, s: f32, rgba: [f32; 4], edge: [f32; 4]) {
    gu.rect(x - s - 0.8, y - s - 0.8, (s + 0.8) * 2.0, (s + 0.8) * 2.0, edge);
    gu.rect(x - s, y - s, s * 2.0, s * 2.0, rgba);
}

fn diamond(gu: &mut GameUi, x: f32, y: f32, s: f32, rgba: [f32; 4], edge: [f32; 4]) {
    let mut d = |s: f32, c: [f32; 4]| gu.quad([[x, y - s], [x + s, y], [x - s, y], [x, y + s]], [c; 4]);
    d(s + 0.9, edge);
    d(s, rgba);
}

fn triangle(gu: &mut GameUi, x: f32, y: f32, s: f32, rgba: [f32; 4], edge: [f32; 4]) {
    let mut tri = |s: f32, c: [f32; 4]| {
        gu.quad([[x, y - s], [x + s, y + s * 0.75], [x - s, y + s * 0.75], [x - s, y + s * 0.75]], [c; 4]);
    };
    tri(s + 0.9, edge);
    tri(s, rgba);
}

fn worn(w: &super::World, slot: usize) -> Option<u16> {
    let (c, i) = w.inv.equip.get(slot).copied().flatten()?;
    let (id, _) = w.inv.slots.get(&(c, i)).copied()?;
    (id != 0).then_some(id)
}

fn used_of(inv: &super::items::Inventory, c: u8) -> usize {
    inv.slots.range((c, 0)..=(c, 255)).filter(|&(&(cc, i), &(id, _))| id != 0 && !(cc == 0 && i == 0)).count()
}

fn cross_status(w: Option<&super::World>, m: &Model) -> &'static str {
    if w.is_none() {
        return "The crossbar is here once you are in the world.";
    }
    if let Some(bad) = m.cross_bad {
        return bad;
    }
    let job_known = w.is_some_and(|world| {
        world.stats.as_ref().and_then(|s| super::thor_cross::job_pair(s.main.0, s.sub.0)).is_some()
    });
    if !job_known {
        return "Waiting for your job.";
    }
    if !m.cross_installed {
        return "Hotbars is not installed.";
    }
    if !m.cross_fork {
        return "The game-screen setting needs this build's Hotbars.";
    }
    if !m.cross_loaded || !m.cross_on {
        return "Hotbars is turned off.";
    }
    if !m.cross_pad {
        return "Hotbars is on the keyboard bars.";
    }
    super::thor_cross::HOLD
}

fn cross_recasting(slots: &[super::thor_cross::Slot], w: &super::World) -> bool {
    let now = std::time::Instant::now();
    slots.iter().any(|slot| {
        if let Some(id) = slot.face.spell {
            return w.spell_recast.get(&id).is_some_and(|end| *end > now);
        }
        if let Some(timer) = slot.face.timer.filter(|t| *t != 900) {
            return w.ability_recast.get(&timer).is_some_and(|end| *end > now);
        }
        false
    })
}

fn cross_dim(face: &super::thor_cross::Face, w: &super::World) -> super::thor_cross::Dim {
    let now = std::time::Instant::now();
    let left = if let Some(id) = face.spell {
        w.spell_recast.get(&id).map(|end| end.saturating_duration_since(now).as_secs_f32()).unwrap_or(0.0)
    } else if let Some(timer) = face.timer.filter(|t| *t != 900) {
        w.ability_recast.get(&timer).map(|end| end.saturating_duration_since(now).as_secs_f32()).unwrap_or(0.0)
    } else {
        0.0
    };
    let (mp, tp) = w.vitals.map(|(_, mp, tp, _, _)| (mp, tp)).unwrap_or((0, 0));
    super::thor_cross::dim(left, face.mp, mp, face.tp_need, tp, face_can(face, w))
}

fn face_can(face: &super::thor_cross::Face, w: &super::World) -> bool {
    if let Some(id) = face.spell {
        let (main, sub) = w.stats.as_ref().map(|s| (s.main, s.sub)).unwrap_or(((0, 0), (0, 0)));
        if w.actions.as_ref().is_some_and(|a| !a.can_cast(id, main, sub, 0)) {
            return false;
        }
        if w.spells_known.is_empty() {
            return true;
        }
        return known_bit(&w.spells_known, id);
    }
    if face.pet {
        return w.my_pet != 0;
    }
    if face.ability.is_some() {
        // A job ability the player cannot use is still drawn. Weapon skills dim on TP, pet commands on the pet.
        return true;
    }
    true
}

fn known_bit(bits: &[u8], id: u16) -> bool {
    bits.get(id as usize / 8).is_some_and(|b| b & (1 << (id % 8)) != 0)
}

fn spell_index(w: &super::World) -> std::collections::HashMap<String, (u16, u32)> {
    use crate::dat::names::NameSource;
    let mut out = std::collections::HashMap::new();
    let (Some(actions), Some(names)) = (w.actions.as_ref(), w.names.as_ref()) else { return out };
    for spell in &actions.spells {
        if spell.id == 0 {
            continue;
        }
        let Some(name) = names.spell(spell.id as u32) else { continue };
        if name.is_empty() {
            continue;
        }
        out.entry(name.to_ascii_lowercase()).or_insert((spell.id, spell.mp as u32));
    }
    out
}

fn ability_index(
    w: &super::World,
) -> (
    std::collections::HashMap<String, super::thor_cross::AbilFacts>,
    std::collections::HashMap<String, super::thor_cross::AbilFacts>,
    std::collections::HashMap<String, super::thor_cross::AbilFacts>,
) {
    use crate::dat::names::NameSource;
    let mut ws = std::collections::HashMap::new();
    let mut ja = std::collections::HashMap::new();
    let mut pet = std::collections::HashMap::new();
    let (Some(actions), Some(names)) = (w.actions.as_ref(), w.names.as_ref()) else { return (ws, ja, pet) };
    for ability in &actions.abilities {
        if ability.id == 0 {
            continue;
        }
        let Some(name) = names.ability(ability.id as u32) else { continue };
        if name.is_empty() {
            continue;
        }
        let facts = super::thor_cross::AbilFacts {
            id: ability.id,
            timer: if ability.id < 0x200 { None } else { (ability.timer != 900).then_some(ability.timer) },
            weaponskill: ability.id < 0x200,
            pet: ability.id >= 0x400,
        };
        let map = if ability.id < 0x200 {
            &mut ws
        } else if ability.id >= 0x400 {
            &mut pet
        } else {
            &mut ja
        };
        map.entry(name.to_ascii_lowercase()).or_insert(facts);
    }
    (ws, ja, pet)
}

fn item_named(w: &super::World, name: &str) -> Option<u16> {
    for (&(container, index), &(id, _)) in &w.inv.slots {
        if container != 0 || index == 0 || id == 0 {
            continue;
        }
        if item_name(w, id).eq_ignore_ascii_case(name) {
            return Some(id);
        }
    }
    None
}

fn push_pick(out: &mut Vec<CrossPick>, name: String, put: super::thor_cross::Put, face: super::thor_cross::Face) {
    if out.len() >= 400 || name.is_empty() {
        return;
    }
    out.push(CrossPick { name, put, spell: face.spell, ability: face.ability, item: face.item });
}

fn fill_spells(out: &mut Vec<CrossPick>, w: &super::World, note: &mut &'static str) {
    use crate::dat::names::NameSource;
    if w.spells_known.is_empty() {
        *note = "Spells are not in yet.";
        return;
    }
    let (Some(actions), Some(names)) = (w.actions.as_ref(), w.names.as_ref()) else {
        *note = "Spells are not in yet.";
        return;
    };
    let mut rows = Vec::new();
    for spell in &actions.spells {
        if spell.id == 0 || (spell.kind != 8 && spell.levels.iter().all(|lv| *lv < 0)) {
            continue;
        }
        if !known_bit(&w.spells_known, spell.id) {
            continue;
        }
        let Some(name) = names.spell(spell.id as u32).filter(|n| !n.is_empty()) else { continue };
        let line = super::thor_cross::action_line("ma", &name, super::thor_cross::aim(spell.targets));
        rows.push((name.to_ascii_lowercase(), name, line, spell.id, spell.mp as u32));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, name, line, id, mp) in rows {
        push_pick(
            out,
            name.clone(),
            super::thor_cross::Put::Macro { name, lines: vec![line] },
            super::thor_cross::Face { spell: Some(id), mp, ..super::thor_cross::Face::default() },
        );
    }
}

fn fill_abilities(out: &mut Vec<CrossPick>, w: &super::World, note: &mut &'static str) {
    use crate::dat::names::NameSource;
    if w.commands_known.is_empty() {
        *note = "Job abilities are not in yet.";
        return;
    }
    let (Some(actions), Some(names)) = (w.actions.as_ref(), w.names.as_ref()) else {
        *note = "Job abilities are not in yet.";
        return;
    };
    let mut rows = Vec::new();
    for ability in &actions.abilities {
        if !(0x200..0x400).contains(&ability.id) {
            continue;
        }
        let bit = ability.id.wrapping_sub(0x200) as usize;
        if !w.commands_known.get(64 + bit / 8).is_some_and(|b| b & (1 << (bit % 8)) != 0) {
            continue;
        }
        let Some(name) = names.ability(ability.id as u32).filter(|n| !n.is_empty()) else { continue };
        let line = super::thor_cross::action_line("ja", &name, super::thor_cross::aim(ability.targets));
        rows.push((name.to_ascii_lowercase(), name, line, ability.id));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, name, line, id) in rows {
        push_pick(
            out,
            name.clone(),
            super::thor_cross::Put::Macro { name, lines: vec![line] },
            super::thor_cross::Face { ability: Some(id), ..super::thor_cross::Face::default() },
        );
    }
}

fn fill_weapons(out: &mut Vec<CrossPick>, w: &super::World, note: &mut &'static str) {
    use crate::dat::names::NameSource;
    let (Some(actions), Some(names)) = (w.actions.as_ref(), w.names.as_ref()) else {
        *note = "Weapon skills are not in yet.";
        return;
    };
    let mut rows = Vec::new();
    for ability in &actions.abilities {
        if ability.id == 0 || ability.id >= 0x200 {
            continue;
        }
        let Some(name) = names.ability(ability.id as u32).filter(|n| !n.is_empty()) else { continue };
        let line = super::thor_cross::action_line("ws", &name, "t");
        rows.push((name.to_ascii_lowercase(), name, line, ability.id));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, name, line, id) in rows {
        push_pick(
            out,
            name.clone(),
            super::thor_cross::Put::Macro { name, lines: vec![line] },
            super::thor_cross::Face { ability: Some(id), tp_need: 1000, ..super::thor_cross::Face::default() },
        );
    }
}

fn fill_items(out: &mut Vec<CrossPick>, w: &super::World) {
    let mut seen = std::collections::BTreeSet::new();
    let mut rows = Vec::new();
    for (&(container, index), &(id, _)) in &w.inv.slots {
        if container != 0 || index == 0 || id == 0 || !seen.insert(id) {
            continue;
        }
        let name = item_name(w, id);
        if name.is_empty() {
            continue;
        }
        let line = super::thor_cross::action_line("item", &name, "me");
        rows.push((name.to_ascii_lowercase(), name, line, id));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, name, line, id) in rows {
        push_pick(
            out,
            name.clone(),
            super::thor_cross::Put::Macro { name, lines: vec![line] },
            super::thor_cross::Face { item: Some(id), ..super::thor_cross::Face::default() },
        );
    }
}

fn fill_macros(out: &mut Vec<CrossPick>, w: &super::World) {
    let Some(book) = w.macros.as_ref() else { return };
    for macro_ in &book.recs {
        if macro_.is_empty() {
            continue;
        }
        let lines: Vec<String> =
            (0..6).map(|k| crate::dat::font::decode_sjis(macro_.line(k))).filter(|s| !s.is_empty()).take(6).collect();
        if lines.is_empty() {
            continue;
        }
        let title = macro_.title();
        let name = if title.trim().is_empty() { lines[0].clone() } else { title };
        push_pick(out, name.clone(), super::thor_cross::Put::Macro { name, lines }, super::thor_cross::Face::default());
    }
}

/// Oldest waiting item, and how many, without copying each slot's lotter name.
fn card_snap(world: &super::World) -> (Option<PoolPick>, u16) {
    let mut best: Option<PoolPick> = None;
    let mut best_key: Option<(u32, u8)> = None;
    let mut n = 0u16;
    for (i, s) in world.treasure.iter().enumerate() {
        if !super::thor_loot::slot_waiting(s.state, s.item, s.acted, s.own_lot) {
            continue;
        }
        n = n.saturating_add(1);
        let index = i as u8;
        let key = (s.start, index);
        if best_key.is_none_or(|k| key < k) {
            best_key = Some(key);
            best = Some(PoolPick { slot: index, item: s.item, start: s.start });
        }
    }
    (best, n)
}

/// Show bit, then the waiting count in the free bits under the slot, then the painted item.
fn card_bits(show: bool, pick: Option<PoolPick>, waiting: u16) -> u64 {
    if !show {
        return 0;
    }
    let Some(p) = pick else { return 1 };
    1 | (u64::from(waiting) & 0x7f) << 1 | u64::from(p.slot) << 8 | u64::from(p.item) << 16 | u64::from(p.start) << 32
}

fn pool_slots(world: &super::World) -> Vec<super::thor_loot::PoolSlot> {
    world.treasure.iter().enumerate().map(|(i, s)| super::thor_loot::PoolSlot::from_slot(i as u8, s)).collect()
}

fn item_name(w: &super::World, id: u16) -> String {
    w.item_info.as_ref().and_then(|c| c.item(id)).map(|it| it.name.clone()).unwrap_or_else(|| format!("{id}"))
}

fn frac(cur: &str, max: &str) -> f32 {
    let c: f32 = cur.chars().filter(|ch| ch.is_ascii_digit()).collect::<String>().parse().unwrap_or(0.0);
    let m: f32 = max.chars().filter(|ch| ch.is_ascii_digit()).collect::<String>().parse().unwrap_or(0.0);
    if m <= 0.0 { 0.0 } else { (c / m).clamp(0.0, 1.0) }
}

fn tail(gu: &GameUi, s: &str, max_w: f32) -> String {
    if gu.text_width(s) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    for i in 0..chars.len() {
        let t: String = chars[i..].iter().collect();
        if gu.text_width(&t) <= max_w {
            return t;
        }
    }
    String::new()
}

fn caret_on() -> bool {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_millis() / 500) % 2 == 0)
        .unwrap_or(true)
}

/// The Items tab Sort for container `c`, from the game's state: an event runs, the moogle-only bags away from the
/// storage view at the moogle, a sort of this bag still inside the 0x03A spacing (from its real release) or waiting on
/// it, any 0x03A still held by the net gate, an empty bag.
pub(super) fn pack_gate(w: &super::World, c: u8) -> thor_logic::SortGate {
    let in_event = super::event::active(w);
    let at_moogle = matches!(&w.win, Some(super::items::Win::Items { store: Some(b), .. }) if b.at_moogle);
    // sort_sent is when each 0x03A was queued; the net gate may hold it a while (one a second over all containers).
    let ages: Vec<Option<f32>> = w.sort_sent.iter().map(|t| t.map(|t| t.elapsed().as_secs_f32())).collect();
    // Any sort still waiting (sort_due, any container) or held counts: it takes the gate's next second.
    let pending =
        c < 32 && (w.sort_due.0 != 0 || thor_logic::sort_pending(c, &ages, super::items::SORT_SPACING.as_secs_f32()));
    thor_logic::sort_gate(c, used_of(&w.inv, c), in_event, pending, at_moogle)
}

fn dot_shown(kind: Mark, nm: bool, filters: u8) -> bool {
    // An NM follows the NM filter alone: NM on shows it even with Mob off, NM off hides it.
    if nm {
        return filters & 8 != 0;
    }
    let bit = match kind {
        Mark::Party | Mark::Alliance | Mark::Pc => 1,
        Mark::Npc => 2,
        Mark::Mob | Mark::Ours | Mark::Allied | Mark::Other | Mark::Aggro | Mark::Dead => 4,
    };
    filters & bit != 0
}

/// Small retail frame on the game screen while the pad is on the companion.
pub fn companion_badge(gu: &mut GameUi) {
    let w = gu.text_width("Companion") + 16.0;
    gu.frame(6.0, 6.0, w.max(24.0), 22.0);
    gu.text("Companion", 14.0, 8.0, 0, WHITE);
}

fn path_len(path: &[[f32; 2]]) -> f32 {
    path.windows(2)
        .map(|w| {
            let dx = w[1][0] - w[0][0];
            let dy = w[1][1] - w[0][1];
            dx.hypot(dy)
        })
        .sum()
}

fn is_chip_button(kind: Kind) -> bool {
    matches!(kind, Kind::ChipEdit | Kind::ChipPinToggle | Kind::ChipDismiss | Kind::ChipUndoPin)
}

fn chip_button_label(kind: Kind, from_pin: bool) -> &'static str {
    match kind {
        Kind::ChipEdit => "Edit",
        Kind::ChipPinToggle if from_pin => "Unpin",
        Kind::ChipPinToggle => "Pin",
        Kind::ChipDismiss => "Cancel",
        Kind::ChipUndoPin => "Undo",
        _ => "",
    }
}

const NAV_INK: [f32; 4] = [0.86, 0.80, 0.62, 1.0];

fn inset_rect(r: [f32; 4], inset: f32) -> [f32; 4] {
    [r[0] + inset, r[1] + inset, (r[2] - inset * 2.0).max(1.0), (r[3] - inset * 2.0).max(1.0)]
}

/// A pill from a centre bar and a few cap slices. No heap, and no rounded-rect primitive.
fn paint_pill(gu: &mut GameUi, r: [f32; 4], rgba: [f32; 4]) {
    if r[2] < 1.0 || r[3] < 1.0 {
        return;
    }
    let rad = (r[3] * 0.5).min(r[2] * 0.5);
    let body = (r[2] - rad * 2.0).max(0.0);
    if body > 0.0 {
        gu.rect(r[0] + rad, r[1], body, r[3], rgba);
    }
    let n = 5.0;
    let mut i = 0.0;
    while i < n {
        let y0 = r[3] * (i / n);
        let y1 = r[3] * ((i + 1.0) / n);
        let mid = (i + 0.5) / n;
        let dy = (mid - 0.5).abs() * 2.0;
        let inside = (1.0 - dy * dy).max(0.0).sqrt();
        let inset = rad * (1.0 - inside);
        let w = (rad - inset).max(0.4);
        let h = (y1 - y0).max(0.4);
        gu.rect(r[0] + inset, r[1] + y0, w, h, rgba);
        gu.rect(r[0] + r[2] - rad, r[1] + y0, w, h, rgba);
        i += 1.0;
    }
}

const NAVY: [f32; 4] = [22.0 / 255.0, 26.0 / 255.0, 44.0 / 255.0, 0.92];
const GOLD: [f32; 4] = [0.78, 0.66, 0.38, 1.0];
/// Near-opaque blue under the menu frame. 0.93 sits in the 90-95% the popups use.
const WINDOW_TOP: [f32; 4] = [0.11, 0.18, 0.36, 0.93];
const WINDOW_BOTTOM: [f32; 4] = [0.04, 0.07, 0.16, 0.93];
/// Dim over the page behind a popup.
const POPUP_SCRIM: [f32; 4] = [0.0, 0.0, 0.0, 0.40];

fn paint_chat_badge(gu: &mut GameUi, label: [f32; 4], text: &str) {
    let d = 14.0_f32.min(label[3] * 0.62).max(10.0);
    let cx = (label[0] + label[2] - d * 0.45).min(label[0] + label[2] - 1.0);
    let cy = label[1] + d * 0.42;
    disc(gu, [cx, cy], d * 0.5, [0.72, 0.22, 0.18, 1.0]);
    let scale = if text.len() > 2 { 0.55 } else { 0.65 };
    gu.companion_text_scaled(text, cx, cy - 7.0 * scale, 1, WHITE, scale);
}

fn paint_nav_shell(gu: &mut GameUi, r: [f32; 4]) {
    paint_pill(gu, [r[0] + 1.5, r[1] + 3.0, r[2], r[3]], [0.0, 0.0, 0.0, 0.35]);
    paint_pill(gu, r, NAVY);
    paint_pill_rim(gu, r, GOLD, 1.5);
}

/// About 40% black over the page, so a popup stands off what is behind it.
fn draw_popup_scrim(gu: &mut GameUi, w: f32, h: f32) {
    gu.rect(0.0, 0.0, w.max(1.0), h.max(1.0), POPUP_SCRIM);
}

/// The game's menu window: a darker near-opaque fill, then the style library's bevelled frame
/// (`GameUi::plain_frame`, the same frame the page already uses). The fill is drawn first so the
/// frame texture's own translucency cannot show the page through the card.
fn draw_ffxi_window(gu: &mut GameUi, r: [f32; 4]) {
    if r[2] < 1.0 || r[3] < 1.0 {
        return;
    }
    let (x, y, w, h) = (r[0], r[1], r[2], r[3]);
    gu.quad([[x, y], [x + w, y], [x, y + h], [x + w, y + h]], [WINDOW_TOP, WINDOW_TOP, WINDOW_BOTTOM, WINDOW_BOTTOM]);
    gu.plain_frame(x, y, w, h);
}

fn paint_pill_rim(gu: &mut GameUi, r: [f32; 4], rgba: [f32; 4], t: f32) {
    if r[2] < 1.0 || r[3] < 1.0 {
        return;
    }
    let rad = (r[3] * 0.5).min(r[2] * 0.5);
    let body = (r[2] - rad * 2.0).max(0.0);
    if body > 0.0 {
        gu.rect(r[0] + rad, r[1], body, t, rgba);
        gu.rect(r[0] + rad, r[1] + r[3] - t, body, t, rgba);
    }
    let n = 5.0;
    let mut i = 0.0;
    while i < n {
        let y0 = r[3] * (i / n);
        let mid = (i + 0.5) / n;
        let dy = (mid - 0.5).abs() * 2.0;
        let inside = (1.0 - dy * dy).max(0.0).sqrt();
        let inset = rad * (1.0 - inside);
        let h = (r[3] / n).max(0.4);
        gu.rect(r[0] + inset, r[1] + y0, t, h, rgba);
        gu.rect(r[0] + r[2] - inset - t, r[1] + y0, t, h, rgba);
        i += 1.0;
    }
}

fn thick_seg(gu: &mut GameUi, a: [f32; 2], b: [f32; 2], rgba: [f32; 4], wide: f32) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = dx.hypot(dy).max(0.001);
    let nx = -dy / len * (wide * 0.5);
    let ny = dx / len * (wide * 0.5);
    let side = |p: [f32; 2], s: f32| [p[0] + s * nx, p[1] + s * ny];
    gu.quad([side(a, 1.0), side(a, -1.0), side(b, 1.0), side(b, -1.0)], [rgba, rgba, rgba, rgba]);
}

fn paint_menu_mark(gu: &mut GameUi, r: [f32; 4]) {
    let x = r[0] + r[3] * 0.28;
    let w = r[3] * 0.34;
    let h = (r[3] * 0.06).max(1.5);
    let cy = r[1] + r[3] * 0.5;
    let gap = r[3] * 0.16;
    gu.rect(x, cy - gap - h, w, h, NAV_INK);
    gu.rect(x, cy - h * 0.5, w, h, NAV_INK);
    gu.rect(x, cy + gap, w, h, NAV_INK);
}

/// A small gear on the tools plate, in the same ink as the bar's own marks.
fn paint_gear(gu: &mut GameUi, r: [f32; 4]) {
    let cx = r[0] + r[2] * 0.5;
    let cy = r[1] + r[3] * 0.5;
    let s = (r[3].min(r[2]) * 0.16).max(2.0);
    let hole = [0.10, 0.12, 0.18, 1.0];
    gu.rect(cx - s * 0.85, cy - s * 0.85, s * 1.7, s * 1.7, NAV_INK);
    gu.rect(cx - s * 0.32, cy - s * 0.32, s * 0.64, s * 0.64, hole);
    let tw = s * 0.46;
    let th = s * 0.85;
    let reach = s * 1.35;
    gu.rect(cx - tw * 0.5, cy - reach - th * 0.15, tw, th, NAV_INK);
    gu.rect(cx - tw * 0.5, cy + reach - th * 0.85, tw, th, NAV_INK);
    gu.rect(cx - reach - th * 0.15, cy - tw * 0.5, th, tw, NAV_INK);
    gu.rect(cx + reach - th * 0.85, cy - tw * 0.5, th, tw, NAV_INK);
}

fn paint_grid(gu: &mut GameUi, r: [f32; 4]) {
    let s = (r[3] * 0.16).max(2.0);
    let gap = s * 0.45;
    let cx = r[0] + r[2] * 0.5;
    let cy = r[1] + r[3] * 0.5;
    for row in 0..2 {
        for col in 0..2 {
            let x = cx - s - gap * 0.5 + col as f32 * (s + gap);
            let y = cy - s - gap * 0.5 + row as f32 * (s + gap);
            gu.rect(x, y, s, s, NAV_INK);
        }
    }
}

fn paint_chevron(gu: &mut GameUi, r: [f32; 4]) {
    let cx = r[0] + r[2] * 0.5;
    let cy = r[1] + r[3] * 0.5;
    let w = (r[3] * 0.18).max(5.0);
    let h = w * 0.5;
    let left = [cx - w, cy - h * 0.4];
    let mid = [cx, cy + h * 0.55];
    let right = [cx + w, cy - h * 0.4];
    thick_seg(gu, left, mid, NAV_INK, 2.0);
    thick_seg(gu, right, mid, NAV_INK, 2.0);
}

fn paint_x(gu: &mut GameUi, r: [f32; 4]) {
    let m = r[3] * 0.28;
    let a = [r[0] + m, r[1] + m];
    let b = [r[0] + r[2] - m, r[1] + r[3] - m];
    let c = [r[0] + r[2] - m, r[1] + m];
    let d = [r[0] + m, r[1] + r[3] - m];
    thick_seg(gu, a, b, NAV_INK, 2.0);
    thick_seg(gu, c, d, NAV_INK, 2.0);
}

/// The zoom factor: dark text on a light chip. Not a button.
fn light_chip(gu: &mut GameUi, r: [f32; 4], label: &str) {
    paint_pill(gu, r, [0.93, 0.91, 0.84, 0.94]);
    let y = r[1] + (r[3] - 16.0) * 0.5;
    gu.companion_text_ink(label, r[0] + r[2] * 0.5, y, 1, super::thor_map::MAP_INK);
}

fn in_rect(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}

/// A menu row in content coordinates, shifted by the list's scroll.
fn menu_shown(row: [f32; 4], scroll: f32) -> [f32; 4] {
    [row[0], row[1] - scroll, row[2], row[3]]
}

/// The part of a scrolled row that lies inside the clip. None when the row is off the list.
fn menu_hit(list: [f32; 4], row: [f32; 4]) -> Option<[f32; 4]> {
    let x0 = row[0].max(list[0]);
    let y0 = row[1].max(list[1]);
    let x1 = (row[0] + row[2]).min(list[0] + list[2]);
    let y1 = (row[1] + row[3]).min(list[1] + list[3]);
    (x1 - x0 > 0.5 && y1 - y0 > 0.5).then_some([x0, y0, x1 - x0, y1 - y0])
}

fn wid_bits(id: super::thor_focus::Wid) -> u64 {
    use super::thor_focus::Wid;
    match id {
        Wid::Tab(t) => t as u64,
        Wid::Menu => 1 << 16,
        Wid::NavMore => 59 << 16,
        Wid::NavShrink => 60 << 16,
        Wid::NavClose => 61 << 16,
        Wid::Zoom(i) => 2 << 16 | i as u64,
        Wid::Filter(i) => 3 << 16 | i as u64,
        Wid::AutoScan => 32 << 16,
        Wid::MapNames => 33 << 16,
        Wid::MapPins => 46 << 16,
        Wid::MapDraw => 47 << 16,
        Wid::MapClear => 48 << 16,
        Wid::MapTools => 66 << 16,
        Wid::MapToolsClose => 67 << 16,
        Wid::Map => 4 << 16,
        Wid::Gear(s) => 5 << 16 | s as u64,
        Wid::Status => 6 << 16,
        // 71, not 69: Warp, row Lot/Pass, Bestiary rows and emotes each took 69 on their own branch.
        Wid::Levels => 71 << 16,
        Wid::Bag(i) => 7 << 16 | i as u64,
        Wid::Sort => 8 << 16,
        Wid::Pack => 31 << 16,
        Wid::Item(i) => 9 << 16 | i as u64,
        Wid::List => 10 << 16,
        Wid::Party(i) => 11 << 16 | i as u64,
        Wid::Channel(i) => 12 << 16 | i as u64,
        Wid::Key(i) => 13 << 16 | i as u64,
        Wid::Chip(i) => 14 << 16 | i as u64,
        Wid::Search => 15 << 16,
        Wid::Wiki(i) => 16 << 16 | i as u64,
        Wid::Quest(i) => 17 << 16 | i as u64,
        Wid::Web => 18 << 16,
        Wid::Close => 24 << 16,
        Wid::Page(i) => 25 << 16 | i as u64,
        Wid::Swipe(i) => 26 << 16 | i as u64,
        Wid::ChatTab(i) => 27 << 16 | i as u64,
        Wid::ChatLine(i) => 28 << 16 | i as u64,
        Wid::ChatReply => 29 << 16,
        Wid::ChatJump => 30 << 16,
        Wid::Emote(i) => 69 << 16 | i as u64,
        Wid::EmoteMotion => 70 << 16,
        Wid::Gm(i) => 36 << 16 | i as u64,
        Wid::Camp(i) => 37 << 16 | i as u64,
        Wid::Spot(i, a) => 38 << 16 | (i as u64) << 8 | a as u64,
        Wid::Pick(i) => 39 << 16 | i as u64,
        Wid::Prompt(i) => 40 << 16 | i as u64,
        Wid::PromptBack => 41 << 16,
        Wid::GmRow(i) => 42 << 16 | i as u64,
        Wid::GmZone => 43 << 16,
        Wid::GmBack => 44 << 16,
        Wid::GmFallback => 45 << 16,
        Wid::Guide(id, sub) => 49u64 << 32 | (id as u64) << 8 | sub as u64,
        // 72, not 69: that tag is the emote row. A group chip must not hash as an emote.
        Wid::Warp(i) => 72 << 16 | i as u64,
        Wid::Prog(i) => 50 << 16 | i as u64,
        Wid::Time(i) => 64 << 16 | i as u64,
        Wid::QuestStep(id, sub) => 51u64 << 32 | (id as u64) << 8 | sub as u64,
        Wid::Pool(i) => 52 << 16 | i as u64,
        Wid::Loot(i) => 53 << 16 | i as u64,
        Wid::Bubble(i) => 68 << 16 | i as u64,
        // 73, not 69: a row Lot must not hash as an emote or a warp chip.
        Wid::RowBubble(slot, which) => 73 << 16 | (slot as u64) << 8 | which as u64,
        Wid::Rule(i) => 54 << 16 | i as u64,
        Wid::LootRules => 62 << 16,
        Wid::RulesBack => 63 << 16,
        Wid::Beast(i) => 55 << 16 | i as u64,
        // 74, not 69: a bestiary row must not hash as an emote, a warp chip, or a row Lot.
        Wid::BeastRow(i) => 74 << 16 | i as u64,
        Wid::Cross(i) => 56 << 16 | i as u64,
        Wid::CrossBar(i) => 57 << 16 | i as u64,
        Wid::CrossRow(i) => 58u64 << 16 | i as u64,
        Wid::JobChip(i) => 75u64 << 16 | i as u64,
        Wid::JobRow(i) => 76u64 << 16 | i as u64,
    }
}

/// Where the pad goes after a row Lot or Pass leaves the screen. The row's body, if it is still
/// drawn; otherwise the next higher slot's Lot. When this was the last row, the first Lot still
/// drawn.
fn next_row_focus(gone: super::thor_focus::Wid, ws: &[super::thor_focus::Widget]) -> Option<super::thor_focus::Wid> {
    use super::thor_focus::Wid;
    let Wid::RowBubble(slot, _) = gone else { return None };
    if ws.iter().any(|w| w.id == Wid::Pool(slot)) {
        return Some(Wid::Pool(slot));
    }
    let mut first = None;
    let mut next_slot = None;
    for w in ws {
        let Wid::RowBubble(s, 0) = w.id else { continue };
        if first.is_none() {
            first = Some(w.id);
        }
        if s > slot && next_slot.is_none_or(|n| s < n) {
            next_slot = Some(s);
        }
    }
    next_slot.map(|s| Wid::RowBubble(s, 0)).or(first)
}

fn kind_of(id: super::thor_focus::Wid, pins: usize) -> Option<Kind> {
    use super::thor_focus::Wid;
    Some(match id {
        Wid::Tab(t) => Kind::Tab(t),
        Wid::Menu => Kind::Menu,
        Wid::NavMore => Kind::NavMore,
        Wid::NavShrink => Kind::NavShrink,
        Wid::NavClose => Kind::SheetClose,
        Wid::Zoom(i) => Kind::Zoom(if i == 0 { -1 } else { 1 }),
        Wid::Filter(i) => Kind::Filter(i),
        Wid::AutoScan => Kind::AutoScan,
        Wid::MapNames => Kind::MapNames,
        Wid::MapPins => Kind::MapPins,
        Wid::MapDraw => Kind::MapDraw,
        Wid::MapClear => Kind::MapClear,
        Wid::MapTools => Kind::MapTools,
        Wid::MapToolsClose => Kind::MapToolsClose,
        Wid::Gear(s) => Kind::Gear(s),
        Wid::Sort => Kind::Sort,
        Wid::Pack => Kind::Pack,
        Wid::Channel(c) => Kind::Channel(c),
        Wid::Chip(i) => {
            if (i as usize) < pins {
                Kind::Pin(i)
            } else {
                Kind::Recent(i.saturating_sub(pins as u8))
            }
        }
        Wid::Search => Kind::Search,
        Wid::Wiki(0) => Kind::WikiBack,
        Wid::Wiki(1) => Kind::WikiFwd,
        Wid::Wiki(2) => Kind::WikiHome,
        Wid::Wiki(_) => Kind::WikiGo,
        Wid::Quest(i) => Kind::Quest(i),
        Wid::Status => Kind::Status,
        Wid::Levels => Kind::Levels,
        Wid::List => Kind::List,
        Wid::Party(_) => Kind::List,
        Wid::Swipe(i) => Kind::Swipe(i),
        Wid::Gm(i) => Kind::Gm(i),
        Wid::Camp(i) => Kind::Camp(i),
        Wid::Spot(i, a) => Kind::Spot(i, a),
        Wid::Pick(i) => Kind::Pick(i),
        Wid::Close => Kind::Close,
        Wid::Page(i) => Kind::Page(if i == 0 { -1 } else { 1 }),
        Wid::ChatTab(t) => Kind::ChatTab(t),
        Wid::ChatLine(i) => Kind::ChatLine(i),
        Wid::ChatReply => Kind::ChatReply,
        Wid::ChatJump => Kind::ChatJump,
        Wid::Emote(i) => Kind::Emote(i),
        Wid::EmoteMotion => Kind::EmoteMotion,
        Wid::Prompt(i) => Kind::MenuPick(i),
        Wid::PromptBack => Kind::MenuBack,
        Wid::GmRow(i) => Kind::GmRow(i),
        Wid::GmZone => Kind::GmZone,
        Wid::GmBack => Kind::GmBack,
        Wid::GmFallback => Kind::GmFallback,
        Wid::Guide(id, 0) => Kind::GuideStar(id),
        Wid::Guide(id, _) => Kind::GuideGo(id),
        Wid::Warp(i) => Kind::WarpGroup(i),
        Wid::Time(i) => Kind::TimeGroup(i),
        // 0..7 are section slots. 0 was Guides and 5 was Maps; pressing either opens Warps. 8 and 9 stay the filters.
        Wid::Prog(i) if i < 8 => Kind::ListSec(i),
        Wid::Prog(8) => Kind::ListShow(0),
        Wid::Prog(9) => Kind::ListShow(1),
        Wid::Prog(i) => Kind::QuestBar(i.saturating_sub(10)),
        Wid::QuestStep(id, 1) => Kind::QuestGuide(id),
        Wid::QuestStep(id, _) => Kind::QuestOpen(id),
        Wid::Pool(i) => Kind::Pool(i),
        Wid::Loot(i) => Kind::Lot(i),
        Wid::Bubble(0) => Kind::Bubble(0),
        Wid::Bubble(1) => Kind::Bubble(1),
        Wid::Bubble(_) => return None,
        Wid::RowBubble(slot, which) => Kind::RowBubble(slot, which),
        Wid::Rule(i) => Kind::Rule(i),
        Wid::LootRules => Kind::LootRules,
        Wid::RulesBack => Kind::RulesBack,
        Wid::Beast(i) => Kind::Beast(i),
        Wid::BeastRow(i) => Kind::BeastRow(i),
        Wid::JobChip(i) => Kind::JobChip(i),
        Wid::JobRow(i) => Kind::JobRow(i),
        Wid::Cross(i) => Kind::Cross(i),
        Wid::CrossBar(i) => Kind::CrossBar(i),
        Wid::CrossRow(i) => Kind::CrossRow(i),
        _ => return None,
    })
}

/// A key on the keyboard page. A second finger types these. It does not open an item, a slot, or a tab.
fn keyboard_key(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Char(_)
            | Kind::Space
            | Kind::Back
            | Kind::Enter
            | Kind::Shift
            | Kind::Caps
            | Kind::Sym
            | Kind::Channel(_)
            | Kind::Recent(_)
            | Kind::Pin(_)
    )
}

fn key_kind(id: thor_logic::KeyId, upper: bool) -> Kind {
    match id {
        thor_logic::KeyId::Char(ch) => {
            let ch = if upper && ch.is_ascii_alphabetic() { ch.to_ascii_uppercase() } else { ch };
            Kind::Char(ch)
        }
        thor_logic::KeyId::Shift => Kind::Shift,
        thor_logic::KeyId::Caps => Kind::Caps,
        thor_logic::KeyId::Sym => Kind::Sym,
        thor_logic::KeyId::Space => Kind::Space,
        thor_logic::KeyId::Back => Kind::Back,
        thor_logic::KeyId::Enter => Kind::Enter,
    }
}

fn key_label(id: thor_logic::KeyId, upper: bool, sym: bool) -> String {
    match id {
        thor_logic::KeyId::Char(ch) => {
            let ch = if upper && ch.is_ascii_alphabetic() { ch.to_ascii_uppercase() } else { ch };
            ch.to_string()
        }
        thor_logic::KeyId::Shift => "Shift".into(),
        thor_logic::KeyId::Caps => "Caps".into(),
        thor_logic::KeyId::Sym => if sym { "abc" } else { "#&" }.into(),
        thor_logic::KeyId::Space => "Space".into(),
        thor_logic::KeyId::Back => "Back".into(),
        thor_logic::KeyId::Enter => "Enter".into(),
    }
}

fn preview_body(input: &str) -> &str {
    let s = input.trim_start();
    let (cmd, rest) = s.split_once(' ').unwrap_or((s, ""));
    match cmd.to_ascii_lowercase().as_str() {
        "/s" | "/say" | "/p" | "/party" | "/l" | "/linkshell" | "/l2" | "/linkshell2" | "/sh" | "/shout" => rest,
        "/t" | "/tell" => rest.split_once(' ').map(|(_, m)| m).unwrap_or(""),
        _ => s,
    }
}

/// Shorten `rect` so its bottom sits on `stop`. A rect that starts at the stop loses its height.
fn end_at(rect: [f32; 4], stop: f32) -> [f32; 4] {
    if rect[2] <= 1.0 || rect[3] <= 1.0 {
        return rect;
    }
    if rect[1] >= stop {
        return [rect[0], stop, rect[2], 0.0];
    }
    let bottom = rect[1] + rect[3];
    if bottom > stop { [rect[0], rect[1], rect[2], stop - rect[1]] } else { rect }
}

/// The bounding box of the rects that actually have a size.
fn band_of(rects: &[[f32; 4]]) -> Option<[f32; 4]> {
    let mut acc: Option<[f32; 4]> = None;
    for r in rects {
        if r[2] <= 1.0 || r[3] <= 1.0 {
            continue;
        }
        acc = Some(match acc {
            None => *r,
            Some(a) => {
                let x0 = a[0].min(r[0]);
                let y0 = a[1].min(r[1]);
                let x1 = (a[0] + a[2]).max(r[0] + r[2]);
                let y1 = (a[1] + a[3]).max(r[1] + r[3]);
                [x0, y0, x1 - x0, y1 - y0]
            }
        });
    }
    acc
}

/// A thick segment. Corners match `GameUi::rect`: start edge, then the end edge.
fn trail_segment(gu: &mut GameUi, a: [f32; 2], b: [f32; 2], ca: [f32; 4], cb: [f32; 4], wide: f32) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = dx.hypot(dy);
    if len < 0.4 {
        gu.rect(a[0] - wide / 2.0, a[1] - wide / 2.0, wide, wide, ca);
        return;
    }
    let nx = -dy / len * (wide / 2.0);
    let ny = dx / len * (wide / 2.0);
    let side = |p: [f32; 2], s: f32| [p[0] + s * nx, p[1] + s * ny];
    gu.quad([side(a, 1.0), side(a, -1.0), side(b, 1.0), side(b, -1.0)], [ca, ca, cb, cb]);
}

/// The command, cut with "..." once it is wider than the chip. The full string is returned when it fits.
fn ellipsize(s: &str, max_w: f32, width: impl Fn(&str) -> f32) -> String {
    if width(s) <= max_w {
        return s.to_string();
    }
    const DOTS: &str = "...";
    let mut kept = String::new();
    for ch in s.chars() {
        let next = format!("{kept}{ch}");
        if width(&format!("{next}{DOTS}")) > max_w {
            break;
        }
        kept = next;
    }
    if kept.is_empty() {
        let mut cut = String::new();
        for ch in s.chars() {
            let next = format!("{cut}{ch}");
            if width(&next) > max_w {
                break;
            }
            cut = next;
        }
        return cut;
    }
    format!("{kept}{DOTS}")
}

/// Menu group 0xc, entry 0x3e plus the family id. An empty string falls back to "Family N" on the row.
fn blue_family_names(gu: &GameUi) -> Vec<String> {
    let mut names = vec![String::new(); 20];
    for id in 1..20usize {
        let name = gu.lobby_msg(0xc, 0x3e + id, "");
        if !name.is_empty() {
            names[id] = name;
        }
    }
    names
}

fn blue_chip_label(i: usize, family: u8, names: &[String], width: f32) -> String {
    match i {
        0 => "All".to_string(),
        1 => {
            if width < 72.0 {
                "Miss".to_string()
            } else {
                "Missing".to_string()
            }
        }
        2 => "Set".to_string(),
        3 => {
            if width < 96.0 {
                "Seen".to_string()
            } else {
                "Seen teacher".to_string()
            }
        }
        _ => {
            if family == 0 {
                if width < 72.0 { "Fam".to_string() } else { "Family".to_string() }
            } else {
                names
                    .get(family as usize)
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("Family {family}"))
            }
        }
    }
}

/// s2c 0x01B unlock bits and stored levels, with the live main and sub from s2c 0x061.
fn gear_level_view(w: &super::World) -> thor_logic::GearLevels {
    let jobs = w.job_info.map(|j| {
        let ((main, main_level), (sub, _)) = thor_logic::gear_job_marks(
            j.main,
            j.sub,
            &j.levels,
            w.stats.as_ref().map(|st| st.main),
            w.stats.as_ref().map(|st| st.sub),
        );
        thor_logic::JobSnap { flags: j.flags & !1, levels: j.levels, main, main_level, sub }
    });
    thor_logic::gear_levels(jobs, w.skill_base.as_ref().map(|s| s.as_slice()))
}

fn paint_job(gu: &mut GameUi, cell: &thor_logic::JobCell, x: f32, y: f32, max_w: f32) {
    let text = format!("{} {}", cell.abbr, cell.level);
    let shown = fit_label(gu, &text, max_w);
    if shown.is_empty() {
        return;
    }
    let ink = match cell.mark {
        thor_logic::JobMark::Main => JOB_MAIN,
        thor_logic::JobMark::Sub => JOB_SUB,
        thor_logic::JobMark::Plain => WHITE,
    };
    gu.companion_text(&shown, x, y, 0, ink);
}

fn fit_label(gu: &GameUi, s: &str, max_w: f32) -> String {
    if gu.text_width(s) <= max_w {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let next = format!("{out}{ch}");
        if gu.text_width(&next) > max_w {
            break;
        }
        out.push(ch);
    }
    out
}

pub(super) fn quest_titles(w: Option<&super::World>) -> Vec<String> {
    let Some(w) = w else { return Vec::new() };
    let Some(logs) = w.logs.as_ref() else { return Vec::new() };
    let mut out = Vec::new();
    for area in 0..logs.quests.len().min(11) {
        if !super::quests::area_on(w.expansions, area) {
            continue;
        }
        for idx in super::quests::rows(w, area, 0) {
            if let Some(e) = logs.quests[area].entries.get(idx) {
                let name = e.name.trim_start_matches(['+', '_']).trim();
                if !name.is_empty() {
                    out.push(name.to_string());
                }
            }
        }
    }
    for (log, file) in logs.missions.iter().enumerate().take(15) {
        if let Ok(idx) = super::journal::current(&w.journal, log, file)
            && let Some(e) = file.entries.get(idx)
        {
            let name = e.name.trim_matches('_').trim();
            if !name.is_empty() {
                out.push(name.to_string());
            }
        }
    }
    out.truncate(12);
    out
}

#[cfg(test)]
mod tests {
    use super::super::thor_cross;

    #[test]
    fn leaving_a_pet_job_returns_to_the_map() {
        let mut m = Model::new();
        m.tab = thor_logic::PETS_TAB;
        m.pets_on = true;
        m.note_job_tabs(&crate::config::Config::default(), None);
        assert_eq!(m.tab, 0);
        assert!(!m.pets_on);
        m.change_tab(thor_logic::PETS_TAB, None);
        assert_eq!(m.tab, 0, "a hidden pets tab is not opened");
        m.change_tab(thor_logic::BLUE_TAB, None);
        m.change_tab(thor_logic::FISHING_TAB, None);
        assert_eq!(m.tab, 0);
    }

    /// Blue Magic opens when the setting and the job allow it, and returns to the map when they do not.
    #[test]
    fn leaving_blue_magic_returns_to_the_map() {
        let mut m = Model::new();
        m.blue_on = true;
        m.change_tab(thor_logic::BLUE_TAB, None);
        assert_eq!(m.tab, thor_logic::BLUE_TAB);
        m.blue_ids = vec![513];
        m.blue_open(0);
        assert_eq!(m.blue_card, Some(513));
        assert!(m.pet_sent.is_empty(), "opening a spell sends nothing");
        m.note_job_tabs(&crate::config::Config::default(), None);
        assert_eq!(m.tab, 0);
        assert!(m.blue_card.is_none());
        m.change_tab(thor_logic::BLUE_TAB, None);
        assert_eq!(m.tab, 0, "a hidden blue tab is not opened");
    }

    /// The strip keeps the chips and two spell rows, and nothing on the page is focused behind it.
    #[test]
    fn blue_widgets_stay_clear_of_the_strip() {
        use super::super::thor_focus::{Wid, Widget};
        for (screen, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)] {
            let mut m = Model::new();
            m.note_density(density);
            m.tab = thor_logic::BLUE_TAB;
            m.blue_on = true;
            m.blue_row_n = 24;
            m.target_show = false;
            let sl = thor_logic::screen_for(screen, density, m.shown());
            let open = m.page_widgets(&sl, &m.focus_in(), &[]);
            m.target_show = true;
            m.target_hide = false;
            let g = m.target_geom(&sl);
            let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
            let rows = |list: &[Widget]| {
                list.iter()
                    .filter(|w| matches!(w.id, Wid::JobChip(_) | Wid::JobRow(_)))
                    .map(|w| (w.id, w.rect))
                    .collect::<Vec<_>>()
            };
            let open_rows = rows(&open);
            assert!(!open_rows.is_empty(), "the page has a chip or a row {screen:?}");
            if screen == [1240, 1080] {
                assert!(!g.hidden && g.card[3] > 2.0, "the tall panel draws the strip {g:?}");
            }
            if g.hidden || g.card[3] <= 2.0 {
                assert_eq!(rows(&ws), open_rows, "a hidden strip leaves the rows {screen:?}");
                continue;
            }
            assert!(
                open_rows.iter().any(|(_, r)| rects_overlap(*r, g.card)),
                "without a target a row sat in the strip {screen:?}"
            );
            for (id, rect) in rows(&ws) {
                assert!(!rects_overlap(rect, g.card), "{id:?} overlaps the strip {screen:?} {rect:?} {:?}", g.card);
            }
            let page = m.view_for(&sl);
            let bar = m.current_nav(&sl);
            let pad = thor_logic::scroll_pad(thor_logic::BLUE_TAB, bar.occlude + m.target_extra(&sl));
            let geom = super::super::thor_blue::layout(page.body, page.target, page.gap, page.size, 24, 0.0, pad);
            for r in geom.chips.iter().take(geom.chip_n as usize) {
                assert!(!rects_overlap(*r, g.card), "a chip hit overlaps the strip {screen:?}");
            }
            for placed in &geom.rows {
                assert!(!rects_overlap(placed.rect, g.card), "a row hit overlaps the strip {screen:?}");
            }
        }
    }

    #[test]
    fn the_blue_pad_walks_the_whole_list_and_back_closes_the_card() {
        use super::super::thor_focus::Wid;
        let mut m = Model::new();
        m.tab = thor_logic::BLUE_TAB;
        m.blue_on = true;
        m.blue_row_n = 40;
        m.page_max = 100_000.0;
        m.focus = Some(Wid::JobRow(0));
        let layout = thor_logic::screen_for([800, 480], 2.0, m.shown());
        let mut span = 1.0;
        for _ in 0..39 {
            m.apply_pad(&[7], [0.0; 6], false, 0.016, None, &layout, &mut span);
            m.apply_pad(&[], [0.0; 6], false, 0.016, None, &layout, &mut span);
        }
        assert_eq!(m.focus, Some(Wid::JobRow(39)));
        assert!(m.scroll > 0.0, "the page followed the focus");
        m.blue_card = Some(520);
        assert!(!m.pad_back());
        assert!(m.blue_card.is_none());
        m.blue_card = None;
        m.blue_row_n = 5;
        m.focus = Some(Wid::JobRow(30));
        assert!(m.nudge_blue(super::super::thor_focus::Dir::Down, &layout));
        let Some(Wid::JobRow(i)) = m.focus else { panic!("the hand left the list") };
        assert!(i < 5, "a filter that shortens the list clamps the row, got {i}");
    }

    #[test]
    fn the_header_uses_the_face_the_skin_draws() {
        let mut gu = super::super::game_ui::GameUi::with_font(crate::dat::font::Font::mono(8));
        let sample = "Learned 2/3   Set 1/6 slots, 1/10 points   Skill 40";
        gu.set_ttf(false);
        assert!(!gu.draws_ttf(), "retail, with the switch off, draws the DAT font");
        let dat = gu.text_width(sample);
        gu.set_ttf(true);
        assert!(gu.draws_ttf());
        let inter = gu.text_width(sample);
        assert_ne!(dat, inter, "the DAT font and Inter are not the same width");
        let width = dat.min(inter) + 1.0;
        gu.set_ttf(false);
        let retail_lines = {
            let mut retail = |s: &str| gu.text_width(s);
            super::super::thor_blue::header_lines(2, 3, 1, 6, 1, 10, 40, false, width, false, false, &mut retail)
        };
        gu.set_ttf(true);
        let modern_lines = {
            let mut modern = |s: &str| gu.text_width(s);
            super::super::thor_blue::header_lines(2, 3, 1, 6, 1, 10, 40, false, width, false, false, &mut modern)
        };
        assert_ne!(retail_lines, modern_lines, "the header fit follows the face");
    }

    #[test]
    fn a_blue_card_covers_rows_and_the_strip() {
        let mut m = Model::new();
        m.tab = thor_logic::BLUE_TAB;
        m.blue_card = Some(520);
        m.hits.push(([10.0, 40.0, 80.0, 30.0], Kind::JobRow(0)));
        m.hits.push(([0.0, 0.0, 400.0, 300.0], Kind::Close));
        m.hits.push(([20.0, 20.0, 200.0, 160.0], Kind::List));
        m.hits.push(([180.0, 24.0, 28.0, 28.0], Kind::Close));
        assert!(matches!(m.hit([40.0, 50.0]), Some(Kind::List)), "the plate swallows the row");
        assert!(matches!(m.hit([190.0, 30.0]), Some(Kind::Close)));
        assert!(matches!(m.hit([4.0, 4.0]), Some(Kind::Close)));
        assert!(m.target_covered(None));
        assert!(m.loot_gate(None).item_card);
        assert_eq!(super::blue_chip_label(1, 0, &[], 50.0), "Miss");
        assert_eq!(super::blue_chip_label(4, 0, &[], 50.0), "Fam");
    }

    #[test]
    fn the_target_card_stamp_follows_health_and_stays_idle() {
        let mut m = Model::new();
        let idle = m.stamp();
        m.target_bits = thor_logic::target_bits(true, 7, 3, 80, 1);
        assert_ne!(m.stamp(), idle);
        let shown = m.stamp();
        m.target_bits = thor_logic::target_bits(true, 7, 3, 80, 1);
        assert_eq!(m.stamp(), shown, "an idle card does not move the stamp");
        m.target_bits = thor_logic::target_bits(true, 7, 3, 40, 1);
        assert_ne!(m.stamp(), shown, "health");
    }

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[2] > 1.0
            && a[3] > 1.0
            && b[2] > 1.0
            && b[3] > 1.0
            && a[0] < b[0] + b[2] - 0.4
            && b[0] < a[0] + a[2] - 0.4
            && a[1] < b[1] + b[3] - 0.4
            && b[1] < a[1] + a[3] - 0.4
    }

    /// Opening a chat line on the map covers the card. The stamp moves, so the panel repaints without it.
    #[test]
    fn opening_the_chat_line_on_the_map_hides_the_card() {
        let mut m = Model::new();
        m.tab = 0;
        m.target_show = true;
        m.target_hide = false;
        m.target_bits = thor_logic::target_bits(true, 7, 3, 80, 1);
        let shown = m.stamp();
        m.tell = Some(String::new());
        m.note_cover(None);
        assert!(m.target_hide, "the chat line covers the card");
        assert!(m.target_show, "the mob is kept");
        assert_ne!(m.stamp(), shown, "the cover changes the stamp");
    }

    fn companion_screens() -> [([u32; 2], f32); 3] {
        [([1240, 1080], 2.5), ([1080, 1920], 3.0), ([800, 480], 2.0)]
    }

    fn centre(r: [f32; 4]) -> [f32; 2] {
        [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]
    }

    /// Treasure keeps every lot button under the strip, with two pool rows above it.
    #[test]
    fn treasure_pass_all_and_the_last_row_clear_the_strip() {
        for (screen, density) in companion_screens() {
            let mut m = Model::new();
            m.note_density(density);
            m.tab = thor_logic::TREASURE_TAB;
            m.target_show = true;
            m.target_hide = false;
            let sl = thor_logic::screen_for(screen, m.density, m.shown());
            let page = m.view_for(&sl);
            let mut chrome = super::super::thor_loot::pool_chrome(page.body, page.target, page.gap);
            m.lift_pool(&page, &mut chrome);
            let g = m.target_geom(&sl);
            assert!(!g.hidden, "the strip stays on Treasure {screen:?}");
            assert!(!rects_overlap(chrome.band(), g.card), "the lot row {screen:?}");
            let strip_bot = g.card[1] + g.card[3];
            let foot = chrome.band()[1];
            assert!(foot + 0.6 >= strip_bot, "the footer is below the strip {screen:?}");
            assert!(foot - strip_bot < 8.0, "no blank band under the strip {screen:?} {foot} {strip_bot}");
            let list_bottom = chrome.list[1] + chrome.list[3];
            assert!(
                list_bottom <= g.card[1] + 0.6,
                "the list ends at the strip {list_bottom} vs {} {screen:?}",
                g.card[1]
            );
            let row = (page.target * 1.15).max(28.0);
            assert!(
                chrome.list[3] + 0.4 >= 4.0 + row * 2.0 + 2.0,
                "two pool rows fit {screen:?} list {}",
                chrome.list[3]
            );
            let bar = m.current_nav(&sl);
            for (i, r) in chrome.lots.iter().enumerate() {
                assert!(r[3] + 0.5 >= page.target * 0.9, "Lot button {i} is short {r:?} {screen:?}");
                assert!(r[1] + r[3] <= bar.pill[1] + 0.6, "Lot button {i} meets the pill {screen:?}");
                assert!(!rects_overlap(*r, g.card), "Lot button {i} meets the strip {screen:?}");
                let hit = m.fresh_hit(centre(*r), screen, None);
                assert!(matches!(hit, Some(Kind::Lot(n)) if n == i as u8), "Lot {i} gets the tap {screen:?}");
            }
            let rules = chrome.rules;
            assert!(rules[3] + 0.5 >= page.target * 0.9, "Loot Rules is short {rules:?} {screen:?}");
            assert!(!rects_overlap(rules, g.card), "Loot Rules meets the strip {screen:?}");
            assert!(
                matches!(m.fresh_hit(centre(rules), screen, None), Some(Kind::LootRules)),
                "Loot Rules gets the tap {screen:?}"
            );
        }
    }

    /// Chat keeps the channel pill, three log lines, and Find and Reply, with the strip between the log and the footer.
    #[test]
    fn chat_keeps_three_lines_and_the_footer_clear_of_the_strip() {
        for (screen, density) in companion_screens() {
            for reply in [false, true] {
                let mut m = Model::new();
                m.note_density(density);
                m.tab = thor_logic::CHAT_TAB;
                m.target_show = true;
                m.target_hide = false;
                if reply {
                    let mut log = super::super::combat::ChatLog::default();
                    log.push_mode("Hello".into(), [0x80, 0x80, 0x80, 0x80], false, 1, false, Some(("Maat".into(), 0)));
                    m.chat.offer = true;
                    m.chat.sync(&log, (0, false), 240.0, 8, &mut |s| s.len() as f32 * 7.0);
                    m.chat.cursor = Some(0);
                    assert!(m.chat.selected().is_some_and(|r| r.reply.is_some()), "Reply is offered {screen:?}");
                }
                let sl = thor_logic::screen_for(screen, m.density, m.shown());
                let page = m.view_for(&sl);
                let chrome = m.chat_chrome_in(&page);
                let g = m.target_geom(&sl);
                assert!(chrome.pill[3] > 1.0, "the channel pill {screen:?}");
                assert!(chrome.find[3] > 1.0, "Find {screen:?}");
                let mut foot = chrome.find[1];
                if chrome.reply[3] > 1.0 {
                    foot = foot.min(chrome.reply[1]);
                }
                let bar = m.current_nav(&sl);
                for (name, r) in [("pill", chrome.pill), ("find", chrome.find), ("reply", chrome.reply)] {
                    if r[3] <= 1.0 {
                        continue;
                    }
                    assert!(r[1] + r[3] <= bar.pill[1] + 0.6, "{name} meets the nav {screen:?} {r:?}");
                    if !g.hidden {
                        assert!(!rects_overlap(r, g.card), "{name} meets the strip {screen:?}");
                    }
                }
                if reply {
                    assert!(chrome.reply[3] > 1.0, "Reply is drawn {screen:?}");
                }
                let clear = chrome.log[1] + chrome.log[3] - (chrome.log[1] + chrome.under);
                // Find and Reply together, at a full touch target, leave two lines on 800x480.
                // Three lines fit once Reply is not taking a second row, and on the taller panels either way.
                let lines = if reply && screen == [800u32, 480] { 2.0 } else { 3.0 };
                assert!(
                    clear + 0.5 >= lines * super::super::thor_chat::LINE,
                    "log lines {clear} {screen:?} reply {reply}"
                );
                if !g.hidden {
                    let strip_bot = g.card[1] + g.card[3];
                    assert!(foot + 0.6 >= strip_bot, "the footer is below the strip {screen:?}");
                    assert!(foot - strip_bot < 8.0, "no blank band {screen:?} {foot} {strip_bot}");
                    let log_bot = chrome.log[1] + chrome.log[3];
                    assert!(log_bot <= g.card[1] + 0.6, "the log ends at the strip {screen:?} {log_bot}");
                }
            }
        }
    }

    /// A hidden loot card keeps its slot and does not take a tap on Lot or Pass.
    #[test]
    fn a_hidden_loot_card_is_not_a_hit() {
        let mut m = Model::new();
        m.note_density(2.5);
        m.tab = 0;
        m.loot_snap_ok = true;
        m.card_pick = Some(PoolPick { slot: 0, item: 1, start: 1 });
        m.note_loot_card(true, None);
        assert!(m.loot_show && m.loot_reserve);
        let screen = [1240u32, 1080];
        let sl = thor_logic::screen_for(screen, m.density, m.shown());
        let bar = m.current_nav(&sl);
        let card = thor_logic::loot_card(&sl, bar.pill);
        m.hits_stale = true;
        assert!(
            matches!(m.fresh_hit(centre(card.lot), screen, None), Some(Kind::Bubble(0))),
            "Lot while the card is up"
        );
        m.press = Some(Kind::List);
        m.note_loot_card(true, None);
        assert!(!m.loot_show && m.loot_reserve, "a press hides the drawing and keeps the slot");
        assert!(m.focus_in().loot_card, "the slot stays in the layout");
        assert!(!m.focus_in().loot_drawn, "a hidden card is not a focus stop");
        m.hits_stale = true;
        let hit = m.fresh_hit(centre(card.lot), screen, None);
        assert!(!matches!(hit, Some(Kind::Bubble(0) | Kind::Bubble(1))), "a hidden Lot is not a hit");
        let pass = m.fresh_hit(centre(card.pass), screen, None);
        assert!(!matches!(pass, Some(Kind::Bubble(0) | Kind::Bubble(1))), "a hidden Pass is not a hit");
    }

    /// A targeted monster is the normal state of this page. The strip keeps the chips and two rows,
    /// dropping to one line or hiding when the panel is too short.
    #[test]
    fn the_pets_strip_keeps_the_chips_and_two_rows() {
        for (px, density, loot) in [
            ([800u32, 480], 2.0, false),
            ([800, 480], 2.0, true),
            ([1240, 1080], 2.5, false),
            ([1240, 1080], 2.5, true),
            ([1080, 1920], 3.0, false),
        ] {
            let mut m = Model::new();
            m.note_density(density);
            m.tab = thor_logic::PETS_TAB;
            m.pets_on = true;
            m.target_show = true;
            m.target_hide = false;
            m.loot_reserve = loot;
            let sl = thor_logic::screen_for(px, density, m.shown());
            let g = m.target_geom(&sl);
            let top = super::super::thor_pets::list_top(sl.body, sl.target, sl.gap, sl.size);
            let keep = top + 2.0 * sl.target + sl.gap;
            let pets = super::super::thor_pets::layout(sl.body, sl.target, sl.gap, sl.size, 4, 4, 0, 0.0, 0.0);
            if g.card[3] < 1.0 {
                assert_eq!(m.target_extra(&sl), 0.0, "a hidden strip does not pad the list {px:?}");
            } else {
                assert!(
                    g.card[1] + 0.6 >= keep,
                    "strip {:?} covers the two rows at {keep} on {px:?} loot={loot}",
                    g.card
                );
                if pets.chip_n == 2 {
                    let chips_bottom = pets.chips[0][1] + pets.chips[0][3];
                    assert!(g.card[1] + 0.6 >= chips_bottom, "strip covers the chips on {px:?} loot={loot}");
                }
            }
        }
    }

    /// A target on the Pets tab leaves every chip and row clear of the strip. With no target the
    /// same rows stay, on the tall panel and the short one.
    #[test]
    fn pets_widgets_stay_clear_of_the_strip() {
        for (screen, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)] {
            let mut m = Model::new();
            m.note_density(density);
            m.tab = thor_logic::PETS_TAB;
            m.pets_on = true;
            m.pet_cmd_n = 24;
            m.pet_job_n = 24;
            m.target_show = false;
            let sl = thor_logic::screen_for(screen, density, m.shown());
            let open = m.page_widgets(&sl, &m.focus_in(), &[]);
            m.target_show = true;
            m.target_hide = false;
            let g = m.target_geom(&sl);
            let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
            let pet = |rows: &[Widget]| {
                rows.iter()
                    .filter(|w| matches!(w.id, Wid::JobChip(_) | Wid::JobRow(_)))
                    .map(|w| (w.id, w.rect))
                    .collect::<Vec<_>>()
            };
            let open_pets = pet(&open);
            assert!(!open_pets.is_empty(), "the page has a chip or a row {screen:?}");
            if screen == [1240, 1080] {
                assert!(!g.hidden && g.card[3] > 2.0, "the tall panel draws the strip {g:?}");
            }
            if g.hidden || g.card[3] <= 2.0 {
                assert_eq!(pet(&ws), open_pets, "a hidden strip leaves the rows {screen:?}");
                assert_eq!(m.target_extra(&sl), 0.0, "a hidden strip does not pad the list {screen:?}");
                continue;
            }
            assert!(
                open_pets.iter().any(|(_, r)| rects_overlap(*r, g.card)),
                "without a target a row sat in the strip {screen:?}"
            );
            let shown = pet(&ws);
            assert!(!shown.is_empty(), "the strip does not remove every row {screen:?}");
            for (id, rect) in &shown {
                assert!(!rects_overlap(*rect, g.card), "{id:?} overlaps the strip {screen:?} {rect:?} {:?}", g.card);
            }
            let page = m.view_for(&sl);
            let bar = m.current_nav(&sl);
            let pad =
                thor_logic::scroll_pad(thor_logic::PETS_TAB, bar.occlude + m.loot_extra(&sl) + m.target_extra(&sl));
            let geom =
                super::super::thor_pets::layout(page.body, page.target, page.gap, page.size, 24, 24, 0, 0.0, pad);
            for r in geom.chips.iter().take(geom.chip_n as usize) {
                assert!(!rects_overlap(*r, g.card), "a chip hit overlaps the strip {screen:?}");
            }
            for placed in geom.commands.iter().chain(geom.job.iter()) {
                assert!(!rects_overlap(placed.rect, g.card), "a row hit overlaps the strip {screen:?}");
            }
        }
    }

    /// A press hides the loot card and keeps its slot, so the strip stays put.
    #[test]
    fn a_press_does_not_jump_the_strip() {
        let mut m = Model::new();
        m.note_density(2.5);
        m.tab = 0;
        m.loot_snap_ok = true;
        m.card_pick = Some(PoolPick { slot: 0, item: 1, start: 1 });
        m.note_loot_card(true, None);
        assert!(m.loot_show && m.loot_reserve);
        m.target_show = true;
        m.target_hide = false;
        let sl = thor_logic::screen_for([1240, 1080], m.density, m.shown());
        let y0 = m.target_geom(&sl).card[1];
        m.press = Some(Kind::List);
        m.note_loot_card(true, None);
        assert!(!m.loot_show, "a press hides the card");
        assert!(m.loot_reserve, "the slot stays");
        let y1 = m.target_geom(&sl).card[1];
        assert!((y0 - y1).abs() < 0.5, "the strip stays {y0} vs {y1}");
    }

    fn seed_lines(m: &mut Model, n: usize) {
        let mut log = super::super::combat::ChatLog::default();
        for i in 0..n {
            log.push_mode(format!("Line {i}"), [0x80, 0x80, 0x80, 0x80], false, 1, false, None);
        }
        m.chat.sync(&log, (0, false), 240.0, n, &mut |s| s.len() as f32 * 7.0);
    }

    /// Bottom-aligned against the log the paint uses, so a line is not a hit inside the strip.
    #[test]
    fn chat_hits_use_the_lifted_log() {
        for (screen, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0)] {
            let mut m = Model::new();
            m.note_density(density);
            m.tab = thor_logic::CHAT_TAB;
            m.target_show = true;
            m.target_hide = false;
            seed_lines(&mut m, 3);
            let sl = thor_logic::screen_for(screen, m.density, m.shown());
            let page = m.view_for(&sl);
            let lifted = m.chat_chrome_in(&page);
            let bare = m.chat_chrome(&page, m.chat_body(&page));
            let g = m.target_geom(&sl);
            assert!(!g.hidden, "the strip is up {screen:?}");
            let (first, n) = m.chat.window();
            assert_eq!(n, 3, "three lines {screen:?}");
            let shift = m.chat.clear_rows() as f32 * super::super::thor_chat::LINE;
            let line = |chrome: &super::super::thor_chat::Chrome, i: usize| {
                let mut y = chrome.log[1] + chrome.log[3] - n as f32 * super::super::thor_chat::LINE + shift;
                if y < chrome.log[1] {
                    y = chrome.log[1];
                }
                y += i as f32 * super::super::thor_chat::LINE;
                [chrome.log[0] + 4.0, y, (chrome.log[2] - 8.0).max(1.0), super::super::thor_chat::LINE - 1.0]
            };
            let low = line(&bare, n - 1);
            assert!(
                rects_overlap(low, g.card),
                "the unlifted bottom line sits in the strip {screen:?} {low:?} {:?}",
                g.card
            );
            let buried = m.fresh_hit(centre(low), screen, None);
            assert!(!matches!(buried, Some(Kind::ChatLine(_))), "a point in the strip is not a line {screen:?}");
            let shown = line(&lifted, n - 1);
            assert!(shown[1] + shown[3] <= g.card[1] + 0.6, "the lifted line is above the strip {screen:?}");
            let got = m.fresh_hit(centre(shown), screen, None);
            let id = u16::try_from(first + n - 1).unwrap();
            assert!(got == Some(Kind::ChatLine(id)), "the lifted line {screen:?} is not line {id}");
            let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
            for w in &ws {
                if matches!(w.id, Wid::ChatLine(_)) {
                    assert!(w.rect[1] + w.rect[3] <= g.card[1] + 0.6, "focus {:?} is in the strip {screen:?}", w.id);
                }
            }
            let find = ws.iter().find(|w| w.id == Wid::Search).expect("Find");
            assert!(find.rect[1] + 0.6 >= g.card[1] + g.card[3], "Find stays under the strip {screen:?}");
        }
    }

    /// No strip: the log, the hits and the pad stops stay on the unlifted chrome.
    #[test]
    fn chat_without_a_target_keeps_the_unlifted_lines() {
        let mut m = Model::new();
        m.note_density(2.5);
        m.tab = thor_logic::CHAT_TAB;
        seed_lines(&mut m, 3);
        let sl = thor_logic::screen_for([1240, 1080], 2.5, m.shown());
        let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
        let bare = thor_focus::widgets(&sl, &m.focus_in());
        let lines = |rows: &[Widget]| {
            rows.iter().filter(|w| matches!(w.id, Wid::ChatLine(_))).map(|w| (w.id, w.rect)).collect::<Vec<_>>()
        };
        assert_eq!(lines(&ws), lines(&bare));
    }

    /// The grid's scroll range grows by the rows the strip covers.
    #[test]
    fn lift_chat_keeps_the_emote_scroll_with_the_clip() {
        let mut covered = 0;
        let mut notes = String::new();
        for (screen, density) in companion_screens() {
            let mut m = Model::new();
            m.note_density(density);
            m.tab = thor_logic::CHAT_TAB;
            m.chat.tab = super::super::thor_chat::EMOTE;
            m.target_show = true;
            m.target_hide = false;
            let sl = thor_logic::screen_for(screen, m.density, m.shown());
            let page = m.view_for(&sl);
            let bare = m.chat_chrome(&page, m.chat_body(&page));
            let lifted = m.chat_chrome_in(&page);
            let g = m.target_geom(&sl);
            let lost = bare.emote_clip[3] - lifted.emote_clip[3];
            notes.push_str(&format!(
                "{screen:?} hidden {} lost {lost:.1} clip {:?} strip {:?}\n",
                g.hidden, bare.emote_clip, g.card
            ));
            if g.hidden || bare.emote_clip[3] <= 1.0 || lost <= 1.0 {
                continue;
            }
            covered += 1;
            // Measured from the buttons: a grid shorter than its area has slack, and the range does not grow past it.
            let top = bare.emote_clip[1];
            let content = bare.emotes.iter().map(|(_, r)| r[1] + r[3]).fold(top, f32::max) - top;
            let want = (content - lifted.emote_clip[3]).max(0.0);
            assert!(
                (lifted.emote_max - want).abs() < 0.51,
                "scroll range {screen:?} lifted {} want {want} bare {} lost {lost}",
                lifted.emote_max,
                bare.emote_max
            );
            assert!(
                lifted.emote_max <= bare.emote_max + lost + 0.51,
                "the range never grows by more than the clip lost"
            );
            let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
            for w in &ws {
                if matches!(w.id, Wid::Emote(_) | Wid::EmoteMotion) {
                    assert!(
                        w.rect[1] + w.rect[3] <= g.card[1] + 0.6,
                        "emote {:?} is behind the strip {screen:?}",
                        w.id
                    );
                }
            }
        }
        assert!(covered > 0, "the strip never covered the emote grid\n{notes}");
    }

    /// Cells painted under the strip are not pad stops. With no target the same cells stay.
    #[test]
    fn cross_focus_stops_above_the_strip() {
        let mut m = Model::new();
        m.note_density(2.5);
        m.tab = thor_logic::CROSSBAR_TAB;
        m.target_show = true;
        m.target_hide = false;
        let sl = thor_logic::screen_for([1240, 1080], 2.5, m.shown());
        let g = m.target_geom(&sl);
        assert!(!g.hidden, "the strip is up");
        let above = [20.0, g.card[1] - 48.0, 40.0, 36.0];
        let over = [70.0, g.card[1] - 10.0, 40.0, 36.0];
        let under = [120.0, g.card[1] + 4.0, 40.0, 36.0];
        m.cross_cells = vec![(0, above), (1, over), (2, under)];
        m.cross_rows = vec![(0, under)];
        m.cross_bars = vec![(1, under)];
        let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
        let cell = |rows: &[Widget], id| rows.iter().find(|w| w.id == Wid::Cross(id)).map(|w| w.rect);
        assert_eq!(cell(&ws, 0), Some(above), "a cell above the strip stays");
        let mid = cell(&ws, 1).expect("the visible part of an overlapping cell");
        assert!(mid[1] + mid[3] <= g.card[1] + 0.6, "the overlap is cut {mid:?}");
        assert!(cell(&ws, 2).is_none(), "a cell behind the strip is not a stop");
        assert!(ws.iter().all(|w| !matches!(w.id, Wid::CrossRow(_) | Wid::CrossBar(_))));
        m.target_show = false;
        m.cross_cells = vec![(2, under)];
        m.cross_rows.clear();
        m.cross_bars.clear();
        let open = m.page_widgets(&sl, &m.focus_in(), &[]);
        assert!(open.iter().any(|w| w.id == Wid::Cross(2) && w.rect == under), "no target keeps the low cell");
    }

    /// Group chips painted under the strip are not pad stops. With no target they stay.
    #[test]
    fn time_chips_stop_above_the_strip() {
        let mut m = Model::new();
        m.note_density(2.5);
        m.tab = thor_logic::TIME_TAB;
        m.target_show = true;
        m.target_hide = false;
        let sl = thor_logic::screen_for([1240, 1080], 2.5, m.shown());
        let g = m.target_geom(&sl);
        assert!(!g.hidden, "the strip is up");
        let above = [8.0, 8.0, 80.0, 28.0];
        let under = [8.0, g.card[1] + 4.0, 80.0, 28.0];
        m.time_chips = vec![(0, above), (1, under)];
        let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
        assert!(ws.iter().any(|w| w.id == Wid::Time(0) && w.rect == above), "a chip above the strip stays");
        assert!(ws.iter().all(|w| w.id != Wid::Time(1)), "a chip behind the strip is not a stop");
        m.target_show = false;
        let open = m.page_widgets(&sl, &m.focus_in(), &[]);
        assert!(open.iter().any(|w| w.id == Wid::Time(1) && w.rect == under), "no target keeps the low chip");
    }

    /// A press hides Lot and Pass and keeps the slot the page was painted in.
    #[test]
    fn a_press_keeps_the_loot_inset_and_hides_the_bubbles() {
        for target in [false, true] {
            let mut m = Model::new();
            m.note_density(2.5);
            m.tab = 1;
            m.loot_snap_ok = true;
            m.card_pick = Some(PoolPick { slot: 0, item: 1, start: 1 });
            m.press = Some(Kind::List);
            m.note_loot_card(true, None);
            assert!(!m.loot_show && m.loot_reserve, "a press hides the drawing and keeps the slot");
            if target {
                m.target_show = true;
                m.target_hide = false;
            }
            let sl = thor_logic::screen_for([1240, 1080], m.density, m.shown());
            let painted = m.view_for(&sl);
            let gear = thor_logic::gear_layout(&painted);
            let ws = m.page_widgets(&sl, &m.focus_in(), &[]);
            let status = ws.iter().find(|w| w.id == Wid::Status).expect("status").rect;
            assert_eq!(status, gear.status, "focus matches the painted status, target {target}");
            assert!(ws.iter().all(|w| !matches!(w.id, Wid::Bubble(_))), "hidden Lot and Pass are not stops");
            let bar = m.current_nav(&sl);
            let card = thor_logic::loot_card(&sl, bar.pill);
            let hit = m.fresh_hit(centre(card.lot), [1240, 1080], None);
            assert!(!matches!(hit, Some(Kind::Bubble(_))), "a hidden Lot is not a hit, target {target}");
        }
    }

    /// The wheel on the strip scrolls the list under it. The map has no list, so this stays off the device.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn the_wheel_on_the_strip_scrolls_the_page() {
        let mut m = Model::new();
        m.note_density(2.0);
        m.tab = thor_logic::TREASURE_TAB;
        m.target_show = true;
        m.target_hide = false;
        m.scroll = 80.0;
        m.page_max = 400.0;
        let sl = thor_logic::screen_layout([1240, 1080], 2.0);
        let g = m.target_geom(&sl);
        m.hits.push((g.card, Kind::TargetCard));
        let x = g.card[0] + 8.0;
        let y = g.card[1] + 8.0;
        m.wheel_scroll(x, y, 1.0, sl.size, sl.size);
        assert!(m.scroll < 80.0, "the page scrolled {}", m.scroll);
        assert!(m.press.is_none(), "the wheel does not leave a press");
    }

    /// The wheel over the strip on Emote scrolls the button grid, not the log.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn the_wheel_on_the_strip_scrolls_emotes() {
        let mut m = Model::new();
        m.note_density(2.0);
        m.tab = thor_logic::CHAT_TAB;
        m.chat.tab = super::super::thor_chat::EMOTE;
        m.target_show = true;
        m.target_hide = false;
        let sl = thor_logic::screen_layout([800, 480], 2.0);
        let page = m.view_for(&sl);
        let chrome = m.chat_chrome_in(&page);
        assert!(chrome.emote_max > 1.0, "the grid overflows {:?}", chrome.emote_clip);
        m.chat.emote_scroll = chrome.emote_max;
        m.chat.note_chrome(&chrome);
        let before = m.chat.emote_scroll;
        assert!(before > 1.0, "the grid was scrolled {before}");
        let g = m.target_geom(&sl);
        assert!(!g.hidden, "the strip is up");
        m.hits.push((g.card, Kind::TargetCard));
        let x = g.card[0] + 8.0;
        let y = g.card[1] + 8.0;
        m.wheel_scroll(x, y, 1.0, sl.size, sl.size);
        assert!(m.chat.emote_scroll < before - 1.0, "the grid scrolled {} vs {before}", m.chat.emote_scroll);
        assert!(m.press.is_none(), "the wheel does not leave a press");
    }

    /// Back returns to the monster that opened the card, after the list has been reordered.
    #[test]
    fn closing_the_bestiary_card_finds_the_row_by_name() {
        let mut m = Model::new();
        m.tab = thor_logic::BESTIARY_TAB;
        let hare =
            super::super::thor_bestiary::Row { unseen: false, name: "Hare".into(), status: "seen".into(), zone: 100 };
        let bee =
            super::super::thor_bestiary::Row { unseen: false, name: "Bee".into(), status: "seen".into(), zone: 100 };
        m.beast_rows = vec![hare, bee];
        m.beast_card = Some(super::BeastPick { zone: 100, name: "Bee".into() });
        m.beast_from = Some(super::BeastPick { zone: 100, name: "Bee".into() });
        m.beast_rows.swap(0, 1);
        assert!(m.system_back(None));
        assert!(m.beast_card.is_none());
        assert_eq!(m.focus, Some(Wid::BeastRow(0)), "Bee is the first row now");
    }

    fn hare(id: u32, index: u16, hpp: u8) -> super::super::thor_bestiary::MobSnap {
        super::super::thor_bestiary::MobSnap {
            id,
            index,
            name: "Hare".into(),
            mob: true,
            hpp,
            despawned: false,
            status: 0,
        }
    }

    /// `note_target` with no world, the setting off, a same-name switch, a corpse, and a despawn.
    /// A full `World` owns the net session, so the in-game cases call the same function with those fields.
    #[test]
    fn note_target_follows_the_mob_and_clears_without_a_world() {
        let t0 = std::time::Instant::now();
        let scan = super::super::widescan::Scan::default();
        let mut m = Model::new();
        m.note_target(true, None, t0);
        assert!(!m.target_show, "logged out");
        let a = hare(1, 10, 80);
        m.apply_target(true, 100, true, Some(&a), None, &scan, 1, None, 0, false, t0);
        assert!(m.target_show);
        assert_eq!(m.target_id, 1);
        m.hits_stale = false;
        m.note_target(false, None, t0);
        assert!(!m.target_show, "the setting is off");
        assert!(m.hits_stale, "hiding the card drops its hit");
        m.hits_stale = false;
        m.apply_target(true, 100, true, Some(&a), None, &scan, 1, None, 0, false, t0);
        assert!(m.hits_stale, "showing the card drops the old hit list");
        m.hits_stale = false;
        m.apply_target(true, 100, true, Some(&a), None, &scan, 1, None, 0, false, t0);
        assert!(!m.hits_stale, "an idle card does not force a fresh hit");
        let b = super::super::thor_bestiary::MobSnap { id: 2, index: 11, hpp: 40, ..a.clone() };
        m.apply_target(true, 100, true, Some(&b), None, &scan, 1, None, 0, false, t0);
        assert_eq!((m.target_id, m.target_index, m.target_name.as_str()), (2, 11, "Hare"));
        let unnamed = m.target_bits;
        let mut late = b.clone();
        late.name.clear();
        m.apply_target(true, 100, true, Some(&late), None, &scan, 1, None, 0, false, t0);
        let blank = m.target_bits;
        late.name = "Hare".into();
        m.apply_target(true, 100, true, Some(&late), None, &scan, 1, None, 3, false, t0);
        assert_ne!(m.target_bits, blank, "the name arriving late restamps");
        m.apply_target(true, 100, true, Some(&late), None, &scan, 1, None, 9, true, t0);
        assert_ne!(m.target_bits, unnamed);
        let dead = super::super::thor_bestiary::MobSnap { status: 2, hpp: 0, ..late.clone() };
        m.apply_target(true, 100, true, Some(&dead), None, &scan, 1, None, 0, false, t0);
        assert!(m.target_show, "status 2 stays up");
        m.apply_target(true, 100, false, None, Some(&dead), &scan, 1, None, 0, false, t0);
        assert!(m.target_show, "the corpse stays through the drop window");
        m.hits_stale = false;
        m.apply_target(true, 100, true, None, Some(&dead), &scan, 1, None, 0, false, t0);
        assert!(!m.target_show, "a target id with no entity is not this corpse");
        assert!(m.hits_stale);
        m.apply_target(true, 100, true, Some(&a), None, &scan, 1, None, 0, false, t0);
        let gone = super::super::thor_bestiary::MobSnap { despawned: true, ..a.clone() };
        m.apply_target(true, 100, true, Some(&gone), None, &scan, 1, None, 0, false, t0);
        assert!(!m.target_show, "a despawn clears at once");
        m.note_target(true, None, t0);
        assert!(!m.target_show, "no world clears the hold");
        m.apply_target(true, 100, true, Some(&a), None, &scan, 1, None, 0, false, t0);
        m.hits_stale = false;
        m.map_tools = true;
        m.note_cover(None);
        assert!(m.target_show, "a cover hides the card without forgetting the mob");
        assert!(m.target_hide);
        assert!(m.hits_stale, "hiding drops the old hit");
        m.hits_stale = false;
        m.note_cover(None);
        assert!(!m.hits_stale, "the cover staying up does not restamp the hits");
        m.map_tools = false;
        m.press = Some(Kind::List);
        m.tab = super::thor_logic::TREASURE_TAB;
        assert!(!m.target_covered(None), "a press and the Treasure tab leave the card up");
        m.tab = 2;
        assert!(m.target_covered(None), "Party already shows the target");
        m.tab = 5;
        m.press = None;
        assert!(!m.target_covered(None), "Wiki keeps the card");
        let layout = thor_logic::screen_layout([1240, 1080], 2.5);
        m.tab = 0;
        m.map_tools = true;
        m.target_show = true;
        m.target_hide = false;
        let g = m.target_geom(&layout);
        let mid = [g.card[0] + 8.0, g.card[1] + 8.0];
        assert!(m.target_at(mid, &layout, None).is_none(), "map tools take the point");
    }

    use super::super::thor_page;
    use super::thor_logic;
    use super::{
        ImeLine, Kind, Mark, Model, PickAct, PickChoice, PoolPick, PoolRowHit, Touch, card_bits, dot_shown, menu_hit,
        nm_ink,
    };
    use crate::client::swipe;
    use crate::client::thor_focus::{self, Wid, Widget};

    #[test]
    fn progress_has_no_maps_section() {
        let names: Vec<&str> = super::PROGRESS_SECTIONS.iter().map(|(_, name)| *name).collect();
        assert!(!names.contains(&"Maps"));
        assert!(!names.contains(&"Guides"));
        assert!(!names.contains(&"Keys"));
        assert_eq!(names, ["Quests", "Warps", "Spells", "Trusts", "Key Items", "Skills"]);
        assert_eq!(super::PROGRESS_SECTIONS.map(|(id, _)| id), [1, 2, 3, 4, 6, 7]);

        // A saved Guides index (0) or Maps index (5) opens Warps. Key Items (6) and Skills (7) stay.
        assert_eq!(super::progress_section(0), 2);
        assert_eq!(super::progress_section(5), 2);
        assert_eq!(super::progress_section(2), 2);
        assert_eq!(super::progress_section(6), 6);
        assert_eq!(super::progress_section(7), 7);
        assert_eq!(super::checklist_for(0), None);
        assert_eq!(super::checklist_for(2), None);
        assert_eq!(super::checklist_for(5), None);
        assert_eq!(super::checklist_for(6), Some(super::Checklist::Keys));
        assert_eq!(super::checklist_for(7), Some(super::Checklist::Skills));

        let mut m = Model::new();
        m.list_sec = 5;
        assert_eq!(m.open_section(), 2);
        m.settle_list_sec();
        assert_eq!(m.list_sec, 2, "a saved Maps index opens Warps");

        let mut span = 1.0;
        m.list_sec = 0;
        m.act(Kind::ListSec(0), None, &mut span);
        assert_eq!(m.list_sec, 2, "a saved Guides index opens Warps");
        m.act(Kind::ListSec(5), None, &mut span);
        assert_eq!(m.list_sec, 2);
        m.act(Kind::ListSec(6), None, &mut span);
        assert_eq!(m.list_sec, 6);
        assert_eq!(super::checklist_for(m.list_sec), Some(super::Checklist::Keys));
        m.act(Kind::ListSec(7), None, &mut span);
        assert_eq!(m.list_sec, 7);
        assert_eq!(super::checklist_for(m.list_sec), Some(super::Checklist::Skills));

        // 0 and 5 stay section slots, so they do not become the quest bar. 8 and 9 stay the filters.
        assert!(matches!(super::kind_of(Wid::Prog(0), 0), Some(Kind::ListSec(0))));
        assert!(matches!(super::kind_of(Wid::Prog(5), 0), Some(Kind::ListSec(5))));
        assert!(matches!(super::kind_of(Wid::Prog(6), 0), Some(Kind::ListSec(6))));
        assert!(matches!(super::kind_of(Wid::Prog(7), 0), Some(Kind::ListSec(7))));
        assert!(matches!(super::kind_of(Wid::Prog(8), 0), Some(Kind::ListShow(0))));
        assert!(matches!(super::kind_of(Wid::Prog(9), 0), Some(Kind::ListShow(1))));
    }

    #[test]
    fn warp_group_switches_once() {
        let mut m = Model::new();
        m.list_sec = 2;
        let mut span = 1.0;
        assert_eq!(m.warp_group, 0);
        let stamped = m.stamp();
        m.warp_group = 4;
        assert_ne!(m.stamp(), stamped, "a group change redraws with no world");
        m.warp_group = 0;
        assert_eq!(
            super::WARP_GROUPS.map(|(_, name)| name),
            ["Home Points", "Survival Guides", "Outpost warps", "Telepoints", "Waypoints",]
        );
        assert!(super::warp_unlocks(0) && super::warp_unlocks(1) && super::warp_unlocks(3) && super::warp_unlocks(4));
        assert!(!super::warp_unlocks(2), "outposts have no unlock bit");
        m.act(Kind::WarpGroup(1), None, &mut span);
        assert_eq!(m.warp_group, 1);
        assert!(m.warp_group_tapped);
        let mut cfg = crate::config::Config::default();
        m.persist_warp_group(&mut cfg);
        assert_eq!(cfg.thor_warp_group, 1);
        assert!(!m.warp_group_tapped);
        m.warp_group = 2;
        m.persist_warp_group(&mut cfg);
        assert_eq!(cfg.thor_warp_group, 1, "a frame that was not a tap does not write");
        m.act(Kind::WarpGroup(9), None, &mut span);
        assert_eq!(m.warp_group, 0, "an unknown group is home points");
        m.act(Kind::WarpGroup(2), None, &mut span);
        assert_eq!(m.warp_group, 2);
        m.act(Kind::WarpGroup(3), None, &mut span);
        assert_eq!(m.warp_group, 3);
        m.act(Kind::WarpGroup(4), None, &mut span);
        assert_eq!(m.warp_group, 4);
    }

    #[test]
    fn warp_wake_changes_when_names_or_the_point_table_arrive() {
        let point = 0x51u64;
        let waiting = super::progress_hash(7, 2, false, false, false, point);
        assert_ne!(super::progress_hash(7, 2, false, true, false, point), waiting, "names");
        assert_ne!(super::progress_hash(7, 2, false, false, true, point), waiting, "item info");
        // A second mix of the same bits cancels them, which is the page that stays on its placeholder.
        let bits = super::loaded_bits(true, true);
        assert_eq!(super::progress_hash(7, 2, false, true, true, point ^ bits), waiting);
        assert!(super::point_kept(Some(false), true));
        assert!(super::point_kept(None, true), "not yet is still missing");
        assert!(!super::point_kept(Some(true), true));
        assert!(super::point_kept(Some(true), false));
    }

    #[test]
    fn outpost_rows_name_the_missing_status_and_offer_no_travel() {
        let rows = super::outpost_rows(|id| format!("R{id}"));
        assert!(rows.iter().any(|r| r.text == super::super::thor_lists::OUTPOST_STATUS));
        assert!(rows.iter().all(|r| r.go.is_none() && r.star.is_none()));
        let nations = rows.iter().filter(|r| r.text == "R0" || r.text == "R1" || r.text == "R2").count();
        assert_eq!(nations, 3);
        let regions = super::super::thor_lists::OUTPOST_REGIONS.len() * 3;
        assert_eq!(
            rows.iter()
                .filter(|r| r.text.starts_with('R') && r.text != "R0" && r.text != "R1" && r.text != "R2")
                .count(),
            regions
        );
    }

    #[test]
    fn key_items_fits_the_narrow_layout() {
        let layout = thor_logic::screen_layout([720, 720], 3.0);
        let body = layout.body[2];
        let label = "Key Items";
        let w = super::button_w(label, body);
        let room = (w - 8.0).max(1.0);
        let glyphs = thor_logic::GLYPH * label.chars().count() as f32;
        assert!(body >= w, "the narrow page is {body} wide and the button is {w}");
        assert!(glyphs <= room, "Key Items is {glyphs}px in a {room}px button");
        assert!(super::PROGRESS_SECTIONS.iter().any(|&(_, name)| name == "Key Items"));
    }

    #[test]
    fn pad_reaches_warp_chips_and_rows() {
        let mut m = Model::new();
        m.tab = thor_logic::PROGRESS_TAB;
        m.list_sec = 2;
        m.warp_group = 0;
        m.progress_tab = true;
        m.list_btns = vec![(2, [8.0, 8.0, 72.0, 22.0]), (8, [8.0, 64.0, 48.0, 22.0])];
        m.warp_chips = vec![(0, [8.0, 36.0, 110.0, 22.0]), (1, [124.0, 36.0, 140.0, 22.0])];
        m.guide_btns = vec![(3, 0, [8.0, 110.0, 22.0, 22.0])];
        let layout = thor_logic::screen_layout([720, 720], 2.0);
        let ws = m.page_widgets(&layout, &m.focus_in(), &[]);
        assert!(!ws.iter().any(|w| matches!(w.id, Wid::List)), "the list rect must not trap the pad");
        assert!(thor_focus::connected(&ws), "pad focus is split");
        assert!(
            reaches(&ws, |id| matches!(id, Wid::Warp(0))),
            "from {:?} the pad never reaches a group chip",
            ws.first().map(|w| w.id)
        );
        assert!(
            reaches(&ws, |id| matches!(id, Wid::Guide(3, 0))),
            "from {:?} the pad never reaches a row",
            ws.first().map(|w| w.id)
        );
        let row = ws.iter().position(|w| matches!(w.id, Wid::Guide(3, 0))).expect("the home point row");
        let up = thor_focus::step(&ws, row, thor_focus::Dir::Up).expect("something is above the row");
        assert!(matches!(ws[up].id, Wid::Warp(_) | Wid::Prog(_)), "up from the row landed on {:?}", ws[up].id);

        m.warp_group = 2;
        m.guide_btns.clear();
        let ws = m.page_widgets(&layout, &m.focus_in(), &[]);
        assert!(ws.iter().any(|w| matches!(w.id, Wid::Warp(_))));
        assert!(ws.iter().all(|w| !matches!(w.id, Wid::Guide(_, _))), "outposts have no travel row");
        assert!(thor_focus::connected(&ws));

        m.warp_group = 3;
        m.guide_btns = vec![(1, 0, [8.0, 110.0, 22.0, 22.0])];
        let ws = m.page_widgets(&layout, &m.focus_in(), &[]);
        assert!(ws.iter().all(|w| !matches!(w.id, Wid::Guide(_, _))), "telepoints have no star or travel");
    }

    fn reaches(ws: &[thor_focus::Widget], pred: impl Fn(Wid) -> bool) -> bool {
        if ws.is_empty() {
            return false;
        }
        let mut seen = vec![false; ws.len()];
        let mut q = vec![0usize];
        seen[0] = true;
        while let Some(i) = q.pop() {
            if pred(ws[i].id) {
                return true;
            }
            for d in [thor_focus::Dir::Left, thor_focus::Dir::Right, thor_focus::Dir::Up, thor_focus::Dir::Down] {
                if let Some(n) = thor_focus::step(ws, i, d)
                    && !seen[n]
                {
                    seen[n] = true;
                    q.push(n);
                }
            }
        }
        false
    }

    #[test]
    fn renaming_a_pin_backspaces_the_name_only() {
        let mut m = Model::new();
        m.pin_edit = Some(0);
        m.pin_name = "Camp".into();
        m.backspace(None);
        assert_eq!(m.pin_name, "Cam");
        assert_eq!(m.keys_sent, 0, "Back while renaming does not reach the game");
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Back));
        m.tab = 0;
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [2.0, 2.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert_eq!(m.pin_name, "Ca", "a held Back repeats on the pin name");
        assert_eq!(m.keys_sent, 0);
    }

    /// Desktop keys while a pin name is open edit that name. Enter commits it. They do not open game chat.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn renaming_a_pin_from_the_desktop_keyboard_edits_the_pin() {
        let mut m = Model::new();
        m.map_pins.push(super::super::thor_map::Pin { x: 1.0, z: 2.0, colour: 0, name: "Camp".into() });
        m.pin_edit = Some(0);
        m.pin_name = "Camp".into();
        m.desktop_type(None, " 9");
        assert_eq!(m.pin_name, "Camp 9");
        m.desktop_enter(None);
        assert!(m.pin_edit.is_none());
        assert_eq!(m.map_pins[0].name, "Camp 9");
    }

    #[test]
    fn a_zone_change_clears_follow_state() {
        let _hold = super::super::thor_map::party_test_lock();
        let mut m = Model::new();
        m.world_zone = 104;
        m.track = Some(super::Tracked { how: 4, id: 1, name: "Pin".into(), x: 1.0, z: 2.0, known: true });
        m.guide = Some((1.0, 2.0));
        m.guide_path.push((0.0, 0.0));
        m.popup = Some(super::MapPopup {
            name: "A".into(),
            extra: String::new(),
            at: [0.0; 2],
            id: 1,
            monster: false,
            nm: false,
            x: 1.0,
            z: 2.0,
        });
        m.seen.push(super::super::thor_map::DotSeen {
            id: 1,
            name: "Goblin".into(),
            dist: 1.0,
            at: [0.0; 2],
            x: 1.0,
            z: 2.0,
            monster: true,
            nm: false,
            live: true,
            claimed: false,
            aggro: false,
        });
        m.zone_kinds.push(super::ZoneKind { name: "Goblin".into(), nm: false, x: 1.0, z: 2.0 });
        m.map_note = "Goblin is on Wide Scan.".into();
        m.map_note_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(4));
        m.map_area = [1.0, 2.0, 3.0, 4.0];
        m.map_xf = Some(super::super::thor_map::xform(
            &super::super::map::Region { zone: 104, key: 0, num: 0, flags: 0, scale: 1, ki: 1, file: 5, ox: 0, oy: 0 },
            [0.0, 0.0, 100.0, 100.0],
            512.0,
            [0.0, 0.0],
            (0.0, 0.0),
        ));
        super::super::thor_map::note_party(0x55, 104, 3.0, 4.0);
        m.left_zone();
        assert!(m.track.is_none());
        assert!(m.guide.is_none());
        assert!(m.guide_path.is_empty());
        assert!(m.popup.is_none());
        assert!(m.seen.is_empty());
        assert!(m.zone_kinds.is_empty());
        assert!(m.map_note.is_empty());
        assert!(m.map_note_until.is_none());
        assert!(m.map_xf.is_none());
        assert_eq!(m.map_area, [0.0; 4]);
        assert_eq!(super::super::thor_map::party_at(0x55, 104), None);
        m.world_zone = u16::MAX;
        m.map_xf = Some(super::super::thor_map::xform(
            &super::super::map::Region { zone: 104, key: 0, num: 0, flags: 0, scale: 1, ki: 1, file: 5, ox: 0, oy: 0 },
            [0.0, 0.0, 40.0, 40.0],
            512.0,
            [0.0, 0.0],
            (0.0, 0.0),
        ));
        m.seen.push(super::super::thor_map::DotSeen {
            id: 2,
            name: "Bee".into(),
            dist: 1.0,
            at: [0.0; 2],
            x: 0.0,
            z: 0.0,
            monster: true,
            nm: false,
            live: true,
            claimed: false,
            aggro: false,
        });
        m.popup = Some(super::MapPopup {
            name: "Bee".into(),
            extra: String::new(),
            at: [0.0; 2],
            id: 2,
            monster: true,
            nm: false,
            x: 0.0,
            z: 0.0,
        });
        m.clear_unmapped();
        assert!(m.map_xf.is_none() && m.seen.is_empty() && m.popup.is_none());
    }

    #[test]
    fn this_zone_reset_uses_the_zone_you_are_in() {
        let mut m = Model::new();
        m.pins_zone = 50;
        m.habitats.push(super::super::thor_map::Habitat {
            name: "Goblin".into(),
            points: vec![(0.0, 0.0)],
            hull: Vec::new(),
        });
        super::super::thor_map::ask_habitat_reset(1);
        m.take_habitat_reset(Some(104));
        assert_eq!(m.reset_zone, Some(104));
        assert_eq!(m.habitats.len(), 1, "another zone's open file is not wiped");
    }

    #[test]
    fn the_track_list_follows_a_kind_and_habitats_record_while_hidden() {
        let mut m = Model::new();
        m.show_habitats = false;
        m.zone_kinds.push(super::ZoneKind { name: "Bee".into(), nm: true, x: 3.0, z: 4.0 });
        m.track_listed(0);
        let t = m.track.as_ref().unwrap();
        assert_eq!(t.how, 3);
        assert_eq!(t.name, "Bee");
        m.seen.push(super::super::thor_map::DotSeen {
            id: 9,
            name: "Goblin".into(),
            dist: 2.0,
            at: [0.0; 2],
            x: 10.0,
            z: 12.0,
            monster: true,
            nm: false,
            live: true,
            claimed: false,
            aggro: false,
        });
        m.record_habitats();
        assert!(m.habitats.iter().any(|k| k.name == "Goblin"), "the shade toggle does not stop recording");
    }

    #[test]
    fn a_scrolled_pin_row_does_not_cover_the_header() {
        let list = [0.0, 24.0, 200.0, 100.0];
        let row = [2.0, 14.0, 80.0, 20.0];
        let hit = menu_hit(list, row).expect("partial row");
        assert!(hit[1] >= list[1], "the hit starts at the list, not in the header");
        assert!(menu_hit(list, [2.0, 0.0, 80.0, 20.0]).is_none());
    }

    #[test]
    fn wiki_hides_while_the_menu_or_help_is_open() {
        let mut m = Model::new();
        m.tab = 5;
        m.web = [1.0, 2.0, 10.0, 10.0];
        let up = m.take_wiki([100, 100], [100, 100], false);
        assert!(up.show);
        m.tab = 5;
        m.menu_open = true;
        assert!(!m.take_wiki([100, 100], [100, 100], true).show);
        assert!(m.menu_open);
        // A layout with no Menu button does not keep the WebView hidden.
        assert!(m.take_wiki([100, 100], [100, 100], false).show);
        assert!(!m.menu_open);
        m.menu_open = false;
        m.help = Some((1, 0, 0, false));
        assert!(!m.take_wiki([100, 100], [100, 100], false).show);
        m.help = None;
        m.server_menu = true;
        assert!(!m.take_wiki([100, 100], [100, 100], false).show, "a server menu hides the wiki page");
    }

    /// The trigger read is not taken twice inside 33 ms. The clock does not move on the refused call.
    #[test]
    fn a_trigger_read_is_not_taken_twice_inside_33_ms() {
        let mut m = Model::new();
        let t0 = std::time::Instant::now();
        assert!(m.take_cross_read(t0));
        assert!(!m.take_cross_read(t0 + std::time::Duration::from_millis(32)));
        assert_eq!(m.cross_reads, 1);
        assert!(m.take_cross_read(t0 + thor_cross::READ_GAP));
        assert_eq!(m.cross_reads, 2);
    }

    /// A tab change, the slot editor, an unload, and leaving the world each drop the held layer.
    #[test]
    fn cross_held_clears_on_tab_change_edit_and_unload() {
        let mut m = Model::new();
        m.cross_held = Some(thor_cross::Side::Lt);
        m.cross_cover = true;
        m.cross_cover_rect = Some([1.0, 2.0, 3.0, 4.0]);
        m.tab = thor_logic::CROSSBAR_TAB;
        m.change_tab(0, None);
        assert!(m.cross_held.is_none(), "a tab change drops the held layer");
        assert!(!m.cross_cover && m.cross_cover_rect.is_none(), "the card rect goes with the hold");

        m.cross_held = Some(thor_cross::Side::Rt);
        m.cross_bar(None, 2);
        assert_eq!(m.cross_edit, 2);
        assert!(m.cross_held.is_none(), "opening the editor drops the held layer");

        m.cross_held = Some(thor_cross::Side::Both);
        m.cross_loaded = true;
        m.cross_was_loaded = true;
        m.note_cross_loaded(false);
        assert!(m.cross_held.is_none(), "an unload drops the held layer");
        assert!(!m.cross_loaded);

        m.cross_held = Some(thor_cross::Side::Lt);
        m.cross_edit = 1;
        assert!(m.poll_cross_held_at(None, std::time::Instant::now()));
        assert!(m.cross_held.is_none(), "leaving the world drops the held layer");

        m.cross_force = false;
        m.cross_top_sent = Some(false);
        m.note_cross_loaded(true);
        assert!(m.cross_force, "a fresh Hotbars load refreshes slots this frame");
        assert!(m.cross_top_sent.is_none());
    }

    /// No world drops the previous character's mode and slots on this pass, not a second later.
    #[test]
    fn leaving_the_world_clears_the_crossbar_cache() {
        let mut m = Model::new();
        let now = std::time::Instant::now();
        m.cross_at = Some(now);
        m.cross_on = true;
        m.cross_pad = true;
        m.cross_who = "old".into();
        m.cross_held = Some(thor_cross::Side::Lt);
        let cfg = crate::config::Config::default();
        m.note_cross(&cfg, None, now);
        assert!(!m.cross_on);
        assert!(!m.cross_pad);
        assert!(m.cross_who.is_empty());
        assert!(m.cross_held.is_none());
    }

    /// While the overlay is up the wiki page is hidden, and it comes back when the layer is released.
    #[test]
    fn the_wiki_hides_while_the_overlay_is_held() {
        let mut m = Model::new();
        m.tab = 5;
        m.web = [0.0, 0.0, 100.0, 80.0];
        assert!(m.take_wiki([200, 100], [200, 100], false).show);
        m.cross_cover = true;
        assert!(!m.take_wiki([200, 100], [200, 100], false).show);
        m.cross_cover = false;
        assert!(m.take_wiki([200, 100], [200, 100], false).show);

        m.tab = 4;
        m.android_kb = true;
        m.ime_rect = [0.0, 0.0, 80.0, 24.0];
        assert!(m.take_ime([200, 100], [200, 100], false, true).show);
        m.cross_cover = true;
        assert!(!m.take_ime([200, 100], [200, 100], false, true).show, "the Android box hides with the overlay");
    }

    /// A tap on the card does not hit the control under it. A tap outside the card still does.
    #[test]
    fn a_tap_on_the_overlay_card_does_not_reach_the_control_under_it() {
        let mut m = Model::new();
        m.hits.push(([0.0, 0.0, 80.0, 20.0], Kind::Tab(1)));
        m.cross_held = Some(thor_cross::Side::Lt);
        m.cross_cover_rect = Some([10.0, 30.0, 40.0, 40.0]);
        assert!(matches!(m.hit([20.0, 40.0]), Some(Kind::CrossCover)));
        assert!(matches!(m.hit([5.0, 5.0]), Some(Kind::Tab(1))));
        m.clear_cross_held();
        assert!(m.cross_held.is_none() && m.cross_cover_rect.is_none() && !m.cross_cover);
        m.hits.push(([10.0, 30.0, 80.0, 40.0], Kind::Tab(2)));
        m.cross_cover_rect = Some([10.0, 30.0, 40.0, 40.0]);
        assert!(
            matches!(m.hit([20.0, 40.0]), Some(Kind::Tab(2))),
            "a rect without a held layer does not swallow the control under it"
        );
        m.tab = thor_logic::CROSSBAR_TAB;
        m.cross_held = Some(thor_cross::Side::Lt);
        assert!(matches!(m.hit([20.0, 40.0]), Some(Kind::Tab(2))), "the Crossbar tab does not keep the overlay card");
    }

    #[test]
    fn backspace_waits_for_a_tap_or_a_held_repeat() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.search = "abcd".into();
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Back));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let at =
            |m: &mut Model, t: std::time::Duration, ev: &[Touch], cfg: &mut crate::config::Config, span: &mut f32| {
                m.apply_at(None, cfg, ev, box_, box_, span, t0 + t);
            };
        let down = Touch::Down { id: 1, pos: [2.0, 2.0], tool: 1 };
        let ms = |n| std::time::Duration::from_millis(n);
        at(&mut m, ms(0), &[down], &mut cfg, &mut span);
        assert_eq!(m.search, "abcd", "finger-down does not delete");
        at(&mut m, ms(40), &[Touch::Move { id: 1, pos: [2.0, -28.0] }], &mut cfg, &mut span);
        assert_eq!(m.search, "abcd", "a drag off Back does not delete");
        at(&mut m, ms(50), &[Touch::Up { id: 1, pos: [2.0, -28.0] }], &mut cfg, &mut span);
        assert_eq!(m.search, "abcd");
        assert!(m.press.is_none(), "a drag release clears the pressed key");

        at(&mut m, ms(80), &[down], &mut cfg, &mut span);
        at(&mut m, ms(90), &[Touch::Up { id: 1, pos: [2.0, 2.0] }], &mut cfg, &mut span);
        assert_eq!(m.search, "abc", "a tap deletes once");

        at(&mut m, ms(100), &[down], &mut cfg, &mut span);
        at(&mut m, ms(200), &[], &mut cfg, &mut span);
        assert_eq!(m.search, "abc", "a short hold does not delete");
        at(&mut m, ms(500), &[], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "repeat starts at 380 ms");
        at(&mut m, ms(550), &[], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "the repeat waits out its gap");

        // The held finger lifts. Two taps in one batch then delete twice.
        let up = Touch::Up { id: 1, pos: [2.0, 2.0] };
        at(&mut m, ms(580), &[up], &mut cfg, &mut span);
        m.search = "abcd".into();
        at(&mut m, ms(600), &[down, up, down, up], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "two quick taps delete two");

        // The second thumb lands before the first lifts. Each one still deletes.
        m.search = "abcd".into();
        let other = Touch::Down { id: 2, pos: [2.0, 2.0], tool: 1 };
        let other_up = Touch::Up { id: 2, pos: [2.0, 2.0] };
        at(&mut m, ms(700), &[down, other, up, other_up], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "two overlapping taps delete two");
    }

    #[test]
    fn press_clears_when_the_finger_lifts() {
        let mut m = Model::new();
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let layout = [100, 100];
        let screen = [100, 100];
        let down = Touch::Down { id: 1, pos: [4.0, 4.0], tool: 1 };
        m.apply(None, &mut cfg, &[down], layout, screen, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('q'))));
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [4.0, -16.0] }], layout, screen, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('q'))));
        m.apply(None, &mut cfg, &[Touch::Up { id: 1, pos: [4.0, -16.0] }], layout, screen, &mut span);
        assert!(m.press.is_none());
    }

    #[test]
    fn a_short_tap_is_not_a_swipe_and_a_drag_inserts_the_word() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [10.0, 10.0] }],
            [100, 100],
            [100, 100],
            &mut span,
        );
        assert_eq!(m.search, "a");
        assert!(m.swipe_word.is_empty());

        m.search.clear();
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [9.0, 0.0];
        m.swipe_a = [0.5, 1.0];
        m.swipe_key = 1.0;
        m.swiping = true;
        m.trail = crate::client::swipe::trace("cure");
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "cure ");
        m.swiping = true;
        m.trail = crate::client::swipe::trace("haste");
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "cure haste ", "a second swipe keeps the space");
        m.search = "hi".into();
        m.swiping = true;
        m.trail = crate::client::swipe::trace("cure");
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "hi cure ");
        assert!(!m.swipe_alts.is_empty());
        let alt = m.swipe_alts[0].clone();
        m.act(Kind::Swipe(0), None, &mut span);
        assert!(m.search.starts_with("hi "), "chip replaces the word: {} -> {}", m.search, alt);
        assert!(m.search.contains(&format!("{alt} ")));
        assert!(!m.search.contains("cure "));
    }

    #[test]
    fn a_swipe_trail_follows_the_finger() {
        let mut m = Model::new();
        m.tab = 4;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(m.swiping);
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [30.0, 10.0] }], box_, box_, &mut span);
        assert_eq!(m.trail.last().copied(), Some([30.0, 10.0]));
    }

    #[test]
    fn scrolled_anchors_follow_the_keys_on_screen() {
        let layout = thor_logic::screen_layout([800, 480], 2.5);
        let area = [0.0, 0.0, layout.body[2].max(280.0), layout.target * 2.2];
        let placed = thor_logic::keys_layout(&layout, area, true, false, 0);
        assert!(placed.max_scroll > 1.0, "a short search keyboard scrolls");
        let center = |ch: char| {
            placed
                .keys
                .iter()
                .find(|(id, _)| *id == thor_logic::KeyId::Char(ch))
                .map(|(_, r)| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5])
                .unwrap_or([0.0; 2])
        };
        let (q, p, a) = (center('q'), center('p'), center('a'));
        let row = a[1] - q[1];
        assert!(row > 1.0, "q {q:?} a {a:?}");
        let mut m = Model::new();
        m.key_scroll = row;
        m.note_swipe_anchors(&placed);
        assert!((m.swipe_q[1] - (q[1] - row)).abs() < 0.2, "anchor {:?}", m.swipe_q);
        assert!((m.swipe_p[1] - (p[1] - row)).abs() < 0.2, "anchor {:?}", m.swipe_p);
        // The finger is on the Q row as drawn, one row above the unscrolled centres.
        let drawn_q = [q[0], q[1] - row];
        let drawn_p = [p[0], p[1] - row];
        let mapped = swipe::from_layout(&[drawn_q, drawn_p], m.swipe_q, m.swipe_p, m.swipe_a);
        assert_eq!(mapped.len(), 2, "mapped {mapped:?}");
        assert!(mapped[0][1].abs() < 0.2, "Q row stays y 0, got {mapped:?}");
        assert!((mapped[1][0] - 9.0).abs() < 0.2, "P stays 9 keys across, got {mapped:?}");
    }

    #[test]
    fn a_vertical_drag_scrolls_an_overflowing_keyboard() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.keys_overflow = true;
        m.key_max = 80.0;
        m.swipe_key = 20.0;
        m.hits.push(([0.0, 0.0, 40.0, 50.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let down = Touch::Down { id: 1, pos: [10.0, 40.0], tool: 1 };
        m.apply(None, &mut cfg, &[down], box_, box_, &mut span);
        // 0.3.1: a keyboard that scrolls does not swipe at all, so a drag never types a word.
        assert!(!m.swiping, "no swipe on a scrolling keyboard");

        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.keys_overflow = true;
        m.key_max = 80.0;
        m.swipe_key = 20.0;
        m.hits.push(([0.0, 0.0, 40.0, 50.0], Kind::Char('q')));
        // Down, slide, and up in one batch. The scroll must not type the key.
        m.apply(
            None,
            &mut cfg,
            &[down, Touch::Move { id: 1, pos: [11.0, 10.0] }, Touch::Up { id: 1, pos: [11.0, 10.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.swiping, "a vertical drag is the scroll");
        assert!(m.trail.is_empty());
        assert!(m.key_scroll > 0.0, "scroll {}", m.key_scroll);
        assert!(m.press.is_none(), "the flick does not leave the key highlighted");
        assert!(m.search.is_empty(), "the scroll is not decoded");
    }

    #[test]
    fn a_second_pointer_cancels_a_swipe() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('q')));
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [9.0, 0.0];
        m.swipe_a = [0.5, 1.0];
        m.swipe_key = 1.0;
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(m.swiping);
        assert_eq!(m.swipe_ptr, 1);
        // The first finger has slid, so the second is not a rollover. Both moving drops the word.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Move { id: 1, pos: [40.0, 10.0] },
                Touch::Down { id: 2, pos: [10.0, 40.0], tool: 1 },
                Touch::Move { id: 2, pos: [40.0, 40.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.swiping);
        assert!(m.trail.is_empty());
        assert!(m.search.is_empty(), "a second finger does not insert the partial word");

        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('q')));
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Move { id: 1, pos: [40.0, 10.0] },
                Touch::Down { id: 4, pos: [12.0, 40.0], tool: 1 },
                Touch::Move { id: 4, pos: [40.0, 40.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.swiping);
        assert!(m.search.is_empty(), "a different pointer does not finish the swipe");
    }

    #[test]
    fn swipe_chips_clear_when_the_line_changes() {
        let mut span = 1.0;
        let mut m = Model::new();
        let prime = |m: &mut Model| {
            m.tab = 5;
            m.search_on = true;
            m.swipe = true;
            m.search.clear();
            m.insert_swipe(None, vec!["cure".into(), "cute".into()]);
            assert_eq!(m.search, "cure ");
            assert_eq!(m.swipe_word, "cure ");
            assert_eq!(m.swipe_alts, vec!["cute".to_string()]);
        };
        prime(&mut m);
        m.act(Kind::Char('x'), None, &mut span);
        assert!(m.swipe_alts.is_empty());
        assert!(m.swipe_word.is_empty());
        assert_eq!(m.search, "cure x");
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.act(Kind::Swipe(0), None, &mut span);
        assert_eq!(m.search, "cure x", "a chip does not rewrite text that was typed after the swipe");

        prime(&mut m);
        m.act(Kind::Back, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert_eq!(m.search, "cure");

        prime(&mut m);
        m.act(Kind::Enter, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());

        prime(&mut m);
        m.act(Kind::Channel(1), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());

        prime(&mut m);
        m.act(Kind::Tab(2), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert_eq!(m.tab, 2);

        prime(&mut m);
        m.recent = vec!["/wave".into()];
        m.swipe_hold = vec![vec!["later".into()]];
        m.act(Kind::Recent(0), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty() && m.swipe_hold.is_empty());

        prime(&mut m);
        m.pins = vec!["/wave".into()];
        m.act(Kind::Pin(0), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());

        prime(&mut m);
        m.act(Kind::Search, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert!(m.search_on);

        prime(&mut m);
        m.search = "cure".into();
        m.act(Kind::WikiGo, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert!(!m.search_on);

        prime(&mut m);
        m.links = vec!["A Quest".into()];
        m.act(Kind::Quest(0), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
    }

    #[test]
    fn a_tell_name_swipe_has_no_space() {
        let mut m = Model::new();
        m.tell = Some(String::new());
        m.insert_swipe(None, vec!["bob".into()]);
        assert_eq!(m.tell.as_deref(), Some("bob"));
        let long = "a".repeat(20);
        m.tell = Some(String::new());
        m.insert_swipe(None, vec![long.clone()]);
        assert_eq!(m.tell.as_deref(), Some(long.as_str()), "the trailing space must not eat the last character");
        m.tell = Some("hi".into());
        m.insert_swipe(None, vec!["bob".into()]);
        assert_eq!(m.tell.as_deref(), Some("bob"), "a swipe replaces the partial name");
        m.tell = Some("Bo".into());
        m.insert_swipe(None, vec!["bob".into()]);
        assert_eq!(m.tell.as_deref(), Some("bob"), "a prefix is completed by the swipe word");
    }

    #[test]
    fn symbol_page_does_not_focus_swipe_chips() {
        let mut m = Model::new();
        m.tab = 4;
        m.swipe = true;
        m.swipe_alts = vec!["cute".into(), "cure".into(), "core".into()];
        m.sym = true;
        let page = m.focus_in();
        assert_eq!(page.swipes, 0);
        let layout = thor_logic::screen_layout([1240, 1080], 2.0);
        let ws = thor_focus::widgets(&layout, &page);
        assert!(ws.iter().all(|w| !matches!(w.id, Wid::Swipe(_))));
        m.sym = false;
        let page = m.focus_in();
        assert_eq!(page.swipes, 3);
        let ws = thor_focus::widgets(&layout, &page);
        assert!(ws.iter().any(|w| matches!(w.id, Wid::Swipe(_))));
    }

    #[test]
    fn the_auto_scan_button_cycles_and_is_saved_with_the_thor_settings() {
        let mut cfg = crate::config::Config::default();
        assert_eq!(cfg.thor_auto_scan, 0, "a fresh config starts with Auto Wide Scan off");
        let mut m = Model::new();
        m.tab = 0;
        let mut span = 160.0;
        let mut tap = |m: &mut Model, cfg: &mut crate::config::Config| {
            m.hits.clear();
            m.hits.push(([0.0, 0.0, 60.0, 30.0], Kind::AutoScan));
            let down = Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 };
            m.apply(None, cfg, &[down], [200, 200], [200, 200], &mut span);
            m.apply(None, cfg, &[Touch::Up { id: 0, pos: [10.0, 10.0] }], [200, 200], [200, 200], &mut span);
        };
        let h0 = m.stamp();
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (15, 15));
        assert_ne!(m.stamp(), h0, "the button redraws");
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (20, 20));
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (0, 0));
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (15, 15));
        // An old in-memory 30 is read as 20 s, so the next tap is Off.
        cfg.thor_auto_scan = 30;
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (0, 0));
        // A config changed elsewhere shows on the next pass; an old 30 shows as 20.
        cfg.thor_auto_scan = 20;
        m.apply(None, &mut cfg, &[], [200, 200], [200, 200], &mut span);
        assert_eq!(m.auto_scan, 20);
        cfg.thor_auto_scan = 30;
        m.apply(None, &mut cfg, &[], [200, 200], [200, 200], &mut span);
        assert_eq!(m.auto_scan, 20);

        // Saved and read back; a config without the field (fresh or older) gets Off.
        let dir = std::env::temp_dir().join(format!("vana-thor-autoscan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, b"{}").unwrap();
        assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, 0);
        cfg.thor_auto_scan = 0;
        cfg.save_to(&path).unwrap();
        assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, 0);
        // A config saved by 0.3.8 with the old 30 s step loads as 20 s.
        std::fs::write(&path, br#"{"thor_auto_scan":30}"#).unwrap();
        assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, 20);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lot_or_pass_press_changes_the_frame_hash() {
        let mut m = Model::new();
        let idle = m.stamp();
        m.press = Some(Kind::RowBubble(2, 0));
        let row = m.stamp();
        assert_ne!(row, idle, "a treasure-row press repaints");
        m.press = Some(Kind::RowBubble(2, 1));
        assert_ne!(m.stamp(), row, "Pass is not Lot");
        m.press = Some(Kind::Bubble(0));
        let card = m.stamp();
        assert_ne!(card, idle, "the card's Lot repaints");
        assert_ne!(card, row, "the card's Lot is not a row button");
        m.press = None;
        assert_eq!(m.stamp(), idle, "lifting the finger repaints");
    }

    #[test]
    fn holding_the_cards_lot_or_pass_keeps_it_shown() {
        let mut m = Model::new();
        let pick = PoolPick { slot: 1, item: 8, start: 2 };
        m.card_pick = Some(pick);
        m.loot_painted = Some(pick);
        m.down_at = Some(std::time::Instant::now());
        m.press = Some(Kind::Bubble(0));
        assert!(m.loot_gate(None).shows(), "Lot held");
        m.press = Some(Kind::Bubble(1));
        assert!(m.loot_gate(None).shows(), "Pass held");
        m.press = Some(Kind::RowBubble(0, 0));
        assert!(!m.loot_gate(None).shows(), "a row button still hides the card");
        m.press = Some(Kind::Bubble(0));
        m.loot_painted = None;
        assert!(!m.loot_gate(None).shows(), "Lot does not keep a card that is not already up");
        m.loot_painted = Some(pick);
        m.press = None;
        assert!(!m.loot_gate(None).shows(), "a finger that is not on Lot or Pass hides the card");
    }

    #[test]
    fn the_loot_card_changes_the_frame_hash() {
        let mut m = Model::new();
        let h0 = m.stamp();
        m.loot_bits = 1;
        assert_ne!(m.stamp(), h0, "showing the card redraws");
        let shown = m.stamp();
        m.loot_bits = 1 | (4u64 << 16) | (9u64 << 32);
        assert_ne!(m.stamp(), shown, "the next item redraws");
        let pick = PoolPick { slot: 1, item: 4, start: 9 };
        let two = card_bits(true, Some(pick), 2);
        let three = card_bits(true, Some(pick), 3);
        assert_ne!(two, three, "1/N redraws when another drop is waiting");
        assert_eq!(card_bits(false, Some(pick), 3), 0);
        m.loot_bits = two;
        let counted = m.stamp();
        m.loot_bits = three;
        assert_ne!(m.stamp(), counted);
    }

    #[test]
    fn a_second_loot_card_press_keeps_the_treasure_selection() {
        let mut m = Model::new();
        let kept = PoolPick { slot: 4, item: 9, start: 3 };
        let shown = PoolPick { slot: 1, item: 8, start: 2 };
        m.pool_at = Some(kept);
        m.loot_painted = Some(shown);
        m.bubble_press(None, true);
        assert_eq!(m.pool_at, Some(kept), "a press puts the Treasure selection back");
        assert!(m.loot_held);
        m.loot_painted = Some(PoolPick { slot: 2, item: 7, start: 6 });
        m.bubble_press(None, true);
        assert_eq!(m.pool_at, Some(kept), "the next press waits until the card is drawn again");
    }

    #[test]
    fn a_row_bubble_press_keeps_the_treasure_selection() {
        let mut m = Model::new();
        let kept = PoolPick { slot: 4, item: 9, start: 3 };
        let shown = PoolPick { slot: 1, item: 8, start: 2 };
        m.pool_at = Some(kept);
        m.row_paint[1] = Some(shown);
        m.row_bubble_press(None, 1, false);
        assert_eq!(m.pool_at, Some(kept), "a row bubble puts the Treasure selection back");
        assert!(m.row_held[1]);
        m.row_bubble_press(None, 1, true);
        assert_eq!(m.pool_at, Some(kept), "the next press waits until the row is drawn again");
        assert!(!m.row_held[0]);
    }

    #[test]
    fn a_slot_replaced_while_pressed_refuses_on_lift() {
        let mut m = Model::new();
        let shown = PoolPick { slot: 1, item: 8, start: 2 };
        let dropped = PoolPick { slot: 1, item: 9, start: 4 };
        m.row_paint[1] = Some(shown);
        m.row_held[1] = true;
        m.down_at = Some(std::time::Instant::now());
        m.press = Some(Kind::RowBubble(1, 0));
        let layout = thor_logic::screen_layout([1240, 1080], 2.0);
        let mut gu = super::super::game_ui::GameUi::with_font(crate::dat::font::Font::mono(8));
        m.treasure_page(&mut gu, None, &layout);
        assert_eq!(m.row_paint[1], Some(shown), "a paint during the hold keeps the item the row drew");
        assert!(m.row_held[1], "the paint does not arm the row again while the finger is down");

        // The press has not fired yet. The pool now holds a different drop in that slot.
        m.row_held[1] = false;
        let mut picks = [None; 10];
        picks[1] = Some(dropped);
        m.paint_row_picks(&picks);
        assert_eq!(m.row_paint[1], Some(shown), "the new drop does not replace the item under the finger");
        let slot = crate::client::thor_loot::PoolSlot {
            index: 1,
            state: 2,
            item: dropped.item,
            qty: 1,
            start: dropped.start,
            seen: None,
            acted: 0,
            own_lot: 0,
            high_lot: 0,
            high_name: String::new(),
        };
        assert!(!m.row_bubble_on(1, false, &[slot.clone()], None), "the lift refuses the item that replaced it");
        let mut probe = Model::new();
        probe.row_paint[1] = Some(dropped);
        assert!(
            probe.row_bubble_on(1, false, &[slot], None),
            "that same drop would lot once a paint is allowed to draw it"
        );

        m.down_at = None;
        m.press = None;
        m.paint_row_picks(&picks);
        assert_eq!(m.row_paint[1], Some(dropped), "once the finger is up, the next paint draws the new drop");
        assert!(!m.row_held[1], "that paint arms the row again");
    }

    #[test]
    fn leaving_treasure_drops_the_pool_rows() {
        let mut m = Model::new();
        m.tab = thor_logic::TREASURE_TAB;
        m.pool_rows.push(PoolRowHit {
            slot: 1,
            body: [4.0, 40.0, 80.0, 24.0],
            lot: [40.0, 40.0, 20.0, 20.0],
            pass: [0.0; 4],
        });
        m.row_paint[1] = Some(PoolPick { slot: 1, item: 8, start: 2 });
        m.change_tab(0, None);
        assert_eq!(m.tab, 0);
        assert!(m.pool_rows.is_empty(), "a row from Treasure is not a hit on the next tab");
        assert!(m.row_paint.iter().all(|p| p.is_none()));
        let slot = crate::client::thor_loot::PoolSlot {
            index: 1,
            state: 2,
            item: 8,
            qty: 1,
            start: 2,
            seen: None,
            acted: 0,
            own_lot: 0,
            high_lot: 0,
            high_name: String::new(),
        };
        assert!(!m.row_bubble_on(1, false, &[slot], None), "the lift cannot lot an item the player cannot see");
    }

    #[test]
    fn a_drag_on_a_row_bubble_scrolls_and_a_moved_lift_does_not_lot() {
        let mut m = Model::new();
        m.tab = thor_logic::TREASURE_TAB;
        m.page_max = 200.0;
        m.scroll = 10.0;
        m.press = Some(Kind::RowBubble(1, 0));
        m.row_paint[1] = Some(PoolPick { slot: 1, item: 8, start: 2 });
        m.scroll_by([0.0, -30.0], [200, 200], [200, 200]);
        assert!(m.scroll > 10.0, "a drag that starts on a bubble scrolls the list: {}", m.scroll);
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.release_primary(
            [0.0, 0.0],
            true,
            std::time::Instant::now(),
            None,
            &mut span,
            [200, 200],
            [200, 200],
            &mut cfg,
        );
        assert!(m.press.is_none());
        assert!(!m.row_held[1], "a moved lift never fires");
    }

    #[test]
    fn a_row_lot_moves_focus_to_that_row_or_the_next_lot() {
        let mut m = Model::new();
        let lot_all = Widget { id: Wid::Loot(0), rect: [0.0, 400.0, 40.0, 24.0] };
        let body = Widget { id: Wid::Pool(1), rect: [0.0, 40.0, 80.0, 24.0] };
        let next_lot = Widget { id: Wid::RowBubble(2, 0), rect: [200.0, 80.0, 24.0, 24.0] };
        m.focus = Some(Wid::RowBubble(1, 0));
        m.place_hand(&[lot_all, body, next_lot]);
        assert_eq!(m.focus, Some(Wid::Pool(1)), "the pad stays on the row that was lotted");

        m.focus = Some(Wid::RowBubble(1, 1));
        m.place_hand(&[lot_all, next_lot]);
        assert_eq!(m.focus, Some(Wid::RowBubble(2, 0)), "a row that has left moves to the next row's Lot");

        m.focus = Some(Wid::RowBubble(3, 0));
        let earlier = Widget { id: Wid::RowBubble(0, 0), rect: [200.0, 20.0, 24.0, 24.0] };
        m.place_hand(&[lot_all, earlier]);
        assert_eq!(m.focus, Some(Wid::RowBubble(0, 0)), "the last row's Lot goes to a Lot that is still drawn");
        assert_ne!(m.focus, Some(lot_all.id));
    }

    #[test]
    fn auto_scan_is_off_for_a_fresh_config_and_a_saved_value_is_kept() {
        assert_eq!(crate::config::Config::default().thor_auto_scan, 0);
        assert_eq!(Model::new().auto_scan, 0, "the button shows Off before the config is read");
        assert_eq!(thor_logic::auto_scan_label(0), "Scan Off");
        let dir = std::env::temp_dir().join(format!("vana-thor-public-autoscan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        // An existing player's config keeps the value it holds, including the old default.
        for v in [15u16, 20, 0] {
            std::fs::write(&path, format!(r#"{{"thor_auto_scan":{v}}}"#)).unwrap();
            assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, v);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turning_auto_scan_on_shows_the_botting_warning() {
        assert!(thor_logic::AUTO_SCAN_WARNING.contains("botting"));
        let mut cfg = crate::config::Config::default();
        let mut m = Model::new();
        m.tab = 0;
        let mut span = 160.0;
        let mut tap = |m: &mut Model, cfg: &mut crate::config::Config| {
            m.hits.clear();
            m.hits.push(([0.0, 0.0, 60.0, 30.0], Kind::AutoScan));
            let down = Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 };
            m.apply(None, cfg, &[down], [200, 200], [200, 200], &mut span);
            m.apply(None, cfg, &[Touch::Up { id: 0, pos: [10.0, 10.0] }], [200, 200], [200, 200], &mut span);
        };
        assert!(m.scan_note.is_none());
        let h0 = m.stamp();
        tap(&mut m, &mut cfg);
        assert_eq!(cfg.thor_auto_scan, 15);
        assert!(m.scan_note.is_some(), "Off -> on warns");
        assert_ne!(m.stamp(), h0, "the warning draws");
        tap(&mut m, &mut cfg);
        assert_eq!(cfg.thor_auto_scan, 20);
        assert!(m.scan_note.is_some(), "15 s -> 20 s keeps the warning that is up");
        tap(&mut m, &mut cfg);
        assert_eq!(cfg.thor_auto_scan, 0);
        assert!(m.scan_note.is_none(), "Off clears it");
        // It times out on a later pass.
        tap(&mut m, &mut cfg);
        m.scan_note = Some(std::time::Instant::now());
        m.apply(None, &mut cfg, &[], [200, 200], [200, 200], &mut span);
        assert!(m.scan_note.is_none(), "the warning goes after its time");
    }

    #[test]
    fn the_nm_filter_alone_shows_an_nm() {
        // NM on, Mob off: the NM still shows. NM off hides it even with Mob on.
        assert!(dot_shown(Mark::Mob, true, 8));
        assert!(dot_shown(Mark::Ours, true, 8 | 1));
        assert!(!dot_shown(Mark::Mob, true, 4));
        assert!(!dot_shown(Mark::Mob, false, 8));
        assert!(dot_shown(Mark::Mob, false, 4));
    }

    fn camp_spot(id: &str, kind: &str) -> thor_page::Spot {
        thor_page::Spot {
            op: "list".into(),
            id: id.into(),
            zone: 101,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            r: 40.0,
            lo: 1,
            hi: 5,
            name: id.into(),
            kind: kind.into(),
            on: true,
            dist: 1.0,
            bots: 0,
        }
    }

    #[test]
    fn a_camp_name_asked_on_gm_lands_on_camps_as_a_tab_change() {
        // Asked on GM: Camps opens as a tab change does, at its top and refreshed.
        let mut m = Model::new();
        m.tab = thor_logic::GM_TAB;
        m.scroll = 120.0;
        m.open_ask(None, thor_page::Ask::CampName, String::new());
        m.ask_text = "creek".into();
        m.enter(None);
        assert_eq!(m.tab, thor_logic::CAMPS_TAB);
        assert_eq!(m.camp_name, "creek");
        assert_eq!(m.scroll, 0.0, "not GM's scroll");
        assert!(m.camp.status.is_empty(), "opening Camps does not send the list");
        assert!(m.hits_stale);
        // Asked on Camps: back where it was, as before (no second refresh, the scroll kept).
        let mut m = Model::new();
        m.tab = thor_logic::CAMPS_TAB;
        m.scroll = 40.0;
        m.open_ask(None, thor_page::Ask::CampName, String::new());
        m.ask_text = "ridge".into();
        m.enter(None);
        assert_eq!((m.tab, m.scroll), (thor_logic::CAMPS_TAB, 40.0));
        assert!(m.camp.status.is_empty());
        // A GM prompt returns to GM unchanged.
        let mut m = Model::new();
        m.tab = thor_logic::GM_TAB;
        m.scroll = 30.0;
        m.open_ask(None, thor_page::Ask::Spawn, String::new());
        m.ask_text = "12".into();
        m.enter(None);
        assert_eq!((m.tab, m.scroll), (thor_logic::GM_TAB, 30.0));
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn a_spot_tap_in_a_stale_batch_lands() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.camp.spots = vec![camp_spot("gm-1", "gm"), camp_spot("1842", "built")];
        // Camps opened in this batch; the new spot has no slot yet (never painted).
        m.spot_slots = vec!["gm-1".into()];
        m.tab = thor_logic::CAMPS_TAB;
        m.hits_stale = true;
        let hits = [thor_page::SpotHit { slot: 0, gm: true }, thor_page::SpotHit { slot: 1, gm: false }];
        let ws = thor_focus::widgets_at(&sl, &m.focus_in(), &hits);
        let centre = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        for (slot, sub) in [(0u8, 0u8), (0, 3), (1, 0)] {
            let r = ws.iter().find(|w| w.id == Wid::Spot(slot, sub)).map(|w| w.rect).expect("on screen");
            let k = m.fresh_hit(centre(r), screen, None);
            assert!(matches!(k, Some(Kind::Spot(s, a)) if s == slot && a == sub), "{slot}/{sub}");
        }
        // The slot it named is the one the tap acts on.
        m.press_spot(None, 1, 0);
        assert_eq!(m.camp.status, "Commands send once you are in game.");
    }

    #[test]
    fn the_sort_hint_strip_is_not_the_row_beneath() {
        let mut m = Model::new();
        let list = [0.0, 100.0, 400.0, 300.0];
        m.hits.push((list, Kind::List));
        // The last row runs under the foot strip.
        m.hits.push(([0.0, 370.0, 400.0, 30.0], Kind::Item(0, 5)));
        let r = m.pack_foot_hit(list);
        assert_eq!(r, thor_logic::pack_hint_foot(list));
        let p = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        assert!(matches!(m.hit(p), Some(Kind::List)), "a tap on the hint opens no item");
        // Above the strip the row is still the row.
        assert!(matches!(m.hit([200.0, r[1] - 2.0]), Some(Kind::Item(0, 5))));
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn a_spot_button_keeps_the_id_it_was_drawn_with() {
        let mut m = Model::new();
        m.camp.spots = vec![camp_spot("gm-9", "gm"), camp_spot("gm-1", "gm")];
        // Drawn when gm-1 was row 0. A reply then put gm-9 first.
        m.spot_slots = vec!["gm-1".into(), "gm-9".into()];
        m.press_spot(None, 0, 3);
        assert_eq!(m.pending, Some(thor_page::Pending::Remove("gm-1".into())));

        let mut m = Model::new();
        m.camp.spots = vec![camp_spot("1842", "built")];
        m.spot_slots = vec!["1842".into()];
        m.press_spot(None, 0, 2);
        assert!(m.pending.is_none());
        assert!(m.camp.status.is_empty(), "radius is not offered on a built spot");
        m.press_spot(None, 0, 0);
        assert_eq!(m.camp.status, "Commands send once you are in game.");

        // Slots left by spots that have gone are reused. A button still on screen keeps its slot.
        let mut m = Model::new();
        m.spot_slots = (0..255).map(|i| format!("old-{i}")).collect();
        m.camp.spots = vec![camp_spot("new-1", "gm")];
        let hits = m.spot_hits();
        assert_eq!(hits.len(), 1);
        assert_eq!(m.spot_slots[hits[0].slot as usize], "new-1");
        m.press_spot(None, hits[0].slot, 3);
        assert_eq!(m.pending, Some(thor_page::Pending::Remove("new-1".into())));

        let mut m = Model::new();
        m.spot_slots = vec!["gone".into()];
        m.hits = vec![([0.0; 4], Kind::Spot(0, 0))];
        m.camp.spots = vec![camp_spot("new-1", "gm")];
        let hits = m.spot_hits();
        assert_eq!(m.spot_slots[0], "gone", "a drawn button still names the spot it was drawn for");
        assert_eq!(m.spot_slots[hits[0].slot as usize], "new-1");
        assert_ne!(hits[0].slot, 0);
    }

    #[test]
    fn spot_slots_are_reclaimed_once_per_pass() {
        let mut m = Model::new();
        m.spot_slots = vec!["gone".into()];
        m.camp.spots = (0..200).map(|i| camp_spot(&format!("id-{i}"), "gm")).collect();
        m.reclaim_n = 0;
        let hits = m.spot_hits();
        assert_eq!(hits.len(), 200);
        assert_eq!(m.reclaim_n, 1, "one reclaim for the whole list, not one per spot");
        assert_eq!(m.spot_slots[hits[0].slot as usize], "id-0");

        // The camps draw reclaims once, then looks each spot up.
        m.reclaim_n = 0;
        m.reclaim_slots();
        for spot in m.camp.spots.clone() {
            assert!(m.slot_for(&spot.id).is_some());
        }
        assert_eq!(m.reclaim_n, 1);
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn a_manual_refresh_clears_the_wait_and_only_the_actions_reply_fires_it() {
        let t0 = std::time::Instant::now();
        let sent = |line: &str| thor_page::on_say(line, false, 0, thor_page::Said::Sent);
        // Toggle A, then a manual Refresh goes out: that list is the refresh, nothing else is queued.
        let mut m = Model::new();
        let toggle = "/say !botcamp off gm-1 --json";
        m.after_send(toggle, sent(toggle), t0);
        assert_eq!(m.refresh_wait.as_ref().map(|w| w.op.as_str()), Some("off"));
        let list = format!("/say {}", thor_page::REFRESH);
        m.after_send(&list, sent(&list), t0);
        assert!(m.refresh_wait.is_none(), "the manual list clears the armed wait");
        assert!(m.camp.fresh);
        assert!(!m.fire_refresh(&["list".into()], t0));
        assert!(m.queued.is_empty(), "no second list");

        // An action's wait ignores list replies and fires on its own op.
        let mut m = Model::new();
        m.after_send(toggle, sent(toggle), t0);
        assert!(!m.fire_refresh(&["list".into()], t0), "a reply to an earlier list does not fire it");
        assert!(m.queued.is_empty());
        assert!(m.fire_refresh(&["off".into()], t0));
        assert_eq!(m.queued.len(), 1);
        assert!(m.queued[0].line.contains(thor_page::REFRESH));

        // A line that did not go out arms nothing.
        let mut m = Model::new();
        m.after_send(toggle, thor_page::on_say(toggle, false, 0, thor_page::Said::Handled), t0);
        assert!(m.refresh_wait.is_none(), "a mod took it: no reply is coming");
    }

    #[test]
    fn an_overflowing_keyboard_does_not_arm_a_swipe() {
        let mut m = Model::new();
        m.swipe = true;
        m.press = Some(Kind::Char('e'));
        m.keys_overflow = true;
        m.arm_swipe([10.0, 10.0], std::time::Instant::now());
        assert!(!m.swiping, "a scrolling keyboard keeps the drag for scrolling");
        m.keys_overflow = false;
        m.arm_swipe([10.0, 10.0], std::time::Instant::now());
        assert!(m.swiping, "a keyboard that fits still swipes");
    }

    #[test]
    fn a_new_press_finishes_the_swipe_already_on_the_keys() {
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [200u32, 200];
        let lay = |p: [f32; 2]| [p[0] * 10.0, p[1] * 10.0];
        let prime = |m: &mut Model| {
            m.tab = 5;
            m.search_on = true;
            m.swipe = true;
            // Layout is swipe space times ten, so a slide clears 12px and still decodes.
            m.swipe_q = [0.0, 0.0];
            m.swipe_p = [90.0, 0.0];
            m.swipe_a = [5.0, 10.0];
            m.swipe_key = 10.0;
            let start = lay(crate::client::swipe::trace("cure")[0]);
            m.hits.push(([start[0] - 4.0, start[1] - 4.0, 8.0, 8.0], Kind::Char('c')));
            m.hits.push(([8.0, 8.0, 6.0, 6.0], Kind::Char('a')));
        };
        let draw = |id: i32, then_new: bool, same_id: bool| -> Vec<Touch> {
            let path = crate::client::swipe::trace("cure");
            let mut ev = Vec::new();
            ev.push(Touch::Down { id, pos: lay(path[0]), tool: 1 });
            for p in path.iter().skip(1) {
                ev.push(Touch::Move { id, pos: lay(*p) });
            }
            ev.push(Touch::Up { id, pos: lay(*path.last().unwrap()) });
            if then_new {
                let nid = if same_id { id } else { id + 1 };
                ev.push(Touch::Down { id: nid, pos: [10.0, 10.0], tool: 1 });
            }
            ev
        };

        let mut m = Model::new();
        prime(&mut m);
        m.apply(None, &mut cfg, &draw(1, true, false), box_, box_, &mut span);
        assert!(m.search.contains("cure"), "the trail is decoded before the new press: {}", m.search);
        assert!(m.swiping, "the new press starts its own swipe");
        assert_eq!(m.trail, vec![[10.0, 10.0]]);

        // The lifted finger's last sample shares the batch with the new press.
        let mut m = Model::new();
        prime(&mut m);
        m.apply(None, &mut cfg, &draw(1, true, false), box_, box_, &mut span);
        assert!(m.search.contains("cure"), "the last sample is part of the old word: {}", m.search);
        assert_eq!(m.trail, vec![[10.0, 10.0]], "the old point is not the new swipe");

        // Android reuses pointer id 0. The new finger's sample stays off the word that just closed.
        let mut m = Model::new();
        prime(&mut m);
        let mut ev = draw(0, true, true);
        ev.push(Touch::Move { id: 0, pos: [1.5, 2.0] });
        m.apply(None, &mut cfg, &ev, box_, box_, &mut span);
        assert!(m.search.contains("cure"), "the new finger's point stayed off the old word: {}", m.search);
        assert_eq!(m.trail, vec![[10.0, 10.0], [1.5, 2.0]], "the new finger's point starts the new swipe");
    }

    #[test]
    fn a_tap_and_a_new_press_in_one_frame_types_each_key_once() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('a')));
        m.hits.push(([30.0, 0.0, 20.0, 20.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('a'))));
        // A's lift and B's down arrive together. B is held, and A is not typed twice.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Up { id: 0, pos: [10.0, 10.0] }, Touch::Down { id: 0, pos: [40.0, 10.0], tool: 1 }],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a");
        assert!(matches!(m.press, Some(Kind::Char('b'))));
        m.apply(None, &mut cfg, &[Touch::Up { id: 0, pos: [40.0, 10.0] }], box_, box_, &mut span);
        assert_eq!(m.search, "ab");
    }

    #[test]
    fn game_enter_drops_the_swipe() {
        let mut m = Model::new();
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.swipe_hold = vec![vec!["haste".into()]];
        m.drop_swipe_for_game_enter();
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty() && m.swipe_hold.is_empty());

        // Search is not that send. The swipe stays.
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.swipe_hold = vec![vec!["haste".into()]];
        m.drop_swipe_for_game_enter();
        assert_eq!(m.swipe_word, "cure ");
        assert_eq!(m.swipe_alts, vec!["cute".to_string()]);
        assert_eq!(m.swipe_hold, vec![vec!["haste".to_string()]]);

        let mut m = Model::new();
        m.tell = Some("bob".into());
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.swipe_hold = vec![vec!["haste".into()]];
        m.drop_swipe_for_game_enter();
        assert_eq!(m.swipe_word, "cure ");
        assert_eq!(m.swipe_hold.len(), 1);
    }

    #[test]
    fn one_frame_taps_type_hello_world() {
        use super::super::thor::{TouchEv, gesture_from_batch};
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let keys = ['h', 'e', 'l', 'o', 'w', 'r', 'd', ' '];
        for (i, ch) in keys.iter().enumerate() {
            let kind = if *ch == ' ' { Kind::Space } else { Kind::Char(*ch) };
            m.hits.push(([i as f32 * 24.0, 0.0, 20.0, 20.0], kind));
        }
        let phrase = "hello world";
        for ch in phrase.chars() {
            let i = keys.iter().position(|c| *c == ch).unwrap();
            let x = i as f32 * 24.0 + 10.0;
            let y = 10.0;
            let ev = gesture_from_batch(
                vec![
                    TouchEv { action: 0, id: 0, x, y, tool: 1, at: None },
                    TouchEv { action: 1, id: 0, x, y, tool: 1, at: None },
                ],
                false,
            );
            m.apply(None, &mut cfg, &ev, box_, box_, &mut span);
            assert!(m.press.is_none(), "the highlight stays up after {ch}");
            assert!(!m.swiping, "a tap must not leave a swipe armed after {ch}");
        }
        assert_eq!(m.search, phrase);
        assert!(m.swipe_word.is_empty(), "taps are not a swipe: {}", m.swipe_word);
    }

    #[test]
    fn quick_taps_in_one_batch_type_hello() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let keys = ['h', 'e', 'l', 'o'];
        for (i, ch) in keys.iter().enumerate() {
            m.hits.push(([i as f32 * 24.0, 0.0, 20.0, 20.0], Kind::Char(*ch)));
        }
        let mut batch = Vec::new();
        for ch in "hello".chars() {
            let i = keys.iter().position(|c| *c == ch).unwrap();
            let pos = [i as f32 * 24.0 + 10.0, 10.0];
            // One pointer id, reused, the way Android numbers a series of taps.
            batch.push(Touch::Down { id: 0, pos, tool: 1 });
            batch.push(Touch::Up { id: 0, pos });
        }
        m.apply(None, &mut cfg, &batch, box_, box_, &mut span);
        assert_eq!(m.search, "hello");
        assert!(m.press.is_none());
        assert!(m.swipe_word.is_empty());
    }

    #[test]
    fn two_thumb_rollover_types_hi() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('h')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('i')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // H is still down when I lands. H is typed now, and I is typed when it lifts.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Down { id: 2, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 1, pos: [10.0, 10.0] },
                Touch::Up { id: 2, pos: [50.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "hi");
        assert!(m.press.is_none());
        assert!(m.swipe_word.is_empty(), "rollover is taps, not a swipe: {}", m.swipe_word);
    }

    #[test]
    fn a_lift_and_a_full_tap_in_one_batch_types_both_keys() {
        use super::super::thor::{TouchEv, gesture_from_batch};
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('a')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let down = gesture_from_batch(vec![TouchEv { action: 0, id: 0, x: 10.0, y: 10.0, tool: 1, at: None }], false);
        m.apply(None, &mut cfg, &down, box_, box_, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('a'))));
        // A's lift and B's whole tap arrive together. B must still be typed, and A must not be lost.
        let g = gesture_from_batch(
            vec![
                TouchEv { action: 1, id: 0, x: 10.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 0, id: 0, x: 50.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 1, id: 0, x: 50.0, y: 10.0, tool: 1, at: None },
            ],
            false,
        );
        m.apply(None, &mut cfg, &g, box_, box_, &mut span);
        assert_eq!(m.search, "ab");
        assert!(m.press.is_none());
        assert!(!m.swiping);
        assert!(m.swipe_word.is_empty(), "neither tap is a swipe: {}", m.swipe_word);
    }

    #[test]
    fn a_drag_release_and_a_tap_in_one_batch_still_types_the_key() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // The drag is long enough to swallow A. B went down and up in the same batch, so B is still typed.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [10.0, 50.0] },
                Touch::Up { id: 1, pos: [10.0, 50.0] },
                Touch::Down { id: 1, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 1, pos: [50.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "b");
        assert!(m.press.is_none(), "a flick does not leave the key highlighted");
        assert!(!m.swiping);
        assert!(m.swipe_word.is_empty(), "the drag did not decode: {}", m.swipe_word);
    }

    #[test]
    fn a_non_moving_lift_beside_a_new_press_still_types() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        m.hits.push(([40.0, 0.0, 30.0, 30.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // 6px of jitter is inside the 8 dp slop, so the lift is a tap.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [16.0, 10.0] },
                Touch::Up { id: 1, pos: [16.0, 10.0] },
                Touch::Down { id: 2, pos: [50.0, 10.0], tool: 1 },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a");
        assert!(matches!(m.press, Some(Kind::Char('b'))));
        assert!(m.swipe_word.is_empty(), "jitter is not a word: {}", m.swipe_word);
    }

    #[test]
    fn a_back_tap_deletes_when_the_next_finger_slides() {
        use super::super::thor::{TouchEv, gesture_from_batch};
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.search = "ab".into();
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Back));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('c')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let down = gesture_from_batch(vec![TouchEv { action: 0, id: 0, x: 10.0, y: 10.0, tool: 1, at: None }], false);
        m.apply(None, &mut cfg, &down, box_, box_, &mut span);
        assert!(matches!(m.press, Some(Kind::Back)));
        let g = gesture_from_batch(
            vec![
                TouchEv { action: 1, id: 0, x: 10.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 0, id: 0, x: 50.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 2, id: 0, x: 80.0, y: 40.0, tool: 1, at: None },
            ],
            false,
        );
        m.apply(None, &mut cfg, &g, box_, box_, &mut span);
        assert_eq!(m.search, "a");
        assert!(!m.search.contains('c'), "the slide is not a key");
    }

    #[test]
    fn a_lifted_drag_still_scrolls_the_list_and_pans_the_map() {
        let mut m = Model::new();
        m.tab = 3;
        m.list_len = 20;
        m.list_rows = 5.0;
        m.row_h = 20.0;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::List));
        m.hits.push(([80.0, 0.0, 20.0, 20.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // The list finger slides, then another finger lands. The rows already moved stay moved.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [10.0, -30.0] },
                Touch::Down { id: 2, pos: [90.0, 10.0], tool: 1 },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!((m.scroll - 2.0).abs() < 0.01, "the list keeps the movement before the new press: {}", m.scroll);

        let mut m = Model::new();
        m.tab = 0;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Zoom(1)));
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [200.0, 200.0], tool: 1 },
                Touch::Move { id: 1, pos: [230.0, 190.0] },
                Touch::Down { id: 2, pos: [10.0, 10.0], tool: 1 },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!((m.map_pan[0] - -30.0).abs() < 0.01, "the map keeps the pan before the new press: {:?}", m.map_pan);
        assert!((m.map_pan[1] - 10.0).abs() < 0.01, "{:?}", m.map_pan);
    }

    #[test]
    fn a_drag_in_one_batch_leaves_no_press() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [10.0, 40.0] },
                Touch::Up { id: 1, pos: [10.0, 60.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(m.press.is_none(), "the flick must not leave a highlighted key");
        assert!(m.search.is_empty(), "a flick is not a tap");
        assert!(!m.finger_down());
    }

    #[test]
    fn a_swipe_start_and_end_in_one_batch_decodes() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [90.0, 0.0];
        m.swipe_a = [5.0, 10.0];
        m.swipe_key = 10.0;
        let path = crate::client::swipe::trace("cure");
        let lay = |p: [f32; 2]| [p[0] * 10.0, p[1] * 10.0];
        let start = lay(path[0]);
        m.hits.push(([start[0] - 4.0, start[1] - 4.0, 8.0, 8.0], Kind::Char('c')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [200u32, 200];
        let mut ev = vec![Touch::Down { id: 1, pos: start, tool: 1 }];
        for p in path.iter().skip(1) {
            ev.push(Touch::Move { id: 1, pos: lay(*p) });
        }
        ev.push(Touch::Up { id: 1, pos: lay(*path.last().unwrap()) });
        m.apply(None, &mut cfg, &ev, box_, box_, &mut span);
        assert!(m.search.contains("cure"), "one batch decodes the word: {}", m.search);
        assert!(m.press.is_none());
        assert!(!m.swiping);
    }

    #[test]
    fn pinch_uses_two_of_three_fingers() {
        let mut m = Model::new();
        m.tab = 0;
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [0.0, 0.0], tool: 1 }], box_, box_, &mut span);
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [40.0, 0.0] }], box_, box_, &mut span);
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [100.0, 0.0], tool: 1 }, Touch::Move { id: 2, pos: [140.0, 0.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(m.pinching(), "two fingers that have both slid pinch");
        assert!((span - 160.0).abs() < 0.01, "the sample that starts the pair does not zoom");
        let started = span;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 3, pos: [0.0, 200.0], tool: 1 }, Touch::Move { id: 3, pos: [0.0, 260.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!((span - started).abs() < 0.01, "a third finger does not join the pair");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [220.0, 0.0] }], box_, box_, &mut span);
        assert!(span < started, "the original pair still zooms: {span}");
        let zoomed = span;
        m.apply(None, &mut cfg, &[Touch::Up { id: 1, pos: [40.0, 0.0] }], box_, box_, &mut span);
        assert!(!m.pinching(), "the pair broke when one finger lifted");
        m.apply(
            None,
            &mut cfg,
            &[Touch::Move { id: 2, pos: [220.0, 0.0] }, Touch::Move { id: 3, pos: [0.0, 260.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(m.pinching(), "the two that remain start a new pair");
        assert!((span - zoomed).abs() < 0.01, "their first sample does not zoom");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [300.0, 0.0] }], box_, box_, &mut span);
        assert!(span < zoomed, "the new pair zooms on the next sample: {span}");
        // The finger left over is not a key.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Up { id: 3, pos: [0.0, 260.0] }, Touch::Up { id: 2, pos: [300.0, 0.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.finger_down());
        assert!(m.press.is_none());
    }

    #[test]
    fn a_down_up_flick_does_not_type_the_key() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // No move event. The up is 40px from the down, so this is a flick, not a tap.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [10.0, 50.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(m.search.is_empty(), "a flick with no move event is not a tap: {}", m.search);
        assert!(m.press.is_none());
        assert!(m.swipe_word.is_empty(), "the flick did not decode: {}", m.swipe_word);

        // 8 px is the 8 dp slop at density 1, so this is still the key.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [18.0, 10.0] }],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a");
    }

    #[test]
    fn a_still_second_finger_keeps_a_third_out_of_the_pinch() {
        let mut m = Model::new();
        m.tab = 0;
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [0.0, 0.0], tool: 1 },
                Touch::Move { id: 1, pos: [40.0, 0.0] },
                Touch::Down { id: 2, pos: [100.0, 0.0], tool: 1 },
                Touch::Down { id: 3, pos: [0.0, 200.0], tool: 1 },
                Touch::Move { id: 3, pos: [0.0, 280.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(
            !m.pinching(),
            "a drag from before the partner landed is not a pinch, and the third finger is not in it"
        );
        assert!((span - 160.0).abs() < 0.01, "the third finger does not zoom");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [160.0, 0.0] }], box_, box_, &mut span);
        assert!(m.pinching(), "the finger that landed second starts the pinch");
        assert!((span - 160.0).abs() < 0.01, "the sample that starts the pinch does not zoom");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [240.0, 0.0] }], box_, box_, &mut span);
        assert!(m.pinching(), "the finger that landed second is still the pair");
        assert!(span < 160.0, "that finger zooms; the third did not take its place: {span}");
    }

    #[test]
    fn two_thumb_his_types_while_h_rests() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('h')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('i')));
        m.hits.push(([80.0, 0.0, 20.0, 20.0], Kind::Char('s')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [200u32, 100];
        // H stays down. I rolls over and lifts. S lands while H is still resting.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Down { id: 2, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 2, pos: [50.0, 10.0] },
                Touch::Down { id: 0, pos: [90.0, 10.0], tool: 1 },
                Touch::Up { id: 0, pos: [90.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "his");
        assert!(m.contacts.contains_key(&1), "H is still down");
        assert!(!m.finger_down());
    }

    #[test]
    fn abandon_drops_the_finger() {
        let mut m = Model::new();
        m.primary = Some(0);
        m.down_at = Some(std::time::Instant::now());
        m.contacts.insert(
            0,
            super::Contact {
                pos: [1.0, 1.0],
                origin: [1.0, 1.0],
                tool: 2,
                moved: false,
                pair_from: [1.0, 1.0],
                pair_moved: false,
                dragged_at_pair: false,
            },
        );
        m.abandon();
        assert!(m.contacts.is_empty());
        assert!(!m.finger_down());
    }

    #[test]
    fn surface_dropped_mid_hold_stops_deleting_and_the_next_tap_works() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.search = "abcd".into();
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Back));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('s')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let ms = |n| std::time::Duration::from_millis(n);
        let mut at = |m: &mut Model, t, ev: &[Touch]| {
            m.apply_at(None, &mut cfg, ev, box_, box_, &mut span, t0 + t);
        };
        at(&mut m, ms(0), &[Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 }]);
        at(&mut m, ms(500), &[]);
        assert_eq!(m.search, "abc", "the hold has started deleting");
        assert!(m.finger_down());
        // The companion surface is recreated. The UP never arrives.
        m.cancel();
        assert!(!m.finger_down());
        assert!(m.press.is_none());
        assert!(m.contacts.is_empty());
        at(&mut m, ms(600), &[]);
        at(&mut m, ms(900), &[]);
        assert_eq!(m.search, "abc", "deleting stops when the surface drops");
        // Android reuses pointer id 0. That tap is a new press.
        at(
            &mut m,
            ms(1000),
            &[Touch::Down { id: 0, pos: [50.0, 10.0], tool: 1 }, Touch::Up { id: 0, pos: [50.0, 10.0] }],
        );
        assert_eq!(m.search, "abcs");
    }

    #[test]
    fn a_chat_reply_sets_the_android_keyboard_tell_name() {
        use crate::client::thor_chat::Reply;
        let mut span = 1.0;
        let mut m = Model::new();
        m.android_kb = true;
        m.channel = 5;
        m.ime_tell_to = Some("Old".into());
        m.do_reply(None, &mut span, Reply::Tell("New".into()));
        assert_eq!(m.channel, 5);
        assert_eq!(m.ime_tell_to.as_deref(), Some("New"), "lines go to the sender replied to");
        assert!(!m.ime_asks_name());
        assert_eq!(m.ime_line("hi there"), ImeLine::Send { name: None, msg: "hi there".into() });
        // A reply with no name asks for it, as the Tell button does.
        m.do_reply(None, &mut span, Reply::Tell(String::new()));
        assert_eq!(m.ime_tell_to, None);
        assert!(m.ime_asks_name());
    }

    #[test]
    fn android_keyboard_box_only_on_the_keyboard_tab() {
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.0).size;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.ime_rect = [10.0, 20.0, 300.0, 40.0];
        let cmd = m.take_ime(screen, layout, false, true);
        assert!(cmd.show && cmd.enabled);
        assert!(cmd.rect[2] > 0 && cmd.rect[3] > 0);
        assert_eq!(cmd.hint, "Type here");
        m.tab = 5;
        assert!(!m.take_ime(screen, layout, false, true).show);
        m.tab = 4;
        m.android_kb = false;
        assert!(!m.take_ime(screen, layout, false, true).show);
        m.android_kb = true;
        m.ime_rect = [0.0; 4];
        assert!(!m.take_ime(screen, layout, false, true).show, "a paint that placed no box hides it");
    }

    #[test]
    fn android_keyboard_box_is_disabled_outside_the_world() {
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.0).size;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.ime_rect = [10.0, 20.0, 300.0, 40.0];
        let cmd = m.take_ime(screen, layout, false, false);
        assert!(cmd.show, "still drawn on title / character select");
        assert!(!cmd.enabled);
        assert_eq!(cmd.hint, "Chat opens in the game world");
    }

    #[test]
    fn android_keyboard_line_off_the_android_page_is_refused() {
        // A touch earlier in the batch opened the wiki search: the line is Java's to keep, not the search's.
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 5;
        m.search_on = true;
        assert!(!m.ime_input(None, "cure", true));
        assert_eq!(m.search, "");
        assert_eq!(m.wiki_url, None);
        assert!(m.search_on);
    }

    #[test]
    fn android_keyboard_line_is_not_swallowed_by_chat_find() {
        let mut span = 1.0;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        assert!(m.ime_page_up());
        // The same batch's touches moved to Chat and opened Find before the line is applied.
        m.act(Kind::Tab(thor_logic::CHAT_TAB), None, &mut span);
        m.chat.find = true;
        assert!(m.finding());
        assert!(!m.ime_page_up());
        assert!(!m.ime_input(None, "hello there", true), "refused: Java puts the line back in its box");
        assert_eq!(m.chat.query, "", "the line is not the find query");
        // Keys mode and the Write page are not the Android page either.
        m.chat.find = false;
        m.tab = 4;
        m.android_kb = false;
        assert!(!m.ime_input(None, "hi", true));
        assert!(m.chat.query.is_empty());
    }

    #[test]
    fn android_keyboard_reply_to_a_yell_stays_a_yell() {
        use crate::client::thor_chat::{Reply, keyboard_prefix};
        let mut span = 1.0;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.do_reply(None, &mut span, Reply::Yell);
        assert_eq!(m.channel, 4);
        // `do_reply` puts this on the chat line; the typed line then gets the channel in front.
        let input = keyboard_prefix(&Reply::Yell);
        let line = m.ime_prefixed(&input).unwrap_or(input) + "hi";
        assert_eq!(line, "/yell hi");
        // A plain Shout line still gets /shout, and a shout reply is not doubled.
        assert_eq!(m.ime_prefixed("").as_deref(), Some("/shout "));
        assert_eq!(m.ime_prefixed("/shout ").as_deref(), Some("/shout "));
        // Tell follows the name the line brought, over one left on the chat line.
        m.channel = 5;
        m.ime_tell_to = Some("Ann".into());
        assert_eq!(m.ime_prefixed("/tell Bob ").as_deref(), Some("/tell Ann "));
        m.channel = 1;
        assert_eq!(m.ime_prefixed("/party ").as_deref(), Some("/party "));
    }

    #[test]
    fn android_page_stale_taps_reach_only_its_own_controls() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 4;
        m.pins = vec!["/pcmd leave".into()];
        m.recent = vec!["/sit".into()];
        // What the keys page would show: keys and chips are under the Android page.
        let keys_page = thor_focus::widgets(&sl, &m.focus_in());
        assert!(keys_page.iter().any(|w| matches!(w.id, Wid::Chip(_))));
        m.android_kb = true;
        m.hits_stale = true;
        let page = m.focus_in();
        let ws = thor_focus::widgets(&sl, &page);
        assert!(!ws.iter().any(|w| matches!(w.id, Wid::Key(_) | Wid::Chip(_) | Wid::Swipe(_))), "{ws:?}");
        let placed = thor_logic::ime_page(&sl, sl.body);
        let chans: Vec<_> = ws.iter().filter(|w| matches!(w.id, Wid::Channel(_))).map(|w| w.rect).collect();
        assert_eq!(chans, placed.channels, "the pad steps over the Android page's channel buttons");
        // Layout coordinates, as `begin_primary` resolves a down.
        let centre = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        // No hidden key or chip answers a stale tap.
        for w in keys_page.iter().filter(|w| matches!(w.id, Wid::Key(_) | Wid::Chip(_))) {
            let k = m.fresh_hit(centre(w.rect), screen, None);
            assert!(
                matches!(k, None | Some(Kind::Channel(_)) | Some(Kind::Tab(_)) | Some(Kind::Menu)),
                "{:?} reached a hidden control",
                w.id
            );
        }
        // The channel buttons, and the box is a no-op.
        assert!(matches!(m.fresh_hit(centre(placed.channels[1]), screen, None), Some(Kind::Channel(1))));
        assert!(matches!(m.fresh_hit(centre(placed.field), screen, None), None));
    }

    #[test]
    fn a_second_finger_rolls_over_a_chip_inside_the_dense_slop() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.hits.push(([200.0, 200.0, 40.0, 40.0], Kind::Char('e')));
        // 8 dp at density 3 is 24 px. 18 px is past the old fixed 12 px and still the chip's tap.
        m.note_density(3.0);
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [28.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(100),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [210.0, 210.0], tool: 1 }, Touch::Up { id: 2, pos: [210.0, 210.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(150),
        );
        assert_eq!(m.search, "e", "the second finger's key is typed, not dropped");
        assert!(m.chip_action.is_none(), "the chip is not held under the rollover");
        assert_eq!(m.chip_did, 0, "nor sent");
    }

    #[test]
    fn android_keyboard_line_without_a_world_is_refused_and_changes_nothing() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        assert!(!m.ime_input(None, "hello there", true), "no chat line: Java keeps the text");
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert!(!m.ime_input(None, "Bob hi there", true));
        assert_eq!(m.tell.as_deref(), Some(""), "a refused line does not become a tell name");
        assert_eq!(m.ime_tell_to, None);
    }

    #[test]
    fn android_keyboard_tell_asks_for_a_name_and_tell_resets_it() {
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.0).size;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.ime_rect = [10.0, 20.0, 300.0, 40.0];
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert!(m.ime_asks_name());
        assert_eq!(m.take_ime(screen, layout, false, true).hint, "Tell: name first (or name and message)");
        assert!(m.ime_preview(None).starts_with("Tell: who to?"));
        // A name set earlier: lines are messages for it.
        m.tell = None;
        m.ime_tell_to = Some("Bob".into());
        assert!(!m.ime_asks_name());
        assert!(m.ime_preview(None).starts_with("Tell Bob: "));
        // Tapping Tell again asks for a new name.
        m.act(Kind::Channel(5), None, &mut span);
        assert!(m.ime_asks_name());
        assert_eq!(m.ime_tell_to, None);
        // Another channel keeps the name for later, and does not ask.
        m.ime_tell_to = Some("Bob".into());
        m.act(Kind::Channel(1), None, &mut span);
        assert!(!m.ime_asks_name());
        assert!(m.ime_preview(None).starts_with("Party: "));
    }

    #[test]
    fn android_keyboard_command_while_tell_asks_for_a_name_is_a_command() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert_eq!(m.ime_line("/wave"), ImeLine::Send { name: None, msg: "/wave".into() });
        assert_eq!(m.ime_line("  /sit"), ImeLine::Send { name: None, msg: "  /sit".into() });
        // Half a name typed on the companion's keys: still a command.
        m.tell = Some("Bo".into());
        assert_eq!(m.ime_line("/wave"), ImeLine::Send { name: None, msg: "/wave".into() });
        // Taken: the buffer is cleared, so the command's text goes to the chat line, not into the name.
        m.ime_take_line(None);
        assert_eq!(m.tell, None);
        m.push_text(None, "/wave");
        assert_eq!(m.tell, None);
        assert!(m.ime_asks_name(), "the name is still asked for after the command");
        assert_eq!(m.ime_tell_to, None);
    }

    #[test]
    fn android_keyboard_tell_lines_sort_before_any_change() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert_eq!(m.ime_line("Bob hi there"), ImeLine::Send { name: Some("Bob".into()), msg: "hi there".into() });
        assert_eq!(m.ime_line("Ann"), ImeLine::Send { name: Some("Ann".into()), msg: String::new() });
        assert_eq!(m.ime_line("hello, there"), ImeLine::BadName);
        assert_eq!(m.ime_line("   "), ImeLine::Blank);
        // Sorting changes nothing; only a taken line commits the name.
        assert_eq!(m.tell.as_deref(), Some(""));
        assert_eq!(m.ime_tell_to, None);
        m.ime_take_line(Some("Bob".into()));
        assert_eq!((m.tell.as_deref(), m.ime_tell_to.as_deref()), (None, Some("Bob")));
        assert!(!m.ime_asks_name());
        assert_eq!(m.ime_line("Ann hi"), ImeLine::Send { name: None, msg: "Ann hi".into() });
    }

    #[test]
    fn android_keyboard_other_channel_before_the_world_drops_the_tell_buffer() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert_eq!(m.tell.as_deref(), Some(""));
        // No World yet (title / character select): the tap still leaves Tell.
        m.act(Kind::Channel(1), None, &mut span);
        assert_eq!(m.tell, None, "later lines must not vanish into the name");
        assert!(!m.ime_asks_name());
        // A buffer left from elsewhere: a refused line (no World) changes nothing; the next line in the world
        // drops it (see `ime_input`).
        m.tell = Some("Bo".into());
        assert!(!m.ime_asks_name());
        assert!(!m.ime_input(None, "hello", true), "no World: refused");
        assert_eq!(m.tell.as_deref(), Some("Bo"), "a refused line changes nothing");
        m.tell = None;
        assert_eq!(m.ime_line("hello"), ImeLine::Send { name: None, msg: "hello".into() });
    }

    #[test]
    fn android_keyboard_tell_split_never_cuts_the_message() {
        let long = "this is a long message that is much longer than twenty characters";
        let (n, msg) = thor_logic::ime_tell_split(None, &format!("Bob {long}")).unwrap();
        assert_eq!(n, "Bob");
        assert_eq!(msg, long);
        let (n, msg) = thor_logic::ime_tell_split(None, "  Bob  ").unwrap();
        assert_eq!((n.as_str(), msg.as_str()), ("Bob", ""), "a line of just a name sets the name");
        let (n, msg) = thor_logic::ime_tell_split(Some("Ann"), long).unwrap();
        assert_eq!((n.as_str(), msg.as_str()), ("Ann", long), "a typed name keeps the whole line as the message");
        assert!(thor_logic::ime_tell_split(None, "   ").is_none());
        assert!(thor_logic::tell_name_ok("Bob"));
        assert!(!thor_logic::tell_name_ok("hello,"));
        assert!(!thor_logic::tell_name_ok(&"a".repeat(16)), "a long first word is refused, not cut");
        assert!(!thor_logic::tell_name_ok(""));
    }

    #[test]
    fn android_keyboard_channel_prefixes() {
        assert_eq!(thor_logic::ime_line_prefix(0, None), None);
        assert_eq!(thor_logic::ime_line_prefix(1, None).as_deref(), Some("/party "));
        assert_eq!(thor_logic::ime_line_prefix(2, None).as_deref(), Some("/linkshell "));
        assert_eq!(thor_logic::ime_line_prefix(3, None).as_deref(), Some("/linkshell2 "));
        assert_eq!(thor_logic::ime_line_prefix(4, None).as_deref(), Some("/shout "));
        assert_eq!(thor_logic::ime_line_prefix(5, Some("Bob")).as_deref(), Some("/tell Bob "));
        assert_eq!(thor_logic::ime_line_prefix(5, None), None);
    }

    #[test]
    fn android_keyboard_page_has_channel_buttons_above_the_box() {
        for (screen, density) in [([1240u32, 1080u32], 2.0f32), ([1080, 1240], 2.0), ([620, 540], 1.0)] {
            let layout = thor_logic::screen_layout(screen, density);
            let area = layout.body;
            let p = thor_logic::ime_page(&layout, area);
            assert_eq!(p.channels.len(), 6, "{screen:?}");
            let inside = |r: [f32; 4]| {
                r[0] >= area[0] - 0.5
                    && r[1] >= area[1] - 0.5
                    && r[0] + r[2] <= area[0] + area[2] + 0.5
                    && r[1] + r[3] <= area[1] + area[3] + 0.5
            };
            for r in &p.channels {
                assert!(inside(*r), "{screen:?} {r:?}");
                assert!(r[1] >= p.preview[1] + p.preview[3], "channels below the preview");
                assert!(r[1] + r[3] <= p.field[1], "channels above the box");
            }
            assert!(p.field[3] >= layout.target, "{screen:?}: the box is at least one target tall");
            assert!(inside(p.field), "{screen:?}");
        }
    }

    #[test]
    fn android_keyboard_box_keeps_its_height_when_the_keyboard_squeezes_the_page() {
        let layout = thor_logic::screen_layout([1240, 1080], 2.0);
        let t = layout.target;
        let g = layout.gap.max(0.5);
        let b = layout.body;
        // Owner's Thor: Gboard up, room for about the channel row and the box only.
        for h in [t * 2.6, t * 3.0, t * 3.4, t * 4.0] {
            let area = [b[0], b[1], b[2], h];
            let p = thor_logic::ime_page(&layout, area);
            assert!((p.field[3] - t * 1.2).abs() < 0.01, "h {h}: the box keeps 1.2 targets, got {}", p.field[3]);
            assert!(p.field[1] + p.field[3] <= area[1] + h + 0.5, "h {h}: the box fits");
            assert!(p.preview[3] == 0.0 || p.preview[3] >= t * 0.5, "h {h}: no sliver preview");
            for r in &p.channels {
                assert!(r[1] + r[3] <= p.field[1] + 0.01 && r[1] >= area[1] - 0.01, "h {h}");
            }
        }
        let tight = thor_logic::ime_page(&layout, [b[0], b[1], b[2], t * 1.2 + t + g * 2.0 + 1.0]);
        assert_eq!(tight.preview[3], 0.0, "the preview gives way first");
    }

    #[test]
    fn one_batch_shift_h_e_types_he() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        // The keyboard sits above the bar. After Shift the next tap is resolved from that page.
        let mut page = sl;
        let bar = thor_logic::nav_geom(&sl, &thor_logic::DEFAULT_NAV_PINS, 5, false, 4);
        page.body[3] = (bar.pill[1] - page.body[1]).max(sl.target).min(page.body[3]);
        let wiki = thor_logic::wiki_layout(&page, 0, true, false);
        let area = wiki.keys.expect("search keyboard");
        let letters = thor_logic::keys_layout(&page, area, true, false, 0);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 5;
        m.search_on = true;
        m.swipe = false;
        for (id, r) in &letters.keys {
            m.hits.push((*r, super::key_kind(*id, false)));
        }
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = false;
        let mut span = 1.0;
        let at = |r: [f32; 4]| {
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32]
        };
        let rect = |ch: char| {
            letters
                .keys
                .iter()
                .find(|(id, _)| *id == thor_logic::KeyId::Char(ch))
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("no {ch}"))
        };
        let shift = letters.keys.iter().find(|(id, _)| *id == thor_logic::KeyId::Shift).map(|(_, r)| *r).unwrap();
        let mut batch = Vec::new();
        for (i, r) in [shift, rect('h'), rect('e')].into_iter().enumerate() {
            let p = at(r);
            batch.push(Touch::Down { id: i as i32, pos: p, tool: 1 });
            batch.push(Touch::Up { id: i as i32, pos: p });
        }
        m.apply(None, &mut cfg, &batch, sl.size, screen, &mut span);
        assert_eq!(m.search, "He");
        assert!(!m.shift, "shift is spent on H");

        // Painted with shift already on, the hits are still uppercase. The second letter follows the shift now.
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.shift = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('H')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('E')));
        let box_ = [100u32, 100];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 },
                Touch::Up { id: 0, pos: [10.0, 10.0] },
                Touch::Down { id: 0, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 0, pos: [50.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "He");
    }

    #[test]
    fn one_batch_sym_then_a_symbol_and_a_tab_then_its_control() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let bar = thor_logic::nav_geom(&sl, &thor_logic::DEFAULT_NAV_PINS, 5, false, 5);
        let page = thor_logic::page_body(&sl, 5, bar.occlude);
        let wiki = thor_logic::wiki_layout(&page, 0, true, false);
        let area = wiki.keys.expect("search keyboard");
        let letters = thor_logic::keys_layout(&page, area, true, false, 0);
        let symbols = thor_logic::keys_layout(&page, area, true, true, 0);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 5;
        m.search_on = true;
        m.swipe = false;
        for (id, r) in &letters.keys {
            m.hits.push((*r, super::key_kind(*id, false)));
        }
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = false;
        let mut span = 1.0;
        let at = |r: [f32; 4]| {
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32]
        };
        let sym = letters.keys.iter().find(|(id, _)| *id == thor_logic::KeyId::Sym).map(|(_, r)| *r).unwrap();
        // A symbol whose center sits on a different letter-grid index. The old search keyboard
        // built symbol hits with the letter layer, then read the symbol at that letter's index.
        let page = thor_focus::FocusIn { tab: 5, search: true, sym: true, ..Default::default() };
        let ws = thor_focus::widgets(&sl, &page);
        let (symbol, srect, wrong) = ws
            .iter()
            .find_map(|w| {
                let Wid::Key(i) = w.id else { return None };
                let (id, _) = symbols.keys.get(i as usize)?;
                let thor_logic::KeyId::Char(ch) = *id else { return None };
                let c = [w.rect[0] + w.rect[2] * 0.5, w.rect[1] + w.rect[3] * 0.5];
                let letter_i = letters.keys.iter().position(|(_, r)| super::in_rect(c, *r))?;
                if letter_i == i as usize {
                    return None;
                }
                let thor_logic::KeyId::Char(other) = symbols.keys[letter_i].0 else { return None };
                (other != ch).then_some((ch, w.rect, other))
            })
            .expect("a symbol that is not the letter key under the same point");
        let sym_at = at(sym);
        let symbol_at = at(srect);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: sym_at, tool: 1 },
                Touch::Up { id: 0, pos: sym_at },
                Touch::Down { id: 0, pos: symbol_at, tool: 1 },
                Touch::Up { id: 0, pos: symbol_at },
            ],
            sl.size,
            screen,
            &mut span,
        );
        assert_eq!(m.search, symbol.to_string(), "the symbol under the finger, not {wrong}");

        // Gear's first slot, tapped in the same batch as the Gear tab. A zoom painted on the map must not run.
        // Gear is not a pinned tab, so the first tap is a painted tab hit, not a bar button.
        assert!(!sl.menu, "the page is the whole panel");
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 1;
        let page = m.focus_in();
        let slot_w =
            thor_focus::widgets(&sl, &page).into_iter().find(|w| matches!(w.id, Wid::Gear(_))).expect("a gear slot");
        let slot = match slot_w.id {
            Wid::Gear(s) => s,
            _ => 0,
        };
        let slot_r = slot_w.rect;
        let gear_tab = [4.0, sl.size[1] as f32 - 28.0, 36.0, 20.0];
        m.tab = 0;
        m.hits.push((gear_tab, Kind::Tab(1)));
        m.hits.push((slot_r, Kind::Zoom(1)));
        let mut span = 160.0;
        let tab_at = at(gear_tab);
        let slot_at = at(slot_r);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: tab_at, tool: 1 },
                Touch::Up { id: 0, pos: tab_at },
                Touch::Down { id: 0, pos: slot_at, tool: 1 },
                Touch::Up { id: 0, pos: slot_at },
            ],
            sl.size,
            screen,
            &mut span,
        );
        assert_eq!(m.tab, 1);
        assert_eq!(m.gear, Some(slot as u8));
        assert!((span - 160.0).abs() < 0.01, "the map's zoom hit is not the gear slot: {span}");
    }

    #[test]
    fn a_second_finger_does_not_activate_the_first_controls() {
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [200u32, 200];
        let second = |m: &mut Model, cfg: &mut crate::config::Config, span: &mut f32| {
            m.apply(
                None,
                cfg,
                &[
                    Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                    Touch::Down { id: 2, pos: [80.0, 80.0], tool: 1 },
                    Touch::Up { id: 2, pos: [80.0, 80.0] },
                    Touch::Up { id: 1, pos: [10.0, 10.0] },
                ],
                box_,
                box_,
                span,
            );
        };

        let mut m = Model::new();
        m.tab = 3;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Item(0, 4)));
        second(&mut m, &mut cfg, &mut span);
        assert!(m.help.is_none(), "an item does not open under a second finger");

        let mut m = Model::new();
        m.tab = 1;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Gear(5)));
        second(&mut m, &mut cfg, &mut span);
        assert!(m.gear.is_none(), "a gear slot does not open under a second finger");

        let mut m = Model::new();
        m.tab = 0;
        m.filters = 0x0f;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Filter(0)));
        second(&mut m, &mut cfg, &mut span);
        assert_eq!(m.filters, 0x0f, "a map filter does not toggle under a second finger");

        let mut m = Model::new();
        m.tab = 0;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Zoom(1)));
        second(&mut m, &mut cfg, &mut span);
        assert!((span - 160.0).abs() < 0.01, "zoom does not run under a second finger: {span}");

        let mut m = Model::new();
        m.tab = 0;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Tab(3)));
        second(&mut m, &mut cfg, &mut span);
        assert_eq!(m.tab, 0, "the tab bar does not switch under a second finger");
    }

    #[test]
    fn a_slow_pinch_adds_up_small_steps() {
        let mut m = Model::new();
        m.tab = 0;
        let mut span = 256.0;
        let a = [0.0, 0.0];
        m.zoom_pair(a, [400.0, 0.0], &mut span);
        // 1% per sample, under the 2% step: the steps must add up, not be dropped.
        let mut x = 400.0;
        for _ in 0..10 {
            x *= 1.01;
            m.zoom_pair(a, [x, 0.0], &mut span);
        }
        assert!(span < 256.0, "a slow spread zooms in, span {span}");
    }

    #[test]
    fn one_anchored_finger_pinch_zooms_the_map() {
        let mut m = Model::new();
        m.tab = 0;
        m.filters = 0x0f;
        m.hits.push(([80.0, 80.0, 40.0, 40.0], Kind::Filter(3)));
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [800u32, 400];
        // The thumb rests on a filter. The index finger spreads. The thumb never moves.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [100.0, 100.0], tool: 1 },
                Touch::Down { id: 2, pos: [300.0, 100.0], tool: 1 },
                Touch::Move { id: 2, pos: [450.0, 100.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.filters, 0x0f, "the resting thumb is not a tap");
        assert!(m.pinching(), "one finger has slid, so the pair is a pinch");
        assert!((span - 160.0).abs() < 0.01, "the sample that starts the pinch does not zoom");
        assert!(m.map_pan[0].abs() < 0.5 && m.map_pan[1].abs() < 0.5, "the spread does not pan: {:?}", m.map_pan);
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [600.0, 100.0] }], box_, box_, &mut span);
        assert!(span < 160.0, "the anchored pinch zooms: {span}");
        assert!(
            m.map_pan[0].abs() < 0.5 && m.map_pan[1].abs() < 0.5,
            "later samples still do not pan: {:?}",
            m.map_pan
        );
    }

    #[test]
    fn a_pan_keeps_going_when_a_second_finger_rests() {
        let mut m = Model::new();
        m.tab = 0;
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [40.0, 40.0], tool: 1 }, Touch::Move { id: 1, pos: [40.0, 100.0] }],
            box_,
            box_,
            &mut span,
        );
        let panned = m.map_pan[1];
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [200.0, 40.0], tool: 1 }, Touch::Move { id: 1, pos: [40.0, 160.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.pinching(), "a resting second finger does not turn the pan into a pinch");
        assert!((m.map_pan[1] - panned).abs() > 20.0, "the pan continues: {:?}", m.map_pan);
        assert!((span - 160.0).abs() < 0.01, "the map does not zoom: {span}");
    }

    #[test]
    fn a_menu_drag_beside_a_resting_finger_scrolls() {
        let mut m = Model::new();
        m.tab = 0;
        m.menu_open = true;
        m.menu_max = 200.0;
        m.hits.push(([0.0, 80.0, 120.0, 80.0], Kind::Tab(1)));
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [20.0, 20.0], tool: 1 },
                Touch::Down { id: 2, pos: [40.0, 100.0], tool: 1 },
                Touch::Move { id: 2, pos: [40.0, 20.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.pinching(), "the menu is not a map pinch");
        assert!(m.menu_scroll > 20.0, "the menu row still scrolls: {}", m.menu_scroll);
        assert!((span - 160.0).abs() < 0.01, "the map under the menu does not zoom: {span}");
    }

    #[test]
    fn a_stale_item_drag_still_scrolls() {
        let screen = [1240u32, 1080];
        let density = 1.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 3;
        m.list_len = 20;
        m.list_rows = 4.0;
        m.row_h = sl.target;
        m.hits_stale = true;
        let page = m.focus_in();
        let row = thor_focus::widgets(&sl, &page)
            .into_iter()
            .find(|w| matches!(w.id, Wid::Item(0)))
            .map(|w| w.rect)
            .expect("an item row");
        let c = [row[0] + row[2] * 0.5, row[1] + 4.0];
        let at = [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32];
        let up = [at[0], (at[1] - sl.target * screen[1] as f32 / sl.size[1] as f32).max(0.0)];
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: at, tool: 1 }, Touch::Move { id: 1, pos: up }],
            sl.size,
            screen,
            &mut span,
        );
        assert!(m.scroll > 0.5, "the item row still scrolls after the page changed: {}", m.scroll);
    }

    #[test]
    fn a_resting_finger_does_not_cancel_the_other_drag() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('h')));
        m.hits.push(([100.0, 0.0, 40.0, 40.0], Kind::Char('e')));
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Down { id: 2, pos: [110.0, 10.0], tool: 1 },
                Touch::Move { id: 2, pos: [110.0, 50.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "h", "the resting finger's key was the rollover");
        assert!(matches!(m.press, Some(Kind::Char('e'))), "the slide is still that key");
        assert!(!m.pinching(), "a keyboard slide beside a resting finger is not a pinch");

        let mut m = Model::new();
        m.tab = 3;
        m.list_len = 20;
        m.list_rows = 4.0;
        m.row_h = 16.0;
        m.hits.push(([0.0, 0.0, 200.0, 200.0], Kind::List));
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [20.0, 20.0], tool: 1 },
                Touch::Down { id: 2, pos: [80.0, 40.0], tool: 1 },
                Touch::Move { id: 2, pos: [80.0, -40.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.pinching(), "a list drag beside a resting finger is not a pinch");
        assert!(m.scroll > 1.0, "the drag still scrolls: {}", m.scroll);
    }

    #[test]
    fn an_up_only_spread_does_not_pan_the_map() {
        let mut m = Model::new();
        m.tab = 0;
        m.filters = 0x0f;
        m.hits.push(([80.0, 80.0, 40.0, 40.0], Kind::Filter(3)));
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [800u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [100.0, 100.0], tool: 1 },
                Touch::Down { id: 2, pos: [300.0, 100.0], tool: 1 },
                Touch::Up { id: 2, pos: [450.0, 100.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.filters, 0x0f, "the resting thumb is not a tap");
        assert!((span - 160.0).abs() < 0.01, "the lift that starts the pinch does not zoom: {span}");
        assert!(m.map_pan[0].abs() < 0.5 && m.map_pan[1].abs() < 0.5, "the spread does not pan: {:?}", m.map_pan);
    }

    #[test]
    fn a_stale_bag_tap_uses_the_bag_under_the_finger() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 3;
        m.bag_n = 2;
        m.bag_ids = vec![0, 8];
        m.bag = 0;
        m.hits_stale = true;
        let page = m.focus_in();
        let ws = thor_focus::widgets(&sl, &page);
        let bag = ws.iter().find(|w| matches!(w.id, Wid::Bag(1))).expect("a second bag");
        m.hits.push((bag.rect, Kind::Char('x')));
        let c = [bag.rect[0] + bag.rect[2] * 0.5, bag.rect[1] + bag.rect[3] * 0.5];
        let at = [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32];
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 0, pos: at, tool: 1 }, Touch::Up { id: 0, pos: at }],
            sl.size,
            screen,
            &mut span,
        );
        assert_eq!(m.bag, 8, "the bag button, not the letter painted on it");
    }

    #[test]
    fn opening_the_sheet_then_a_tab_uses_the_sheet() {
        let screen = [160u32, 800];
        let density = 1.0;
        let sl = thor_logic::screen_layout(screen, density);
        assert!(!sl.menu, "the sheet replaces the old menu fallback");
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 4;
        m.search_on = true;
        m.search = String::new();
        let button = thor_focus::widgets(&sl, &m.focus_in())
            .into_iter()
            .find(|w| w.id == Wid::NavMore)
            .map(|w| w.rect)
            .expect("more");
        m.nav_sheet = true;
        let gear = thor_focus::widgets(&sl, &m.focus_in())
            .into_iter()
            .find(|w| matches!(w.id, Wid::Tab(1)))
            .map(|w| w.rect)
            .expect("gear cell");
        m.nav_sheet = false;
        m.hits.push((button, Kind::NavMore));
        m.hits.push((gear, Kind::Char('z')));
        let at = |r: [f32; 4]| {
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32]
        };
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let button_at = at(button);
        let gear_at = at(gear);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: button_at, tool: 1 },
                Touch::Up { id: 0, pos: button_at },
                Touch::Down { id: 0, pos: gear_at, tool: 1 },
                Touch::Up { id: 0, pos: gear_at },
            ],
            sl.size,
            screen,
            &mut span,
        );
        assert!(!m.nav_sheet, "the sheet closes once a tab is chosen");
        assert_eq!(m.tab, 1, "the sheet cell is the gear tab, not the letter under it");
        assert!(m.search.is_empty(), "the painted letter was not typed: {}", m.search);
    }

    #[test]
    fn nav_pins_load_from_config_and_back_closes_the_sheet() {
        let mut m = Model::new();
        let mut cfg = crate::config::Config::default();
        cfg.thor_nav_pins = vec![0, 1, 2];
        cfg.thor_nav_shrunk = true;
        m.absorb(Vec::new(), &mut cfg);
        assert_eq!(&m.nav_pins[..m.nav_n as usize], &[0, 1, 2]);
        assert!(m.nav_shrunk);
        m.nav_sheet = true;
        assert!(!m.pad_back(), "closing the sheet does not hand the pad back to the game");
        assert!(!m.nav_sheet);
        m.nav_pins = super::thor_logic::pin_slots(&[0, 1, 2, 3, 4]);
        m.nav_n = 5;
        m.toggle_nav_pin(5, &mut cfg);
        assert_eq!(m.nav_n, 5, "a sixth pin is refused");
        assert!(m.nav_note_until.is_some());
        assert_eq!(cfg.thor_nav_pins, vec![0, 1, 2], "the refused pin is not saved");
        m.toggle_nav_pin(4, &mut cfg);
        assert_eq!(cfg.thor_nav_pins, vec![0, 1, 2, 3]);
        m.nav_shrunk = false;
        m.nav_dirty = true;
        m.absorb(Vec::new(), &mut cfg);
        assert!(!cfg.thor_nav_shrunk);
    }

    #[test]
    fn a_long_press_on_a_sheet_cell_pins_it_and_the_lift_does_not_open_the_tab() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_for(screen, density, thor_logic::Shown::with_gm(false));
        let mut m = Model::new();
        m.note_density(density);
        m.nav_sheet = true;
        m.nav_pins = super::thor_logic::pin_slots(&[0]);
        m.nav_n = 1;
        m.tab = 0;
        m.hits_stale = true;
        let (ids, n) = thor_logic::sheet_ids(m.shown(), &m.nav_pins, m.nav_n);
        let sheet = thor_logic::nav_sheet(&sl, &ids, n);
        let gear = sheet.cells.iter().find(|(id, _)| *id == 1).map(|(_, r)| *r).expect("gear cell");
        let c = [gear[0] + gear[2] * 0.5, gear[1] + gear[3] * 0.5];
        let at = [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32];
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let t0 = std::time::Instant::now();
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 0, pos: at, tool: 1 }], sl.size, screen, &mut span, t0);
        assert!(matches!(m.press, Some(Kind::SheetTab(1))), "the finger is on the gear cell");
        m.apply_at(
            None,
            &mut cfg,
            &[],
            sl.size,
            screen,
            &mut span,
            t0 + std::time::Duration::from_millis(thor_logic::CHIP_HOLD_MS),
        );
        assert!(m.nav_pins[..m.nav_n as usize].contains(&1), "the hold pins the cell");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 0, pos: at }],
            sl.size,
            screen,
            &mut span,
            t0 + std::time::Duration::from_millis(thor_logic::CHIP_HOLD_MS + 20),
        );
        assert_eq!(m.tab, 0, "lifting after the pin does not open the tab");
    }

    #[test]
    fn a_swipe_up_opens_the_shrunk_bar_and_does_not_pan_the_map() {
        let layout = [400u32, 400];
        let mut m = Model::new();
        m.tab = 0;
        m.nav_shrunk = true;
        m.map_pan = [0.0, 0.0];
        let edge = thor_logic::nav_edge(layout[1] as f32);
        let y0 = layout[1] as f32 - 4.0;
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let step = |m: &mut Model, y: f32, cfg: &mut crate::config::Config, span: &mut f32| {
            m.apply(None, cfg, &[Touch::Move { id: 0, pos: [200.0, y] }], layout, layout, span);
        };
        m.apply(None, &mut cfg, &[Touch::Down { id: 0, pos: [200.0, y0], tool: 1 }], layout, layout, &mut span);
        assert!(m.nav_shrunk);
        assert_eq!(m.map_pan, [0.0, 0.0]);
        // Several small moves. One of them is past the slide slop and short of the swipe threshold:
        // that one used to pan the map before the bar opened.
        for frac in [0.2_f32, 0.35, 0.44] {
            step(&mut m, y0 - edge * frac, &mut cfg, &mut span);
            assert!(m.nav_shrunk, "not yet a swipe at {frac}");
            assert_eq!(m.map_pan, [0.0, 0.0], "held pan at {frac}");
        }
        step(&mut m, y0 - edge * 0.7, &mut cfg, &mut span);
        assert!(!m.nav_shrunk, "the swipe opens the bar");
        assert_eq!(m.map_pan, [0.0, 0.0], "the same gesture does not pan");
    }

    #[test]
    fn a_downward_drag_from_the_bottom_edge_still_pans_the_map() {
        let layout = [400u32, 400];
        let mut m = Model::new();
        m.tab = 0;
        m.nav_shrunk = true;
        m.map_pan = [0.0, 0.0];
        let y0 = layout[1] as f32 - 4.0;
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.apply(None, &mut cfg, &[Touch::Down { id: 0, pos: [200.0, y0], tool: 1 }], layout, layout, &mut span);
        m.apply(None, &mut cfg, &[Touch::Move { id: 0, pos: [200.0, y0 + 6.0] }], layout, layout, &mut span);
        assert_eq!(m.map_pan, [0.0, 0.0], "inside the slop is still undecided");
        m.apply(None, &mut cfg, &[Touch::Move { id: 0, pos: [200.0, y0 + 20.0] }], layout, layout, &mut span);
        assert!(m.nav_shrunk, "down is not the opening swipe");
        assert!(m.map_pan[1].abs() > 1.0, "once it is a drag, the map pans");
    }

    #[test]
    fn a_stale_tap_inside_the_tools_card_grabs_it_and_places_nothing() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 0;
        m.map_tools = true;
        m.hits_stale = true;
        let sl = thor_logic::screen_for(screen, density, m.shown());
        let tools = thor_logic::map_tools(&sl);
        // The title row, left of Close. Not a control: the old stale path returned None and the map took the tap.
        let p = [tools.card[0] + 8.0, tools.close[1] + tools.close[3] * 0.5];
        assert!(p[0] < tools.close[0], "the sample sits left of Close");
        assert!(p[1] < tools.zoom[0][1], "the sample sits above the zoom row");
        assert!(
            p[0] >= tools.card[0]
                && p[1] >= tools.card[1]
                && p[0] < tools.card[0] + tools.card[2]
                && p[1] < tools.card[1] + tools.card[3],
            "the sample is on the card"
        );
        let close_at = [tools.close[0] + tools.close[2] * 0.5, tools.close[1] + tools.close[3] * 0.5];
        assert!(matches!(m.fresh_hit(close_at, screen, None), Some(Kind::MapToolsClose)), "Close still closes");
        assert!(matches!(m.fresh_hit(p, screen, None), Some(Kind::MapToolsGrab)));

        // A dot and a guide under the card, and a picture the hold can pin on. The miss used to open the dot or drop a pin.
        m.seen.push(super::super::thor_map::DotSeen {
            id: 7,
            name: "Goblin".into(),
            dist: 1.0,
            at: p,
            x: 10.0,
            z: 20.0,
            monster: true,
            nm: false,
            live: true,
            claimed: false,
            aggro: false,
        });
        m.guide = Some((9.0, 8.0));
        m.map_area = [0.0, 0.0, sl.size[0] as f32, sl.size[1] as f32];
        m.map_xf = Some(super::super::thor_map::xform(
            &super::super::map::Region { zone: 104, key: 0, num: 0, flags: 0, scale: 1, ki: 1, file: 5, ox: 0, oy: 0 },
            m.map_area,
            512.0,
            [0.0, 0.0],
            (0.0, 0.0),
        ));
        let at = [p[0] * screen[0] as f32 / sl.size[0] as f32, p[1] * screen[1] as f32 / sl.size[1] as f32];
        let mut cfg = crate::config::Config::default();
        let mut span = 512.0;
        let t0 = std::time::Instant::now();
        m.hits_stale = true;
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 0, pos: at, tool: 1 }], sl.size, screen, &mut span, t0);
        assert!(matches!(m.press, Some(Kind::MapToolsGrab)), "the finger is on the card");
        assert!(m.map_xf.is_some(), "the picture is still under the card");
        m.apply_at(
            None,
            &mut cfg,
            &[],
            sl.size,
            screen,
            &mut span,
            t0 + std::time::Duration::from_millis(thor_logic::CHIP_HOLD_MS + 20),
        );
        assert!(m.map_pins.is_empty(), "a hold on the card does not drop a pin");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 0, pos: at }],
            sl.size,
            screen,
            &mut span,
            t0 + std::time::Duration::from_millis(thor_logic::CHIP_HOLD_MS + 40),
        );
        assert!(m.popup.is_none(), "the lift does not open the dot");
        assert_eq!(m.guide, Some((9.0, 8.0)), "the lift does not clear the guide");
        assert!(m.map_pins.is_empty());
        assert!(m.map_tools, "the card stays open");
    }

    #[test]
    fn pins_closes_the_tools_sheet_and_a_second_tap_closes_the_list() {
        let mut m = Model::new();
        m.tab = 0;
        m.map_tools = true;
        let mut span = 1.0;
        m.act(Kind::MapPins, None, &mut span);
        assert!(m.pins_open);
        assert!(!m.map_tools, "the tools sheet closes before the list opens");
        m.act(Kind::MapPins, None, &mut span);
        assert!(!m.pins_open, "the second tap closes the list");
    }

    #[test]
    fn back_closes_the_map_tools_sheet_and_treasure_waits() {
        let mut m = Model::new();
        m.tab = 0;
        m.map_tools = true;
        assert!(m.pool_blocked(None), "an open tools sheet holds the treasure switch");
        assert!(m.system_back(None), "Android Back closes the tools sheet");
        assert!(!m.map_tools);
        m.map_tools = true;
        assert!(!m.pad_back(), "pad Back closes the tools sheet and stays on the companion");
        assert!(!m.map_tools);
        let mut span = 512.0;
        m.act(Kind::MapTools, None, &mut span);
        assert!(m.map_tools);
        m.act(Kind::MapDraw, None, &mut span);
        assert!(m.draw_on);
        assert!(!m.map_tools, "drawing closes the sheet so the map takes the strokes");
        m.act(Kind::MapDraw, None, &mut span);
        assert!(!m.draw_on);
    }

    fn window_fill(gu: &super::super::game_ui::GameUi, rect: [f32; 4]) -> bool {
        let top = super::WINDOW_TOP;
        gu.solid_quads()
            .iter()
            .any(|(r, c)| (0..4).all(|i| (r[i] - rect[i]).abs() < 0.6) && (0..4).all(|i| (c[i] - top[i]).abs() < 0.02))
    }

    fn scrim_at(gu: &super::super::game_ui::GameUi, layout: &thor_logic::ScreenLayout) -> bool {
        let want = [0.0, 0.0, layout.size[0] as f32, layout.size[1] as f32];
        let scrim = super::POPUP_SCRIM;
        gu.solid_quads().iter().any(|(r, c)| {
            (0..4).all(|i| (r[i] - want[i]).abs() < 0.6) && (0..4).all(|i| (c[i] - scrim[i]).abs() < 0.02)
        })
    }

    fn framed(gu: &super::super::game_ui::GameUi, rect: [f32; 4]) -> bool {
        gu.plain_frames().iter().any(|r| (0..4).all(|i| (r[i] - rect[i]).abs() < 0.6))
    }

    /// The body of one method, so a call in the next method does not count.
    fn method_body<'a>(src: &'a str, name: &str) -> &'a str {
        let at = src.find(name).unwrap_or_else(|| panic!("missing {name}"));
        let rest = &src[at + name.len()..];
        let end = rest.find("\n    fn ").unwrap_or(rest.len());
        &rest[..end]
    }

    #[test]
    fn menu_buttons_on_lot_and_pass() {
        let src = include_str!("thor_ui.rs");
        let bubble = method_body(src, "fn paint_loot_bubble");
        assert!(bubble.contains("draw_menu_button"), "the bubble does not use the command bar");
        assert!(!bubble.contains("paint_pill"), "the bubble still paints a flat pill");
        for name in ["fn paint_loot_card", "fn treasure_page"] {
            assert!(
                method_body(src, name).contains("paint_loot_bubble"),
                "{name} does not draw Lot and Pass through the bubble"
            );
        }
        let draw = include_str!("game_ui.rs");
        let at = draw.find("fn draw_menu_button").expect("draw_menu_button");
        let body = draw[at..].split("\n    fn ").next().unwrap();
        assert!(body.contains("menu_button_stamp") && body.contains("bar_slice"), "the button does not use the stamp");
        let slice = draw[draw.find("fn bar_slice").expect("bar_slice")..].split("\n    fn ").next().unwrap();
        assert!(slice.contains("MENU_BAR_LIB"), "the slice is not the command-bar library");
        assert!(!body.contains("self.cursor("), "pressed does not draw the pointing hand");
        let idle = super::super::game_ui::menu_button_stamp([10.0, 20.0, 48.0, 36.0], false);
        let down = super::super::game_ui::menu_button_stamp([10.0, 20.0, 48.0, 36.0], true);
        assert_eq!(idle.tint, 0x8080_8080, "idle tint");
        assert_eq!(down.tint, 0x8080_5020, "pressed highlight");
        assert_ne!(idle, down, "pressed state changes the stamp");
        assert!(idle.highlight.is_none(), "idle has no highlight");
        let lit = down.highlight.expect("pressed highlight");
        assert!(lit[0] + 0.05 >= 10.0 && lit[1] + 0.05 >= 20.0, "highlight stays in the button {lit:?}");
        assert!(lit[0] + lit[2] <= 58.05 && lit[1] + lit[3] <= 56.05, "highlight stays in the button {lit:?}");
        // Wider than the native 88: the caps stay 8 texels tall-scaled, and the middle grows.
        let wide = super::super::game_ui::menu_button_stamp([0.0, 0.0, 160.0, 30.0], false);
        let cap = 8.0 * 30.0 / 15.0;
        assert!((wide.slices[0][2] - cap).abs() < 0.05 && (wide.slices[2][2] - cap).abs() < 0.05);
        assert!((wide.slices[1][2] - (160.0 - cap * 2.0)).abs() < 0.05, "the middle is the stretched piece");
    }

    #[test]
    fn popup_sheets_draw_the_ffxi_window() {
        assert!((0.90..=0.95).contains(&super::WINDOW_TOP[3]), "fill opacity");
        assert!((super::WINDOW_BOTTOM[3] - super::WINDOW_TOP[3]).abs() < 0.001);
        assert!((super::POPUP_SCRIM[3] - 0.40).abs() < 0.001, "scrim");
        let src = include_str!("thor_ui.rs");
        for name in
            ["fn draw_map_tools", "fn draw_sheet", "fn paint_rules_sheet", "fn help_window", "fn paint_beast_card"]
        {
            let body = method_body(src, name);
            assert!(body.contains("draw_ffxi_window"), "{name} does not use the window");
            assert!(body.contains("draw_popup_scrim"), "{name} does not dim the page");
        }
        assert!(
            method_body(src, "fn paint_loot_card").contains("draw_ffxi_window"),
            "the loot card does not use the window"
        );
        for name in ["fn paint_gm_menu", "fn draw_cross_live"] {
            let body = method_body(src, name);
            assert!(body.contains("draw_ffxi_window"), "{name} does not use the window");
        }
        assert!(
            !method_body(src, "fn paint_gm_menu").contains("[0.05, 0.04, 0.03, 0.92]"),
            "the server menu still paints a flat fill"
        );
        assert!(
            !method_body(src, "fn draw_cross_live").contains("[0.07, 0.08, 0.11, 1.0]"),
            "the held crossbar card still paints a flat fill"
        );
        let mut gu = super::super::game_ui::GameUi::with_font(crate::dat::font::Font::mono(8));
        let layout = thor_logic::screen_layout([1240, 1080], 2.0);
        let mut m = Model::new();
        m.draw_map_tools(&mut gu, &layout);
        let tools = thor_logic::map_tools(&layout);
        assert!(window_fill(&gu, tools.card), "map tools fill");
        assert!(framed(&gu, tools.card), "map tools frame");
        assert!(scrim_at(&gu, &layout), "map tools scrim");
        gu.clear();
        m.draw_sheet(&mut gu, &layout);
        let (ids, n) = thor_logic::sheet_ids(m.shown(), &m.nav_pins, m.nav_n);
        let sheet = thor_logic::nav_sheet(&layout, &ids, n);
        assert!(window_fill(&gu, sheet.panel), "More sheet fill");
        assert!(framed(&gu, sheet.panel), "More sheet frame");
        assert!(scrim_at(&gu, &layout), "More sheet scrim");
        gu.clear();
        m.paint_rules_sheet(&mut gu, None, &layout);
        assert!(window_fill(&gu, layout.body), "Loot Rules fill");
        assert!(framed(&gu, layout.body), "Loot Rules frame");
        assert!(scrim_at(&gu, &layout), "Loot Rules scrim");
    }

    #[test]
    fn the_x_hit_closes_the_sheet() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let mut m = Model::new();
        m.note_density(density);
        let sl = thor_logic::screen_for(screen, density, m.shown());
        let at = |r: [f32; 4]| {
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32]
        };
        m.tab = 0;
        m.map_tools = true;
        m.hits_stale = true;
        let tools = thor_logic::map_tools(&sl);
        let x = thor_logic::sheet_x(tools.card, tools.close);
        let mid = [x[0] + x[2] * 0.5, x[1] + x[3] * 0.5];
        assert!(matches!(m.fresh_hit(mid, screen, None), Some(Kind::MapToolsClose)), "the X is the close hit");
        let mut cfg = crate::config::Config::default();
        let mut span = 512.0;
        let pos = at(x);
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 0, pos, tool: 1 }, Touch::Up { id: 0, pos }],
            sl.size,
            screen,
            &mut span,
        );
        assert!(!m.map_tools, "a tap on the X closes the tools sheet");

        m.nav_sheet = true;
        m.hits_stale = true;
        let (ids, n) = thor_logic::sheet_ids(m.shown(), &m.nav_pins, m.nav_n);
        let sheet = thor_logic::nav_sheet(&sl, &ids, n);
        let sx = thor_logic::sheet_x(sheet.panel, sheet.close);
        let mid = [sx[0] + sx[2] * 0.5, sx[1] + sx[3] * 0.5];
        assert!(matches!(m.fresh_hit(mid, screen, None), Some(Kind::SheetClose)), "the More X is the close hit");
        let pos = at(sx);
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 0, pos, tool: 1 }, Touch::Up { id: 0, pos }],
            sl.size,
            screen,
            &mut span,
        );
        assert!(!m.nav_sheet, "a tap on the X closes the More sheet");

        // Painted hits: the X this frame drew, not a layout rebuilt because the hits were stale.
        let mut gu = super::super::game_ui::GameUi::with_font(crate::dat::font::Font::mono(8));
        m.map_tools = true;
        m.tab = 0;
        m.draw(None, &mut gu, &sl, screen, 512.0, None, None, false);
        assert!(!m.hits_stale, "draw keeps the painted hits");
        let tools = thor_logic::map_tools(&sl);
        let x = thor_logic::sheet_x(tools.card, tools.close);
        let mid = [x[0] + x[2] * 0.5, x[1] + x[3] * 0.5];
        assert!(matches!(m.hit(mid), Some(Kind::MapToolsClose)), "a painted X is the close hit");
        let pos = at(x);
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 0, pos, tool: 1 }, Touch::Up { id: 0, pos }],
            sl.size,
            screen,
            &mut span,
        );
        assert!(!m.map_tools, "a tap on the painted X closes the tools sheet");

        // The item card's plate is square, and both the painted hit and a fresh hit close it.
        m.help = Some((1, 0, 0, false));
        m.gear = Some(3);
        m.help_rows = 8;
        let bar = m.current_nav(&sl);
        let help_layout = thor_logic::help_page(&sl, bar.occlude);
        let card = thor_logic::help_frame(help_layout.body, help_layout.target, m.help_rows);
        let plate = thor_logic::help_close(card, sl.target);
        assert!((plate[2] - plate[3]).abs() < 0.01, "the item close plate is square {plate:?}");
        let hx = thor_logic::sheet_x(card, plate);
        assert!((hx[0] - plate[0]).abs() < 0.4, "the X and the pad hand share the plate {hx:?} {plate:?}");
        gu.clear();
        m.hits.clear();
        m.paint_close_x(&mut gu, card, plate, Kind::Close);
        m.hits_stale = false;
        let hmid = [hx[0] + hx[2] * 0.5, hx[1] + hx[3] * 0.5];
        assert!(matches!(m.hit(hmid), Some(Kind::Close)), "a painted item X is the close hit");
        m.hits_stale = true;
        assert!(matches!(m.fresh_hit(hmid, screen, None), Some(Kind::Close)), "a fresh item X is the close hit");
        let pos = at(hx);
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos, tool: 1 }, Touch::Up { id: 1, pos }],
            sl.size,
            screen,
            &mut span,
        );
        assert!(m.help.is_none() && m.gear.is_none(), "a tap on the X closes the item card");
    }

    #[test]
    fn a_stale_picker_tap_uses_the_page_above_the_bar() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 4;
        m.ask = Some(thor_page::Ask::Names { bring: false });
        m.pick_rows.push(PickChoice {
            label: "A".into(),
            nm: false,
            act: PickAct::Name { bring: false, name: "A".into() },
        });
        m.hits_stale = true;
        let sl = thor_logic::screen_for(screen, density, m.shown());
        let page = m.view_for(&sl);
        let split = thor_logic::picker_split(page.body, page.target, page.gap, false);
        let full = thor_logic::picker_split(sl.body, sl.target, sl.gap, false);
        // Back sits higher once the page stops above the bar. Row 0 does not, so the old test passed
        // on a layout that ignored the bar.
        assert!(split.back[1] + 1.0 < full.back[1], "the footer moves with the page");
        let p = [split.back[0] + 4.0, split.back[1] + split.back[3] * 0.5];
        let hit = m.fresh_hit(p, screen, None);
        assert!(matches!(hit, Some(Kind::GmBack)), "the footer on the page above the bar");
        m.hits_stale = true;
        let low = [full.back[0] + 4.0, full.back[1] + full.back[3] * 0.5];
        let miss = m.fresh_hit(low, screen, None);
        assert!(!matches!(miss, Some(Kind::GmBack)), "the full-panel footer is not this page");
        m.pick_rows.push(PickChoice {
            label: "A".into(),
            nm: false,
            act: PickAct::Name { bring: false, name: "A".into() },
        });
        m.hits_stale = true;
        let row = [split.list[0] + 8.0, split.list[1] + 4.0];
        let none = m.fresh_hit(row, screen, None);
        assert!(!matches!(none, Some(Kind::GmRow(_))), "an empty fresh list is not the painted row");
    }

    #[test]
    fn pad_b_closes_the_sheet_and_a_server_menu_takes_it_first() {
        let mut m = Model::new();
        m.nav_sheet = true;
        assert!(m.eat_cancel(true, None), "B closes the sheet while the pad is with the game");
        assert!(!m.nav_sheet);
        assert!(m.eat_cancel(true, None), "the rest of that hold stays out of the game");
        assert!(!m.eat_cancel(false, None));
        m.nav_sheet = true;
        m.server_menu = true;
        assert!(m.system_back(None));
        assert!(m.nav_sheet, "Back goes to the server menu while it is drawn over the sheet");
        m.server_menu = false;
        assert!(m.system_back(None));
        assert!(!m.nav_sheet);
        m.server_menu = true;
        m.cancel_was = false;
        m.cancel_eaten = false;
        assert!(!m.eat_cancel(true, None), "B reaches the game when the sheet is closed");
        assert!(!m.blocks_pad_cancel());
        assert!(m.system_back(None), "a server menu takes Back when the sheet is closed");
        m.server_menu = false;
        assert!(!m.system_back(None), "Back reaches the game when nothing on the companion is open");
        m.nav_sheet = true;
        m.server_menu = false;
        m.cancel_was = false;
        assert!(m.eat_cancel(true, None), "B closes the sheet");
        assert!(!m.nav_sheet);
        assert!(m.blocks_pad_cancel(), "mods do not see a fresh B while it is still held");
        assert!(!m.eat_cancel(false, None), "the release is not a press to strip");
        assert!(!m.blocks_pad_cancel());
    }

    #[test]
    fn android_back_closes_an_open_overlay_and_a_touch_close_keeps_the_next_press() {
        let mut m = Model::new();
        m.ask = Some(thor_page::Ask::Zones);
        assert!(m.system_back(None), "an open picker consumes Back");
        assert!(m.ask.is_none(), "that Back closes the picker");

        m.ask = Some(thor_page::Ask::ZoneForMob);
        assert!(m.system_back(None));
        assert_eq!(m.ask, Some(thor_page::Ask::Zones), "the zone step stays inside the picker");
        m.ask = None;
        m.zone_for_mob = false;

        m.help = Some((1, 0, 0, false));
        m.gear = Some(3);
        assert!(m.system_back(None));
        assert!(m.help.is_none() && m.gear.is_none(), "help and the item card close together");

        m.pins_open = true;
        assert!(m.system_back(None));
        assert!(!m.pins_open);

        m.cross_edit = 2;
        assert!(m.system_back(None));
        assert_eq!(m.cross_edit, 1, "one Back leaves the category list");
        assert!(m.system_back(None));
        assert_eq!(m.cross_edit, 0);

        assert!(!m.system_back(None), "nothing open: Back reaches the game");

        m.ask = Some(thor_page::Ask::Zones);
        m.press = Some(Kind::GmBack);
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.type_unmoved([0.0, 0.0], std::time::Instant::now(), None, &mut span, [80, 80], [80, 80], &mut cfg);
        assert!(m.ask.is_none(), "the tap closed the picker");
        assert!(m.touch_closed.is_some());
        assert!(m.system_back(None), "Back in that moment does not reach the game");

        let past =
            std::time::Instant::now().checked_sub(std::time::Duration::from_millis(thor_logic::BACK_AFTER_TOUCH_MS));
        m.touch_closed = Some(past.expect("the clock can step back 250 ms"));
        assert!(!m.system_back(None), "a Back after the window reaches the game");
    }

    #[test]
    fn the_bestiary_card_opens_from_the_pad_and_back_closes_it() {
        let mut m = Model::new();
        m.tab = thor_logic::BESTIARY_TAB;
        m.beast_rows = vec![
            super::super::thor_bestiary::Row { unseen: true, name: "???".into(), status: String::new(), zone: 100 },
            super::super::thor_bestiary::Row {
                unseen: false,
                name: "Funguar".into(),
                status: "seen".into(),
                zone: 100,
            },
            super::super::thor_bestiary::Row { unseen: false, name: "Hare".into(), status: "x2".into(), zone: 101 },
        ];
        m.focus = Some(super::super::thor_focus::Wid::BeastRow(0));
        let layout = thor_logic::screen_layout([1240, 1080], 2.5);
        let mut span = 1.0;
        m.apply_pad(&[3], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert!(m.beast_card.is_none(), "an unseen row does not open the card");
        m.prev_pad.clear();
        m.focus = Some(super::super::thor_focus::Wid::BeastRow(1));
        m.apply_pad(&[3], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.beast_card.as_ref().map(|p| p.name.as_str()), Some("Funguar"));
        let open = m.page_widgets(&layout, &m.focus_in(), &[]);
        m.place_hand(&open);
        assert_eq!(m.focus, Some(Wid::Close), "the pad moves onto the card");
        assert!(m.system_back(None));
        assert!(m.beast_card.is_none(), "Back closes the card");
        let closed = m.page_widgets(&layout, &m.focus_in(), &[]);
        m.place_hand(&closed);
        assert_eq!(m.focus, Some(Wid::BeastRow(1)), "Back returns to the row that opened the card");
        assert!(closed.iter().any(|w| w.id == Wid::BeastRow(1)));
        assert_ne!(closed.first().map(|w| w.id), Some(Wid::BeastRow(1)), "the row is not simply the first widget");
        m.beast_card = Some(super::BeastPick { zone: 101, name: "Hare".into() });
        assert!(!m.pad_back(), "pad Back stays on the companion");
        assert!(m.beast_card.is_none());
    }

    #[test]
    fn the_upgrades_card_opens_from_the_pad_scrolls_and_back_closes_it() {
        use super::super::thor_upgrades::{Card, CardLine, NO_HIGHER, Page, Row, Tone};
        let row = |slot: u8| Row {
            slot,
            slot_name: "Head".into(),
            name: if slot == 4 { "Helm".into() } else { String::new() },
            bag: if slot == 4 { "Mog Safe".into() } else { String::new() },
            mark: if slot == 4 { "+1 exists, Lv 74".into() } else { NO_HIGHER.into() },
            short_mark: if slot == 4 { "+1".into() } else { String::new() },
            tone: if slot == 4 { Tone::Owned } else { Tone::Empty },
            card: Card { note: Some("path".into()), steps: Vec::new(), shopping: Vec::new() },
            lines: vec![CardLine { text: "path".into(), complete: false }],
        };
        let mut m = Model::new();
        let idle = m.stamp();
        assert_eq!(idle, m.stamp(), "an idle gear page does not repaint");
        m.tab = 1;
        m.gear_view = super::super::thor_upgrades::VIEW_UPGRADES;
        assert_ne!(m.stamp(), idle, "the chip is part of the frame");
        m.upgrade_cached = Some(Page { job_label: "WAR75".into(), rows: (0..16).map(row).collect(), list_ready: true });
        m.focus = Some(Wid::JobRow(4));
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.5);
        let mut span = 1.0;
        m.apply_pad(&[3], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.upgrade_card, Some(4));
        let open = m.page_widgets(&layout, &m.focus_in(), &[]);
        assert!(open.iter().any(|w| w.id == Wid::Close));
        assert!(open.iter().all(|w| !matches!(w.id, Wid::JobRow(_))), "the list is not a stop under the card");
        assert!(m.target_covered(None), "the target strip stays off the card");
        m.place_hand(&open);
        assert_eq!(m.focus, Some(Wid::Close));
        m.prev_pad.clear();
        m.upgrade_max = 400.0;
        m.upgrade_scroll = 0.0;
        let before = m.stamp();
        m.apply_pad(&[], [0.0, 0.0, 0.0, -1.0, 0.0, 0.0], false, 0.016, None, &layout, &mut span);
        assert!(m.upgrade_scroll > 0.0, "the stick scrolls the card");
        assert_ne!(m.stamp(), before, "scrolling the card repaints");
        m.apply_pad(&[0], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert!(m.upgrade_card.is_none(), "B closes the card");
        assert_eq!(m.focus, Some(Wid::JobRow(4)), "B returns to the row");
        m.upgrade_card = Some(4);
        m.upgrade_lines = 8;
        m.hits_stale = true;
        let bar = m.current_nav(&layout);
        let help_layout = thor_logic::help_page(&layout, bar.occlude);
        let plate = super::super::thor_bestiary::card_plate(help_layout.body, help_layout.target, m.upgrade_lines);
        let at = super::super::thor_bestiary::close_at(plate, help_layout.target);
        let outside = [help_layout.body[0] + 2.0, help_layout.body[1] + 2.0];
        assert!(!super::in_rect(outside, plate), "the corner sits outside the plate");
        assert!(matches!(m.fresh_hit(outside, screen, None), Some(Kind::Close)), "a tap beside the card closes it");
        let mid = [at[0] + at[2] * 0.5, at[1] + at[3] * 0.5];
        assert!(matches!(m.fresh_hit(mid, screen, None), Some(Kind::Close)));
    }

    #[test]
    fn switching_to_upgrades_closes_the_item_card() {
        let mut m = Model::new();
        m.tab = 1;
        m.gear = Some(4);
        m.help = Some((100, 0, 1, true));
        m.help_page = 2;
        m.gear_chip_tap(super::super::thor_upgrades::VIEW_UPGRADES);
        assert_eq!(m.gear_view, super::super::thor_upgrades::VIEW_UPGRADES);
        assert!(m.gear.is_none(), "the equipped slot card does not stay over the list");
        assert!(m.help.is_none(), "the description does not stay over the list");
        assert_eq!(m.help_page, 0, "the next card does not open on the old page");
        assert!(!m.focus_in().help, "focus is the upgrade list, not the leftover card");
        m.gear = Some(4);
        m.help = Some((100, 0, 1, true));
        m.help_page = 2;
        m.gear_chip_tap(super::super::thor_upgrades::VIEW_UPGRADES);
        assert!(m.gear.is_none() && m.help.is_none() && m.help_page == 0, "the same chip clears the card too");
    }

    #[test]
    fn opening_the_path_card_sizes_the_plate_the_way_paint_does() {
        use super::super::thor_upgrades::{Card, CardLine, Page, Row, Tone, path_plate_rows};
        let lines = vec![
            CardLine { text: "one".into(), complete: false },
            CardLine { text: "two".into(), complete: false },
            CardLine { text: "three".into(), complete: true },
            CardLine { text: "four".into(), complete: false },
        ];
        let n = lines.len();
        let row = |slot: u8| Row {
            slot,
            slot_name: "Head".into(),
            name: if slot == 4 { "Helm".into() } else { String::new() },
            bag: String::new(),
            mark: "next".into(),
            short_mark: "next".into(),
            tone: if slot == 4 { Tone::Owned } else { Tone::Empty },
            card: Card { note: None, steps: Vec::new(), shopping: Vec::new() },
            lines: if slot == 4 { lines.clone() } else { Vec::new() },
        };
        let mut m = Model::new();
        m.tab = 1;
        m.gear_view = super::super::thor_upgrades::VIEW_UPGRADES;
        m.upgrade_cached = Some(Page { job_label: "WAR75".into(), rows: (0..16).map(row).collect(), list_ready: true });
        m.focus = Some(Wid::JobRow(4));
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.5);
        let mut span = 1.0;
        m.apply_pad(&[3], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.upgrade_card, Some(4));
        let bar = m.current_nav(&layout);
        let help = thor_logic::help_page(&layout, bar.occlude);
        let step = super::super::thor_blue::card_step(help.target);
        let expect = path_plate_rows(n, step);
        assert_eq!(m.upgrade_lines, expect, "opening stores the count paint draws");
        assert_eq!(expect, super::super::thor_blue::plate_rows(n, step).saturating_add(1));
        assert_ne!(m.upgrade_lines, n, "the plate is not the raw line count");
        let open = m.page_widgets(&layout, &m.focus_in(), &[]);
        let plate = super::super::thor_bestiary::card_plate(help.body, help.target, m.upgrade_lines);
        let at = super::super::thor_bestiary::close_at(plate, help.target);
        let widget = open.iter().find(|w| w.id == Wid::Close).expect("the pad close control");
        assert_eq!(widget.rect, at, "the pad's close square uses that plate");
    }

    #[test]
    fn the_bestiary_close_is_the_item_card_square() {
        let mut m = Model::new();
        m.tab = thor_logic::BESTIARY_TAB;
        m.bestiary_tab = true;
        m.beast_card = Some(super::BeastPick { zone: 100, name: "Funguar".into() });
        m.beast_lines = 8;
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.5);
        let ws = m.page_widgets(&layout, &m.focus_in(), &[]);
        let widget = ws.iter().find(|w| w.id == Wid::Close).expect("the pad's close control");
        let bar = m.current_nav(&layout);
        let help_layout = thor_logic::help_page(&layout, bar.occlude);
        let plate = super::super::thor_bestiary::card_plate(help_layout.body, help_layout.target, m.beast_lines);
        let at = super::super::thor_bestiary::close_at(plate, help_layout.target);
        assert_eq!(at, thor_logic::help_close(plate, help_layout.target));
        assert_eq!(widget.rect, at, "the pad, close_at and a fresh hit share one square");
        assert!((at[2] - at[3]).abs() < 0.01, "the close plate is square {at:?}");
        let mid = [at[0] + at[2] * 0.5, at[1] + at[3] * 0.5];
        m.hits_stale = true;
        assert!(matches!(m.fresh_hit(mid, screen, None), Some(Kind::Close)));
    }

    #[test]
    fn hiding_the_bestiary_tab_drops_the_open_card() {
        let mut m = Model::new();
        m.tab = thor_logic::BESTIARY_TAB;
        m.beast_card = Some(super::BeastPick { zone: 100, name: "Funguar".into() });
        m.beast_scroll = 18.0;
        assert!(m.pool_blocked(None), "an open card holds treasure auto-open");
        assert!(m.loot_gate(None).item_card, "an open card hides the loot card");
        m.note_bestiary_tab(false);
        assert_eq!(m.tab, 0, "the page returns to the map");
        assert!(m.beast_card.is_none(), "the card does not stay open on the map");
        assert_eq!(m.beast_scroll, 0.0);
        assert!(!m.bestiary_tab);
        assert!(!m.pool_blocked(None), "treasure auto-open is free once the card is gone");
        assert!(!m.loot_gate(None).item_card, "the loot card is not blocked by a hidden bestiary card");
        assert!(!m.system_back(None), "Android Back reaches the game");
        assert!(m.pad_back(), "pad B reaches the game");
    }

    #[test]
    fn back_closes_loot_rules_a_map_card_and_the_chip_row() {
        let mut m = Model::new();
        m.tab = thor_logic::TREASURE_TAB;
        m.rules_open = true;
        m.scroll = 24.0;
        m.pool_rows.push(PoolRowHit { slot: 0, body: [0.0, 0.0, 40.0, 20.0], lot: [0.0; 4], pass: [0.0; 4] });
        assert!(m.system_back(None));
        assert!(!m.rules_open && m.scroll == 0.0 && m.pool_rows.is_empty(), "Back closes Loot Rules");
        assert!(!m.system_back(None));

        m.popup = Some(super::MapPopup {
            name: "Goblin".into(),
            extra: String::new(),
            at: [0.0; 2],
            id: 1,
            monster: true,
            nm: false,
            x: 1.0,
            z: 2.0,
        });
        assert!(m.system_back(None));
        assert!(m.popup.is_none(), "Back closes a map card");

        m.menu_open = true;
        assert!(m.system_back(None));
        assert!(!m.menu_open, "Back closes the collapsed Menu");

        m.chip_action = Some(super::ChipAction { cmd: "/sit".into(), from_pin: true, anchor: [0.0, 0.0, 40.0, 20.0] });
        m.chip_buttons.push(([0.0, 0.0, 40.0, 20.0], Kind::ChipDismiss));
        assert!(m.system_back(None));
        assert!(m.chip_action.is_none() && m.chip_buttons.is_empty(), "Back closes the chip row");

        m.rules_open = true;
        m.scroll = 8.0;
        assert!(!m.pad_back(), "pad B closes Loot Rules");
        assert!(!m.rules_open && m.scroll == 0.0);

        m.rules_open = true;
        m.press = Some(Kind::RulesBack);
        m.touch_closed = None;
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.type_unmoved([0.0, 0.0], std::time::Instant::now(), None, &mut span, [80, 80], [80, 80], &mut cfg);
        assert!(!m.rules_open);
        assert!(m.touch_closed.is_some(), "the sheet's own Back keeps the next Android Back");
    }

    #[test]
    fn a_finger_or_an_open_sheet_holds_the_treasure_switch() {
        let mut m = Model::new();
        m.tab = thor_logic::TREASURE_TAB;
        assert!(!m.pool_blocked(None), "an idle Treasure page still returns when the pool empties");
        m.rules_open = true;
        assert!(m.pool_blocked(None));
        m.rules_open = false;
        m.nav_sheet = true;
        assert!(m.pool_blocked(None), "the More sheet blocks on Treasure");
        m.nav_sheet = false;
        m.server_menu = true;
        assert!(m.pool_blocked(None), "a server menu blocks on Treasure");
        m.server_menu = false;
        m.help = Some((1, 0, 0, false));
        assert!(m.pool_blocked(None));
        m.help = None;
        m.beast_card = Some(super::BeastPick { zone: 100, name: "Funguar".into() });
        assert!(m.pool_blocked(None), "an open bestiary card holds the treasure switch");
        m.beast_card = None;
        m.popup = Some(super::MapPopup {
            name: "A".into(),
            extra: String::new(),
            at: [0.0; 2],
            id: 1,
            monster: false,
            nm: false,
            x: 0.0,
            z: 0.0,
        });
        assert!(m.pool_blocked(None));
        m.popup = None;

        m.tab = 0;
        m.pins_open = true;
        assert!(m.pool_blocked(None), "the pins list holds an auto-open");
        m.pins_open = false;
        m.menu_open = true;
        assert!(m.pool_blocked(None));
        m.menu_open = false;
        m.chip_action = Some(super::ChipAction { cmd: "/sit".into(), from_pin: false, anchor: [0.0; 4] });
        assert!(m.pool_blocked(None));
        m.chip_action = None;

        m.down_at = Some(std::time::Instant::now());
        assert!(m.pool_blocked(None), "a finger still down holds the switch");
        m.down_at = None;
        m.press = Some(Kind::Cross(1));
        assert!(m.pool_blocked(None));
        m.change_tab(thor_logic::TREASURE_TAB, None);
        assert!(m.press.is_none(), "the lift must not run the control from the page we left");
    }

    #[test]
    fn loot_rules_and_the_pool_do_not_share_hit_rows() {
        let mut m = Model::new();
        m.tab = thor_logic::TREASURE_TAB;
        m.pool_rows.push(PoolRowHit { slot: 0, body: [4.0, 40.0, 80.0, 24.0], lot: [0.0; 4], pass: [0.0; 4] });
        m.rule_rows.push((1, [4.0, 80.0, 80.0, 24.0]));
        let layout = thor_logic::screen_for([1240, 1080], 2.5, m.shown());
        let open = |m: &Model| {
            let page = m.focus_in();
            m.page_widgets(&layout, &page, &[])
        };
        let pool = open(&m);
        assert!(pool.iter().any(|w| w.id == Wid::Pool(0)));
        assert!(pool.iter().all(|w| !matches!(w.id, Wid::Rule(_))));
        m.rules_open = true;
        let rules = open(&m);
        assert!(rules.iter().any(|w| w.id == Wid::Rule(1)));
        assert!(rules.iter().all(|w| !matches!(w.id, Wid::Pool(_))));

        let mut span = 1.0;
        m.act(Kind::RulesBack, None, &mut span);
        assert!(!m.rules_open);
        assert!(m.pool_rows.is_empty() && m.rule_rows.is_empty());
        assert_eq!(m.scroll, 0.0);

        m.pool_rows.push(PoolRowHit { slot: 0, body: [4.0, 40.0, 80.0, 24.0], lot: [0.0; 4], pass: [0.0; 4] });
        m.rule_rows.push((1, [4.0, 80.0, 80.0, 24.0]));
        m.scroll = 30.0;
        m.act(Kind::LootRules, None, &mut span);
        assert!(m.rules_open);
        assert!(m.pool_rows.is_empty() && m.rule_rows.is_empty());
        assert_eq!(m.scroll, 0.0);
    }

    #[test]
    fn leaving_the_world_forgets_the_treasure_return_tab() {
        let mut m = Model::new();
        let drop = [thor_logic::PoolDrop { slot: 0, item: 9, start: 1 }];
        assert_eq!(
            thor_logic::watch_loot(&mut m.loot_watch, 0, true, true, false, &drop, drop.len(), 1).tab,
            thor_logic::TREASURE_TAB
        );
        m.note_pool_open(true, 3, None);
        assert_eq!(
            thor_logic::watch_loot(&mut m.loot_watch, thor_logic::TREASURE_TAB, true, true, false, &[], 0, 1).tab,
            thor_logic::TREASURE_TAB,
            "a logged-out watch does not carry the previous character's tab"
        );
    }

    #[test]
    fn an_auto_open_keeps_a_held_trigger_layer() {
        let mut m = Model::new();
        m.tab = 0;
        m.treasure_tab = true;
        m.rules_open = true;
        m.scroll = 12.0;
        m.rule_rows.push((2, [0.0, 0.0, 10.0, 10.0]));
        m.pool_rows.push(PoolRowHit { slot: 0, body: [0.0, 20.0, 10.0, 10.0], lot: [0.0; 4], pass: [0.0; 4] });
        m.cross_held = Some(thor_cross::Side::Lt);
        m.cross_cover = true;
        m.cross_cover_rect = Some([8.0, 12.0, 40.0, 30.0]);
        m.apply_loot_tab(thor_logic::LootStep { tab: thor_logic::TREASURE_TAB, show_pool: true }, None);
        assert_eq!(m.tab, thor_logic::TREASURE_TAB);
        assert!(!m.rules_open && m.rule_rows.is_empty() && m.pool_rows.is_empty());
        assert_eq!(m.cross_held, Some(thor_cross::Side::Lt));
        assert!(m.cross_cover);
        assert_eq!(m.cross_cover_rect, Some([8.0, 12.0, 40.0, 30.0]));
        assert!(matches!(m.cover_at([10.0, 20.0]), Some(Kind::CrossCover)));
    }

    #[test]
    fn a_rolling_tap_at_density_3_types_its_key() {
        let mut m = Model::new();
        m.note_density(3.0);
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 80.0, 80.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [200u32, 200];
        // 20 px is inside 8 dp at density 3 (24 px), on the move and on an up with no move.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [30.0, 10.0] },
                Touch::Up { id: 1, pos: [30.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a", "a 20 px roll on the move still types");
        m.search.clear();
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [30.0, 10.0] }],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a", "a 20 px roll on the up still types");
        m.search.clear();
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [36.0, 10.0] },
                Touch::Up { id: 1, pos: [36.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(m.search.is_empty(), "past 8 dp the roll is a drag, not a key");
    }

    #[test]
    fn a_stylus_curve_keeps_all_its_samples() {
        use super::super::thor::{TouchEv, gesture_from_batch, note_touch};
        let curve = [
            [12.0, 18.0],
            [20.0, 30.0],
            [28.0, 44.0],
            [40.0, 52.0],
            [55.0, 60.0],
            [70.0, 72.0],
            [84.0, 80.0],
            [96.0, 90.0],
            [110.0, 96.0],
            [124.0, 110.0],
        ];
        let mut q = Vec::new();
        note_touch(&mut q, TouchEv { action: 0, id: 2, x: 10.0, y: 10.0, tool: 2, at: None });
        for p in curve {
            note_touch(&mut q, TouchEv { action: 2, id: 2, x: p[0], y: p[1], tool: 2, at: None });
        }
        note_touch(&mut q, TouchEv { action: 1, id: 2, x: 130.0, y: 120.0, tool: 2, at: None });
        let moves: Vec<_> = q.iter().filter(|e| e.action == 2).collect();
        assert_eq!(moves.len(), curve.len(), "the queue keeps every stylus sample");
        for (ev, p) in moves.iter().zip(curve) {
            assert_eq!([ev.x, ev.y], p);
        }
        // A finger's swipe is the same path. Ten moves stay ten moves.
        let mut finger = Vec::new();
        for p in curve {
            note_touch(&mut finger, TouchEv { action: 2, id: 1, x: p[0], y: p[1], tool: 1, at: None });
        }
        assert_eq!(finger.len(), curve.len());
        let _ = (q, gesture_from_batch);
    }

    fn chat_log(n: usize) -> (crate::client::combat::ChatLog, usize) {
        let mut log = crate::client::combat::ChatLog::default();
        for i in 0..n {
            log.push_mode(format!("line {i} sits on its own row"), [0x80; 4], false, 1, false, None);
        }
        (log, n.saturating_sub(1))
    }

    #[test]
    fn a_downward_drag_scrolls_the_log_toward_older_rows() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let (log, _) = chat_log(12);
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert!(m.chat.follow.follow);
        m.press = Some(Kind::ChatLine(0));
        m.scroll_by([0.0, 48.0], [200, 200], [200, 200]);
        assert!(!m.chat.follow.follow, "finger down should leave the bottom");
        assert!(m.chat.follow.back >= 2, "back {}", m.chat.follow.back);
    }

    #[test]
    fn a_released_stick_pages_again_on_the_next_flick() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let (log, _) = chat_log(20);
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), 400.0, 3, &mut measure);
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        let mut span = 48.0;
        let up = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let before = m.chat.cursor;
        m.apply_pad(&[], up, false, 0.016, None, &layout, &mut span);
        assert_ne!(m.chat.cursor, before);
        assert_eq!(m.chat.page_ms, 1);
        m.apply_pad(&[], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.chat.page_ms, 0, "a neutral stick has to clear the page timer");
        let mid = m.chat.cursor;
        m.apply_pad(&[], up, false, 0.016, None, &layout, &mut span);
        assert_ne!(m.chat.cursor, mid, "the next flick should page at once");
    }

    #[test]
    fn focus_follows_the_chat_cursor() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        let mut log_body = layout.body;
        let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, 4);
        log_body[3] = (bar.pill[1] - log_body[1]).max(layout.target).min(log_body[3]);
        let chrome = crate::client::thor_chat::chat_layout(&layout, log_body, false, false, false);
        let vis = crate::client::thor_chat::visible_rows(chrome.log[3]);
        let (mut log, _) = chat_log(vis + 10);
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        for i in 0..8 {
            log.push_mode(format!("newer {i}"), [0x80; 4], false, 1, false, None);
        }
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        let cursor = m.chat.cursor.expect("a row");
        m.focus = Some(Wid::ChatLine(0));
        let ws = thor_focus::widgets(&layout, &m.focus_in());
        assert!(ws.iter().any(|w| w.id == Wid::ChatLine(cursor as u16)));
        assert!(!ws.iter().any(|w| w.id == Wid::ChatLine(0)));
        m.chat_move(thor_focus::Dir::Right, &ws, &layout);
        assert_eq!(m.focus, Some(Wid::ChatLine(cursor as u16)));
    }

    fn row(label: &str, act: PickAct) -> PickChoice {
        PickChoice { label: label.to_string(), nm: false, act }
    }

    #[test]
    fn a_picked_zone_or_spawn_waits_for_a_second_tap_and_enter_does_not_take_row_0() {
        let mut m = Model::new();
        m.gm_tab = true;
        m.ask_from = thor_logic::GM_TAB;
        m.tab = 4;
        m.ask = Some(thor_page::Ask::Zones);
        m.pick_rows = vec![row("East Ronfaure", PickAct::Zone(101))];
        m.enter(None);
        assert!(m.picker_open(), "Enter does not take the first zone");
        assert!(m.pending.is_none());
        assert!(m.gm_lines.is_empty());

        assert!(m.choose_pick(None, 0));
        assert_eq!(m.pending, Some(thor_page::Pending::Zone("101".into())));
        assert!(m.gm_label(8, "Zone").contains("East Ronfaure"));
        assert!(m.gm_lines.is_empty(), "the row arms the confirm and does not send");
        assert!(!m.picker_open());

        m.ask = Some(thor_page::Ask::Mobs { spawn: true });
        m.tab = 4;
        m.pick_rows = vec![row("NM  Jack  3-5", PickAct::Mob { spawn: true, id: 9 })];
        assert!(m.choose_pick(None, 0));
        assert_eq!(m.pending, Some(thor_page::Pending::Spawn("9".into())));
        assert!(m.gm_lines.is_empty());

        m.put_pending(None);
        m.ask = Some(thor_page::Ask::Mobs { spawn: false });
        m.tab = 4;
        m.pick_rows = vec![row("Hare", PickAct::Mob { spawn: false, id: 4 })];
        assert!(m.choose_pick(None, 0));
        assert!(m.pending.is_none(), "goto id still sends on one tap");
        assert!(!m.gm_lines.is_empty());
    }

    #[test]
    fn a_name_tap_uses_the_list_that_was_shown() {
        let mut m = Model::new();
        m.ask = Some(thor_page::Ask::Names { bring: false });
        m.ask_from = thor_logic::GM_TAB;
        m.tab = 4;
        m.pick_rows = vec![row("Alice", PickAct::Name { bring: false, name: "Alice".into() })];
        assert!(m.choose_pick(None, 0));
        assert_eq!(m.picked, "Alice");
    }

    #[test]
    fn a_drag_on_a_picker_row_scrolls() {
        let mut m = Model::new();
        m.tab = 4;
        m.ask = Some(thor_page::Ask::Zones);
        m.pick_rows = (0..40).map(|i| row(&format!("Zone {i}"), PickAct::Zone(i))).collect();
        m.press = Some(Kind::GmRow(3));
        m.page_max = 800.0;
        m.scroll_by([0.0, -50.0], [200, 200], [200, 200]);
        assert!(m.scroll > 0.0, "a row drag scrolls");
        assert!(m.pending.is_none());
        assert!(m.picker_open());
    }

    #[test]
    fn the_monster_zone_id_stays_in_the_monster_flow_and_gm_off_returns_to_the_map() {
        let mut m = Model::new();
        m.gm_tab = true;
        m.mob_spawn = true;
        m.zone_for_mob = true;
        m.ask_from = thor_logic::GM_TAB;
        m.tab = 4;
        m.ask = Some(thor_page::Ask::Zones);
        m.picker_fallback();
        assert_eq!(m.ask, Some(thor_page::Ask::ZoneForMob));
        m.ask_text = "230".into();
        m.enter(None);
        assert_eq!(m.mob_zone, 230);
        assert_eq!(m.ask, Some(thor_page::Ask::Mobs { spawn: true }));
        assert!(m.pending.is_none());
        assert_eq!(m.tab, 4);

        m.note_gm_tab(false);
        assert!(!m.gm_tab);
        assert!(m.ask.is_none());
        assert_eq!(m.tab, 0);
        assert_eq!(m.ask_from, 0);
    }

    #[test]
    fn answering_a_menu_by_touch_resets_its_scroll() {
        let mut m = Model::new();
        m.server_menu = true;
        m.gm_menu_n = 8;
        m.gm_menu_scroll = 40.0;
        m.gm_menu_cursor = 0;
        let mut span = 1.0;
        m.act(Kind::MenuBack, None, &mut span);
        assert!(!m.server_menu);
        assert_eq!(m.gm_menu_scroll, 0.0);
        assert_eq!(m.gm_menu_n, 0);
        assert!(m.hits_stale);
        let before = m.stamp();
        m.server_menu = true;
        m.gm_menu_scroll = 12.0;
        assert_ne!(m.stamp(), before);
    }

    #[test]
    fn a_second_prompt_keeps_its_own_prefill() {
        let mut m = Model::new();
        m.open_ask(None, thor_page::Ask::Goto, "Alice".into());
        m.open_ask(None, thor_page::Ask::CampName, "creek".into());
        assert_eq!(m.ask_text, "creek");
    }

    fn shoulder(tab: u8, button: u8) -> u8 {
        let mut m = Model::new();
        m.tab = tab;
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        let mut span = 48.0;
        m.apply_pad(&[button], [0.0; 6], false, 0.016, None, &layout, &mut span);
        m.tab
    }

    #[test]
    fn shoulders_follow_the_bars_and_can_leave_chat() {
        assert_eq!(shoulder(4, 11), thor_logic::CHAT_TAB, "Keyboard R1 is Chat");
        assert_eq!(shoulder(6, 11), 0, "the GM tab is off, so that page is not in the row");
        assert_eq!(thor_logic::step_frame(thor_logic::CHAT_TAB, 1, false), 5);
        assert_eq!(thor_logic::step_frame(thor_logic::CHAT_TAB, -1, false), 4);
        #[cfg(feature = "dev-tools")]
        {
            assert_eq!(shoulder(thor_logic::CAMPS_TAB, 11), thor_logic::TIME_TAB, "Camps R1 is Time");
            assert_eq!(shoulder(0, 8), thor_logic::CROSSBAR_TAB, "Map L1 is Crossbar");
            assert_eq!(thor_logic::step_frame(6, 1, true), thor_logic::CAMPS_TAB, "GM R1 is Camps when the tab is on");
        }
        #[cfg(not(feature = "dev-tools"))]
        {
            assert_eq!(shoulder(0, 8), thor_logic::CROSSBAR_TAB, "Map L1 is Crossbar");
            assert_eq!(thor_logic::step_frame(6, 1, true), thor_logic::TIME_TAB, "GM R1 is Time");
        }
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let mut span = 48.0;
        m.shift_tab(1, None, &mut span);
        assert_eq!(m.tab, 5, "leaving Chat goes to Wiki");
        m.tab = thor_logic::CHAT_TAB;
        m.shift_tab(-1, None, &mut span);
        assert_eq!(m.tab, 4, "leaving Chat goes to Keyboard");
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(0);
        m.apply_pad(&[11], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, thor_logic::CHAT_TAB, "R1 on Chat changes channel");
        assert_eq!(m.chat.tab, 1);
    }

    #[test]
    fn shoulders_leave_chat_from_the_end_channels() {
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        let mut span = 48.0;
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(0);
        m.apply_pad(&[8], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, 4, "L1 on the first channel leaves Chat for Keyboard");

        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(crate::client::thor_chat::BATTLE);
        m.apply_pad(&[11], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, 5, "R1 on the last channel leaves Chat for Wiki");

        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(crate::client::thor_chat::SAY);
        m.apply_pad(&[11], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, thor_logic::CHAT_TAB);
        assert_eq!(m.chat.tab, crate::client::thor_chat::SHOUT);
        m.apply_pad(&[], [0.0; 6], false, 0.016, None, &layout, &mut span);
        m.apply_pad(&[8], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, thor_logic::CHAT_TAB);
        assert_eq!(m.chat.tab, crate::client::thor_chat::SAY);
    }

    #[test]
    fn picking_a_reply_at_the_bottom_does_not_count_lines_still_on_screen() {
        use crate::client::thor_chat::Reply;
        let mut log = crate::client::combat::ChatLog::default();
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.push_mode("A : after".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..m.chat.len())
            .find(|i| matches!(m.chat.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        let mut span = 48.0;
        m.chat_pick(tell as u16, None, &mut span);
        assert!(m.chat.offer);
        assert!(m.chat.follow.follow, "a tap at the bottom keeps following");
        assert_eq!(m.chat.follow.back, 0);
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(m.chat.follow.fresh, 0, "the new party line is still on screen");
        assert!(m.chat.follow.follow);
        assert_eq!(m.chat.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        assert!(!m.pad_back(), "Back closes the offer");
        assert!(!m.chat.offer);
        assert!(m.chat.follow.follow, "Back left the log stuck off the bottom");
        log.push_mode("A : later".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(m.chat.follow.fresh, 0);
        assert!(m.chat.follow.follow);

        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..m.chat.len())
            .find(|i| matches!(m.chat.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        m.chat_pick(tell as u16, None, &mut span);
        m.do_reply(None, &mut span, Reply::Tell("Raven".into()));
        assert!(!m.chat.offer);
        assert!(m.chat.follow.follow, "Reply left the log stuck off the bottom");
    }

    #[test]
    fn moving_from_reply_onto_another_line_drops_the_offer() {
        use crate::client::thor_chat::Reply;
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let mut log = crate::client::combat::ChatLog::default();
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..m.chat.len())
            .find(|i| matches!(m.chat.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        let mut span = 48.0;
        m.chat_pick(tell as u16, None, &mut span);
        assert!(m.chat.offer);
        m.focus = Some(Wid::ChatReply);
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        let ws = thor_focus::widgets(&layout, &m.focus_in());
        assert!(ws.iter().any(|w| w.id == Wid::ChatReply));
        m.chat_move(thor_focus::Dir::Up, &ws, &layout);
        assert!(matches!(m.focus, Some(Wid::Search)), "Up from Reply lands on Find, focus {:?}", m.focus);
        m.chat_move(thor_focus::Dir::Up, &ws, &layout);
        assert!(
            matches!(m.focus, Some(Wid::ChatLine(_))),
            "Up from Find should land on a log line, focus {:?}",
            m.focus
        );
        assert!(!m.chat.offer, "the reply followed the line the d-pad landed on");
        assert_ne!(m.chat.cursor, Some(tell));
        assert!(m.chat.follow.follow, "the bottom line is the newest, so the log still follows");
    }

    #[test]
    fn moving_onto_an_older_line_stops_following() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        let chrome = crate::client::thor_chat::chat_layout(&layout, layout.body, false, false, false);
        let vis = crate::client::thor_chat::visible_rows(chrome.log[3]);
        assert!(vis >= 4, "vis {vis}");
        let mut log = crate::client::combat::ChatLog::default();
        for i in 0..(vis + 8) {
            log.push_mode(format!("line {i}"), [0x80; 4], false, 1, false, None);
        }
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        assert!(m.chat.follow.follow);
        let newest = m.chat.cursor.expect("a row");
        m.focus = Some(Wid::Search);
        let ws = thor_focus::widgets(&layout, &m.focus_in());
        m.chat_move(thor_focus::Dir::Up, &ws, &layout);
        assert!(matches!(m.focus, Some(Wid::ChatLine(_))), "focus {:?}", m.focus);
        m.chat_move(thor_focus::Dir::Up, &ws, &layout);
        let landed = m.chat.cursor.expect("a line");
        assert!(matches!(m.focus, Some(Wid::ChatLine(_))), "focus {:?}", m.focus);
        assert!(landed < newest, "up from Find landed on {landed}, newest {newest}");
        assert!(!m.chat.follow.follow);
        let (first, _) = m.chat.window();
        log.push_mode("later".into(), [0x80; 4], false, 1, false, None);
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        assert_eq!(m.chat.cursor, Some(landed), "the next line put the cursor back on the tail");
        assert_eq!(m.chat.window().0, first, "the reading place chased the new line");
    }

    #[test]
    fn every_emote_is_reachable_by_the_pad() {
        use thor_focus::Dir;
        for (px, density) in [([1080u32, 1920], 3.0f32), ([800, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let mut m = Model::new();
            m.tab = thor_logic::CHAT_TAB;
            m.chat.set_tab(crate::client::thor_chat::EMOTE);
            let n = crate::client::thor_chat::EMOTES.len();
            let mut seen = [false; 32];
            let mut visited = std::collections::BTreeSet::new();
            let mut q = vec![(0u8, 0i32)];
            let mut steps = 0;
            while let Some((id, sq)) = q.pop() {
                steps += 1;
                assert!(steps < 2000, "emote walk did not finish {px:?}");
                if !visited.insert((id, sq)) {
                    continue;
                }
                seen[id as usize] = true;
                if seen[..n].iter().all(|on| *on) {
                    break;
                }
                m.chat.set_tab(crate::client::thor_chat::EMOTE);
                m.focus = Some(Wid::Emote(id));
                m.chat.emote_scroll = sq as f32;
                let ws = thor_focus::widgets(&layout, &m.focus_in());
                for d in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
                    m.chat.set_tab(crate::client::thor_chat::EMOTE);
                    m.focus = Some(Wid::Emote(id));
                    m.chat.emote_scroll = sq as f32;
                    m.chat_move(d, &ws, &layout);
                    if let Some(Wid::Emote(next)) = m.focus {
                        q.push((next, m.chat.emote_scroll.round() as i32));
                    }
                }
            }
            let missing: Vec<_> = (0..n).filter(|i| !seen[*i]).collect();
            assert!(missing.is_empty(), "unreachable emotes {missing:?} on {px:?} d={density}");
        }
    }

    #[test]
    fn every_channel_tab_is_reachable_by_the_pad() {
        use thor_focus::Dir;
        for (px, density) in [([1080u32, 1920], 3.0f32), ([800, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let mut m = Model::new();
            m.tab = thor_logic::CHAT_TAB;
            let n = crate::client::thor_chat::N;
            let mut seen = [false; 16];
            let mut visited = std::collections::BTreeSet::new();
            let mut q = vec![(0u8, 0i32)];
            let mut steps = 0;
            while let Some((id, sq)) = q.pop() {
                steps += 1;
                assert!(steps < 2000, "tab walk did not finish {px:?}");
                if !visited.insert((id, sq)) {
                    continue;
                }
                seen[id as usize] = true;
                if seen[..n].iter().all(|on| *on) {
                    break;
                }
                m.focus = Some(Wid::ChatTab(id));
                m.chat.tab_scroll = sq as f32;
                let ws = thor_focus::widgets(&layout, &m.focus_in());
                for d in [Dir::Left, Dir::Right] {
                    m.focus = Some(Wid::ChatTab(id));
                    m.chat.tab_scroll = sq as f32;
                    m.chat_move(d, &ws, &layout);
                    if let Some(Wid::ChatTab(next)) = m.focus {
                        q.push((next, m.chat.tab_scroll.round() as i32));
                    }
                }
            }
            let missing: Vec<_> = (0..n).filter(|i| !seen[*i]).collect();
            assert!(missing.is_empty(), "unreachable tabs {missing:?} on {px:?} d={density}");
        }
    }

    /// Index 0 of every variant. A new `Wid` fails this match until its sample is added.
    fn wid_zero(id: Wid) -> Wid {
        match id {
            Wid::Tab(_) => Wid::Tab(0),
            Wid::Menu => Wid::Menu,
            Wid::NavMore => Wid::NavMore,
            Wid::NavShrink => Wid::NavShrink,
            Wid::NavClose => Wid::NavClose,
            Wid::Zoom(_) => Wid::Zoom(0),
            Wid::Filter(_) => Wid::Filter(0),
            Wid::AutoScan => Wid::AutoScan,
            Wid::MapNames => Wid::MapNames,
            Wid::MapPins => Wid::MapPins,
            Wid::MapDraw => Wid::MapDraw,
            Wid::MapClear => Wid::MapClear,
            Wid::MapTools => Wid::MapTools,
            Wid::MapToolsClose => Wid::MapToolsClose,
            Wid::Map => Wid::Map,
            Wid::Gear(_) => Wid::Gear(0),
            Wid::Status => Wid::Status,
            Wid::Levels => Wid::Levels,
            Wid::Bag(_) => Wid::Bag(0),
            Wid::Sort => Wid::Sort,
            Wid::Pack => Wid::Pack,
            Wid::Item(_) => Wid::Item(0),
            Wid::List => Wid::List,
            Wid::Party(_) => Wid::Party(0),
            Wid::Channel(_) => Wid::Channel(0),
            Wid::Key(_) => Wid::Key(0),
            Wid::Chip(_) => Wid::Chip(0),
            Wid::Search => Wid::Search,
            Wid::Wiki(_) => Wid::Wiki(0),
            Wid::Quest(_) => Wid::Quest(0),
            Wid::Web => Wid::Web,
            Wid::Close => Wid::Close,
            Wid::Page(_) => Wid::Page(0),
            Wid::Swipe(_) => Wid::Swipe(0),
            Wid::ChatTab(_) => Wid::ChatTab(0),
            Wid::ChatLine(_) => Wid::ChatLine(0),
            Wid::ChatReply => Wid::ChatReply,
            Wid::ChatJump => Wid::ChatJump,
            Wid::Emote(_) => Wid::Emote(0),
            Wid::EmoteMotion => Wid::EmoteMotion,
            Wid::Gm(_) => Wid::Gm(0),
            Wid::Camp(_) => Wid::Camp(0),
            Wid::Spot(_, _) => Wid::Spot(0, 0),
            Wid::Pick(_) => Wid::Pick(0),
            Wid::GmRow(_) => Wid::GmRow(0),
            Wid::GmZone => Wid::GmZone,
            Wid::GmBack => Wid::GmBack,
            Wid::GmFallback => Wid::GmFallback,
            Wid::Prompt(_) => Wid::Prompt(0),
            Wid::PromptBack => Wid::PromptBack,
            Wid::Guide(_, _) => Wid::Guide(0, 0),
            Wid::Warp(_) => Wid::Warp(0),
            Wid::Prog(_) => Wid::Prog(0),
            Wid::Time(_) => Wid::Time(0),
            Wid::QuestStep(_, _) => Wid::QuestStep(0, 0),
            Wid::Pool(_) => Wid::Pool(0),
            Wid::RowBubble(_, _) => Wid::RowBubble(0, 0),
            Wid::Loot(_) => Wid::Loot(0),
            Wid::Bubble(_) => Wid::Bubble(0),
            Wid::Rule(_) => Wid::Rule(0),
            Wid::LootRules => Wid::LootRules,
            Wid::RulesBack => Wid::RulesBack,
            Wid::Beast(_) => Wid::Beast(0),
            Wid::BeastRow(_) => Wid::BeastRow(0),
            Wid::Cross(_) => Wid::Cross(0),
            Wid::CrossBar(_) => Wid::CrossBar(0),
            Wid::CrossRow(_) => Wid::CrossRow(0),
            Wid::JobChip(_) => Wid::JobChip(0),
            Wid::JobRow(_) => Wid::JobRow(0),
        }
    }

    #[test]
    fn wid_bits_tags_are_distinct() {
        let samples = [
            Wid::Tab(0),
            Wid::Menu,
            Wid::NavMore,
            Wid::NavShrink,
            Wid::NavClose,
            Wid::Zoom(0),
            Wid::Filter(0),
            Wid::AutoScan,
            Wid::MapNames,
            Wid::MapPins,
            Wid::MapDraw,
            Wid::MapClear,
            Wid::MapTools,
            Wid::MapToolsClose,
            Wid::Map,
            Wid::Gear(0),
            Wid::Status,
            Wid::Levels,
            Wid::Bag(0),
            Wid::Sort,
            Wid::Pack,
            Wid::Item(0),
            Wid::List,
            Wid::Party(0),
            Wid::Channel(0),
            Wid::Key(0),
            Wid::Chip(0),
            Wid::Search,
            Wid::Wiki(0),
            Wid::Quest(0),
            Wid::Web,
            Wid::Close,
            Wid::Page(0),
            Wid::Swipe(0),
            Wid::ChatTab(0),
            Wid::ChatLine(0),
            Wid::ChatReply,
            Wid::ChatJump,
            Wid::Emote(0),
            Wid::EmoteMotion,
            Wid::Gm(0),
            Wid::Camp(0),
            Wid::Spot(0, 0),
            Wid::Pick(0),
            Wid::GmRow(0),
            Wid::GmZone,
            Wid::GmBack,
            Wid::GmFallback,
            Wid::Prompt(0),
            Wid::PromptBack,
            Wid::Guide(0, 0),
            Wid::Warp(0),
            Wid::Prog(0),
            Wid::Time(0),
            Wid::QuestStep(0, 0),
            Wid::Pool(0),
            Wid::RowBubble(0, 0),
            Wid::Loot(0),
            Wid::Bubble(0),
            Wid::Rule(0),
            Wid::LootRules,
            Wid::RulesBack,
            Wid::Beast(0),
            Wid::BeastRow(0),
            Wid::Cross(0),
            Wid::CrossBar(0),
            Wid::CrossRow(0),
            Wid::JobChip(0),
            Wid::JobRow(0),
        ];
        let mut tags = std::collections::BTreeMap::new();
        for id in samples {
            assert_eq!(wid_zero(id), id, "sample is index 0 of {id:?}");
            let tag = super::wid_bits(id) >> 16;
            if let Some(prev) = tags.insert(tag, id) {
                panic!("Wid tag {tag} is shared by {prev:?} and {id:?}");
            }
        }
    }

    #[test]
    fn stamp_folds_the_bits_that_used_to_overlap() {
        let mut m = Model::new();
        let base = m.stamp();
        m.rules.pass_rest = true;
        let pass = m.stamp();
        m.rules.pass_rest = false;
        m.server_menu = true;
        let menu = m.stamp();
        assert_ne!(pass, base);
        assert_ne!(menu, base);
        assert_ne!(pass, menu, "pass_rest must not hash as the server menu");
        m.server_menu = false;
        m.gm_tab = true;
        let gm = m.stamp();
        m.gm_tab = false;
        m.ime_tell_to = Some("A".into());
        let ime = m.stamp();
        m.ime_tell_to = None;
        // Time is on by default. Turning it off must not land on the tell-name hash.
        m.time_tab = false;
        let time = m.stamp();
        assert_ne!(gm, base);
        assert_ne!(ime, base);
        assert_ne!(time, base);
        assert_ne!(gm, ime);
        assert_ne!(ime, time, "a one-letter tell name must not hash as the Time tab");
    }

    #[test]
    fn focus_hash_keeps_a_chat_line_apart_from_reply() {
        assert_ne!(super::wid_bits(Wid::ChatLine(256)), super::wid_bits(Wid::ChatReply));
        assert_eq!(super::wid_bits(Wid::ChatLine(256)) >> 16, 28);
        assert_ne!(super::wid_bits(Wid::ChatLine(512)), super::wid_bits(Wid::ChatJump));
        assert_ne!(super::wid_bits(Wid::Guide(0, 0)), super::wid_bits(Wid::Guide(256, 0)));
        assert_ne!(super::wid_bits(Wid::Guide(144, 1)), super::wid_bits(Wid::Guide(400, 1)));
        assert_ne!(super::wid_bits(Wid::Guide(400, 0)), super::wid_bits(Wid::Prog(0)));
        assert_ne!(super::wid_bits(Wid::QuestStep(256, 0)), super::wid_bits(Wid::QuestStep(0, 1)));
        assert_ne!(super::wid_bits(Wid::QuestStep(1, 0)), super::wid_bits(Wid::Guide(1, 0)));
        assert_ne!(super::wid_bits(Wid::Time(0)), super::wid_bits(Wid::LootRules));
        assert_eq!(super::wid_bits(Wid::Time(0)) >> 16, 64);
        assert_eq!(super::wid_bits(Wid::LootRules) >> 16, 62);
        // Each of these took tag 69 on its own branch. They must stay apart, including a zero index.
        assert_ne!(super::wid_bits(Wid::Emote(0)) >> 16, super::wid_bits(Wid::Levels) >> 16);
        assert_ne!(super::wid_bits(Wid::Warp(0)) >> 16, super::wid_bits(Wid::Emote(0)) >> 16);
        assert_ne!(super::wid_bits(Wid::RowBubble(0, 0)) >> 16, super::wid_bits(Wid::Warp(0)) >> 16);
        assert_ne!(super::wid_bits(Wid::BeastRow(0)) >> 16, super::wid_bits(Wid::RowBubble(0, 0)) >> 16);
        assert_ne!(super::wid_bits(Wid::EmoteMotion) >> 16, super::wid_bits(Wid::Emote(0)) >> 16);
        assert_eq!(super::wid_bits(Wid::Emote(0)) >> 16, 69);
        assert_eq!(super::wid_bits(Wid::EmoteMotion) >> 16, 70);
        assert_eq!(super::star_glyph(true), "★");
        assert_eq!(super::star_glyph(false), "☆");
        assert_eq!(super::button_w("All", 0.0), 0.0);
        assert_eq!(super::button_w("Missing", 10.0), 10.0);
        assert!(super::button_w("Guides", 400.0) > 24.0);
        let mut m = Model::new();
        m.focus = Some(Wid::ChatLine(256));
        let line = m.stamp();
        m.focus = Some(Wid::ChatReply);
        assert_ne!(line, m.stamp());
    }

    #[test]
    fn reply_does_not_keep_text_left_after_typing() {
        assert_eq!(Model::tell_line("Raven", false, "left behind"), "/tell Raven ");
        assert_eq!(Model::tell_line("Raven", false, "/say hello"), "/tell Raven ");
        assert_eq!(Model::tell_line("Raven", true, "/say hello"), "/tell Raven hello");
        assert_eq!(Model::tell_line("Raven", true, ""), "/tell Raven ");
    }

    #[test]
    fn a_chip_tap_sends_and_a_hold_edits() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let up = Touch::Up { id: 1, pos: [10.0, 10.0] };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/sea all".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(40));
        assert_eq!(m.chip_did, 1, "a short lift sends");
        assert!(!m.chip_edited);
        assert!(m.chip_action.is_none());

        // The hold itself does not fill the line. At 500 ms a still finger opens the row.
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/sea all".into()];
        m.swipe_word = "omw ".into();
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // A resting finger jitters a couple of pixels. That is still a hold.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(400));
        assert_eq!(m.chip_did, 0, "400 ms changes nothing");
        assert!(m.chip_action.is_none());
        assert_eq!(m.swipe_word, "omw ");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.is_some(), "a still 500 ms hold opens the row");
        assert_eq!(m.chip_did, 0, "opening the row does not edit or pin");
        assert_eq!(m.recent, vec!["/sea all".to_string()]);
        assert_eq!(m.swipe_word, "omw ");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(520),
        );
        assert_eq!(m.chip_did, 0, "the lift does not send");
        assert!(m.chip_action.is_some(), "the row stays for a tap");

        // A second finger is not a lift. The chip must not send.
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [90.0, 10.0], tool: 1 }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.chip_did, 0, "a second finger does not send the chip");

        // A chip that is not a complete command is left in the line even on a tap.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/echo hi".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(40));
        assert_eq!(m.chip_did, 2);
    }

    #[test]
    fn a_slow_hold_on_a_pin_opens_the_row_and_does_not_unpin() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sea all".into(), "/logout".into()];
        m.swipe_word = "zone ".into();
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [11.0, 12.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(250),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(750));
        assert_eq!(m.pins, vec!["/sea all".to_string(), "/logout".to_string()]);
        assert_eq!(m.chip_did, 0);
        assert_eq!(m.swipe_word, "zone ");
        assert!(m.chip_action.as_ref().is_some_and(|a| a.from_pin && a.cmd == "/sea all"));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [10.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(800),
        );
        assert_eq!(m.pins.len(), 2, "lifting a slow hold does not remove the pin");
        assert!(!cfg.thor_pins_ready);
    }

    #[test]
    fn unpin_is_one_tap_and_undo_puts_a_default_back() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [10.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(540),
        );
        let unpin = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipPinToggle).unwrap().0;
        let at = [unpin[0] + unpin[2] * 0.5, unpin[1] + unpin[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: at, tool: 1 }, Touch::Up { id: 2, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(600),
        );
        assert_eq!(m.pins, vec!["/sit".to_string()], "unpin asks for no second confirm");
        assert!(cfg.thor_pins_ready);
        assert!(m.chip_undo.is_some());
        let undo = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipUndoPin).unwrap().0;
        let at = [undo[0] + undo[2] * 0.5, undo[1] + undo[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 3, pos: at, tool: 1 }, Touch::Up { id: 3, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.pins, vec!["/logout".to_string(), "/sit".to_string()]);
        assert!(m.chip_undo.is_none());

        // The offer lasts 5 s, then the default stays gone.
        m.pins = vec!["/logout".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let t1 = t0 + std::time::Duration::from_secs(2);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t1);
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t1 + std::time::Duration::from_millis(500));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [10.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t1 + std::time::Duration::from_millis(540),
        );
        let unpin = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipPinToggle).unwrap().0;
        let at = [unpin[0] + unpin[2] * 0.5, unpin[1] + unpin[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 4, pos: at, tool: 1 }, Touch::Up { id: 4, pos: at }],
            box_,
            box_,
            &mut span,
            t1 + std::time::Duration::from_millis(600),
        );
        assert!(m.pins.is_empty());
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t1 + std::time::Duration::from_millis(600 + 4999));
        assert!(m.chip_undo.is_some(), "undo is still there just before 5 s");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t1 + std::time::Duration::from_millis(600 + 5000));
        assert!(m.chip_undo.is_none() && m.chip_action.is_none());
        assert!(m.pins.is_empty());
        assert!(cfg.thor_pins_ready);
    }

    #[test]
    fn edit_from_the_row_fills_the_line_and_keeps_the_pin() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sea all".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        let edit = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipEdit).unwrap().0;
        let at = [edit[0] + edit[2] * 0.5, edit[1] + edit[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: at, tool: 1 }, Touch::Up { id: 2, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(600),
        );
        assert_eq!(m.chip_did, 2);
        assert_eq!(m.pins, vec!["/sea all".to_string()]);
        assert!(m.chip_action.is_none());
    }

    #[test]
    fn a_creep_on_an_overflowing_keyboard_does_not_fill_the_line() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.keys_overflow = true;
        m.key_max = 80.0;
        m.recent = vec!["/logout".into()];
        m.swipe_word = "keep ".into();
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // Under the slide slop, so the old hold still treated this as a still finger.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [14.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(300),
        );
        assert_eq!(m.chip_did, 0);
        assert!(m.chip_action.is_none());
        assert_eq!(m.swipe_word, "keep ");
        assert!(m.key_scroll.abs() < 0.01);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [14.0, -20.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(360),
        );
        assert!(m.key_scroll > 0.0, "the drag scrolls");
        assert_eq!(m.chip_did, 0);
        assert!(m.chip_action.is_none());
        assert_eq!(m.swipe_word, "keep ");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(700));
        assert!(m.chip_action.is_none(), "a finger that moved never opens the row");
    }

    #[test]
    fn a_swallowed_chip_enter_does_not_drop_a_later_word() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let up = Touch::Up { id: 1, pos: [10.0, 10.0] };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/check".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.hits.push(([90.0, 10.0, 20.0, 20.0], Kind::Char('a')));
        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0);
        assert!(m.bare_chip_send("/check"), "the enter queued with the tap still matches");

        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(30));
        m.note_swkbd_drained();
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(50));
        assert!(!m.bare_chip_send("/check"), "a game frame that drained the queue retires a swallowed enter");

        m.apply_at(
            None,
            &mut cfg,
            &[down, up, Touch::Down { id: 2, pos: [95.0, 15.0], tool: 1 }, Touch::Up { id: 2, pos: [95.0, 15.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(80),
        );
        assert!(!m.bare_chip_send("/check"), "typing retires the chip enter in the same frame");
    }

    #[test]
    fn a_swipe_trail_keeps_the_last_600ms() {
        let mut m = Model::new();
        let t0 = std::time::Instant::now();
        let ms = |n| std::time::Duration::from_millis(n);
        m.trail = vec![[0.0, 0.0], [6.0, 0.0], [12.0, 0.0]];
        m.trail_at = vec![t0, t0 + ms(200), t0 + ms(500)];
        m.retain_trail(t0 + ms(600));
        assert_eq!(m.trail.len(), 3, "a point 600 ms old is still on the line");
        m.retain_trail(t0 + ms(601));
        assert_eq!(m.trail, vec![[6.0, 0.0], [12.0, 0.0]]);
        m.retain_trail(t0 + ms(200 + 601));
        assert_eq!(m.trail, vec![[12.0, 0.0]]);
        m.retain_trail(t0 + ms(500 + 600));
        assert_eq!(m.trail, vec![[12.0, 0.0]], "a point exactly 600 ms old stays");
        m.retain_trail(t0 + ms(500 + 601));
        assert_eq!(m.trail, vec![[12.0, 0.0]], "the point under a resting finger is not aged off");
    }

    #[test]
    fn a_paused_finger_keeps_the_dot_when_the_trail_was_emptied() {
        let mut m = Model::new();
        let t0 = std::time::Instant::now();
        m.swipe_path = vec![[1.0, 2.0], [5.0, 2.0]];
        // The drawn line has already faded. The finger has not moved past the last sample.
        m.push_trail_point([5.0, 2.0], t0);
        assert_eq!(m.trail, vec![[5.0, 2.0]], "a still finger puts the dot back");
        m.retain_trail(t0 + std::time::Duration::from_millis(700));
        assert_eq!(m.trail.len(), 1, "pausing does not erase the dot");
    }

    #[test]
    fn a_faded_trail_still_decodes_the_whole_swipe() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swiping = true;
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [9.0, 0.0];
        m.swipe_a = [0.5, 1.0];
        m.swipe_key = 1.0;
        let path = crate::client::swipe::trace("cure");
        m.swipe_path = path.clone();
        m.trail = vec![*path.last().unwrap()];
        m.trail_at = vec![std::time::Instant::now()];
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "cure ");
        assert!(m.trail.is_empty() && m.swipe_path.is_empty());
    }

    #[test]
    fn a_swipe_highlights_the_key_under_the_finger_and_clears_on_lift() {
        let mut m = Model::new();
        m.tab = 4;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('q')));
        m.hits.push(([30.0, 0.0, 20.0, 20.0], Kind::Char('w')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(m.under == Some(Kind::Char('q')));
        assert!(m.swiping);
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [35.0, 10.0] }], box_, box_, &mut span);
        assert!(m.under == Some(Kind::Char('w')));
        assert!(m.trail.len() >= 2);
        m.apply(None, &mut cfg, &[Touch::Up { id: 1, pos: [35.0, 10.0] }], box_, box_, &mut span);
        assert!(m.under.is_none());
        assert!(m.trail.is_empty(), "the line is cleared when the finger lifts");
        assert!(!m.swiping);
    }

    #[test]
    fn a_resting_finger_jitters_and_the_hold_still_opens_the_row() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(1.0);
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // 2 px, then 3 px: normal touchscreen noise, inside 8 dp at density 1.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(180),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [10.0, 13.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(360),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "jitter under 8 dp still opens the row");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [11.0, 12.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.chip_did, 0, "the lift after the row is open does not send");

        // Past the slop at density 1: no row and no send. 10 px is still under the 12 px drag.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [20.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.is_none(), "10 px at density 1 is past the hold slop");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [20.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.chip_did, 0, "a drifted hold does not send on the way up");

        // The same 10 px is inside 8 dp once the panel is denser (8 * 2.5 = 20).
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [13.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(120),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [20.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(240),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "10 px is inside 8 dp at density 2.5");

        // 16 px is past the 12 px key drag and inside 8 dp at density 2.5 (20 px). It is still a hold.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [26.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(
            m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"),
            "16 px is inside 8 dp at density 2.5, so the 12 px drag does not cancel the hold"
        );

        // The same travel, lifted before 500 ms, is a tap.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [26.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.bare_line.as_deref(), Some("/sit"), "a short lift inside 8 dp still sends");
        assert_eq!(m.chip_did, 1);

        // Past 8 dp (22 px) the hold does not open and the lift does not send.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [32.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.is_none(), "22 px is past 8 dp at density 2.5");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [32.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.chip_did, 0, "a hold past the slop does not send on the way up");
    }

    #[test]
    fn a_second_finger_lift_does_not_block_the_chip_hold() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        // Finger 1 rests on empty space. Finger 2 takes the chip and becomes the primary.
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 1, pos: [200.0, 200.0], tool: 1 }], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [10.0, 10.0], tool: 1 }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        // Finger 1 lifts well past the slop. That is not the chip's finger.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [213.0, 200.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(80),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 2, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(540));
        assert!(
            m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"),
            "the other finger's lift does not cancel the hold"
        );
    }

    #[test]
    fn a_second_finger_inside_the_dp_slop_rolls_over_the_chip() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        // 8 dp at density 2.5 is 20 px. 16 px is past the old fixed 12 px and still inside the chip's tap.
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [26.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [200.0, 200.0], tool: 1 }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(300),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        // The rollover rule follows the same 8 dp slop: the second finger is the next press (its key is not
        // dropped), and the chip under it is neither held nor sent.
        assert!(m.chip_action.is_none(), "a second finger inside 8 dp rolls the chip over");
        assert_eq!(m.chip_did, 0);
        assert_eq!(m.primary, Some(2));
    }

    #[test]
    fn a_press_keeps_the_command_it_landed_on() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // A command noted before the lift inserts at the front and shifts every later recent.
        m.recent.insert(0, "/wave".into());
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [11.0, 12.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.bare_line.as_deref(), Some("/sit"), "the lift sends the command the finger landed on");
        assert_eq!(m.chip_did, 1);

        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.recent.insert(0, "/wave".into());
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "the row is for the command under the finger");
    }

    #[test]
    fn a_press_uses_the_command_painted_before_the_recent_list_shifts() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        // The chip was painted as Recent(1) = "/sit". Absorb inserts at the front before the finger lands,
        // so a fresh lookup of that index is "/logout".
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.chip_paint.push((Kind::Recent(1), "/sit".into()));
        m.recent.insert(0, "/wave".into());
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.bare_line.as_deref(), Some("/sit"), "the tap sends the command that was painted");
        assert_eq!(m.chip_did, 1);

        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.chip_paint.push((Kind::Recent(1), "/sit".into()));
        m.recent.insert(0, "/wave".into());
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "the row is for the command that was painted");
    }

    #[test]
    fn a_full_pin_row_refuses_another_pin() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = (0..16).map(|i| format!("/p{i}")).collect();
        let kept = m.pins.clone();
        m.recent = vec!["/wave".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(540),
        );
        let pin = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipPinToggle).unwrap().0;
        let at = [pin[0] + pin[2] * 0.5, pin[1] + pin[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: at, tool: 1 }, Touch::Up { id: 2, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(600),
        );
        assert_eq!(m.pins, kept, "a full row does not drop the oldest pin");
        assert_eq!(m.recent, vec!["/wave".to_string()], "the recent stays when the pin is refused");
        assert!(m.chip_undo.is_none());
        assert_eq!(m.chip_status, super::PIN_FULL);
        assert!(!cfg.thor_pins_ready, "a refused pin is not saved");
    }

    #[test]
    fn a_chip_enter_waits_for_the_game_frame_to_drain() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let up = Touch::Up { id: 1, pos: [12.0, 11.0] };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/heal".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0);
        assert_eq!(m.bare_line.as_deref(), Some("/heal"));
        // The companion runs again with no game frame (main surface down, or the opening movie).
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(30));
        assert_eq!(m.bare_line.as_deref(), Some("/heal"), "a companion pass does not drop the token");
        assert!(m.bare_chip_send("/heal"), "the enter still matches when the game frame finally runs");

        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(60));
        // Several companion passes, still no game frame: the token waits.
        for ms in [70, 80] {
            m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(ms));
        }
        assert_eq!(m.bare_line.as_deref(), Some("/heal"), "companion passes alone never retire it");
        m.note_swkbd_drained();
        assert_eq!(m.bare_line.as_deref(), Some("/heal"), "the drain itself leaves it for that frame's Enter");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(90));
        assert!(m.bare_line.is_none(), "the companion pass after a drain retires an Enter that was swallowed");
    }

    #[test]
    fn a_chip_label_is_the_command_cut_with_dots() {
        let width = |s: &str| s.chars().count() as f32;
        assert_eq!(super::ellipsize("/sea all", 20.0, width), "/sea all");
        assert_eq!(super::ellipsize("/pcmd breakup", 8.0, width), "/pcmd...");
        assert_eq!(super::ellipsize("/sea all", 2.0, width), "/s");
    }

    /// An items page with `len` rows, four on screen, and a drag of `px` per 16 ms sample, then a lift.
    fn flung(len: usize, px: f32) -> (Model, std::time::Instant, thor_logic::ScreenLayout) {
        let screen = [1240u32, 1080];
        let sl = thor_logic::screen_layout(screen, 1.0);
        let mut m = Model::new();
        m.note_density(1.0);
        m.tab = 3;
        m.list_len = len;
        m.list_rows = 4.0;
        m.row_h = sl.target;
        m.hits.push(([0.0, 0.0, sl.size[0] as f32, sl.size[1] as f32], Kind::List));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let t0 = std::time::Instant::now();
        let ms = |n: u64| t0 + std::time::Duration::from_millis(n);
        let k = screen[1] as f32 / sl.size[1] as f32;
        let mut y = 700.0;
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [300.0, y], tool: 1 }],
            sl.size,
            screen,
            &mut span,
            ms(0),
        );
        for i in 1..=6u64 {
            y -= px * k;
            let ev = [Touch::Move { id: 1, pos: [300.0, y] }];
            m.apply_at(None, &mut cfg, &ev, sl.size, screen, &mut span, ms(i * 16));
        }
        m.apply_at(None, &mut cfg, &[Touch::Up { id: 1, pos: [300.0, y] }], sl.size, screen, &mut span, ms(6 * 16));
        (m, ms(6 * 16), sl)
    }

    #[test]
    fn an_item_drag_flings_in_pixels_and_a_touch_stops_it() {
        let (mut m, t, sl) = flung(200, 30.0);
        assert!(m.flinging(), "a fast lift flings");
        let lifted = m.scroll;
        assert!(lifted.fract() != 0.0, "the list scrolls in pixels, not rows: {lifted}");
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let one = std::time::Duration::from_millis(16);
        m.apply_at(None, &mut cfg, &[], sl.size, [1240, 1080], &mut span, t + one);
        let after = m.scroll;
        assert!(after > lifted, "momentum keeps the drag's direction: {lifted} -> {after}");
        // A finger down stops it where it is.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [300.0, 500.0], tool: 1 }],
            sl.size,
            [1240, 1080],
            &mut span,
            t + one * 2,
        );
        assert!(!m.flinging());
        let held = m.scroll;
        m.apply_at(None, &mut cfg, &[], sl.size, [1240, 1080], &mut span, t + one * 3);
        assert_eq!(m.scroll, held);
    }

    #[test]
    fn an_item_fling_stops_at_the_end() {
        let (mut m, t, sl) = flung(9, 30.0);
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let one = std::time::Duration::from_millis(16);
        let max = m.list_len as f32 - m.list_rows;
        let mut frames = 0;
        while m.flinging() && frames < 400 {
            frames += 1;
            m.apply_at(None, &mut cfg, &[], sl.size, [1240, 1080], &mut span, t + one * frames);
        }
        assert!(!m.flinging(), "the end stops the fling");
        assert!(frames < 60, "a hard stop, not a long coast past the end: {frames} frames");
        assert!((m.scroll - max).abs() < 1e-4, "stopped on the last row: {} vs {max}", m.scroll);
    }

    #[test]
    fn nm_label_ink_is_dimmer_for_scan_dots() {
        let live = nm_ink(false);
        let dim = nm_ink(true);
        let paper = super::super::thor_map::PAPER_RGB;
        let live_k = super::super::thor_map::contrast_on(live, paper);
        let scan_k = super::super::thor_map::contrast_on(dim, paper);
        assert!(live_k >= 4.5, "{live_k}");
        assert!(scan_k >= 4.5, "{scan_k}");
        assert!(scan_k < live_k, "a Wide Scan label is the quieter red: {scan_k} vs {live_k}");
        assert!(live[2] > live[0] && live[2] > live[1], "an NM stays red");
        assert!(dim[2] > dim[0] && dim[2] > dim[1], "a scan stays red");
        assert_eq!(live[3], 0x80);
        assert_eq!(dim[3], 0x80);
    }

    #[test]
    fn a_map_chip_draws_dark_ink_with_alpha() {
        use crate::render::ui::Blend;
        let mut gu = super::super::game_ui::GameUi::with_font(crate::dat::font::Font::mono(8));
        super::map_chip(&mut gu, "Goblin", 4.0, 8.0, super::super::thor_map::MAP_INK);
        let dark = gu.glyph_quads();
        assert_eq!(dark.len(), 6, "Goblin is six glyphs: {dark:?}");
        assert!(dark.iter().all(|(b, _, _)| *b == Blend::Alpha), "{dark:?}");
        gu.clear();
        super::nm_chip(&mut gu, "NM", 4.0, 8.0, false);
        let nm = gu.glyph_quads();
        assert!(nm.iter().all(|(b, _, _)| *b == Blend::Alpha), "{nm:?}");
        gu.clear();
        gu.companion_text("Scan", 0.0, 0.0, 0, super::WHITE);
        let light = gu.glyph_quads();
        assert_eq!(light.len(), 4, "{light:?}");
        assert!(light.iter().all(|(b, _, _)| *b == Blend::Glyph), "{light:?}");
    }

    use super::PupSrc;

    struct PupFake {
        zone: u16,
        zone_gen: u64,
        zoning: bool,
        house: bool,
        main: u8,
        sub: u8,
        retail: bool,
        slots: Option<[u8; 14]>,
        activated: bool,
        missing: u8,
        throttle: bool,
        /// Send-time element totals. Off while the queue is planned, on when the step must be refused.
        tight: bool,
        sent: Option<std::time::Instant>,
        sends: Vec<u16>,
        refused: u32,
    }

    fn pup_fake() -> PupFake {
        let mut slots = [0u8; 14];
        slots[0] = 1;
        PupFake {
            zone: 100,
            zone_gen: 3,
            zoning: false,
            house: false,
            main: 18,
            sub: 0,
            retail: false,
            slots: Some(slots),
            activated: false,
            missing: 0,
            throttle: true,
            tight: false,
            sent: None,
            sends: Vec::new(),
            refused: 0,
        }
    }

    fn pup_rec(id: u16) -> Option<(u16, u32)> {
        match id {
            0x2001 => Some((0, 0x6666_6666)),
            0x2101 => Some((2, 0x6)),
            0x2102 => Some((2, 0x7)),
            0x2103 => Some((2, 0x2)),
            0x2105 => Some((0, 0)),
            0x2106 => Some((2, 0x1)),
            _ => None,
        }
    }

    fn pup_name(id: u16) -> String {
        match id {
            0x2001 => "Valoredge".into(),
            0x2102 => "Strobe".into(),
            0x2103 => "Coiler".into(),
            _ => String::new(),
        }
    }

    impl PupFake {
        /// A send happened. The stamp moves, and the one-second gate shuts until the test opens it.
        fn stamp_send(&mut self) {
            self.sent = Some(match self.sent {
                Some(t) => t + std::time::Duration::from_millis(1),
                None => std::time::Instant::now(),
            });
            self.throttle = false;
        }
    }

    impl PupSrc for PupFake {
        fn zone(&self) -> u16 {
            self.zone
        }
        fn zone_gen(&self) -> u64 {
            self.zone_gen
        }
        fn zoning(&self) -> bool {
            self.zoning
        }
        fn in_house(&self) -> bool {
            self.house
        }
        fn jobs(&self) -> (u8, u8) {
            (self.main, self.sub)
        }
        fn playonline_locked(&self) -> bool {
            self.retail
        }
        fn char_name(&self) -> &str {
            ""
        }
        fn world_name(&self) -> &str {
            ""
        }
        fn side(&self) -> Option<usize> {
            Some(0)
        }
        fn slots(&self, _side: usize) -> Option<[u8; 14]> {
            self.slots
        }
        fn activated(&self, _side: usize) -> bool {
            self.activated
        }
        fn bonus(&self, _side: usize) -> i32 {
            0
        }
        fn owned(&self, _side: usize, _slot: usize, byte: u8) -> bool {
            byte != 0 && byte != self.missing
        }
        fn rec(&self, id: u16) -> Option<(u16, u32)> {
            if self.tight {
                return match id {
                    // One of each element on the head, and Coiler still costs two. The step no longer fits.
                    0x2001 => Some((0, 0x1111_1111)),
                    0x2103 => Some((2, 0x2)),
                    other => pup_rec(other),
                };
            }
            pup_rec(id)
        }
        fn item_name(&self, id: u16) -> String {
            pup_name(id)
        }
        fn refusal_line(&self) -> String {
            String::new()
        }
        fn throttle_ready(&self) -> bool {
            self.throttle
        }
        fn sent_at(&self) -> Option<std::time::Instant> {
            self.sent
        }
        fn remove_all(&mut self, _side: usize) {
            self.stamp_send();
            self.sends.push(0);
        }
        fn set_slot(&mut self, _slot: usize, item: u16) -> Result<(), &'static str> {
            self.stamp_send();
            self.sends.push(item);
            Ok(())
        }
        fn refuse_out(&mut self) {
            self.refused += 1;
        }
    }

    fn pup_line(act: super::super::thor_pets::Act) -> super::super::thor_pets::Line {
        super::super::thor_pets::Line {
            text: String::new(),
            command: String::new(),
            hold: false,
            dim: false,
            timer: 900,
            act,
            red: false,
        }
    }

    fn cmd_row(text: &str, command: &str, timer: u16) -> super::super::thor_pets::Line {
        super::super::thor_pets::Line {
            text: text.into(),
            command: command.into(),
            hold: timer == 0,
            dim: false,
            timer,
            act: super::super::thor_pets::Act::None,
            red: false,
        }
    }

    fn with_loadout(slots: [u8; 14]) -> (Model, PupFake) {
        let mut m = Model::new();
        m.pets_tap = true;
        // Apply is only reachable with the Pets panel on. The gate ends a queue when it is not.
        m.pets_on = true;
        m.pup_book.rows.push(super::super::thor_pets::Loadout { name: "Storm".into(), slots });
        (m, pup_fake())
    }

    fn coiler() -> [u8; 14] {
        let mut s = [0u8; 14];
        s[0] = 1;
        s[2] = 3;
        s
    }

    #[test]
    fn tick_pup_sends_one_step_after_consider_apply_starts() {
        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(m.pup_apply.is_some());
        assert_eq!(m.pup_apply.as_ref().unwrap().loadout_name(), "Storm");
        assert!(fake.sends.is_empty(), "starting the queue sends nothing");
        let now = std::time::Instant::now();
        assert!(m.pump_pup(&mut fake, now));
        assert_eq!(fake.sends, vec![0x2103]);
        assert!(m.pup_apply.is_some(), "the queue waits for the echo");
    }

    #[test]
    fn apply_then_delete_in_one_frame_keeps_the_list_and_the_queue() {
        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_pick = Some(0);
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Delete));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Rename));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Save));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert_eq!(m.pup_book.rows.len(), 1);
        assert_eq!(m.pup_book.rows[0].name, "Storm");
        assert!(m.pup_draft.is_none());
        assert_eq!(m.pup_apply.as_ref().map(|a| a.loadout_name()), Some("Storm"));
        assert!(fake.sends.is_empty());
    }

    #[test]
    fn consider_apply_refuses_the_whole_set_before_a_send() {
        let mut tight = [0u8; 14];
        tight[0] = 1;
        tight[2] = 2;
        let (mut m, mut fake) = with_loadout(tight);
        m.consider_apply(&mut fake, 0, true);
        assert!(m.pup_apply.is_none());
        assert_eq!(m.pup_note, "Doesn't fit: Strobe");
        assert!(fake.sends.is_empty());

        let mut unknown = [0u8; 14];
        unknown[0] = 1;
        unknown[2] = 4;
        let (mut m, mut fake) = with_loadout(unknown);
        m.consider_apply(&mut fake, 0, true);
        assert_eq!(m.pup_note, "Unknown part in this loadout");
        assert!(m.pup_apply.is_none());

        let mut kind = [0u8; 14];
        kind[0] = 1;
        kind[2] = 5;
        let (mut m, mut fake) = with_loadout(kind);
        m.consider_apply(&mut fake, 0, true);
        assert_eq!(m.pup_note, "Unknown part in this loadout");

        let mut twice = coiler();
        twice[3] = 3;
        let (mut m, mut fake) = with_loadout(twice);
        m.consider_apply(&mut fake, 0, true);
        assert_eq!(m.pup_note, "Doesn't fit: Coiler");
        assert!(fake.sends.is_empty());

        let (mut m, mut fake) = with_loadout(fake.slots.unwrap());
        m.consider_apply(&mut fake, 0, true);
        assert_eq!(m.pup_note, "Already set");
        assert!(m.pup_apply.is_none());
    }

    #[test]
    fn going_on_without_a_missing_part_checks_what_is_left() {
        let mut saved = [0u8; 14];
        saved[0] = 1;
        saved[2] = 9;
        saved[3] = 2;
        let (mut m, mut fake) = with_loadout(saved);
        fake.missing = 9;
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(ask_about(&m, "Storm", saved));
        assert!(m.pup_apply.is_none());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::AskYes));
        assert!(m.pup_apply.is_none());
        assert_eq!(m.pup_note, "Doesn't fit: Strobe");
        assert!(fake.sends.is_empty());

        saved[3] = 0;
        let (mut m, mut fake) = with_loadout(saved);
        fake.missing = 9;
        m.consider_apply(&mut fake, 0, true);
        assert!(ask_about(&m, "Storm", saved));
        m.consider_apply(&mut fake, 0, false);
        assert_eq!(m.pup_note, "Already set");
        assert!(m.pup_apply.is_none());
    }

    #[test]
    fn tick_pup_stops_on_zone_job_and_a_long_gap() {
        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.zone = 101;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert!(fake.sends.is_empty());
        assert_eq!(m.pup_note, "Stopped: you changed zones");

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.zoning = true;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert!(fake.sends.is_empty());
        assert_eq!(m.pup_note, "Stopped: you changed zones");

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.zone_gen += 1;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert_eq!(fake.zone, 100);
        assert_eq!(m.pup_note, "Stopped: you changed zones");
        assert!(fake.sends.is_empty());

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.house = true;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert_eq!(m.pup_note, "Stopped: you changed zones");

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.main = 1;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert_eq!(m.pup_note, "Stopped: you changed jobs");
        assert!(fake.sends.is_empty());

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.activated = true;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert_eq!(m.pup_note, "Stopped: the automaton is out");

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.retail = true;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert_eq!(m.pup_note, "Off on a PlayOnline login");

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.slots = None;
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert_eq!(m.pup_note, "Stopped: no automaton data");

        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        let later = std::time::Instant::now() + super::super::thor_pets::STEP_GAP + std::time::Duration::from_secs(1);
        m.tick_pup(&mut fake, later);
        assert_eq!(m.pup_note, "Stopped: timed out");
        assert!(fake.sends.is_empty());
        assert!(m.pup_apply.is_none());
    }

    #[test]
    fn turning_the_pets_tab_off_ends_the_queue() {
        let (mut m, mut fake) = with_loadout(coiler());
        m.pets_on = true;
        m.tab = thor_logic::PETS_TAB;
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(m.pup_apply.is_some());
        let mut cfg = crate::config::Config::default();
        cfg.thor_pets_tab = false;
        m.note_pet_jobs(&cfg, 18, 0);
        assert!(m.pup_apply.is_some(), "the tick is what ends it, after a job stop would have been named");
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert!(m.pup_apply.is_none());
        assert_eq!(m.tab, 0);
        assert!(fake.sends.is_empty());
        assert!(m.pup_note.is_empty());

        let (mut m, mut fake) = with_loadout(coiler());
        m.pets_on = true;
        m.tab = thor_logic::PETS_TAB;
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        fake.main = 1;
        m.note_pet_jobs(&crate::config::Config::default(), 1, 0);
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert_eq!(m.pup_note, "Stopped: you changed jobs");
        assert!(m.pup_apply.is_none());
        assert!(fake.sends.is_empty());
    }

    #[test]
    fn apply_is_dim_until_pet_commands_on_tap() {
        let (mut m, mut fake) = with_loadout(coiler());
        m.pets_tap = false;
        let panel = m.pup_panel(&fake);
        assert!(panel.dim_apply);
        assert_eq!(panel.refusal, super::super::thor_pets::TAP_HINT);
        assert_eq!(panel.loadouts.len(), 1);
        let mut line = pup_line(super::super::thor_pets::Act::Apply(0));
        line.dim = true;
        m.pup_act(&mut fake, &line);
        assert!(m.pup_apply.is_none());
        line.dim = false;
        m.pup_act(&mut fake, &line);
        assert_eq!(m.pup_note, super::super::thor_pets::TAP_HINT);
        assert!(fake.sends.is_empty());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Save));
        assert_eq!(m.pup_book.rows.len(), 2);
        m.pup_painted();
        m.pup_pick = Some(0);
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Rename));
        assert_eq!(m.pup_draft.as_deref(), Some("Storm"));
        m.pup_painted();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Type('1')));
        assert_eq!(m.pup_draft.as_deref(), Some("Storm1"));
        m.close_pup_pad();
        m.pup_painted();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Delete));
        assert_eq!(m.pup_book.rows.len(), 1);
    }

    /// Off is the old view-only page: a command tap, a held two-hour, and Apply send nothing.
    #[test]
    fn with_pet_commands_off_a_tap_and_apply_send_nothing() {
        let (mut m, mut fake) = with_loadout(coiler());
        m.pets_tap = false;
        m.tab = thor_logic::PETS_TAB;
        m.pet_rows =
            vec![cmd_row("Assault", "/pet \"Assault\" <t>", 12), cmd_row("Astral Flow", "/ja \"Astral Flow\" <me>", 0)];
        m.pet_run(None, 0, false);
        m.pet_run(None, 0, true);
        m.pet_run(None, 1, true);
        assert!(m.pet_sent.is_empty());
        let mut line = pup_line(super::super::thor_pets::Act::Apply(0));
        line.dim = true;
        m.pup_act(&mut fake, &line);
        assert!(m.pup_apply.is_none());
        line.dim = false;
        m.pup_act(&mut fake, &line);
        assert!(m.pup_apply.is_none());
        assert_eq!(m.pup_note, super::super::thor_pets::TAP_HINT);
        assert!(fake.sends.is_empty());
    }

    /// On, a tap and a pad confirm still refuse a two-hour. A hold is what sends it.
    #[test]
    fn a_plain_tap_never_sends_a_two_hour() {
        let mut m = Model::new();
        assert!(m.pets_tap, "the model default is on");
        m.pets_on = true;
        m.tab = thor_logic::PETS_TAB;
        m.pet_rows =
            vec![cmd_row("Assault", "/pet \"Assault\" <t>", 12), cmd_row("Astral Flow", "/ja \"Astral Flow\" <me>", 0)];
        m.pet_cmd_n = 2;
        m.pet_run(None, 1, false);
        assert!(m.pet_sent.is_empty(), "a tap does not send a two-hour");
        m.focus = Some(super::super::thor_focus::Wid::JobRow(1));
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        let mut span = 48.0;
        m.apply_pad(&[3], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert!(m.pet_sent.is_empty(), "a pad confirm is a tap");
        m.pet_run(None, 0, false);
        assert_eq!(m.pet_sent, vec!["/pet \"Assault\" <t>".to_string()]);
        m.pet_sent.clear();
        m.pet_run(None, 1, true);
        assert_eq!(m.pet_sent, vec!["/ja \"Astral Flow\" <me>".to_string()]);
    }

    /// Opening the page, dragging a row, or moving the pad onto a row never sends, on or off.
    #[test]
    fn opening_scrolling_or_focusing_the_pets_page_sends_nothing() {
        for tap in [false, true] {
            let mut m = Model::new();
            m.pets_on = true;
            m.pets_tap = tap;
            m.pet_rows = vec![
                cmd_row("Assault", "/pet \"Assault\" <t>", 12),
                cmd_row("Astral Flow", "/ja \"Astral Flow\" <me>", 0),
            ];
            m.pet_cmd_n = 2;
            m.change_tab(thor_logic::PETS_TAB, None);
            assert_eq!(m.tab, thor_logic::PETS_TAB, "tap {tap}");
            assert!(m.pet_sent.is_empty(), "opening sends nothing, tap {tap}");

            m.page_max = 200.0;
            m.press = Some(Kind::JobRow(0));
            m.scroll_by([0.0, -40.0], [1920, 1080], [1920, 1080]);
            assert!(m.scroll > 0.0, "the list moved, tap {tap}");
            let mut span = 48.0;
            let mut cfg = crate::config::Config::default();
            m.release_primary(
                [0.0, 0.0],
                true,
                std::time::Instant::now(),
                None,
                &mut span,
                [1920, 1080],
                [1920, 1080],
                &mut cfg,
            );
            assert!(m.pet_sent.is_empty(), "scrolling a row sends nothing, tap {tap}");

            let layout = thor_logic::screen_layout([1920, 1080], 2.0);
            let ws = m.page_widgets(&layout, &m.focus_in(), &[]);
            let row = ws.iter().position(|w| matches!(w.id, super::super::thor_focus::Wid::JobRow(_)));
            assert!(row.is_some(), "a row is on the page, tap {tap}");
            let start = ws.iter().position(|w| !matches!(w.id, super::super::thor_focus::Wid::JobRow(_)));
            if let Some(start) = start {
                m.focus = Some(ws[start].id);
            }
            let mut landed = matches!(m.focus, Some(super::super::thor_focus::Wid::JobRow(_)));
            for button in [7u8, 6, 4, 5] {
                if landed {
                    break;
                }
                m.apply_pad(&[button], [0.0; 6], false, 0.016, None, &layout, &mut span);
                m.apply_pad(&[], [0.0; 6], false, 0.016, None, &layout, &mut span);
                landed = matches!(m.focus, Some(super::super::thor_focus::Wid::JobRow(_)));
            }
            assert!(landed, "the pad can rest on a row, tap {tap}, focus {:?}", m.focus);
            assert!(m.pet_sent.is_empty(), "focusing a row sends nothing, tap {tap}");
        }
    }

    #[test]
    fn pad_b_and_back_close_the_ask_and_the_rename_pad() {
        let mut m = Model::new();
        m.pup_ask = Some(who_named("A", [0; 14]));
        assert!(m.system_back(None));
        assert!(m.pup_ask.is_none());
        m.pup_draft = Some("Loadout 1".into());
        m.pup_rename = Some(who_named("Loadout 1", [0; 14]));
        assert!(!m.pad_back(), "pad B stays on the companion");
        assert!(m.pup_draft.is_none());
        assert!(m.pup_rename.is_none());
        m.pup_ask = Some(who_named("B", [1; 14]));
        m.pup_draft = Some("A".into());
        m.pup_rename = Some(who_named("A", [1; 14]));
        m.change_tab(0, None);
        assert!(m.pup_ask.is_none());
        assert!(m.pup_draft.is_none());
        assert!(m.pup_rename.is_none());
    }

    fn who_named(name: &str, slots: [u8; 14]) -> super::PupWho {
        super::PupWho { name: name.into(), slots }
    }

    fn ask_about(m: &super::Model, name: &str, slots: [u8; 14]) -> bool {
        m.pup_ask.as_ref().is_some_and(|w| w.name == name && w.slots == slots)
    }

    /// Apply on a loadout with a missing part, then Delete, in one paint. The book stays, and the
    /// question is still about the loadout that was tapped.
    #[test]
    fn apply_missing_then_delete_in_one_frame_keeps_that_loadout() {
        let mut a = [0u8; 14];
        a[0] = 1;
        a[2] = 9;
        let mut b = a;
        b[3] = 3;
        let mut m = Model::new();
        m.pets_tap = true;
        m.pets_on = true;
        m.pup_book.rows.push(super::super::thor_pets::Loadout { name: "A".into(), slots: a });
        m.pup_book.rows.push(super::super::thor_pets::Loadout { name: "B".into(), slots: b });
        m.pup_pick = Some(0);
        let mut fake = pup_fake();
        fake.missing = 9;
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Delete));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Rename));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Save));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(1)));
        assert_eq!(m.pup_book.rows.len(), 2);
        assert_eq!(m.pup_book.rows[0].name, "A");
        assert_eq!(m.pup_book.rows[1].name, "B");
        assert_eq!(m.pup_book.rows[1].slots, b);
        assert!(ask_about(&m, "A", a));
        assert!(m.pup_draft.is_none());
        assert!(m.pup_apply.is_none());
        assert!(fake.sends.is_empty());
        m.pup_painted();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::AskYes));
        assert!(m.pup_ask.is_none());
        assert!(m.pup_apply.is_none());
        assert_eq!(m.pup_note, "Already set");
        assert!(fake.sends.is_empty(), "Yes is about A, which has nothing left to send");
        assert_eq!(m.pup_book.rows.len(), 2);
    }

    /// The question remembers the loadout. Once that row is gone, Yes sends nothing.
    #[test]
    fn yes_on_a_removed_loadout_sends_nothing() {
        let mut saved = [0u8; 14];
        saved[0] = 1;
        saved[2] = 9;
        saved[3] = 3;
        let (mut m, mut fake) = with_loadout(saved);
        fake.missing = 9;
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(ask_about(&m, "Storm", saved));
        m.pup_book.rows.clear();
        m.pup_painted();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::AskYes));
        m.tick_pup(&mut fake, std::time::Instant::now());
        assert!(m.pup_ask.is_none());
        assert!(m.pup_apply.is_none());
        assert!(fake.sends.is_empty());
    }

    /// OK remembers the loadout the pad was opened on. A row that slid into its old index is not renamed.
    #[test]
    fn ok_on_a_removed_loadout_does_not_rename_the_one_that_slid_over() {
        let (mut m, mut fake) = with_loadout(coiler());
        let mut other = coiler();
        other[3] = 4;
        m.pup_book.rows.push(super::super::thor_pets::Loadout { name: "Other".into(), slots: other });
        m.pup_pick = Some(0);
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Rename));
        assert_eq!(m.pup_draft.as_deref(), Some("Storm"));
        m.pup_book.rows.remove(0);
        m.pup_painted();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Type('x')));
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::TypeOk));
        assert!(m.pup_draft.is_none());
        assert!(m.pup_rename.is_none());
        assert_eq!(m.pup_book.rows.len(), 1);
        assert_eq!(m.pup_book.rows[0].name, "Other");
        assert_eq!(m.pup_book.rows[0].slots, other);
    }

    /// Head already on, then Coiler and a one-cost attachment. Two sends, and the gate between them.
    fn two_steps() -> [u8; 14] {
        let mut s = [0u8; 14];
        s[0] = 1;
        s[2] = 3;
        s[3] = 6;
        s
    }

    fn echo(fake: &mut PupFake, slot: usize, value: u8) {
        let mut slots = fake.slots.unwrap();
        slots[slot] = value;
        fake.slots = Some(slots);
    }

    #[test]
    fn an_echo_sends_the_next_step_only_after_the_one_second_gate() {
        let (mut m, mut fake) = with_loadout(two_steps());
        let t0 = std::time::Instant::now();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(m.pup_apply.is_some());
        assert!(m.tick_pup(&mut fake, t0));
        assert_eq!(fake.sends, vec![0x2103]);
        assert!(!fake.throttle, "the send shuts the one-second gate");
        echo(&mut fake, 2, 3);
        assert!(
            !m.pump_pup(&mut fake, t0 + std::time::Duration::from_millis(200)),
            "the matching echo is in, and the next step waits for the gate"
        );
        assert_eq!(fake.sends, vec![0x2103]);
        assert!(m.pup_apply.is_some());
        fake.throttle = true;
        assert!(m.tick_pup(&mut fake, t0 + std::time::Duration::from_secs(1)));
        assert_eq!(fake.sends, vec![0x2103, 0x2106]);
    }

    #[test]
    fn an_echo_for_another_slot_stops_and_sends_nothing_more() {
        let (mut m, mut fake) = with_loadout(two_steps());
        let t0 = std::time::Instant::now();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(m.tick_pup(&mut fake, t0));
        assert_eq!(fake.sends, vec![0x2103]);
        echo(&mut fake, 5, 1);
        assert!(m.tick_pup(&mut fake, t0 + std::time::Duration::from_millis(200)));
        assert_eq!(m.pup_note, "Stopped: the server answered differently");
        assert!(m.pup_apply.is_none());
        fake.throttle = true;
        assert!(!m.tick_pup(&mut fake, t0 + std::time::Duration::from_secs(1)));
        assert_eq!(fake.sends, vec![0x2103]);
    }

    #[test]
    fn five_seconds_without_an_echo_stops_with_the_timeout_line() {
        let (mut m, mut fake) = with_loadout(two_steps());
        let t0 = std::time::Instant::now();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(m.tick_pup(&mut fake, t0));
        assert_eq!(fake.sends, vec![0x2103]);
        let early = t0 + std::time::Duration::from_millis(4999);
        assert!(!m.tick_pup(&mut fake, early));
        assert!(m.pup_apply.is_some());
        assert!(m.pup_note.is_empty());
        assert!(m.tick_pup(&mut fake, t0 + std::time::Duration::from_secs(5)));
        assert_eq!(m.pup_note, "Stopped: no answer");
        assert!(m.pup_apply.is_none());
        fake.throttle = true;
        echo(&mut fake, 2, 3);
        assert!(!m.tick_pup(&mut fake, t0 + std::time::Duration::from_secs(6)));
        assert_eq!(fake.sends, vec![0x2103]);
    }

    #[test]
    fn a_send_time_capacity_refusal_sends_nothing() {
        let (mut m, mut fake) = with_loadout(coiler());
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(m.pup_apply.is_some());
        fake.tight = true;
        assert!(m.tick_pup(&mut fake, std::time::Instant::now()));
        assert!(fake.sends.is_empty());
        assert_eq!(m.pup_note, "Stopped: that part does not fit");
        assert!(m.pup_apply.is_none());
    }

    #[test]
    fn cancel_between_a_send_and_its_echo_sends_nothing_more() {
        let (mut m, mut fake) = with_loadout(two_steps());
        let t0 = std::time::Instant::now();
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Apply(0)));
        assert!(m.tick_pup(&mut fake, t0));
        assert_eq!(fake.sends, vec![0x2103]);
        m.pup_act(&mut fake, &pup_line(super::super::thor_pets::Act::Cancel));
        assert!(m.pup_apply.is_none());
        echo(&mut fake, 2, 3);
        fake.throttle = true;
        assert!(!m.tick_pup(&mut fake, t0 + std::time::Duration::from_secs(1)));
        assert_eq!(fake.sends, vec![0x2103], "the late echo has no queue left to advance");
        assert!(m.pup_apply.is_none());
    }
}
