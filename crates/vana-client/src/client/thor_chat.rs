//! Companion chat log. Reads the client's `ChatLog` (already filtered the way the game view filters
//! battle lines) and lays it out for the bottom screen. No packets, no second copy of the log:
//! `Board` only keeps the wrapped rows of the tab on screen.

use super::combat::{self, ChatLog};
use super::thor_logic::{self, ScreenLayout};

/// Bottom-bar tab. Keyboard stays 4, Wiki 5, GM 6.
pub const TAB: u8 = thor_logic::CHAT_TAB;

pub const N: usize = 10;
pub const ALL: u8 = 0;
pub const SAY: u8 = 1;
pub const SHOUT: u8 = 2;
pub const PARTY: u8 = 3;
pub const LS1: u8 = 4;
pub const LS2: u8 = 5;
pub const TELL: u8 = 6;
pub const EMOTE: u8 = 7;
pub const SYSTEM: u8 = 8;
pub const BATTLE: u8 = 9;

/// Short labels that fit a thumb. Shout includes yell. LS1 / LS2 are linkshell 1 and 2.
/// Battle also holds the item and loot lines, so the label says so.
pub const LABELS: [&str; N] =
    ["All", "Say", "Shout", "Party", "LS1", "LS2", "Tell", "Emote", "System", "Battle & Loot"];

/// Emote buttons, in the order the grid draws them. The second word is the command the client already
/// parses. Thank is `/praise` (there is no `/thank`). Huh and Think are in the client's emote table.
/// Sit is command 0x33, not an emote id; typing `/sit` is still the path the button uses.
pub const EMOTES: &[(&str, &str)] = &[
    ("Wave", "wave"),
    ("Bow", "bow"),
    ("Cheer", "cheer"),
    ("Clap", "clap"),
    ("Laugh", "laugh"),
    ("Cry", "cry"),
    ("Dance", "dance"),
    ("Yes", "yes"),
    ("No", "no"),
    ("Point", "point"),
    ("Salute", "salute"),
    ("Kneel", "kneel"),
    ("Sit", "sit"),
    ("Poke", "poke"),
    ("Thank", "praise"),
    ("Smile", "smile"),
    ("Sulk", "sulk"),
    ("Shocked", "shocked"),
    ("Doze", "doze"),
    ("Panic", "panic"),
    ("Hurray", "hurray"),
    ("Huh", "huh"),
    ("Think", "think"),
];

/// One wrapped row, in layout units. The retail chat line is about this tall.
pub const LINE: f32 = 16.0;

/// Where a Reply goes on the keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Say,
    Shout,
    Yell,
    Party,
    Ls,
    Ls2,
    Tell(String),
}

/// One wrapped row of a log line. `k` is the log's line number.
#[derive(Clone, Debug)]
pub struct Row {
    pub k: usize,
    pub text: String,
    pub colour: [u8; 4],
    pub reply: Option<Reply>,
}

/// How far the viewport sits above the newest row. `back == 0` follows the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Follow {
    pub back: usize,
    pub follow: bool,
    pub fresh: u32,
}

impl Follow {
    pub const fn bottom() -> Self {
        Self { back: 0, follow: true, fresh: 0 }
    }
}

/// The channel pill, the find box, the log, and (on Emote) the button grid, inside `area`.
#[derive(Clone, Debug)]
pub struct Chrome {
    pub rail: bool,
    pub tabs: Vec<(u8, [f32; 4])>,
    pub tab_clip: [f32; 4],
    pub tab_max: f32,
    /// The floating pill. Labels scroll inside [`Self::tab_clip`], which sits inside this.
    pub pill: [f32; 4],
    /// How far the log runs under the pill. The oldest line can scroll this far clear of it.
    pub under: f32,
    pub find: [f32; 4],
    pub log: [f32; 4],
    pub reply: [f32; 4],
    pub jump: [f32; 4],
    /// Emote buttons at their unscrolled positions. Empty off the Emote channel.
    pub emotes: Vec<(u8, [f32; 4])>,
    pub emote_clip: [f32; 4],
    pub emote_max: f32,
    pub motion: [f32; 4],
}

/// The open tab, unread marks, scroll, and the wrapped rows of that tab.
pub struct Board {
    pub tab: u8,
    seen: [usize; N],
    primed: bool,
    pub follow: Follow,
    pub cursor: Option<usize>,
    pub query: String,
    pub find: bool,
    pub offer: bool,
    pub tab_scroll: f32,
    switched: bool,
    /// Scroll the open channel into its clip on the next paint. A rail drag does not set this.
    snap_tab: bool,
    /// Clip the open channel was last painted in. A drag keeps its offset until this changes.
    seen_clip: bool,
    clip_key: u64,
    /// Timestamp mode baked into the wrapped rows. Turning stamps on or off rebuilds them.
    stamp_key: u64,
    rows: Vec<Row>,
    covered_start: usize,
    covered_end: usize,
    edits: u64,
    width_bits: u32,
    query_key: u64,
    visible: usize,
    drag: f32,
    pub page_ms: u32,
    rail: bool,
    tab_max: f32,
    /// Battle lines and item drops on All. Off until the setting says otherwise.
    battle_in_all: bool,
    /// Extra rows of scroll so the oldest line can sit clear of the pill.
    pad: usize,
    /// Left edge of each label, as a scroll offset. A finger-up snaps to the nearest one.
    label_at: Vec<f32>,
    /// "motion" on an emote, so the client posts no text.
    pub motion: bool,
    pub emote_scroll: f32,
    emote_max: f32,
}

impl Board {
    pub const fn new() -> Self {
        Self {
            tab: ALL,
            seen: [0; N],
            primed: false,
            follow: Follow::bottom(),
            cursor: None,
            query: String::new(),
            find: false,
            offer: false,
            tab_scroll: 0.0,
            switched: false,
            snap_tab: false,
            seen_clip: false,
            clip_key: 0,
            stamp_key: 0,
            rows: Vec::new(),
            covered_start: 0,
            covered_end: 0,
            edits: 0,
            width_bits: 0,
            query_key: 0,
            visible: 1,
            drag: 0.0,
            page_ms: 0,
            rail: false,
            tab_max: 0.0,
            battle_in_all: false,
            pad: 0,
            label_at: Vec::new(),
            motion: false,
            emote_scroll: 0.0,
            emote_max: 0.0,
        }
    }

    /// The setting changed. The open tab's rows are rebuilt on the next sync.
    pub fn set_battle_in_all(&mut self, on: bool) {
        if self.battle_in_all == on {
            return;
        }
        self.battle_in_all = on;
        self.switched = true;
    }

    pub fn toggle_motion(&mut self) {
        self.motion = !self.motion;
    }

    pub fn set_tab(&mut self, tab: u8) {
        let tab = tab.min(N as u8 - 1);
        if tab == self.tab {
            return;
        }
        self.tab = tab;
        self.switched = true;
        self.snap_tab = true;
        self.offer = false;
    }

    pub fn cycle(&mut self, delta: i32) {
        let n = N as i32;
        let t = (self.tab as i32 + delta).rem_euclid(n) as u8;
        self.set_tab(t);
    }

    pub fn set_visible(&mut self, visible: usize) {
        let before = self.rows_below();
        let was_follow = self.follow.follow;
        self.visible = visible.max(1);
        // The page after sync can shrink (the Reply or "N new" row). Keep the picked line,
        // and scroll it into the new window instead of aiming Reply at whatever is left.
        if self.offer && self.cursor.is_some_and(|c| c < self.rows.len()) {
            self.reveal_row(self.cursor.unwrap());
            // `fresh` was the hidden tail. A shorter log hides more of that tail, and a pin
            // that has just left the bottom has to count the rows now sitting under it.
            if !self.follow.follow && (was_follow || self.follow.fresh as usize == before) {
                self.follow.fresh = u32::try_from(self.rows_below()).unwrap_or(u32::MAX);
            }
            return;
        }
        self.clamp_cursor();
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn row(&self, i: usize) -> Option<&Row> {
        self.rows.get(i)
    }

    pub fn selected(&self) -> Option<&Row> {
        self.rows.get(self.cursor?)
    }

    /// First wrapped row to draw, and how many fit.
    pub fn window(&self) -> (usize, usize) {
        let total = self.rows.len();
        let vis = self.visible.max(1);
        if total == 0 {
            return (0, 0);
        }
        let first = first_row(&self.follow, total, vis);
        let n = vis.min(total - first);
        (first, n)
    }

    /// Rebuild or extend the wrapped rows from the log. Battle lines already dropped by the game's
    /// filters are not in `chat`.
    pub fn sync(
        &mut self,
        chat: &ChatLog,
        stamps: (u32, bool),
        width: f32,
        visible: usize,
        measure: &mut dyn FnMut(&str) -> f32,
    ) {
        let start = chat.start();
        let len = chat.len();
        let edits = chat.edits();
        let qk = query_key(&self.query);
        let bits = width.to_bits();
        let query_changed = self.primed && self.query_key != qk;
        // Reply stays on the log line that was picked. A later append or rebuild must not retarget it.
        let keep = if self.offer && !self.switched && !query_changed {
            self.cursor.and_then(|i| {
                let k = self.rows.get(i)?.k;
                let sub = self.rows[..i].iter().rev().take_while(|r| r.k == k).count();
                Some((k, sub))
            })
        } else {
            None
        };
        let sk = stamp_key(stamps);
        let stamps_changed = self.stamp_key != sk;
        let edit_list = if self.edits != edits
            && !self.switched
            && !query_changed
            && !stamps_changed
            && self.covered_start == start
            && self.width_bits == bits
            && self.query_key == qk
            && len >= self.covered_end
        {
            chat.edited_since(self.edits)
        } else {
            None
        };
        let rebuild = self.switched
            || query_changed
            || stamps_changed
            || self.covered_start != start
            || self.width_bits != bits
            || self.query_key != qk
            || len < self.covered_end
            || (self.edits != edits && edit_list.is_none());
        let end_before = self.covered_end;
        if rebuild {
            self.rows.clear();
            self.covered_end = start;
            self.covered_start = start;
            self.edits = edits;
            self.width_bits = bits;
            self.query_key = qk;
            self.stamp_key = sk;
        } else if self.edits != edits
            && let Some(ks) = &edit_list
        {
            self.rewrap_edited(chat, ks, stamps, width, measure);
            self.edits = edits;
        }
        let at_append = self.rows.len();
        for k in self.covered_end..len {
            self.push_k(chat, k, stamps, width, measure);
        }
        self.covered_end = len;
        let total = self.rows.len();
        // A quiet paint and an in-place rewrap already know how many rows were appended.
        // Walking every wrapped row is the rebuild, where old indexes were thrown away.
        let appended = total.saturating_sub(at_append);
        self.visible = visible.max(1);
        let arrived = arrived_count(rebuild, &self.rows, end_before, appended);
        let placed = self.cursor;
        let was_follow = self.follow.follow;
        if self.switched || query_changed {
            self.follow = Follow::bottom();
            self.cursor = total.checked_sub(1);
            self.offer = false;
            self.switched = false;
        } else if !rebuild {
            note_append(&mut self.follow, arrived);
            clamp_follow(&mut self.follow, total, self.visible, self.pad);
            if self.follow.follow {
                self.cursor = total.checked_sub(1);
            } else {
                self.clamp_cursor();
            }
        } else if self.follow.follow {
            self.follow = Follow::bottom();
            self.cursor = total.checked_sub(1);
        } else {
            note_append(&mut self.follow, arrived);
            clamp_follow(&mut self.follow, total, self.visible, self.pad);
            self.clamp_cursor();
        }
        if let Some((k, sub)) = keep {
            // The index still names that log line unless the rows were rebuilt.
            let same = !rebuild && placed.is_some_and(|i| self.rows.get(i).is_some_and(|r| r.k == k));
            if same {
                self.cursor = placed;
                if let Some(c) = self.cursor {
                    self.reveal_row(c);
                }
            } else if let Some(first) = self.rows.iter().position(|r| r.k == k) {
                let n = self.rows[first..].iter().take_while(|r| r.k == k).count();
                if n == 0 {
                    self.offer = false;
                } else {
                    self.cursor = Some(first + sub.min(n - 1));
                    if let Some(c) = self.cursor {
                        self.reveal_row(c);
                    }
                }
            } else {
                self.offer = false;
            }
        }
        // Following stays on until the pinned row would leave. Lines that then sit below the
        // window are what "N new" counts, including when the shorter page did it with no new line.
        if was_follow && !self.follow.follow {
            self.follow.fresh = u32::try_from(self.rows_below()).unwrap_or(u32::MAX);
        }
        self.mark(len);
    }

    fn push_k(
        &mut self,
        chat: &ChatLog,
        k: usize,
        stamps: (u32, bool),
        width: f32,
        measure: &mut dyn FnMut(&str) -> f32,
    ) {
        self.rows.extend(self.rows_for(chat, k, stamps, width, measure));
    }

    /// Replace wrapped rows whose log line was edited in place. Lines not on this tab are skipped,
    /// so a condensed battle line does not remeasure the open channel.
    fn rewrap_edited(
        &mut self,
        chat: &ChatLog,
        ks: &[usize],
        stamps: (u32, bool),
        width: f32,
        measure: &mut dyn FnMut(&str) -> f32,
    ) {
        let mut done = Vec::new();
        for &k in ks {
            if k < self.covered_start || k >= self.covered_end || done.contains(&k) {
                continue;
            }
            done.push(k);
            let built = self.rows_for(chat, k, stamps, width, measure);
            if let Some(start) = self.rows.iter().position(|r| r.k == k) {
                let end = start + self.rows[start..].iter().take_while(|r| r.k == k).count();
                self.splice_rows(start, end, built);
            } else if !built.is_empty() {
                let at = self.rows.iter().position(|r| r.k > k).unwrap_or(self.rows.len());
                self.splice_rows(at, at, built);
            }
        }
    }

    fn splice_rows(&mut self, start: usize, end: usize, fresh: Vec<Row>) {
        let old_n = end - start;
        let new_n = fresh.len();
        self.rows.splice(start..end, fresh);
        let Some(c) = self.cursor else { return };
        if c >= end {
            let delta = new_n as i32 - old_n as i32;
            self.cursor = Some(((c as i32) + delta).max(0) as usize);
        } else if c >= start {
            if new_n == 0 {
                self.cursor = if start > 0 { Some(start - 1) } else { None };
            } else {
                self.cursor = Some(start + (c - start).min(new_n - 1));
            }
        }
    }

    fn rows_for(
        &self,
        chat: &ChatLog,
        k: usize,
        stamps: (u32, bool),
        width: f32,
        measure: &mut dyn FnMut(&str) -> f32,
    ) -> Vec<Row> {
        let Some(((text, colour), (time, is_chat, _))) = chat.timed(k) else { return Vec::new() };
        let colour = *colour;
        let mode = chat.mode(k).unwrap_or(combat::NO_MODE);
        if !shows(self.tab, mode, self.battle_in_all) {
            return Vec::new();
        }
        let who = chat.who(k).map(|(n, _)| n);
        let stamp = stamp_prefix(stamps.0, stamps.1, time, is_chat);
        let shown = if stamp.is_empty() { text.clone() } else { format!("{stamp}{text}") };
        if !self.query.is_empty() && !contains_ignore(&shown, &self.query) {
            return Vec::new();
        }
        let reply = reply_of(mode, who, text);
        wrap_text(&shown, width, measure)
            .into_iter()
            .map(|piece| Row { k, text: piece, colour, reply: reply.clone() })
            .collect()
    }

    fn mark(&mut self, len: usize) {
        if !self.primed {
            self.seen = [len; N];
            self.primed = true;
        }
        mark_seen(&mut self.seen, self.tab, len, self.battle_in_all);
    }

    /// Unread on each tab since it was last on screen. The open tab is always 0. All counts as
    /// viewing every tab it shows, so a say you just read on All is not waiting on Say. Battle
    /// stays unread until Battle (All does not show it).
    pub fn badges(&self, modes: &[u16], start: usize, len: usize) -> [u32; N] {
        let mut out = [0u32; N];
        if !self.primed {
            return out;
        }
        for t in 0..N {
            if t == self.tab as usize {
                continue;
            }
            let from = self.seen[t].clamp(start, len);
            let Some(slice) = modes.get(from.saturating_sub(start)..) else { continue };
            let n = slice.iter().filter(|&&m| shows(t as u8, m, self.battle_in_all)).count();
            out[t] = u32::try_from(n).unwrap_or(u32::MAX);
        }
        out
    }

    pub fn label(&self, index: usize) -> String {
        LABELS.get(index).copied().unwrap_or("").to_string()
    }

    /// One wrapped row toward newer (`delta` > 0) or older. False at the end of the log.
    pub fn step_line(&mut self, delta: i32) -> bool {
        let total = self.rows.len();
        if total == 0 {
            return false;
        }
        let cur = self.cursor.unwrap_or(total - 1) as i32;
        let next = (cur + delta).clamp(0, total as i32 - 1);
        if next == cur {
            return false;
        }
        self.cursor = Some(next as usize);
        self.reveal_row(next as usize);
        // A step off the newest row stops following, even when that row is still on screen.
        if (next as usize) + 1 < total {
            self.follow.follow = false;
        }
        self.offer = false;
        true
    }

    pub fn page(&mut self, dir: i32) {
        let total = self.rows.len();
        if total == 0 {
            return;
        }
        let vis = self.visible.max(1) as i32;
        let cur = self.cursor.unwrap_or(total - 1) as i32;
        let next = (cur + dir * vis).clamp(0, total as i32 - 1) as usize;
        self.cursor = Some(next);
        self.reveal_row(next);
        self.offer = false;
    }

    pub fn jump(&mut self) {
        self.follow = Follow::bottom();
        self.cursor = self.rows.len().checked_sub(1);
        self.offer = false;
    }

    /// A new press starts from no leftover part-row.
    pub fn reset_drag(&mut self) {
        self.drag = 0.0;
    }

    /// Finger drag. Positive `dy` (finger moved down) reveals older rows.
    pub fn drag(&mut self, dy: f32) {
        if !dy.is_finite() {
            return;
        }
        self.drag += dy;
        let steps = (self.drag / LINE) as i32;
        if steps == 0 {
            return;
        }
        self.drag -= steps as f32 * LINE;
        let saved = self.follow;
        self.scroll_rows(-steps);
        // Nowhere to go (a short log). scroll_rows would turn following back on because
        // back stays 0; a picked line has to stay picked.
        if self.follow.back == saved.back {
            self.follow = saved;
        }
        self.offer = false;
    }

    /// A fling of `dy` (finger direction) has nowhere to go: the oldest row is up, or the log follows the bottom.
    pub fn fling_blocked(&self, dy: f32) -> bool {
        let max_back = max_back(self.rows.len(), self.visible, self.pad);
        if dy > 0.0 { self.follow.back >= max_back } else { self.follow.back == 0 }
    }

    /// Pill, pad and emote range from the layout just painted.
    pub fn note_chrome(&mut self, chrome: &Chrome) {
        self.note_rail(chrome.rail, chrome.tab_max);
        self.label_at.clear();
        for (_, r) in &chrome.tabs {
            self.label_at.push((r[0] - chrome.tab_clip[0]).max(0.0));
        }
        self.pad = (chrome.under / LINE).ceil() as usize;
        self.emote_max = chrome.emote_max.max(0.0);
        self.emote_scroll = self.emote_scroll.clamp(0.0, self.emote_max);
        clamp_follow(&mut self.follow, self.rows.len(), self.visible, self.pad);
    }

    /// A finger-up after a drag on the pill. The open tab is not pulled back; the row stops on a label.
    pub fn snap_tabs(&mut self) {
        self.tab_scroll = snap_offset(self.tab_scroll, &self.label_at, self.tab_max);
    }

    /// Scroll the emote grid so a button's home rect sits inside `clip`.
    pub fn reveal_emote(&mut self, home: [f32; 4], clip: [f32; 4], max: f32) {
        self.emote_max = max.max(0.0);
        let top = home[1] - self.emote_scroll;
        let bottom = top + home[3];
        if top < clip[1] {
            self.emote_scroll = (home[1] - clip[1]).max(0.0);
        } else if bottom > clip[1] + clip[3] {
            self.emote_scroll = (home[1] + home[3] - (clip[1] + clip[3])).max(0.0);
        }
        self.emote_scroll = self.emote_scroll.clamp(0.0, self.emote_max);
    }

    /// Finger drag on the emote grid. Positive `dy` (finger moved down) reveals the rows above.
    pub fn scroll_emotes(&mut self, dy: f32) {
        if !dy.is_finite() {
            return;
        }
        self.emote_scroll = (self.emote_scroll - dy).clamp(0.0, self.emote_max);
    }

    /// Rows of scroll past the last line. The paint shifts the window down by this, clear of the pill.
    pub fn clear_rows(&self) -> usize {
        let vis = self.visible.max(1);
        self.follow.back.saturating_sub(self.rows.len().saturating_sub(vis))
    }

    pub fn note_rail(&mut self, rail: bool, tab_max: f32) {
        self.rail = rail;
        self.tab_max = tab_max.max(0.0);
        self.tab_scroll = self.tab_scroll.clamp(0.0, self.tab_max);
    }

    pub fn scroll_tabs(&mut self, delta: f32, max: f32) {
        if !delta.is_finite() {
            return;
        }
        self.tab_scroll = (self.tab_scroll - delta).clamp(0.0, max.max(0.0));
    }

    /// A drag on the channel rail. Vertical when the tabs are a column, horizontal when they are a row.
    pub fn scroll_rail(&mut self, dx: f32, dy: f32) {
        let delta = if self.rail { dy } else { dx };
        self.scroll_tabs(delta, self.tab_max);
    }

    /// Keep the open channel tab inside its clip after the tab changes, or after the rail's clip
    /// changes (Find, or a rotation). A drag on the same clip stays where the finger left it.
    pub fn reveal_tab(&mut self, chrome: &Chrome) {
        let key = clip_key(chrome, self.tab);
        let clip_changed = self.seen_clip && self.clip_key != key;
        if !self.snap_tab && !clip_changed {
            self.clip_key = key;
            self.seen_clip = true;
            return;
        }
        let Some((_, r)) = chrome.tabs.iter().find(|(id, _)| *id == self.tab) else { return };
        self.snap_tab = false;
        self.clip_key = key;
        self.seen_clip = true;
        let clip = chrome.tab_clip;
        if chrome.rail {
            let y = r[1] - self.tab_scroll;
            if y < clip[1] {
                self.tab_scroll = (r[1] - clip[1]).max(0.0);
            } else if y + r[3] > clip[1] + clip[3] {
                self.tab_scroll = (r[1] + r[3] - (clip[1] + clip[3])).max(0.0);
            }
        } else {
            let x = r[0] - self.tab_scroll;
            if x < clip[0] {
                self.tab_scroll = (r[0] - clip[0]).max(0.0);
            } else if x + r[2] > clip[0] + clip[2] {
                self.tab_scroll = (r[0] + r[2] - (clip[0] + clip[2])).max(0.0);
            }
        }
        self.tab_scroll = self.tab_scroll.clamp(0.0, chrome.tab_max);
    }

    fn scroll_rows(&mut self, delta: i32) {
        scroll_rows(&mut self.follow, delta, self.rows.len(), self.visible, self.pad);
        self.clamp_cursor();
    }

    fn reveal_row(&mut self, index: usize) {
        let total = self.rows.len();
        if total == 0 || index >= total {
            return;
        }
        let vis = self.visible.max(1);
        // The pill covers `pad` rows at the top of a full window. clear_rows() shifts that
        // window down, which uncovers the top and clips the same number off the bottom.
        // A row has to land in the band that is actually on screen.
        for _ in 0..total + self.pad + 2 {
            let first = first_row(&self.follow, total, vis);
            let n = vis.min(total - first);
            if n == 0 {
                break;
            }
            let clear = self.follow.back.saturating_sub(total.saturating_sub(vis));
            let cover = self.pad.saturating_sub(clear).saturating_sub(vis.saturating_sub(n));
            let vis_first = first + cover;
            let vis_last = first + n - 1 - clear.min(n - 1);
            let before = self.follow.back;
            if index < vis_first {
                scroll_rows(&mut self.follow, -((vis_first - index) as i32), total, vis, self.pad);
            } else if index > vis_last {
                scroll_rows(&mut self.follow, (index - vis_last) as i32, total, vis, self.pad);
            } else {
                break;
            }
            if self.follow.back == before {
                break;
            }
        }
    }

    fn rows_below(&self) -> usize {
        let total = self.rows.len();
        if total == 0 {
            return 0;
        }
        let (first, n) = self.window();
        total.saturating_sub(first + n)
    }

    fn clamp_cursor(&mut self) {
        let total = self.rows.len();
        if total == 0 {
            self.cursor = None;
            return;
        }
        let vis = self.visible.max(1);
        let first = first_row(&self.follow, total, vis);
        let last = (first + vis - 1).min(total - 1);
        let c = self.cursor.unwrap_or(last).clamp(first, last);
        self.cursor = Some(c);
    }

    /// Mix of what the chat page draws besides the log text itself.
    pub fn bits(&self) -> u64 {
        let mut h = self.tab as u64;
        h = h.wrapping_mul(0x9E37_79B9).wrapping_add(self.follow.back as u64);
        h ^= (self.follow.follow as u64) << 8;
        h ^= (self.follow.fresh as u64) << 16;
        h ^= self.cursor.unwrap_or(0) as u64 ^ ((self.find as u64) << 40) ^ ((self.offer as u64) << 41);
        h ^= (self.motion as u64) << 42;
        h ^= (self.battle_in_all as u64) << 43;
        // Mixed apart so equal pill and emote offsets do not cancel.
        h = h.wrapping_mul(0x9E37_79B9).wrapping_add(self.tab_scroll.to_bits() as u64);
        h = h.wrapping_mul(0x9E37_79B9).wrapping_add(self.emote_scroll.to_bits() as u64);
        h = h.wrapping_mul(0x1000_0000_01b3).wrapping_add(self.query.len() as u64);
        for b in self.query.bytes().take(48) {
            h = h.wrapping_mul(0x1000_0000_01b3).wrapping_add(b as u64);
        }
        h
    }
}

fn stamp_key(stamps: (u32, bool)) -> u64 {
    (stamps.0 as u64) << 1 | u64::from(stamps.1)
}

fn clip_key(chrome: &Chrome, tab: u8) -> u64 {
    let mut h = u64::from(chrome.rail);
    for x in chrome.tab_clip {
        h = h.wrapping_mul(0x9E37_79B9).wrapping_add(x.to_bits() as u64);
    }
    h = h.wrapping_mul(0x9E37_79B9).wrapping_add(chrome.tab_max.to_bits() as u64);
    if let Some((_, r)) = chrome.tabs.iter().find(|(id, _)| *id == tab) {
        for x in *r {
            h = h.wrapping_mul(0x9E37_79B9).wrapping_add(x.to_bits() as u64);
        }
    }
    h
}

fn query_key(q: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    q.hash(&mut s);
    s.finish()
}

fn mark_seen(seen: &mut [usize; N], tab: u8, len: usize, battle_in_all: bool) {
    let t = (tab as usize).min(N - 1);
    seen[t] = len;
    if t == ALL as usize {
        for i in 0..N {
            if i == BATTLE as usize && !battle_in_all {
                continue;
            }
            seen[i] = len;
        }
    }
}

/// A line of this mode belongs on `tab`. All leaves battle and loot lines out unless the setting is on.
pub fn shows(tab: u8, mode: u16, battle_in_all: bool) -> bool {
    let moved = combat::is_battle(mode) || combat::is_loot(mode);
    if tab == BATTLE {
        return moved;
    }
    if moved {
        return tab == ALL && battle_in_all;
    }
    if tab == ALL {
        return true;
    }
    if mode >= 0x100 {
        return false;
    }
    let m = mode as u8;
    match tab {
        SAY => matches!(m, 1 | 9),
        SHOUT => matches!(m, 2 | 10 | 3 | 11),
        PARTY => matches!(m, 5 | 13 | 0xd2),
        LS1 => matches!(m, 6 | 14 | 0xcd),
        LS2 => matches!(m, 0xd5 | 0xd6 | 0xd9),
        TELL => matches!(m, 4 | 12),
        EMOTE => matches!(m, 7 | 15 | 0xd0),
        SYSTEM => is_system(m),
        _ => false,
    }
}

/// Command text, the system banner, and the log window's System rows. Not a channel and not battle.
pub fn is_system(mode: u8) -> bool {
    matches!(mode, 8 | 16 | 0x79 | 0x7b | 0xc8 | 127..=140)
}

/// Tell keeps the sender. Party and linkshell set that channel. Yell is its own prefix.
/// Emote answers in say. System and battle are not a reply.
pub fn reply_of(mode: u16, who: Option<&str>, text: &str) -> Option<Reply> {
    if combat::is_battle(mode) || mode >= 0x100 {
        return None;
    }
    let m = mode as u8;
    Some(match m {
        1 | 9 => Reply::Say,
        2 | 10 => Reply::Shout,
        3 | 11 => Reply::Yell,
        5 | 13 | 0xd2 => Reply::Party,
        6 | 14 | 0xcd => Reply::Ls,
        0xd5 | 0xd6 | 0xd9 => Reply::Ls2,
        4 | 12 => Reply::Tell(tell_name(who, text)),
        7 | 15 | 0xd0 => Reply::Say,
        _ => return None,
    })
}

fn tell_name(who: Option<&str>, text: &str) -> String {
    if let Some(n) = who.map(str::trim).filter(|n| !n.is_empty()) {
        return n.to_string();
    }
    let text = text.trim_start_matches("[GM]");
    if let Some(rest) = text.strip_prefix(">>") {
        if let Some((name, _)) = rest.split_once(" : ") {
            return name.trim().to_string();
        }
    }
    if let Some((name, _)) = text.split_once(">>") {
        return name.trim().trim_start_matches("[GM]").to_string();
    }
    String::new()
}

/// Keyboard chip index: Say, Party, LS, LS2, Shout, Tell.
pub fn keyboard_channel(reply: &Reply) -> u8 {
    match reply {
        Reply::Say => 0,
        Reply::Party => 1,
        Reply::Ls => 2,
        Reply::Ls2 => 3,
        Reply::Shout | Reply::Yell => 4,
        Reply::Tell(_) => 5,
    }
}

pub fn keyboard_prefix(reply: &Reply) -> String {
    match reply {
        Reply::Say => "/say ".to_string(),
        Reply::Shout => "/shout ".to_string(),
        Reply::Yell => "/yell ".to_string(),
        Reply::Party => "/party ".to_string(),
        Reply::Ls => "/linkshell ".to_string(),
        Reply::Ls2 => "/linkshell2 ".to_string(),
        Reply::Tell(n) if n.is_empty() => "/tell ".to_string(),
        Reply::Tell(n) => format!("/tell {n} "),
    }
}

/// Timestamp the log already stored, under the same rule as the game view (config 0xb5, and the
/// every-line switch).
pub fn stamp_prefix(mode: u32, all_lines: bool, time: [u8; 3], chat: bool) -> String {
    match (all_lines, chat) {
        (true, _) => super::cfgapply::stamp_text(if mode == 0 { 2 } else { mode }, time),
        (false, true) => super::cfgapply::stamp_text(mode, time),
        _ => String::new(),
    }
}

fn contains_ignore(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.to_lowercase().contains(&needle.to_lowercase())
}

/// Words onto lines of at most `max`. A word wider than the line breaks by character.
pub fn wrap_text(line: &str, max: f32, measure: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    if line.is_empty() {
        return Vec::new();
    }
    if !max.is_finite() || max < 1.0 {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    for (i, part) in line.split('\n').enumerate() {
        if i > 0 && part.is_empty() {
            out.push(String::new());
            continue;
        }
        wrap_part(part, max, measure, &mut out);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn wrap_part(line: &str, max: f32, measure: &mut dyn FnMut(&str) -> f32, out: &mut Vec<String>) {
    let mut cur = String::new();
    for word in line.split_inclusive(' ') {
        if !cur.is_empty() && measure(&(cur.clone() + word.trim_end())) > max {
            out.push(std::mem::take(&mut cur).trim_end().to_string());
        }
        cur.push_str(word);
        while measure(cur.trim_end()) > max && cur.chars().count() > 1 {
            let mut head = String::new();
            for ch in cur.chars() {
                let next = format!("{head}{ch}");
                if measure(&next) > max && !head.is_empty() {
                    break;
                }
                head.push(ch);
                if measure(&head) > max {
                    break;
                }
            }
            if head.is_empty() {
                break;
            }
            let rest = cur[head.len()..].to_string();
            if rest.is_empty() {
                break;
            }
            cur = rest;
            out.push(head);
        }
    }
    if !cur.trim_end().is_empty() || out.is_empty() {
        out.push(cur.trim_end().to_string());
    }
}

pub fn visible_rows(log_h: f32) -> usize {
    (log_h / LINE).floor().max(1.0) as usize
}

/// Rows that arrived on this paint. A rebuild has to look at log line numbers, because every
/// wrapped row was just created. Anything else only appended past the old end.
fn arrived_count(rebuild: bool, rows: &[Row], end_before: usize, appended: usize) -> usize {
    if rebuild { rows.iter().filter(|r| r.k >= end_before).count() } else { appended }
}

fn note_append(s: &mut Follow, added: usize) {
    if added == 0 {
        return;
    }
    if s.follow {
        s.back = 0;
        s.fresh = 0;
    } else {
        // `back` counts rows up from the bottom. New rows have to join it, or the window slides.
        s.fresh = s.fresh.saturating_add(u32::try_from(added).unwrap_or(u32::MAX));
        s.back = s.back.saturating_add(added);
    }
}

fn max_back(total: usize, visible: usize, pad: usize) -> usize {
    // Extra scroll only for rows that actually sit under the pill. A short log has none,
    // or a downward drag pushes every line off the bottom.
    total.saturating_add(pad).saturating_sub(visible.max(1))
}

fn clamp_follow(s: &mut Follow, total: usize, visible: usize, pad: usize) {
    let max_back = max_back(total, visible, pad);
    // Only the scroll is clamped. Following comes back when the user scrolls to the bottom (scroll_rows) or
    // jumps, never because a short log has nowhere to scroll: a picked line must stay picked.
    if s.back > max_back {
        s.back = max_back;
    }
}

/// `delta` > 0 moves toward newer rows. `pad` is the extra rows that let the oldest line clear the pill.
pub fn scroll_rows(s: &mut Follow, delta: i32, total: usize, visible: usize, pad: usize) {
    let vis = visible.max(1);
    let max_back = max_back(total, vis, pad);
    let next = if delta >= 0 {
        s.back.saturating_sub(delta as usize)
    } else {
        s.back.saturating_add((-delta) as usize).min(max_back)
    };
    s.back = next.min(max_back);
    if s.back == 0 {
        s.follow = true;
        s.fresh = 0;
    } else {
        s.follow = false;
    }
}

pub fn first_row(s: &Follow, total: usize, visible: usize) -> usize {
    let vis = visible.max(1).min(total.max(1));
    total.saturating_sub(vis).saturating_sub(s.back)
}

/// Shorten the log and the emote grid so they end at `stop`. Find and Reply stay where they are.
/// The scroll range is measured again from the buttons, so a row the strip covers can still be reached
/// and a grid that still fits does not scroll.
pub fn lift_chrome(chrome: &mut Chrome, stop: f32) {
    let old = chrome.emote_clip[3];
    chrome.log = clip_end(chrome.log, stop);
    chrome.emote_clip = clip_end(chrome.emote_clip, stop);
    chrome.motion = clip_end(chrome.motion, stop);
    chrome.under = chrome.under.min(chrome.log[3].max(0.0));
    if old - chrome.emote_clip[3] > 0.0 {
        let top = chrome.emote_clip[1];
        let content = chrome.emotes.iter().map(|(_, r)| r[1] + r[3]).fold(top, f32::max) - top;
        chrome.emote_max = (content - chrome.emote_clip[3]).max(0.0);
    }
}

/// Shorten `rect` so its bottom sits on `stop`. A rect that starts at the stop loses its height.
fn clip_end(rect: [f32; 4], stop: f32) -> [f32; 4] {
    if rect[2] <= 1.0 || rect[3] <= 1.0 {
        return rect;
    }
    if rect[1] >= stop {
        return [rect[0], stop, rect[2], 0.0];
    }
    let bottom = rect[1] + rect[3];
    if bottom > stop { [rect[0], rect[1], rect[2], stop - rect[1]] } else { rect }
}

/// One sideways pill at the top. The log fills the page and runs under the pill; Find sits in the footer
/// so it is not covered. On Emote, the button grid takes the band under the pill and the log stays below it.
pub fn chat_layout(layout: &ScreenLayout, area: [f32; 4], reply: bool, jump: bool, emotes: bool) -> Chrome {
    let t = layout.target.max(1.0);
    let g = layout.gap.max(0.0);
    let margin = g.max(4.0);
    let pill_h = t.min(area[3]);
    let pill = [area[0] + margin, area[1] + (margin * 0.35).min(6.0), (area[2] - margin * 2.0).max(t), pill_h];
    let inset = (pill_h * 0.28).min(10.0);
    let tab_clip = [pill[0] + inset, pill[1], (pill[2] - inset * 2.0).max(1.0), pill[3]];
    let (tabs, tab_max) = place_tabs(false, tab_clip, t, g);
    // Full width, same as Reply: a short button on the right is skipped by the d-pad, which
    // steps from the log line onto the wider control below it.
    let (reply_r, jump_r, find, log_bottom) = place_footer(area, pill, t, g, reply, jump);
    let (emote_list, emote_clip, emote_max, motion, content_top) = if emotes {
        place_emotes(area[0], area[2], pill[1] + pill[3] + g, log_bottom, t, g)
    } else {
        (Vec::new(), [0.0; 4], 0.0, [0.0; 4], area[1])
    };
    let log = [area[0], content_top, area[2], (log_bottom - content_top).max(1.0)];
    // The grid already starts below the pill, so the log does not need to clear it.
    let under = if emotes { 0.0 } else { (pill[1] + pill[3] - log[1]).max(0.0).min(log[3]) };
    Chrome {
        rail: false,
        tabs,
        tab_clip,
        tab_max,
        pill,
        under,
        find,
        log,
        reply: reply_r,
        jump: jump_r,
        emotes: emote_list,
        emote_clip,
        emote_max,
        motion,
    }
}

/// Reply, jump and find, from the bottom. They share the room under the pill: a short page
/// shrinks them instead of laying Find over the pill or above `area`.
fn place_footer(
    area: [f32; 4],
    pill: [f32; 4],
    t: f32,
    g: f32,
    reply: bool,
    jump: bool,
) -> ([f32; 4], [f32; 4], [f32; 4], f32) {
    let bottom = area[1] + area[3];
    let reply_h = if reply { t.min(area[3]) } else { 0.0 };
    let jump_h = if jump { t.min((area[3] - reply_h).max(0.0)) } else { 0.0 };
    let find_h = t.min((area[3] - reply_h - jump_h).max(1.0));
    let stacked = stack_footer(area, bottom, g, reply_h, jump_h, find_h);
    let pill_bottom = pill[1] + pill[3];
    let legal = footer_inside(&stacked, area, pill_bottom);
    if legal {
        return stacked;
    }
    // The room under the pill, after one gap. Optional rows drop before Find overlaps it.
    let ceiling = pill_bottom.max(area[1]);
    let room = (bottom - ceiling - g).max(0.0);
    for (use_reply, use_jump) in [(reply, jump), (reply, false), (false, false)] {
        let rows = 1 + usize::from(use_reply) + usize::from(use_jump);
        let gaps = g * rows.saturating_sub(1) as f32;
        if room <= gaps + 1.0 {
            continue;
        }
        let each = ((room - gaps) / rows as f32).min(t);
        if each <= 1.0 {
            continue;
        }
        let stacked =
            stack_footer(area, bottom, g, if use_reply { each } else { 0.0 }, if use_jump { each } else { 0.0 }, each);
        if footer_inside(&stacked, area, pill_bottom) {
            return stacked;
        }
    }
    ([0.0; 4], [0.0; 4], [0.0; 4], bottom.max(area[1] + 1.0))
}

fn footer_inside(stacked: &([f32; 4], [f32; 4], [f32; 4], f32), area: [f32; 4], pill_bottom: f32) -> bool {
    let (reply, jump, find, _) = stacked;
    let row_ok = |r: [f32; 4]| r[3] <= 1.0 || r[1] >= area[1] - 0.5;
    row_ok(*reply) && row_ok(*jump) && row_ok(*find) && (find[3] <= 1.0 || find[1] + 0.5 >= pill_bottom)
}

fn stack_footer(
    area: [f32; 4],
    bottom: f32,
    g: f32,
    reply_h: f32,
    jump_h: f32,
    find_h: f32,
) -> ([f32; 4], [f32; 4], [f32; 4], f32) {
    let mut y = bottom;
    let reply_r = if reply_h > 1.0 {
        y -= reply_h;
        let r = [area[0], y, area[2], reply_h];
        y -= g;
        r
    } else {
        [0.0; 4]
    };
    let jump_r = if jump_h > 1.0 {
        y -= jump_h;
        let r = [area[0], y, area[2], jump_h];
        y -= g;
        r
    } else {
        [0.0; 4]
    };
    y -= find_h;
    let find = if find_h > 1.0 { [area[0], y, area[2], find_h] } else { [0.0; 4] };
    let log_bottom = (y - g).max(area[1] + 1.0);
    (reply_r, jump_r, find, log_bottom)
}

/// The motion chip and the button grid between the pill and the log. At most three rows show; the rest scroll.
fn place_emotes(
    x: f32,
    width: f32,
    top: f32,
    limit: f32,
    t: f32,
    g: f32,
) -> (Vec<(u8, [f32; 4])>, [f32; 4], f32, [f32; 4], f32) {
    let room = (limit - top).max(0.0);
    let keep = if room >= LINE * 2.0 + t { LINE * 2.0 } else { LINE.min(room * 0.45) };
    let band = (room - keep).max(0.0);
    // A button row comes before a full-height chip. A short page shrinks both so one row still fits.
    let btn_want = (t * 0.92).clamp(24.0, 52.0).min(width.max(1.0));
    let chip_want = t * 0.72;
    let (chip_h, btn) = fit_emote_band(band, g, chip_want, btn_want);
    let grid_top = top + chip_h + if chip_h > 1.0 { g } else { 0.0 };
    let grid_room = (top + band - grid_top).max(0.0);
    let cols = if btn > 1.0 { ((width + g) / (btn + g)).floor().max(1.0) as usize } else { 1 };
    let row_pitch = btn + g;
    // The fitted row is `btn` tall. A float short of one pitch must still count as a row.
    let shown = if row_pitch > 1.0 { ((grid_room + g) / row_pitch + 1e-3).floor().clamp(0.0, 3.0) as usize } else { 0 };
    let clip_h = if shown == 0 { 0.0 } else { shown as f32 * btn + shown.saturating_sub(1) as f32 * g };
    let clip = [x, grid_top, width, clip_h];
    let mut emotes = Vec::new();
    let rows = if shown == 0 || btn <= 1.0 {
        0
    } else {
        emotes.reserve(EMOTES.len());
        for i in 0..EMOTES.len() {
            let col = i % cols;
            let row = i / cols;
            emotes.push((i as u8, [x + col as f32 * row_pitch, grid_top + row as f32 * row_pitch, btn, btn]));
        }
        EMOTES.len().div_ceil(cols.max(1))
    };
    let content_h = if rows == 0 { 0.0 } else { rows as f32 * btn + rows.saturating_sub(1) as f32 * g };
    let max = (content_h - clip_h).max(0.0);
    let motion_w = (t * 4.2).min(width).max(btn);
    let motion = if chip_h > 1.0 { [x, top, motion_w, chip_h] } else { [0.0; 4] };
    // `band` is everything above the lines kept for the log, so the grid cannot cover them.
    (emotes, clip, max, motion, (top + band).min(limit))
}

fn place_tabs(rail: bool, clip: [f32; 4], t: f32, g: f32) -> (Vec<(u8, [f32; 4])>, f32) {
    let mut tabs = Vec::with_capacity(N);
    if rail {
        let mut y = clip[1];
        for i in 0..N {
            tabs.push((i as u8, [clip[0], y, clip[2], t]));
            y += t + g;
        }
        let max = (y - g - (clip[1] + clip[3])).max(0.0);
        return (tabs, max);
    }
    let nat: Vec<f32> = LABELS.iter().map(|s| (8.0 + s.chars().count() as f32 * 8.0).max(t)).collect();
    let gaps = g * (N.saturating_sub(1) as f32);
    let need: f32 = nat.iter().sum::<f32>() + gaps;
    if need <= clip[2] + 0.4 {
        let extra = (clip[2] - need).max(0.0) / N as f32;
        let mut x = clip[0];
        for (i, w) in nat.iter().enumerate() {
            let w = w + extra;
            tabs.push((i as u8, [x, clip[1], w, clip[3].min(t)]));
            x += w + g;
        }
        (tabs, 0.0)
    } else {
        let mut x = clip[0];
        for (i, w) in nat.iter().enumerate() {
            tabs.push((i as u8, [x, clip[1], *w, clip[3].min(t)]));
            x += w + g;
        }
        let max = (x - g - (clip[0] + clip[2])).max(0.0);
        (tabs, max)
    }
}

pub fn visible_tabs(chrome: &Chrome, scroll: f32) -> Vec<(u8, [f32; 4])> {
    let s = scroll.clamp(0.0, chrome.tab_max);
    chrome
        .tabs
        .iter()
        .filter_map(|(id, r)| {
            let rect = if chrome.rail { [r[0], r[1] - s, r[2], r[3]] } else { [r[0] - s, r[1], r[2], r[3]] };
            inside(rect, chrome.tab_clip).then_some((*id, rect))
        })
        .collect()
}

fn inside(r: [f32; 4], clip: [f32; 4]) -> bool {
    r[2] > 1.0
        && r[3] > 1.0
        && r[1] >= clip[1] - 0.4
        && r[1] + r[3] <= clip[1] + clip[3] + 0.4
        && r[0] >= clip[0] - 0.4
        && r[0] + r[2] <= clip[0] + clip[2] + 0.4
}

/// Emote buttons whose scrolled rect sits fully in the grid's clip.
pub fn visible_emotes(chrome: &Chrome, scroll: f32) -> Vec<(u8, [f32; 4])> {
    let s = scroll.clamp(0.0, chrome.emote_max);
    chrome
        .emotes
        .iter()
        .filter_map(|(id, r)| {
            let rect = [r[0], r[1] - s, r[2], r[3]];
            inside(rect, chrome.emote_clip).then_some((*id, rect))
        })
        .collect()
}

/// The scroll that lands on the nearest label's left edge.
pub fn snap_offset(scroll: f32, starts: &[f32], max: f32) -> f32 {
    let max = max.max(0.0);
    let scroll = if scroll.is_finite() { scroll.clamp(0.0, max) } else { 0.0 };
    let mut best = scroll;
    let mut best_d = f32::MAX;
    for &start in starts {
        let start = start.clamp(0.0, max);
        let d = (start - scroll).abs();
        if d + 0.01 < best_d {
            best_d = d;
            best = start;
        }
    }
    best
}

/// The unread disc. None at zero, so a quiet channel draws no badge.
pub fn badge_text(n: u32) -> Option<String> {
    if n == 0 {
        None
    } else if n > 99 {
        Some("99+".to_string())
    } else {
        Some(n.to_string())
    }
}

/// The line a tap sends. `motion` is the client's word and has to come before `<t>`, or the
/// parser treats it as a name and still posts the text. Sit is packet 0x0EA, not an emote:
/// it takes neither a target nor "motion".
pub fn emote_command(index: u8, targeted: bool, motion: bool) -> Option<String> {
    let verb = EMOTES.get(index as usize)?.1;
    if verb == "sit" {
        return Some("/sit".to_string());
    }
    let mut line = format!("/{verb}");
    if motion {
        line.push_str(" motion");
    }
    if targeted {
        line.push_str(" <t>");
    }
    Some(line)
}

/// Chip and button heights for `band` px under the pill. The gap is taken out before the
/// scale, and the chip shrinks or drops before a button goes below 18.
fn fit_emote_band(band: f32, g: f32, chip_want: f32, btn_want: f32) -> (f32, f32) {
    if !band.is_finite() || band <= 0.0 {
        return (0.0, 0.0);
    }
    let g = g.max(0.0);
    if band >= chip_want + g + btn_want {
        return (chip_want, btn_want);
    }
    if band < 18.0 {
        return (band, 0.0);
    }
    let avail = (band - g).max(0.0);
    let sum = (chip_want + btn_want).max(1.0);
    let scale = (avail / sum).min(1.0);
    let mut btn = btn_want * scale;
    let mut chip = chip_want * scale;
    if btn < 18.0 {
        btn = 18.0_f32.min(band);
        chip = (avail - btn).max(0.0);
    }
    // A pair that overruns the band by a fraction still floors to zero rows.
    if chip + g + btn > band {
        chip = (band - g - btn).max(0.0);
    }
    if chip <= 1.0 {
        chip = 0.0;
        btn = band.min(btn_want).max(18.0).min(band);
    }
    (chip, btn)
}

/// The keyboard band under the log while Find is open. Same height the wiki search uses.
pub fn find_keys(body: [f32; 4], target: f32) -> [f32; 4] {
    let h = thor_logic::search_keyboard_h(body[3], target);
    [body[0], body[1] + body[3] - h, body[2], h]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_log_keeps_the_picked_line_when_a_message_arrives() {
        let mut f = Follow { back: 0, follow: false, fresh: 0 };
        // 4 lines on a 6-row page: back gets clamped, but follow must stay off.
        f.back = 1;
        clamp_follow(&mut f, 4, 6, 0);
        assert_eq!(f.back, 0);
        assert!(!f.follow, "a picked line on a short tab is not snapped back to following");
    }

    fn measure_chars(s: &str) -> f32 {
        s.chars().count() as f32 * 8.0
    }

    fn sample_modes() -> Vec<(u16, u8)> {
        vec![
            (1, SAY),
            (9, SAY),
            (2, SHOUT),
            (10, SHOUT),
            (3, SHOUT),
            (11, SHOUT),
            (5, PARTY),
            (13, PARTY),
            (0xd2, PARTY),
            (6, LS1),
            (14, LS1),
            (0xd5, LS2),
            (0xd6, LS2),
            (4, TELL),
            (12, TELL),
            (7, EMOTE),
            (15, EMOTE),
            (0x79, SYSTEM),
            (0xc8, SYSTEM),
            (combat::BATTLE | 50, BATTLE),
            (combat::BATTLE_MODE, BATTLE),
        ]
    }

    #[test]
    fn lines_land_on_the_channel_and_battle_stays_off_all() {
        for (mode, tab) in sample_modes() {
            assert!(shows(tab, mode, false), "mode {mode:#x} on {tab}");
            assert!(shows(ALL, mode, false) == (tab != BATTLE), "all {mode:#x}");
            for other in 1..N as u8 {
                if other == tab {
                    continue;
                }
                assert!(!shows(other, mode, false), "mode {mode:#x} leaked onto {other}");
            }
        }
        assert!(shows(ALL, combat::NO_MODE, false));
        assert!(!shows(SYSTEM, combat::NO_MODE, false));
        assert!(shows(ALL, 0xd4, false) && !shows(SAY, 0xd4, false), "unity stays on All");
        assert!(shows(ALL, combat::BATTLE | 80, true));
    }

    #[test]
    fn reply_sets_the_channel_and_the_tell_name() {
        assert_eq!(reply_of(9, Some("A"), "A : hi"), Some(Reply::Say));
        assert_eq!(reply_of(11, None, "A[Zone]: hi"), Some(Reply::Yell));
        assert_eq!(reply_of(5, None, "(A) hi"), Some(Reply::Party));
        assert_eq!(reply_of(6, None, "[1]<A> hi"), Some(Reply::Ls));
        assert_eq!(reply_of(0xd6, None, "[2]<A> hi"), Some(Reply::Ls2));
        assert_eq!(reply_of(7, Some("A"), "A waves."), Some(Reply::Say));
        assert_eq!(reply_of(12, Some("Raven"), "Raven>> hi"), Some(Reply::Tell("Raven".into())));
        assert_eq!(reply_of(4, None, ">>Raven : hi"), Some(Reply::Tell("Raven".into())));
        assert_eq!(reply_of(12, None, "[GM]Raven>> hi"), Some(Reply::Tell("Raven".into())));
        assert!(reply_of(0x79, None, "system").is_none());
        assert!(reply_of(combat::BATTLE | 50, None, "hits").is_none());
        let tell = Reply::Tell("Raven".into());
        assert_eq!(keyboard_channel(&tell), 5);
        assert_eq!(keyboard_prefix(&tell), "/tell Raven ");
        assert_eq!(keyboard_channel(&Reply::Party), 1);
        assert_eq!(keyboard_prefix(&Reply::Ls), "/linkshell ");
        assert_eq!(keyboard_prefix(&Reply::Ls2), "/linkshell2 ");
        assert_eq!(keyboard_prefix(&Reply::Yell), "/yell ");
    }

    #[test]
    fn unread_counts_since_the_tab_was_viewed() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        log.push_mode("A : one".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        log.push_mode("A : two".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        log.push_battle("hits".into(), [0x80; 4], 50);
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let modes = log.modes().to_vec();
        let (start, len) = (log.start(), log.len());
        let b = board.badges(&modes, start, len);
        assert_eq!(b[ALL as usize], 0, "All is on screen");
        assert_eq!(b[SAY as usize], 0, "All showed the says");
        assert_eq!(b[TELL as usize], 0);
        assert_eq!(b[BATTLE as usize], 1, "battle is not on All");
        board.set_tab(BATTLE);
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let b = board.badges(log.modes(), log.start(), log.len());
        assert_eq!(b[BATTLE as usize], 0);
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let b = board.badges(log.modes(), log.start(), log.len());
        assert_eq!(b[PARTY as usize], 1);
        assert_eq!(b[ALL as usize], 1);
        assert_eq!(b[BATTLE as usize], 0);
        assert_eq!(board.len(), 1, "the battle tab is one battle line");
    }

    #[test]
    fn follow_stays_at_the_bottom_until_scrolled() {
        let mut f = Follow::bottom();
        note_append(&mut f, 4);
        assert!(f.follow && f.fresh == 0 && f.back == 0);
        scroll_rows(&mut f, -3, 20, 5, 0);
        assert!(!f.follow && f.back == 3 && f.fresh == 0);
        note_append(&mut f, 2);
        assert_eq!(f.fresh, 2);
        assert_eq!(f.back, 5, "the rows on screen stay put");
        assert_eq!(first_row(&f, 22, 5), 12);
        scroll_rows(&mut f, 100, 22, 5, 0);
        assert!(f.follow && f.fresh == 0 && f.back == 0);
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..12 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert!(board.follow.follow);
        assert!(board.step_line(-1));
        assert!(!board.follow.follow);
        let fresh_at = board.len();
        log.push_mode("say later".into(), [0x80; 4], false, 9, false, None);
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert_eq!(board.follow.fresh, (board.len() - fresh_at) as u32);
        board.jump();
        assert!(board.follow.follow && board.follow.fresh == 0);
        board.page(-1);
        assert!(!board.follow.follow);
        board.page(1);
        assert!(board.follow.follow);
    }

    #[test]
    fn wrap_grows_on_the_narrow_panels() {
        let long = "The quick brown tarutaru jumps over the lazy golem and keeps talking until this line wraps on a wide panel.";
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        let mut narrowest = f32::MAX;
        let mut widest = 0.0f32;
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let layout = thor_logic::screen_layout(px, density);
                let chrome = chat_layout(&layout, layout.body, false, false, false);
                let width = (chrome.log[2] - 8.0).max(1.0);
                let mut measure = measure_chars;
                let rows = wrap_text(long, width, &mut measure);
                assert!(rows.len() >= 2, "{px:?} d={density} w={width} {:?}", rows);
                assert_eq!(wrap_text("Hi", width, &mut measure).len(), 1);
                let one = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
                let broken = wrap_text(one, 8.0 * 4.0, &mut measure);
                assert!(broken.len() >= 6, "{broken:?}");
                assert!(broken.iter().all(|r| r.chars().count() <= 4), "{broken:?}");
                narrowest = narrowest.min(width);
                widest = widest.max(width);
                assert!(chrome.find[3] + 0.6 >= layout.target, "find {px:?}");
                for (_, r) in &chrome.tabs {
                    assert!(r[2] + 0.6 >= layout.target && r[3] + 0.6 >= layout.target, "tab {r:?} {px:?}");
                }
                let mut seen = [false; N];
                let mut s = 0.0;
                loop {
                    for (id, _) in visible_tabs(&chrome, s) {
                        seen[id as usize] = true;
                    }
                    if s >= chrome.tab_max {
                        break;
                    }
                    s = (s + layout.target).min(chrome.tab_max);
                }
                assert!(seen.iter().all(|on| *on), "tabs reachable {px:?} d={density} rail {}", chrome.rail);
            }
        }
        let wide = thor_logic::screen_layout([1920, 1080], 2.0);
        let tall = thor_logic::screen_layout([1080, 1920], 2.0);
        assert!(!chat_layout(&wide, wide.body, false, false, false).rail, "the pill is one row");
        assert!(!chat_layout(&tall, tall.body, false, false, false).rail);
        assert!(widest > narrowest + 8.0, "wide {widest} narrow {narrowest}");
        let mut measure = measure_chars;
        let wide_rows = wrap_text(long, widest, &mut measure).len();
        let narrow_rows = wrap_text(long, narrowest, &mut measure).len();
        assert!(narrow_rows >= wide_rows, "narrow {narrow_rows} wide {wide_rows}");
    }

    #[test]
    fn drag_and_new_lines_keep_the_place() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..8 {
            log.push_mode(format!("line {i} is long enough to sit on its own row"), [0x80; 4], false, 1, false, None);
        }
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        let at = board.follow.back;
        board.drag(LINE * 2.0 + 1.0);
        assert!(board.follow.back >= at + 2);
        assert!(!board.follow.follow);
        let (first, _) = board.window();
        let top = board.row(first).map(|r| r.text.clone());
        let back = board.follow.back;
        log.push_mode("newer".into(), [0x80; 4], false, 1, false, None);
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert_eq!(board.window().0, first, "the dragged place slid onto the new line");
        assert_eq!(board.row(first).map(|r| r.text.clone()), top);
        assert!(board.follow.back > back, "back {}", board.follow.back);
        assert!(board.follow.fresh >= 1);
        board.query = "newer".into();
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert!(board.follow.follow);
        assert_eq!(board.len(), 1);
    }

    #[test]
    fn a_drag_of_the_tab_rail_is_kept_until_the_tab_changes() {
        let layout = thor_logic::screen_layout([1080, 1920], 3.0);
        let chrome = chat_layout(&layout, layout.body, false, false, false);
        assert!(!chrome.rail, "portrait is a row");
        assert!(chrome.tab_max > 1.0, "tabs overflow {}", chrome.tab_max);
        let mut board = Board::new();
        board.note_rail(chrome.rail, chrome.tab_max);
        board.scroll_rail(-100.0, 0.0);
        let kept = board.tab_scroll;
        assert!(kept > 1.0, "scrolled {kept}");
        board.reveal_tab(&chrome);
        assert!((board.tab_scroll - kept).abs() < 0.01, "a paint put the rail back at {}", board.tab_scroll);
        board.scroll_rail(10_000.0, 0.0);
        let at_start: Vec<u8> = visible_tabs(&chrome, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(!at_start.contains(&BATTLE), "battle starts off screen {at_start:?}");
        board.set_tab(BATTLE);
        board.reveal_tab(&chrome);
        let shown: Vec<u8> = visible_tabs(&chrome, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(shown.contains(&BATTLE), "opening battle scrolls it in {shown:?}");
    }

    #[test]
    fn an_edit_rewraps_only_the_changed_line() {
        let mut board = Board::new();
        board.set_tab(SAY);
        let mut log = ChatLog::default();
        log.set_fold(true);
        for i in 0..24 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        log.push_battle("The goblin hits you.".into(), [0x80; 4], 50);
        let sync_calls = |board: &mut Board, log: &ChatLog| {
            let calls = std::cell::Cell::new(0u32);
            let mut measure = |s: &str| {
                calls.set(calls.get() + 1);
                s.chars().count() as f32 * 8.0
            };
            board.sync(log, (0, false), 400.0, 6, &mut measure);
            calls.get()
        };
        let full = sync_calls(&mut board, &log);
        assert!(full > 24, "baseline {full}");
        assert_eq!(board.len(), 24, "battle stays off Say");
        log.push_battle("The goblin hits you.".into(), [0x80; 4], 50);
        let folded = sync_calls(&mut board, &log);
        assert_eq!(folded, 0, "a folded battle line remeasured the say tab");
        log.set_text(0, "edited".into());
        let edited = sync_calls(&mut board, &log);
        assert!(edited > 0 && edited * 3 < full, "edited line measured {edited}, full rebuild was {full}");
        assert_eq!(board.len(), 24);
        assert!(board.row(0).is_some_and(|r| r.text.contains("edited")));
    }

    #[test]
    fn fresh_counts_lines_that_arrive_during_a_rebuild() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..10 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 200.0, 3, &mut measure);
        board.drag(LINE * 4.0);
        assert!(!board.follow.follow);
        assert_eq!(board.follow.fresh, 0);
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.set_text(0, "say 0 edited".into());
        board.sync(&log, (0, false), 200.0, 3, &mut measure);
        assert!(board.follow.fresh >= 1, "an edit hid the new tell, fresh {}", board.follow.fresh);
        assert!((0..board.len()).any(|i| board.row(i).is_some_and(|r| r.text.contains("edited"))));
        let fresh = board.follow.fresh;
        log.push_mode("Raven>> again".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        board.sync(&log, (0, false), 280.0, 3, &mut measure);
        assert!(board.follow.fresh > fresh, "a width change hid the new tell, fresh {}", board.follow.fresh);
        assert!(!board.follow.follow);
    }

    #[test]
    fn a_picked_line_stays_the_reply_target() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        log.push_mode("A : one".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.push_mode("A : two".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..board.len())
            .find(|i| matches!(board.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        board.cursor = Some(tell);
        board.offer = true;
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        assert!(board.offer);
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        assert!(board.offer);
    }

    #[test]
    fn a_pinned_line_stays_put_when_the_window_shrinks() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..5 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        board.cursor = Some(2);
        board.offer = true;
        board.follow.follow = false;
        log.push_mode("B : new".into(), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        log.push_mode("B : newer".into(), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        board.set_visible(3);
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains("A : 2")));
        assert!(board.offer);
        let (first, n) = board.window();
        let c = board.cursor.unwrap();
        assert!(c >= first && c < first + n, "pinned row {c} left the window {first}+{n}");
    }

    #[test]
    fn a_stamp_change_rewrites_every_row() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        log.push_mode("one".into(), [0x80; 4], false, 9, false, None);
        log.push_mode("two".into(), [0x80; 4], false, 9, false, None);
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert!(board.row(0).is_some_and(|r| !r.text.starts_with('[')));
        assert!(board.row(1).is_some_and(|r| r.text.contains("two") && !r.text.starts_with('[')));
        board.sync(&log, (1, false), 400.0, 6, &mut measure);
        assert!(board.row(0).is_some_and(|r| r.text.starts_with('[') && r.text.contains("one")));
        assert!(board.row(1).is_some_and(|r| r.text.starts_with('[') && r.text.contains("two")));
        log.set_text(0, "edited".into());
        board.sync(&log, (1, false), 400.0, 6, &mut measure);
        assert!(board.row(0).is_some_and(|r| r.text.contains("edited") && r.text.starts_with('[')));
        assert!(board.row(1).is_some_and(|r| r.text.starts_with('[') && r.text.contains("two")));
    }

    #[test]
    fn a_clip_change_brings_the_open_tab_back() {
        let row = tabs_along(false, 640.0);
        assert!(row.tab_max > 1.0, "row overflows {}", row.tab_max);
        let mut board = Board::new();
        board.note_rail(row.rail, row.tab_max);
        board.reveal_tab(&row);
        board.scroll_rail(-10_000.0, 0.0);
        let kept = board.tab_scroll;
        assert!(kept > 1.0, "scrolled {kept}");
        board.reveal_tab(&row);
        assert!((board.tab_scroll - kept).abs() < 0.01, "same clip snapped back to {}", board.tab_scroll);
        let hidden: Vec<u8> = visible_tabs(&row, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(!hidden.contains(&ALL), "a drag should leave All outside {hidden:?}");
        let rail = tabs_along(true, 120.0);
        assert!(rail.tab_max > kept, "rail must still hide All at the old scroll, max {}", rail.tab_max);
        let before: Vec<u8> = visible_tabs(&rail, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(!before.contains(&ALL), "old scroll still hides All on the rail {before:?}");
        board.reveal_tab(&rail);
        let shown: Vec<u8> = visible_tabs(&rail, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(shown.contains(&ALL), "a rotation left All outside {shown:?}");
        board.note_rail(rail.rail, rail.tab_max);
        board.scroll_rail(0.0, -40.0);
        let dragged = board.tab_scroll;
        assert!(dragged > 1.0, "the rail drag did not move, scroll {dragged}");
        board.reveal_tab(&rail);
        assert!((board.tab_scroll - dragged).abs() < 0.01, "the new clip must keep a later drag");
    }

    #[test]
    fn a_scrolled_log_keeps_its_rows_when_lines_arrive() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..20 {
            log.push_mode(format!("hist {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 400.0, 5, &mut measure);
        board.drag(LINE * 6.0);
        assert!(!board.follow.follow);
        let (first, _) = board.window();
        let top = board.row(first).unwrap().text.clone();
        let back = board.follow.back;
        for i in 0..10 {
            log.push_mode(format!("new {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 400.0, 5, &mut measure);
        assert_eq!(board.window().0, first, "the reading place slid toward the new rows");
        assert_eq!(board.row(first).unwrap().text, top);
        assert_eq!(board.follow.back, back + 10);
        assert_eq!(board.follow.fresh, 10);
    }

    #[test]
    fn a_pinned_row_counts_only_the_lines_that_fall_below() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..8 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 4, &mut measure);
        assert!(board.follow.follow);
        let (first, _) = board.window();
        assert_eq!(first, 4);
        board.cursor = Some(first);
        board.offer = true;
        for i in 0..3 {
            log.push_mode(format!("B : {i}"), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 4, &mut measure);
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains("A : 4")));
        assert!(board.offer);
        let (now, n) = board.window();
        let c = board.cursor.unwrap();
        assert!(c >= now && c < now + n, "pinned row {c} left the window {now}+{n}");
        assert_eq!(board.follow.fresh, 3, "three lines fell below the pinned row");
        assert!(!board.follow.follow);
    }

    #[test]
    fn lines_still_in_the_window_are_not_counted_new() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..10 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.window().0, 4);
        board.cursor = Some(6);
        board.offer = true;
        for i in 0..3 {
            log.push_mode(format!("B : {i}"), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains("A : 6")));
        let (now, n) = board.window();
        assert!(board.row(now + n - 1).is_some_and(|r| r.text.contains("B : 1")));
        assert_eq!(board.follow.fresh, 1, "two of the three new lines are still on screen");
    }

    #[test]
    fn a_shorter_page_counts_lines_the_pin_pushes_below() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..12 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 8, &mut measure);
        assert!(board.follow.follow);
        let top = board.window().0;
        board.cursor = Some(top);
        board.offer = true;
        board.set_visible(5);
        assert!(!board.follow.follow, "the shorter page left the pin on the tail");
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains(&format!("A : {top}"))));
        let (now, n) = board.window();
        let c = board.cursor.unwrap();
        assert!(c >= now && c < now + n, "pin {c} left {now}+{n}");
        let below = board.len() - (now + n);
        assert!(below > 0);
        assert_eq!(board.follow.fresh, below as u32, "fresh {}", board.follow.fresh);

        let mut board = Board::new();
        let mut log = ChatLog::default();
        for i in 0..10 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        board.cursor = Some(board.window().0);
        board.offer = true;
        for i in 0..4 {
            log.push_mode(format!("B : {i}"), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.follow.fresh, 4, "fresh {}", board.follow.fresh);
        board.set_visible(4);
        let (now, n) = board.window();
        assert_eq!(board.follow.fresh, (board.len() - (now + n)) as u32, "the jump row hid more lines");
        assert!(board.cursor.is_some_and(|c| c >= now && c < now + n));
    }

    #[test]
    fn a_repaint_counts_only_rows_added_past_the_old_end() {
        let rows: Vec<Row> = (0..40).map(|k| Row { k, text: format!("{k}"), colour: [0; 4], reply: None }).collect();
        // The old count kept every wrapped row with k >= end_before. On a no-rebuild paint
        // that is the whole log when end_before is still 0, not the one row just appended.
        let end_before = 0;
        assert_eq!(rows.iter().filter(|r| r.k >= end_before).count(), rows.len());
        assert_eq!(arrived_count(false, &rows, end_before, 1), 1);
        assert_eq!(arrived_count(true, &rows, 38, 40), 2);
    }

    #[test]
    fn an_old_line_growing_a_wrap_is_not_a_new_row() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..12 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        board.drag(LINE * 4.0);
        assert!(!board.follow.follow);
        assert_eq!(board.follow.fresh, 0);
        let before = board.len();
        let top = board.row(board.window().0).unwrap().text.clone();
        log.set_text(0, "say 0 now wraps onto a second row because the panel is narrow".into());
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert!(board.len() > before, "the edit did not wrap, len {}", board.len());
        assert_eq!(board.follow.fresh, 0, "a rewrap of an old line counted as new");
        assert_eq!(board.row(board.window().0).unwrap().text, top);
        let mid = board.window().0;
        log.push_mode("say later".into(), [0x80; 4], false, 9, false, None);
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert_eq!(board.follow.fresh, 1, "fresh {}", board.follow.fresh);
        assert_eq!(board.window().0, mid);
        assert_eq!(board.row(mid).unwrap().text, top);
    }

    #[test]
    fn a_quiet_sync_keeps_a_pinned_reply_without_counting_the_log() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..30 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = board.len() - 1;
        board.cursor = Some(tell);
        board.offer = true;
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert!(board.follow.follow);
        assert_eq!(board.follow.fresh, 0);
        assert_eq!(board.cursor, Some(tell));
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.follow.fresh, 0, "the new line is still on screen");
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
    }

    #[test]
    fn loot_and_battle_leave_all_until_the_setting_is_on() {
        for &(id, mode) in combat::LOOT_LINES {
            let stored = combat::LOOT | mode as u16;
            assert!(combat::is_loot_message(id, mode), "{id:#x} {mode:#x}");
            assert!(shows(BATTLE, stored, false), "battle {id:#x}");
            assert!(!shows(ALL, stored, false), "all {id:#x}");
            assert!(!shows(SYSTEM, stored, false), "system {id:#x}");
            assert!(shows(ALL, stored, true), "setting {id:#x}");
            assert!(shows(BATTLE, stored, true), "battle stays {id:#x}");
            for other in 1..N as u8 {
                if other == BATTLE {
                    continue;
                }
                assert!(!shows(other, stored, false), "{id:#x} leaked onto {other}");
            }
        }
        assert!(shows(BATTLE, combat::BATTLE | 50, false));
        assert!(!shows(ALL, combat::BATTLE | 50, false));
        assert!(shows(ALL, combat::BATTLE | 50, true));
        assert!(shows(SYSTEM, 0x79, false) && shows(ALL, 0x79, false));
        assert!(!shows(BATTLE, 0x79, false), "a system line is not loot");
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        log.push_loot("You find a crystal.".into(), [0x80; 4], 0x79);
        log.push_mode("A : hi".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        log.push_battle("The goblin hits you.".into(), [0x80; 4], 50);
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.len(), 1, "All keeps the say");
        assert!(board.row(0).is_some_and(|r| r.text.contains("hi")));
        board.set_tab(BATTLE);
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.len(), 2, "the drop and the hit");
        assert!(board.row(0).is_some_and(|r| r.text.contains("crystal")));
        board.set_battle_in_all(true);
        board.set_tab(ALL);
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.len(), 3, "the setting puts them back on All");
    }

    #[test]
    fn the_pill_snaps_to_a_label_and_badges_stay_short() {
        assert_eq!(badge_text(0), None);
        assert_eq!(badge_text(7).as_deref(), Some("7"));
        assert_eq!(badge_text(99).as_deref(), Some("99"));
        assert_eq!(badge_text(100).as_deref(), Some("99+"));
        let starts = [0.0, 40.0, 90.0, 150.0];
        assert_eq!(snap_offset(10.0, &starts, 200.0), 0.0);
        assert_eq!(snap_offset(30.0, &starts, 200.0), 40.0);
        assert_eq!(snap_offset(70.0, &starts, 200.0), 90.0);
        assert_eq!(snap_offset(500.0, &starts, 160.0), 150.0);
        assert_eq!(snap_offset(f32::NAN, &starts, 80.0), 0.0);
        let layout = thor_logic::screen_layout([1080, 1920], 3.0);
        let chrome = chat_layout(&layout, layout.body, false, false, false);
        let mut board = Board::new();
        board.note_chrome(&chrome);
        board.scroll_rail(-80.0, 0.0);
        assert!(board.tab_scroll > 1.0, "scrolled {}", board.tab_scroll);
        board.snap_tabs();
        let snapped = board.tab_scroll;
        let edges: Vec<f32> = chrome.tabs.iter().map(|(_, r)| (r[0] - chrome.tab_clip[0]).max(0.0)).collect();
        assert!(
            edges.iter().any(|s| (*s - snapped).abs() < 0.01) || (snapped - chrome.tab_max).abs() < 0.01,
            "snapped {snapped} not on {edges:?}"
        );
    }

    #[test]
    fn each_emote_button_builds_the_command() {
        assert_eq!(EMOTES.iter().find(|e| e.0 == "Thank").map(|e| e.1), Some("praise"));
        assert!(EMOTES.iter().any(|e| e.0 == "Huh" && e.1 == "huh"));
        assert!(EMOTES.iter().any(|e| e.0 == "Think" && e.1 == "think"));
        assert!(EMOTES.iter().any(|e| e.0 == "Sit" && e.1 == "sit"));
        for (i, (_, verb)) in EMOTES.iter().enumerate() {
            let i = i as u8;
            if *verb == "sit" {
                assert_eq!(emote_command(i, false, false).as_deref(), Some("/sit"));
                assert_eq!(emote_command(i, true, false).as_deref(), Some("/sit"));
                assert_eq!(emote_command(i, true, true).as_deref(), Some("/sit"));
                continue;
            }
            assert_eq!(emote_command(i, false, false).as_deref(), Some(format!("/{verb}")).as_deref());
            assert_eq!(emote_command(i, true, false).as_deref(), Some(format!("/{verb} <t>")).as_deref());
            assert_eq!(emote_command(i, false, true).as_deref(), Some(format!("/{verb} motion")).as_deref());
            assert_eq!(emote_command(i, true, true).as_deref(), Some(format!("/{verb} motion <t>")).as_deref());
        }
        assert!(emote_command(u8::MAX, true, true).is_none());
    }

    #[test]
    fn the_pill_and_emotes_fit_the_three_screens() {
        fn holds(r: [f32; 4], area: [f32; 4]) -> bool {
            r[2] <= 1.0
                || r[3] <= 1.0
                || (r[0] >= area[0] - 0.5
                    && r[1] >= area[1] - 0.5
                    && r[0] + r[2] <= area[0] + area[2] + 0.5
                    && r[1] + r[3] <= area[1] + area[3] + 0.5)
        }
        for px in [[1240u32, 1080], [1080, 1920], [800, 480]] {
            let layout = thor_logic::screen_layout(px, 2.0);
            let area = layout.body;
            for (reply, jump) in [(false, false), (true, true)] {
                let chrome = chat_layout(&layout, area, reply, jump, true);
                assert!(!chrome.rail, "{px:?}");
                assert!(holds(chrome.pill, area), "pill {px:?} {:?}", chrome.pill);
                assert!(holds(chrome.find, area), "find {px:?}");
                assert!(holds(chrome.jump, area), "jump {px:?}");
                assert!(holds(chrome.reply, area), "reply {px:?}");
                assert!(holds(chrome.motion, area), "motion {px:?}");
                assert!(holds(chrome.emote_clip, area), "grid {px:?}");
                assert!(holds(chrome.log, area), "log {px:?}");
                assert!(chrome.pill[1] + chrome.pill[3] <= chrome.find[1] + 0.5, "pill covers find {px:?}");
                let clear = chrome.log[3] - chrome.under;
                assert!(clear + 0.5 >= LINE, "log clear {clear} {px:?} reply {reply}");
                if !reply && !jump {
                    assert!(chrome.find[3] + 0.6 >= layout.target, "find height {px:?}");
                    assert!(chrome.emote_clip[3] + 0.5 >= 18.0, "grid shows a row {px:?} {:?}", chrome.emote_clip);
                    assert_eq!(chrome.emotes.len(), EMOTES.len(), "{px:?}");
                    let btn = r_h(&chrome);
                    let shown_rows =
                        if btn > 1.0 { (chrome.emote_clip[3] + layout.gap) / (btn + layout.gap) } else { 0.0 };
                    assert!(shown_rows <= 3.05, "too many rows {shown_rows} {px:?}");
                    assert!(shown_rows >= 0.9, "no row {shown_rows} {px:?}");
                }
                for (_, r) in &chrome.emotes {
                    let dy = (r[1] - chrome.emote_clip[1]).clamp(0.0, chrome.emote_max);
                    let shown = [r[0], r[1] - dy, r[2], r[3]];
                    assert!(holds(shown, area), "button {shown:?} {px:?}");
                    assert!(
                        shown[1] + 0.5 >= chrome.emote_clip[1]
                            && shown[1] + shown[3] <= chrome.emote_clip[1] + chrome.emote_clip[3] + 0.5,
                        "button not in the grid {shown:?} clip {:?} {px:?}",
                        chrome.emote_clip
                    );
                }
                for (_, r) in visible_tabs(&chrome, 0.0) {
                    assert!(holds(r, chrome.pill), "label {r:?} outside the pill {px:?}");
                }
            }
        }
    }

    #[test]
    fn battle_in_all_and_the_two_scrolls_change_the_stamp() {
        let mut board = Board::new();
        let base = board.bits();
        board.set_battle_in_all(true);
        assert_ne!(board.bits(), base, "toggling battle in All has to repaint");
        board.set_battle_in_all(false);
        assert_eq!(board.bits(), base);
        // The same offset on both strips used to XOR to the base stamp.
        board.tab_scroll = 40.0;
        let tabs = board.bits();
        board.tab_scroll = 0.0;
        board.emote_scroll = 40.0;
        let emotes = board.bits();
        assert_ne!(tabs, emotes, "one scroll matched the other");
        board.tab_scroll = 40.0;
        assert_ne!(board.bits(), base, "equal scrolls cancelled");
    }

    #[test]
    fn a_short_log_cannot_scroll_off_the_page() {
        assert_eq!(max_back(2, 20, 3), 0);
        assert_eq!(max_back(40, 20, 3), 23);
        assert_eq!(max_back(20, 20, 3), 3);
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        log.push_mode("one".into(), [0x80; 4], false, 1, false, None);
        log.push_mode("two".into(), [0x80; 4], false, 1, false, None);
        board.sync(&log, (0, false), 400.0, 20, &mut measure);
        let mut chrome =
            chat_layout(&thor_logic::screen_layout([1920, 1080], 2.0), [0.0, 0.0, 800.0, 400.0], false, false, false);
        chrome.under = LINE * 3.0;
        board.note_chrome(&chrome);
        board.cursor = Some(0);
        board.follow.follow = false;
        board.drag(LINE * 8.0);
        assert_eq!(board.follow.back, 0, "a short log scrolled off");
        assert!(!board.follow.follow, "the drag turned following back on");
        assert_eq!(board.cursor, Some(0));
    }

    #[test]
    fn the_top_row_scrolls_clear_of_the_pill() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..40 {
            log.push_mode(format!("line {i}"), [0x80; 4], false, 1, false, None);
        }
        board.sync(&log, (0, false), 400.0, 10, &mut measure);
        let mut chrome =
            chat_layout(&thor_logic::screen_layout([1920, 1080], 2.0), [0.0, 0.0, 800.0, 400.0], false, false, false);
        chrome.under = LINE * 3.0;
        board.note_chrome(&chrome);
        assert_eq!(board.clear_rows(), 0);
        while board.step_line(-1) {}
        assert_eq!(board.cursor, Some(0));
        assert!(board.clear_rows() >= 3, "clear {}", board.clear_rows());
        let (first, n) = board.window();
        let clear = board.clear_rows();
        let vis_last = first + n - 1 - clear.min(n.saturating_sub(1));
        assert!(board.cursor.unwrap() <= vis_last, "cursor on a clipped row");
        assert!(board.step_line(1));
        let (first, n) = board.window();
        let clear = board.clear_rows();
        let c = board.cursor.unwrap();
        let cover = 3usize.saturating_sub(clear);
        let vis_first = first + cover;
        let vis_last = first + n - 1 - clear.min(n.saturating_sub(1));
        assert!(c >= vis_first && c <= vis_last, "cursor {c} outside {vis_first}..={vis_last} clear {clear}");
    }

    #[test]
    fn emotes_keep_a_row_on_the_short_screen_under_the_bar() {
        let layout = thor_logic::screen_layout([800, 480], 2.0);
        let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, thor_logic::CHAT_TAB);
        let page = thor_logic::page_for(&layout, thor_logic::CHAT_TAB, bar.occlude);
        let chrome = chat_layout(&page, page.body, false, false, true);
        assert!(chrome.emote_clip[3] + 0.5 >= 18.0, "grid {:?}", chrome.emote_clip);
        assert_eq!(chrome.emotes.len(), EMOTES.len());
        assert!(!visible_emotes(&chrome, 0.0).is_empty(), "no emote on 800x480 under the bar");
        let btn = chrome.emotes[0].1[3];
        assert!(btn + 0.01 >= 18.0, "button {btn}");
    }

    #[test]
    fn the_footer_stays_under_the_pill_on_a_short_screen() {
        let layout = thor_logic::screen_layout([800, 480], 2.0);
        let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, thor_logic::CHAT_TAB);
        let page = thor_logic::page_for(&layout, thor_logic::CHAT_TAB, bar.occlude);
        for (reply, jump, find_keys_on) in
            [(false, false, false), (true, false, false), (false, true, false), (true, true, false), (true, true, true)]
        {
            let area = if find_keys_on {
                let band = find_keys(page.body, page.target);
                [page.body[0], page.body[1], page.body[2], (band[1] - page.body[1]).max(1.0)]
            } else {
                page.body
            };
            let chrome = chat_layout(&page, area, reply, jump, false);
            for (name, r) in [
                ("pill", chrome.pill),
                ("find", chrome.find),
                ("jump", chrome.jump),
                ("reply", chrome.reply),
                ("log", chrome.log),
            ] {
                if r[3] > 1.0 {
                    assert!(
                        r[1] + 0.5 >= area[1],
                        "{name} above the area {r:?} reply {reply} jump {jump} find {find_keys_on}"
                    );
                }
            }
            if chrome.find[3] > 1.0 {
                assert!(
                    chrome.find[1] + 0.5 >= chrome.pill[1] + chrome.pill[3],
                    "find overlaps the pill {:?} pill {:?} reply {reply} jump {jump} find {find_keys_on}",
                    chrome.find,
                    chrome.pill
                );
            }
        }
    }

    fn r_h(chrome: &Chrome) -> f32 {
        chrome.emotes.first().map(|(_, r)| r[3]).unwrap_or(1.0)
    }

    fn tabs_along(rail: bool, span: f32) -> Chrome {
        let g = 8.0;
        let mut at = 0.0;
        let mut tabs = Vec::new();
        for i in 0..N {
            let rect = if rail { [0.0, at, 80.0, 36.0] } else { [at, 0.0, 72.0, 36.0] };
            tabs.push((i as u8, rect));
            at += if rail { 36.0 + g } else { 72.0 + g };
        }
        let tab_clip = if rail { [0.0, 0.0, 80.0, span] } else { [0.0, 0.0, span, 36.0] };
        let tab_max = (at - g - span).max(0.0);
        Chrome {
            rail,
            tabs,
            tab_clip,
            tab_max,
            pill: [0.0; 4],
            under: 0.0,
            find: [0.0; 4],
            log: [0.0; 4],
            reply: [0.0; 4],
            jump: [0.0; 4],
            emotes: Vec::new(),
            emote_clip: [0.0; 4],
            emote_max: 0.0,
            motion: [0.0; 4],
        }
    }
}
