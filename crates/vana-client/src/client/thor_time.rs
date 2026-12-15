//! The Time tab. Vana'diel time, the day's element, the moon and the zone weather come from the
//! clock and the zone packet. The client is not sent a boat, airship or guild timetable, so the
//! departures and guild hours below are the fixed times (numbers only). Airship minutes are the
//! clock minute when LandSandBoat starts that run's departing phase. A wait is Earth time: one
//! Vana'diel minute is 2.4 seconds. The departure clock time stays Vana'diel.

use crate::dat::msgfmt::VanaParts;

/// Weekday 0 is Firesday, matching `VanaParts::weekday` and group 0x10.
pub const DAYS: [&str; 8] =
    ["Firesday", "Earthsday", "Watersday", "Windsday", "Iceday", "Lightningday", "Lightsday", "Darksday"];

/// The element's name, Firesday first (the same order as the day's orb).
pub const ELEMENTS: [&str; 8] = ["Fire", "Earth", "Water", "Wind", "Ice", "Lightning", "Light", "Dark"];

/// Group 0x11, twelve names. Phase 1 is Waxing Crescent, as the clock example.
const MOONS: [&str; 12] = [
    "New Moon",
    "Waxing Crescent",
    "Waxing Crescent",
    "First Quarter",
    "Waxing Gibbous",
    "Waxing Gibbous",
    "Full Moon",
    "Waning Gibbous",
    "Waning Gibbous",
    "Last Quarter",
    "Waning Crescent",
    "Waning Crescent",
];

/// Weather number to the name the zone uses. Same order as `dat::weather::WEATHER_TAGS`.
const WEATHERS: [&str; 20] = [
    "Clear",
    "Sunshine",
    "Clouds",
    "Fog",
    "Hot Spells",
    "Heat Waves",
    "Rain",
    "Squalls",
    "Dust Storms",
    "Sand Storms",
    "Wind",
    "Gales",
    "Snow",
    "Blizzards",
    "Thunder",
    "Thunderstorms",
    "Auroras",
    "Stellar Glare",
    "Gloom",
    "Darkness",
];

const DAY_MIN: u16 = 24 * 60;
/// One Vana'diel day, in Earth seconds. One Vana hour is 144 s, so a day is 3456 s.
const DAY_EARTH: u32 = 24 * 144;

/// The minute `VanaParts` shows at `earth` seconds past a Vana'diel midnight.
/// One Vana hour is 144 Earth seconds. The minute truncates, as `(t % 144) * 60 / 144`.
const fn clock_minute(earth: u32) -> u16 {
    let sec = earth % DAY_EARTH;
    let hour = (sec / 144) as u16;
    let minute = ((sec % 144) * 60 / 144) as u16;
    hour * 60 + minute
}

/// Earth-second offset of the first second on which the clock shows `minute`.
/// The displayed minute is `(sec * 60) / 144`, so minute `m` starts at the smallest such second.
const fn minute_earth(minute: u16) -> u32 {
    let minute = minute % DAY_MIN;
    let hour = (minute / 60) as u32;
    let m = (minute % 60) as u32;
    hour * 144 + (m * 144 + 59) / 60
}

/// Earth seconds until the clock shows `minute`. Zero while it already does.
fn seconds_until(now: u64, minute: u16) -> u32 {
    let minute = minute % DAY_MIN;
    let day = (now % DAY_EARTH as u64) as u32;
    if clock_minute(day) == minute {
        return 0;
    }
    let target = minute_earth(minute);
    if target > day { target - day } else { DAY_EARTH - day + target }
}

/// Earth seconds until `minute`, `days` Vana days ahead (0 is today).
fn seconds_until_day(now: u64, days: u32, minute: u16) -> u32 {
    if days == 0 {
        return seconds_until(now, minute);
    }
    let day = (now % DAY_EARTH as u64) as u32;
    let target = minute_earth(minute % DAY_MIN);
    (DAY_EARTH - day) + (days - 1) * DAY_EARTH + target
}

/// Four departures, one every six Vana hours, from the first clock minute.
const fn every_six(earth: u32) -> [u16; 4] {
    let first = clock_minute(earth);
    [first, (first + 360) % DAY_MIN, (first + 720) % DAY_MIN, (first + 1080) % DAY_MIN]
}

/// Earth seconds from the Vana'diel epoch to the start of a run's departing phase:
/// `offset + arriving + docked + closing` in that zone's transport schedule. The cycle is 864 s
/// (six Vana hours) and the day is 3456 s, so the same minute repeats four times.
/// Jeuno to San d'Oria: port_jeuno `jeuno_sandoria_airship` 2 + 26 + 151 + 3.
const JEUNO_SANDORIA: [u16; 4] = every_six(182);
/// San d'Oria to Jeuno: port_san_doria `sandoria_jeuno_airship` 434 + 23 + 151 + 4.
const SANDORIA_JEUNO: [u16; 4] = every_six(612);
/// Jeuno to Bastok: port_jeuno `jeuno_bastok_airship` 434 + 26 + 152 + 2.
const JEUNO_BASTOK: [u16; 4] = every_six(614);
/// Bastok to Jeuno: port_bastok `bastok_jeuno_airship` 2 + 29 + 143 + 4.
const BASTOK_JEUNO: [u16; 4] = every_six(178);
/// Jeuno to Windurst: port_jeuno `jeuno_windurst_airship` 218 + 26 + 152 + 2.
const JEUNO_WINDURST: [u16; 4] = every_six(398);
/// Windurst to Jeuno: port_windurst `windurst_jeuno_airship` 650 + 40 + 139 + 4.
const WINDURST_JEUNO: [u16; 4] = every_six(833);
/// Jeuno to Kazham: port_jeuno `jeuno_kazham_airship` 650 + 45 + 118 + 3.
const JEUNO_KAZHAM: [u16; 4] = every_six(816);
/// Kazham to Jeuno: kazham `kazham_jeuno_airship` 218 + 40 + 131 + 4.
const KAZHAM_JEUNO: [u16; 4] = every_six(393);

/// One route's departure minutes, past midnight in Vana'diel time.
pub struct Route {
    pub name: &'static str,
    pub at: &'static [u16],
}

/// Ferries leave both ends together. Each airship is one ship, so the two docks leave at different
/// minutes and each direction is its own row. Manaclipper times are the departure minute at that dock.
pub const ROUTES: &[Route] = &[
    Route { name: "Selbina-Mhaura ferry", at: &[0, 480, 960] },
    Route { name: "Mhaura-Whitegate ferry", at: &[240, 720, 1200] },
    Route { name: "Whitegate-Nashmau ferry", at: &[0, 480, 960] },
    Route { name: "Manaclipper, Bibiki Bay", at: &[50, 330, 770, 1050] },
    Route { name: "Manaclipper, Purgonorgo Isle", at: &[555, 1275] },
    Route { name: "Jeuno → San d'Oria", at: &JEUNO_SANDORIA },
    Route { name: "San d'Oria → Jeuno", at: &SANDORIA_JEUNO },
    Route { name: "Jeuno → Bastok", at: &JEUNO_BASTOK },
    Route { name: "Bastok → Jeuno", at: &BASTOK_JEUNO },
    Route { name: "Jeuno → Windurst", at: &JEUNO_WINDURST },
    Route { name: "Windurst → Jeuno", at: &WINDURST_JEUNO },
    Route { name: "Jeuno → Kazham", at: &JEUNO_KAZHAM },
    Route { name: "Kazham → Jeuno", at: &KAZHAM_JEUNO },
];

/// A guild shop. `open` is included, `shut` is not, and `holiday` is the weekday it stays closed.
pub struct Guild {
    pub place: &'static str,
    pub open: u8,
    pub shut: u8,
    pub holiday: u8,
}

/// Shops the client can be standing in front of. Hours are the retail open and close.
pub const GUILDS: &[Guild] = &[
    Guild { place: "Amulya, Metalworks", open: 8, shut: 23, holiday: 2 },
    Guild { place: "Maymunah, Bastok Mines", open: 8, shut: 23, holiday: 6 },
    Guild { place: "Visala, Bastok Markets", open: 8, shut: 23, holiday: 4 },
    Guild { place: "Doggomehr, Northern San d'Oria", open: 8, shut: 23, holiday: 2 },
    Guild { place: "Gaudylox, Northern San d'Oria", open: 11, shut: 22, holiday: 0 },
    Guild { place: "Chaupire, Northern San d'Oria", open: 6, shut: 21, holiday: 0 },
    Guild { place: "Paunelie, Southern San d'Oria", open: 12, shut: 20, holiday: 7 },
    Guild { place: "Kueh Igunahmori, Southern San d'Oria", open: 3, shut: 18, holiday: 4 },
    Guild { place: "Shih Tayuun, Windurst Woods", open: 8, shut: 23, holiday: 3 },
    Guild { place: "Kuzah Hpirohpon, Windurst Woods", open: 6, shut: 21, holiday: 0 },
    Guild { place: "Kopopo, Windurst Waters", open: 5, shut: 20, holiday: 7 },
    Guild { place: "Scavnix, Windurst Walls", open: 11, shut: 22, holiday: 6 },
    Guild { place: "Tilala, Selbina", open: 6, shut: 21, holiday: 0 },
    Guild { place: "Graegham, Selbina", open: 3, shut: 18, holiday: 5 },
    Guild { place: "Kamilah, Mhaura", open: 8, shut: 23, holiday: 2 },
    Guild { place: "Yabby Tanmikey, Mhaura", open: 8, shut: 23, holiday: 4 },
    Guild { place: "Babubu, Port Windurst", open: 3, shut: 18, holiday: 5 },
    Guild { place: "Khel Pahlhama, Port Windurst", open: 12, shut: 20, holiday: 7 },
    Guild { place: "Silver Owl, Port Bastok", open: 1, shut: 23, holiday: 4 },
    Guild { place: "Jabbar, Port Bastok", open: 1, shut: 23, holiday: 4 },
    Guild { place: "Ilita, Port Bastok", open: 12, shut: 20, holiday: 7 },
    Guild { place: "Blabbivix, Port Bastok", open: 11, shut: 22, holiday: 7 },
    Guild { place: "Achika, Norg", open: 9, shut: 23, holiday: 7 },
    Guild { place: "Chiyo, Norg", open: 9, shut: 23, holiday: 7 },
    Guild { place: "Jirokichi, Norg", open: 9, shut: 23, holiday: 7 },
    Guild { place: "Vuliaie, Norg", open: 9, shut: 23, holiday: 7 },
    Guild { place: "Bornahn, Al Zahbi", open: 8, shut: 23, holiday: 4 },
    Guild { place: "Ndego, Al Zahbi", open: 8, shut: 23, holiday: 2 },
    Guild { place: "Taten-Bilten, Al Zahbi", open: 6, shut: 21, holiday: 0 },
    Guild { place: "Dehbi Moshal, Al Zahbi", open: 6, shut: 21, holiday: 0 },
    Guild { place: "Wahraga, Whitegate", open: 8, shut: 23, holiday: 5 },
    Guild { place: "Wahnid, Whitegate", open: 1, shut: 18, holiday: 6 },
    Guild { place: "Beugungel, Carpenter's Landing", open: 5, shut: 22, holiday: 0 },
    Guild { place: "Mep Nhapopoluko, Bibiki Bay", open: 1, shut: 18, holiday: 5 },
    Guild { place: "Tsutsuroon, Nashmau", open: 1, shut: 23, holiday: 7 },
    Guild { place: "Gathweeda, Whitegate", open: 8, shut: 23, holiday: 5 },
    Guild { place: "Mendoline, Selbina", open: 3, shut: 18, holiday: 5 },
    Guild { place: "Lokhong, ship to Mhaura", open: 1, shut: 23, holiday: 5 },
    Guild { place: "Rajmonda, ship to Selbina", open: 1, shut: 23, holiday: 5 },
    Guild { place: "Cehn Teyohngo, open sea to Al Zahbi", open: 1, shut: 23, holiday: 5 },
    Guild { place: "Pashi Maccaleh, open sea to Mhaura", open: 1, shut: 23, holiday: 5 },
    Guild { place: "Jidwahn, silver sea to Nashmau", open: 1, shut: 23, holiday: 5 },
    Guild { place: "Yahliq, silver sea to Al Zahbi", open: 1, shut: 23, holiday: 5 },
];

/// BGRA, 0x80 full, the companion's ink. One colour per element so the day is not only a word.
pub fn element_ink(day: usize) -> [u8; 4] {
    const INK: [[u8; 4]; 8] = [
        [0x20, 0x28, 0x80, 0x80],
        [0x20, 0x58, 0x70, 0x80],
        [0x78, 0x40, 0x28, 0x80],
        [0x30, 0x78, 0x38, 0x80],
        [0x78, 0x70, 0x48, 0x80],
        [0x70, 0x38, 0x68, 0x80],
        [0x78, 0x78, 0x70, 0x80],
        [0x40, 0x30, 0x48, 0x80],
    ];
    INK.get(day).copied().unwrap_or([0x80, 0x80, 0x80, 0x80])
}

pub fn weather_name(id: u16) -> &'static str {
    WEATHERS.get(id as usize).copied().unwrap_or("Weather")
}

pub fn moon_name(phase: usize) -> &'static str {
    MOONS.get(phase).copied().unwrap_or("Moon")
}

/// The next departure's clock minute and the Earth seconds until the clock shows it.
/// Zero seconds while the clock already shows that minute (boarding, "now"). Wraps past midnight.
/// `now` is Earth seconds since the Vana'diel epoch, so a second inside the current minute counts.
pub fn next_departure(now: u64, at: &[u16]) -> Option<(u16, u32)> {
    let mut best: Option<(u16, u32)> = None;
    for &m in at {
        let m = m % DAY_MIN;
        let wait = seconds_until(now, m);
        match best {
            Some((_, w)) if wait >= w => {}
            _ => best = Some((m, wait)),
        }
    }
    best
}

/// Earth seconds until the next departure. See [`next_departure`].
pub fn next_wait(now: u64, at: &[u16]) -> Option<u32> {
    next_departure(now, at).map(|(_, wait)| wait)
}

/// A wait in Earth time. Zero is "now". Under a minute, "45 s". Under an hour, "3:25".
/// An hour or more is "1 h 12 m" (the minutes of that hour; the seconds wait for the next minute).
pub fn wait_text(secs: u32) -> String {
    if secs == 0 {
        return "now".into();
    }
    if secs < 60 {
        return format!("{secs} s");
    }
    if secs < 3600 {
        return format!("{}:{:02}", secs / 60, secs % 60);
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    format!("{h} h {m} m")
}

/// The Vana'diel departure ("Departs 06:00") and the real-time wait beside it.
pub fn depart_text(at: u16, wait: u32) -> String {
    let at = at % DAY_MIN;
    format!("Departs {:02}:{:02} {}", at / 60, at % 60, wait_text(wait))
}

/// Width left inside the departure column after the pad that keeps the glyphs off its edge.
pub fn depart_room(time_w: f32) -> f32 {
    (time_w - 4.0).max(1.0)
}

/// The departure label that fits in `room`. "Departs" goes first, then the clock time.
/// The countdown is returned whole rather than cut off the right.
pub fn depart_label(at: u16, wait: u32, room: f32, width: impl Fn(&str) -> f32) -> String {
    let full = depart_text(at, wait);
    if width(&full) <= room {
        return full;
    }
    let at = at % DAY_MIN;
    let wait = wait_text(wait);
    let clock = format!("{:02}:{:02} {wait}", at / 60, at % 60);
    if width(&clock) <= room { clock } else { wait }
}

/// Filter chips. All is 0. A saved value that is not one of these is All.
pub const GROUP_ALL: u8 = 0;
pub const GROUP_FERRY: u8 = 1;
pub const GROUP_AIRSHIP: u8 = 2;
pub const GROUP_CLIPPER: u8 = 3;

/// The Time card's date and time, relative to a normal line. 1.3 still fits the left column
/// on the Thor at 1240×1080, density 2.5.
pub const WHEN_SCALE: f32 = 1.3;
const LINE: f32 = 16.0;

fn route_group(name: &str) -> Option<u8> {
    if name.contains("ferry") {
        Some(GROUP_FERRY)
    } else if name.starts_with("Manaclipper") {
        Some(GROUP_CLIPPER)
    } else if name.contains('→') {
        Some(GROUP_AIRSHIP)
    } else {
        None
    }
}

pub fn group_label(id: u8) -> &'static str {
    match id {
        GROUP_FERRY => "Ferries",
        GROUP_AIRSHIP => "Airships",
        GROUP_CLIPPER => "Manaclipper",
        _ => "All",
    }
}

/// All, then each group that has a route, in ferry, airship, manaclipper order.
pub fn group_chips() -> Vec<(u8, &'static str)> {
    let mut ids = vec![GROUP_ALL];
    for id in [GROUP_FERRY, GROUP_AIRSHIP, GROUP_CLIPPER] {
        if ROUTES.iter().any(|r| route_group(r.name) == Some(id)) {
            ids.push(id);
        }
    }
    ids.into_iter().map(|id| (id, group_label(id))).collect()
}

pub fn normalize_group(id: u8) -> u8 {
    if group_chips().iter().any(|(g, _)| *g == id) { id } else { GROUP_ALL }
}

/// One departure, soonest first. `group` is [`GROUP_ALL`] or one chip.
/// `at` is the Vana'diel minute. `wait` is Earth seconds until the clock shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Departure {
    pub name: &'static str,
    pub at: u16,
    pub wait: u32,
    pub group: u8,
}

/// Soonest first, from the exact timestamp. Equal waits keep route order, so the row does not jump.
pub fn departures(now: u64, group: u8) -> Vec<Departure> {
    let group = normalize_group(group);
    let mut rows: Vec<(usize, Departure)> = ROUTES
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let g = route_group(r.name)?;
            if group != GROUP_ALL && g != group {
                return None;
            }
            let (at, wait) = next_departure(now, r.at)?;
            Some((i, Departure { name: r.name, at, wait, group: g }))
        })
        .collect();
    rows.sort_by(|a, b| a.1.wait.cmp(&b.1.wait).then(a.0.cmp(&b.0)));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// Vana'diel minute of the day, when the clock is in.
pub fn vana_minute(now: &Now) -> Option<u16> {
    let p = VanaParts::of(now.vana?);
    Some((p.hour as u16) * 60 + p.minute as u16)
}

/// The clock card. Empty strings are the lines a missing clock does not have.
pub struct ClockCard {
    pub when: String,
    pub day: String,
    pub day_ink: [u8; 4],
    pub moon: String,
    pub weather: String,
    pub local: String,
}

pub fn clock_card(now: &Now) -> ClockCard {
    let local = local_text(now);
    let Some(t) = now.vana else {
        return ClockCard {
            when: "Waiting for the clock.".into(),
            day: String::new(),
            day_ink: WHITE,
            moon: String::new(),
            weather: String::new(),
            local,
        };
    };
    let p = VanaParts::of(t);
    let day = p.weekday.min(7);
    let elem = ELEMENTS[day];
    ClockCard {
        when: format!("{:04}/{:02}/{:02}   {:02}:{:02}", p.year, p.month, p.day, p.hour, p.minute),
        day: format!("{}   {elem}", DAYS[day]),
        day_ink: element_ink(day),
        moon: format!("{}   {}%", moon_name(p.phase), p.moon),
        weather: weather_name(now.weather).into(),
        local,
    }
}

fn local_text(now: &Now) -> String {
    let h = now.local_hour.clamp(0, 23);
    let m = now.local_minute.clamp(0, 59);
    format!("Local   {h:02}:{m:02}")
}

/// How tall the old six-line header was, at this control size.
pub fn old_header_h(target: f32) -> f32 {
    row_h(target) * 6.0
}

pub fn row_h(target: f32) -> f32 {
    (target * 0.72).max(LINE)
}

/// "Departs 23:59 59:59" is the longest column, plus a pad so the glyphs sit inside it.
pub fn time_column_w() -> f32 {
    19.0 * super::thor_logic::GLYPH + 8.0
}

/// Where the guild block starts, under the departure rows.
pub fn guild_origin(departures: usize, row_h: f32) -> f32 {
    departures as f32 * row_h + row_h * 0.5
}

/// Height of the scrolling list. `guild_rows` is 0, or the heading plus each shop.
pub fn list_content_h(departures: usize, guild_rows: usize, row_h: f32) -> f32 {
    if guild_rows == 0 {
        departures as f32 * row_h
    } else {
        guild_origin(departures, row_h) + guild_rows as f32 * row_h
    }
}

/// Scroll limit so the last row can sit `nav_clear` above the bottom of the list.
pub fn time_scroll(content_h: f32, list_h: f32, nav_clear: f32) -> f32 {
    (content_h + nav_clear.max(0.0) - list_h).max(0.0)
}

/// The card, the chips and the table. `full` is the clock card; without it, the waiting line and local time.
#[derive(Clone, Debug)]
pub struct TimeGeom {
    pub card: [f32; 4],
    pub left: [f32; 4],
    pub right: [f32; 4],
    pub when_y: f32,
    pub day_y: f32,
    pub moon_y: f32,
    pub weather_y: f32,
    pub local_y: f32,
    pub chips: Vec<[f32; 4]>,
    pub list: [f32; 4],
    pub row_h: f32,
    pub name_x: f32,
    pub name_w: f32,
    pub time_x: f32,
    pub time_w: f32,
}

/// Same width as Progress's All / Missing chips (`button_w` in the page).
fn chip_width(label: &str, cap: f32) -> f32 {
    let cap = if cap.is_finite() { cap.max(0.0) } else { 0.0 };
    let raw = 8.0 * label.len() as f32 + 16.0;
    let floor = 24.0_f32.min(cap);
    raw.min(cap).max(floor)
}

pub fn time_geom(body: [f32; 4], target: f32, labels: &[&str], full: bool) -> TimeGeom {
    let margin = 2.0;
    let inset_x = 2.0;
    let inset_y = 4.0;
    let gap = 4.0;
    let col_gap = 2.0;
    let big = LINE * WHEN_SCALE;
    let left_h = if full { big + gap + LINE } else { LINE };
    let right_h = if full { LINE * 3.0 + gap * 2.0 } else { LINE };
    let content_h = left_h.max(right_h);
    let card = [body[0] + margin, body[1] + margin, (body[2] - margin * 2.0).max(1.0), inset_y + content_h + inset_y];
    let inner = (card[2] - inset_x * 2.0 - col_gap).max(2.0);
    let col = inner * 0.5;
    let left = [card[0] + inset_x, card[1] + inset_y, col, content_h];
    let right = [left[0] + col + col_gap, card[1] + inset_y, col, content_h];
    let when_y = card[1] + inset_y;
    let day_y = when_y + big + gap;
    let moon_y = card[1] + inset_y;
    let weather_y = moon_y + LINE + gap;
    let local_y = if full { weather_y + LINE + gap } else { moon_y };
    let row = row_h(target);
    let mut chips = Vec::with_capacity(labels.len());
    let mut x = body[0];
    let mut y = card[1] + card[3] + gap;
    for label in labels {
        let w = chip_width(label, body[2]);
        if x > body[0] && x + w > body[0] + body[2] {
            x = body[0];
            y += row + 2.0;
        }
        chips.push([x, y, w, row]);
        x += w + gap;
    }
    let chips_bottom = chips.last().map(|r| r[1] + r[3]).unwrap_or(y);
    let top = (chips_bottom + gap).min(body[1] + body[3]);
    let list = [body[0], top, body[2], (body[1] + body[3] - top).max(0.0)];
    let time_w = time_column_w().min((list[2] * 0.45).max(8.0));
    let name_x = list[0] + gap;
    let time_x = list[0] + list[2] - time_w;
    let name_w = (time_x - name_x - gap).max(1.0);
    TimeGeom {
        card,
        left,
        right,
        when_y,
        day_y,
        moon_y,
        weather_y,
        local_y,
        chips,
        list,
        row_h: row,
        name_x,
        name_w,
        time_x,
        time_w,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shop {
    Open,
    Closed,
    Holiday,
}

/// `hour` is 0..23. Open from `open` inclusive to `shut` exclusive, except on `holiday`.
pub fn shop_state(open: u8, shut: u8, holiday: u8, weekday: u8, hour: u8) -> Shop {
    if weekday == holiday {
        Shop::Holiday
    } else if hour >= open && hour < shut {
        Shop::Open
    } else {
        Shop::Closed
    }
}

/// Days ahead and the clock minute of the next opening. Today when it is still before `open`
/// and today is not the holiday; otherwise the next day that is not the holiday.
fn next_open(weekday: u8, hour: u8, open: u8, holiday: u8) -> (u32, u16) {
    let at = (open as u16) * 60;
    if weekday != holiday && hour < open {
        return (0, at);
    }
    let tomorrow = (weekday + 1) % 8;
    if tomorrow == holiday { (2, at) } else { (1, at) }
}

/// Place, the full status, and the holiday status with "today  opens" left out.
struct ShopRow {
    place: &'static str,
    status: String,
    brief: String,
    wait: String,
}

/// The shop's place and its status. The clock time stays Vana'diel. The wait is Earth seconds from `now`.
fn shop_row(g: &Guild, now: u64) -> ShopRow {
    let p = VanaParts::of(now);
    let day = p.weekday.min(7) as u8;
    let hour = p.hour.clamp(0, 23) as u8;
    match shop_state(g.open, g.shut, g.holiday, day, hour) {
        Shop::Holiday => {
            let (days, at) = next_open(day, hour, g.open, g.holiday);
            let wait = wait_text(seconds_until_day(now, days, at));
            let status = format!("closed today  opens {:02}:00  {wait}", g.open);
            // "closed  03:00": the same clock time, without "today  opens".
            let brief = format!("closed  {:02}:00  {wait}", g.open);
            ShopRow { place: g.place, status, brief, wait }
        }
        Shop::Open => {
            let wait = wait_text(seconds_until(now, (g.shut as u16) * 60));
            let status = format!("closes {:02}:00  {wait}", g.shut);
            ShopRow { place: g.place, brief: status.clone(), status, wait }
        }
        Shop::Closed => {
            let (days, at) = next_open(day, hour, g.open, g.holiday);
            let wait = wait_text(seconds_until_day(now, days, at));
            let status = format!("opens {:02}:00  {wait}", g.open);
            ShopRow { place: g.place, brief: status.clone(), status, wait }
        }
    }
}

/// The shop line. The clock time stays Vana'diel. The wait beside it is Earth seconds from `now`.
pub fn shop_text(g: &Guild, now: u64) -> String {
    let row = shop_row(g, now);
    format!("{}  {}", row.place, row.status)
}

/// One guild row. The heading has no place. `brief` is the holiday status once "today  opens" is gone.
#[derive(Debug)]
pub struct GuildRow {
    pub heading: bool,
    pub place: &'static str,
    pub status: String,
    pub brief: String,
    pub wait: String,
    pub ink: [u8; 4],
}

/// Width the guild status may use. The place is drawn in whatever is left of the row.
pub fn guild_room(list_w: f32) -> f32 {
    (list_w - 8.0).max(1.0)
}

/// Status text that fits in `room`. A holiday line shortens before the countdown would be cut,
/// and the countdown itself is never returned as a prefix.
pub fn guild_label<'a>(row: &'a GuildRow, room: f32, width: impl Fn(&str) -> f32) -> &'a str {
    if row.heading || width(&row.status) <= room {
        &row.status
    } else if width(&row.brief) <= room {
        &row.brief
    } else {
        &row.wait
    }
}

/// What the Time tab is showing. `vana` is Earth seconds since the Vana'diel epoch.
pub struct Now {
    pub vana: Option<u64>,
    pub local_hour: i32,
    pub local_minute: i32,
    pub weather: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub ink: [u8; 4],
}

const WHITE: [u8; 4] = [0x80, 0x80, 0x80, 0x80];
const GREY: [u8; 4] = [0x60, 0x60, 0x60, 0x80];
const YELLOW: [u8; 4] = [0x30, 0x78, 0x80, 0x80];
const OPEN: [u8; 4] = [0x30, 0x70, 0x40, 0x80];

fn mix_text(mut k: u64, text: &str) -> u64 {
    k = k.wrapping_mul(0x100000001b3).wrapping_add(text.len() as u64);
    for b in text.bytes() {
        k = k.wrapping_mul(0x100000001b3).wrapping_add(b as u64);
    }
    k
}

/// Hash of the lines the page shows. A second that leaves every line the same keeps the key,
/// so the tab does not repaint. Under an hour the countdown text moves once a real second.
pub fn minute_key(now: &Now) -> u64 {
    let mut k = 0u64;
    for line in lines(now) {
        k = mix_text(k, &line.text);
    }
    k
}

fn head(text: &str) -> Line {
    Line { text: text.into(), ink: YELLOW }
}

/// Guild heading and each shop, one line each. Empty until the clock is in.
/// The page paints [`guild_rows`]: the place can be shortened without cutting the wait.
pub fn guild_lines(now: &Now) -> Vec<Line> {
    guild_rows(now)
        .into_iter()
        .map(|r| Line { text: if r.heading { r.status } else { format!("{}  {}", r.place, r.status) }, ink: r.ink })
        .collect()
}

/// Heading plus each shop, split so the page can keep the countdown on the right.
pub fn guild_rows(now: &Now) -> Vec<GuildRow> {
    let Some(t) = now.vana else { return Vec::new() };
    let p = VanaParts::of(t);
    let day = p.weekday.min(7) as u8;
    let hour = p.hour.clamp(0, 23) as u8;
    let mut out = Vec::with_capacity(1 + GUILDS.len());
    out.push(GuildRow {
        heading: true,
        place: "",
        status: "Guilds".into(),
        brief: "Guilds".into(),
        wait: String::new(),
        ink: YELLOW,
    });
    for g in GUILDS {
        let ink = if shop_state(g.open, g.shut, g.holiday, day, hour) == Shop::Open { OPEN } else { GREY };
        let row = shop_row(g, t);
        out.push(GuildRow {
            heading: false,
            place: row.place,
            status: row.status,
            brief: row.brief,
            wait: row.wait,
            ink,
        });
    }
    out
}

/// The full dump: the card's lines, then departures in route order, then the guilds.
pub fn lines(now: &Now) -> Vec<Line> {
    let mut out = Vec::with_capacity(16 + ROUTES.len() + GUILDS.len());
    out.push(head("Vana'diel"));
    let card = clock_card(now);
    let Some(t) = now.vana else {
        out.push(Line { text: card.when, ink: GREY });
        out.push(Line { text: card.local, ink: WHITE });
        return out;
    };
    out.push(Line { text: card.when, ink: WHITE });
    out.push(Line { text: card.day, ink: card.day_ink });
    out.push(Line { text: card.moon, ink: WHITE });
    out.push(Line { text: card.weather, ink: WHITE });
    out.push(Line { text: card.local, ink: WHITE });
    out.push(head("Departures"));
    for r in ROUTES {
        let Some((at, wait)) = next_departure(t, r.at) else { continue };
        out.push(Line { text: format!("{}   {}", r.name, depart_text(at, wait)), ink: WHITE });
    }
    out.extend(guild_lines(now));
    out
}

/// Local hour and minute. Seconds are dropped so the local clock does not redraw every second.
pub fn local_hm() -> (i32, i32) {
    let unix =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    crate::dat::msgfmt::earth_parts(unix).map(|p| (p[3], p[4])).unwrap_or((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock example: Earth 2026-10-23, Vana t = 782991912 is Firesday 3:50, phase 1, moon 19%.
    #[test]
    fn vana_clock_matches_the_known_timestamp() {
        let p = VanaParts::of(782_991_912);
        assert_eq!((p.weekday, p.hour, p.minute, p.phase, p.moon), (0, 3, 50, 1, 19));
        assert_eq!((DAYS[p.weekday], ELEMENTS[p.weekday], moon_name(p.phase)), ("Firesday", "Fire", "Waxing Crescent"));
        let rows = lines(&Now { vana: Some(782_991_912), local_hour: 19, local_minute: 45, weather: 0 });
        let text: Vec<&str> = rows.iter().map(|l| l.text.as_str()).collect();
        assert!(text.iter().any(|s| s.contains("0886") || s.contains(&p.year.to_string()) && s.contains("03:50")));
        assert!(text.iter().any(|s| *s == "Firesday   Fire"));
        assert!(text.iter().any(|s| *s == "Waxing Crescent   19%"));
        assert!(text.iter().any(|s| *s == "Clear"));
        assert!(text.iter().any(|s| *s == "Local   19:45"));
        let day = rows.iter().find(|l| l.text == "Firesday   Fire").unwrap();
        assert_eq!(day.ink, element_ink(0));
    }

    #[test]
    fn the_key_follows_the_shown_text() {
        let base = Now { vana: Some(782_991_912), local_hour: 19, local_minute: 45, weather: 6 };
        assert_eq!(minute_key(&base), minute_key(&base), "the same second does not repaint");
        // One Earth second later the clock still reads 3:50, and the countdown text has moved.
        let stepped = Now { vana: Some(782_991_912 + 1), ..base };
        assert_ne!(lines(&base), lines(&stepped));
        assert_ne!(minute_key(&base), minute_key(&stepped));
        // Remainder 120 of 144. Three seconds later the Vana minute itself steps.
        let next = Now { vana: Some(782_991_912 + 3), ..base };
        assert_ne!(minute_key(&base), minute_key(&next));
        let rain = Now { weather: 7, ..base };
        assert_ne!(minute_key(&base), minute_key(&rain));
        let later = Now { local_minute: 46, ..base };
        assert_ne!(minute_key(&base), minute_key(&later));
    }

    /// "1 h 12 m" holds for the whole real minute. The key is the text, so that minute does not repaint.
    #[test]
    fn no_repaint_when_the_text_has_not_changed() {
        assert_eq!(wait_text(3600 + 12 * 60), "1 h 12 m");
        assert_eq!(wait_text(3600 + 12 * 60 + 59), "1 h 12 m");
        let row = |s: &str| Line { text: s.into(), ink: WHITE };
        let held = row("1 h 12 m");
        let still = row(&wait_text(3600 + 12 * 60 + 59));
        assert_eq!(mix_text(0, &held.text), mix_text(0, &still.text));
        // A second that changes the text does repaint.
        assert_ne!(wait_text(59), wait_text(60));
        assert_ne!(mix_text(0, "59 s"), mix_text(0, "1:00"));
        // No clock: nothing is counting, so the key has no second in it.
        let waiting = Now { vana: None, local_hour: 8, local_minute: 5, weather: 1 };
        assert_eq!(minute_key(&waiting), minute_key(&waiting));
        assert!(lines(&waiting).iter().all(|l| !l.text.contains('s') || l.text.contains("Waiting")));
    }

    /// 25 Vana minutes is 60 real seconds from every minute start. 60 Vana minutes is 2:24.
    #[test]
    fn vana_minutes_convert_to_real_time() {
        for start in 0..DAY_MIN {
            let a = minute_earth(start);
            let b = minute_earth((start + 25) % DAY_MIN);
            let span = if b >= a { b - a } else { DAY_EARTH - a + b };
            assert_eq!(span, 60, "25 Vana'diel minutes = 60 s at {start}");
            let c = minute_earth((start + 60) % DAY_MIN);
            let hour = if c >= a { c - a } else { DAY_EARTH - a + c };
            assert_eq!(hour, 144, "60 Vana'diel minutes at {start}");
        }
        assert_eq!(minute_earth(25), 60);
        assert_eq!(wait_text(minute_earth(25)), "1:00");
        assert_eq!(wait_text(minute_earth(60)), "2:24", "60 Vana'diel minutes = 2:24");
    }

    #[test]
    fn wait_text_uses_each_band() {
        assert_eq!(wait_text(0), "now");
        assert_eq!(wait_text(45), "45 s");
        assert_eq!(wait_text(59), "59 s");
        assert_eq!(wait_text(60), "1:00");
        assert_eq!(wait_text(3 * 60 + 25), "3:25");
        assert_eq!(wait_text(144), "2:24");
        assert_eq!(wait_text(3599), "59:59");
        assert_eq!(wait_text(3600), "1 h 0 m");
        assert_eq!(wait_text(3600 + 12 * 60), "1 h 12 m");
        assert_eq!(wait_text(3600 + 12 * 60 + 59), "1 h 12 m");
    }

    /// One second into 3:50 is still that minute on the clock. The countdown has already moved.
    #[test]
    fn a_fractional_minute_counts_the_real_second() {
        let t = 782_991_912;
        assert_eq!(clock_minute((t % DAY_EARTH as u64) as u32), 230);
        assert_eq!(clock_minute(((t + 1) % DAY_EARTH as u64) as u32), 230);
        let (_, at_start) = next_departure(t, &SANDORIA_JEUNO).unwrap();
        let (_, inside) = next_departure(t + 1, &SANDORIA_JEUNO).unwrap();
        assert_eq!(at_start, 60, "25 Vana'diel minutes = 60 s on the minute");
        assert_eq!(inside, 59, "one real second later, still showing 3:50");
        assert_eq!(wait_text(inside), "59 s");
        let rows = lines(&Now { vana: Some(t + 1), local_hour: 0, local_minute: 0, weather: 0 });
        assert!(rows.iter().any(|l| l.text == "San d'Oria → Jeuno   Departs 04:15 59 s"));
    }

    #[test]
    fn next_departure_wraps_the_day() {
        let at = |m: u16| minute_earth(m) as u64;
        assert_eq!(next_wait(at(230), &[0, 360, 720, 1080]), Some(312));
        assert_eq!(next_wait(at(230), &[0, 480, 960]), Some(600));
        assert_eq!(next_wait(at(480), &[0, 480, 960]), Some(0));
        assert_eq!(next_wait(at(1400), &[0, 480, 960]), Some(96));
        assert_eq!(next_wait(at(1000), &[0, 480, 960]), Some(1056));
        let rows = lines(&Now { vana: Some(782_991_912), local_hour: 0, local_minute: 0, weather: 0 });
        assert!(rows.iter().any(|l| l.text == "Selbina-Mhaura ferry   Departs 08:00 10:00"));
    }

    /// Departing-phase earth seconds from the zone transport schedules, shown as the client's clock minute.
    #[test]
    fn airships_leave_when_the_departing_phase_starts() {
        assert_eq!(clock_minute(182), 75, "Jeuno to San d'Oria is 1:15");
        assert_eq!(clock_minute(612), 255, "San d'Oria to Jeuno is 4:15");
        assert_eq!(clock_minute(614), 255, "Jeuno to Bastok is 4:15");
        assert_eq!(clock_minute(178), 74, "Bastok to Jeuno is 1:14");
        assert_eq!(clock_minute(398), 165, "Jeuno to Windurst is 2:45");
        assert_eq!(clock_minute(833), 347, "Windurst to Jeuno is 5:47");
        assert_eq!(clock_minute(816), 340, "Jeuno to Kazham is 5:40");
        assert_eq!(clock_minute(393), 163, "Kazham to Jeuno is 2:43");
        assert_eq!(JEUNO_SANDORIA, [75, 435, 795, 1155]);
        assert_eq!(SANDORIA_JEUNO, [255, 615, 975, 1335]);
        assert_eq!(JEUNO_BASTOK, [255, 615, 975, 1335]);
        assert_eq!(BASTOK_JEUNO, [74, 434, 794, 1154]);
        assert_eq!(JEUNO_WINDURST, [165, 525, 885, 1245]);
        assert_eq!(WINDURST_JEUNO, [347, 707, 1067, 1427]);
        assert_eq!(JEUNO_KAZHAM, [340, 700, 1060, 1420]);
        assert_eq!(KAZHAM_JEUNO, [163, 523, 883, 1243]);
        // The known timestamp is 3:50. San d'Oria's ship to Jeuno leaves at 4:15.
        assert_eq!(next_wait(minute_earth(230) as u64, &SANDORIA_JEUNO), Some(60));
        let rows = lines(&Now { vana: Some(782_991_912), local_hour: 0, local_minute: 0, weather: 0 });
        assert!(rows.iter().any(|l| l.text == "San d'Oria → Jeuno   Departs 04:15 1:00"));
        assert!(rows.iter().any(|l| l.text == "Jeuno → Bastok   Departs 04:15 1:00"));
        assert!(rows.iter().any(|l| l.text == "Windurst → Jeuno   Departs 05:47 4:41"));
        let marks = crate::dat::font::encode_sjis("→");
        assert!(!marks.contains(&b'?'), "the route arrow is in the game font");
    }

    fn earth_on(weekday: u8, hour: u8) -> u64 {
        weekday as u64 * DAY_EARTH as u64 + minute_earth(hour as u16 * 60) as u64
    }

    #[test]
    fn guilds_open_close_and_take_their_holiday() {
        assert_eq!(shop_state(8, 23, 2, 1, 8), Shop::Open);
        assert_eq!(shop_state(8, 23, 2, 1, 7), Shop::Closed);
        assert_eq!(shop_state(8, 23, 2, 1, 23), Shop::Closed);
        assert_eq!(shop_state(8, 23, 2, 2, 12), Shop::Holiday);
        // Firesday (0) at 3:00 is Chaupire's holiday. Earthsday at 10:00 is open; at 3:00 it is shut.
        let g = &GUILDS.iter().find(|g| g.place.starts_with("Chaupire")).unwrap();
        assert_eq!(shop_text(g, earth_on(0, 3)), "Chaupire, Northern San d'Oria  closed today  opens 06:00  1 h 4 m");
        let holiday = guild_rows(&Now { vana: Some(earth_on(0, 3)), local_hour: 0, local_minute: 0, weather: 0 });
        let cha = holiday.iter().find(|r| r.place.starts_with("Chaupire")).unwrap();
        assert_eq!(cha.status, "closed today  opens 06:00  1 h 4 m");
        assert_eq!(cha.brief, "closed  06:00  1 h 4 m");
        assert_eq!(cha.wait, "1 h 4 m");
        assert_eq!(shop_text(g, earth_on(1, 10)), "Chaupire, Northern San d'Oria  closes 21:00  26:24");
        assert_eq!(shop_text(g, earth_on(1, 3)), "Chaupire, Northern San d'Oria  opens 06:00  7:12");
        // One real second into the open hour: the close is a second sooner. The hour on the clock is unchanged.
        assert_eq!(shop_text(g, earth_on(1, 10) + 1), "Chaupire, Northern San d'Oria  closes 21:00  26:23");
        // Windsday 23:00, and Iceday is the holiday, so the next open is two Vana days out.
        let owl = &GUILDS.iter().find(|g| g.place.starts_with("Silver Owl")).unwrap();
        assert_eq!(shop_text(owl, earth_on(3, 23)), "Silver Owl, Port Bastok  opens 01:00  1 h 2 m");
    }

    #[test]
    fn no_clock_still_shows_local_time() {
        let rows = lines(&Now { vana: None, local_hour: 8, local_minute: 5, weather: 1 });
        assert!(rows.iter().any(|l| l.text == "Waiting for the clock."));
        assert!(rows.iter().any(|l| l.text == "Local   08:05"));
        assert!(rows.iter().all(|l| !l.text.contains("ferry")));
        assert!(vana_minute(&Now { vana: None, local_hour: 8, local_minute: 5, weather: 1 }).is_none());
    }

    /// Soonest first. A tie keeps the order the routes are defined in.
    #[test]
    fn departures_sort_soonest_first() {
        let at = |m: u16| minute_earth(m) as u64;
        let rows = departures(at(230), GROUP_ALL);
        assert!(rows.windows(2).all(|w| w[0].wait <= w[1].wait));
        assert_eq!(rows.len(), ROUTES.len());
        let san = rows.iter().position(|r| r.name == "San d'Oria → Jeuno").unwrap();
        let bastok = rows.iter().position(|r| r.name == "Jeuno → Bastok").unwrap();
        assert_eq!(rows[san].wait, 60);
        assert_eq!(rows[bastok].wait, 60);
        assert_eq!(rows[san].at, 255);
        assert!(san < bastok, "the same wait keeps definition order");
        let late = departures(at(1400), GROUP_ALL);
        assert!(late.windows(2).all(|w| w[0].wait <= w[1].wait));
        let ferry = late.iter().find(|r| r.name == "Selbina-Mhaura ferry").unwrap();
        assert_eq!(ferry.wait, 96);
        assert_eq!(depart_text(ferry.at, ferry.wait), "Departs 00:00 1:36");
        let boarding = departures(at(480), GROUP_FERRY);
        assert_eq!(boarding[0].name, "Selbina-Mhaura ferry");
        assert_eq!(boarding[0].wait, 0);
        assert_eq!(boarding[1].name, "Whitegate-Nashmau ferry");
        assert_eq!(boarding[1].wait, 0);
        assert_eq!(wait_text(boarding[0].wait), "now");
        assert_eq!(depart_text(boarding[0].at, boarding[0].wait), "Departs 08:00 now");
    }

    #[test]
    fn group_filter_keeps_one_kind() {
        let chips: Vec<&str> = group_chips().into_iter().map(|(_, s)| s).collect();
        assert_eq!(chips, ["All", "Ferries", "Airships", "Manaclipper"]);
        assert_eq!(normalize_group(9), GROUP_ALL);
        assert_eq!(normalize_group(GROUP_FERRY), GROUP_FERRY);
        let all = departures(0, GROUP_ALL);
        let ferries = departures(0, GROUP_FERRY);
        let air = departures(0, GROUP_AIRSHIP);
        let clip = departures(0, GROUP_CLIPPER);
        assert!(ferries.iter().all(|r| r.name.contains("ferry") && r.group == GROUP_FERRY));
        assert!(air.iter().all(|r| r.name.contains('→') && r.group == GROUP_AIRSHIP));
        assert!(clip.iter().all(|r| r.name.starts_with("Manaclipper") && r.group == GROUP_CLIPPER));
        assert_eq!(ferries.len() + air.len() + clip.len(), all.len());
        assert_eq!(all.len(), ROUTES.len());
        assert_eq!(departures(0, 9).len(), all.len(), "an unknown group is All");
    }

    /// The card, the chips and the table fit the Thor's 1240×1080 panel.
    #[test]
    fn header_chips_and_table_fit_the_thor() {
        use super::super::thor_logic;
        let labels: Vec<&str> = group_chips().into_iter().map(|(_, s)| s).collect();
        let longest_day = "Lightningday   Lightning";
        for density in [2.0_f32, 2.5] {
            let layout = thor_logic::screen_layout([1240, 1080], density);
            let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, thor_logic::TIME_TAB);
            let nav = thor_logic::scroll_pad(thor_logic::TIME_TAB, bar.occlude);
            assert!(nav > 8.0, "the pill takes space d={density}");
            let g = time_geom(layout.body, layout.target, &labels, true);
            let old = old_header_h(layout.target);
            let card_bottom = g.card[1] + g.card[3] - layout.body[1];
            assert!(card_bottom <= old * 0.55, "card {card_bottom} is not about half of {old} d={density}");
            assert!(g.left[0] + g.left[2] <= g.right[0] + 0.1, "columns overlap");
            assert!(g.right[0] + g.right[2] <= g.card[0] + g.card[2] + 0.1);
            assert!((g.when_y - g.moon_y).abs() < 0.1, "the two columns start together");
            assert!(g.day_y > g.when_y && g.local_y > g.weather_y && g.weather_y > g.moon_y);
            assert!(g.chips.len() == labels.len());
            assert!(g.chips.iter().all(|c| (c[1] - g.chips[0][1]).abs() < 0.1), "one chip row d={density}");
            let body_r = layout.body[0] + layout.body[2];
            assert!(g.card[0] + g.card[2] <= body_r + 0.1);
            assert!(g.chips.iter().all(|c| c[0] >= layout.body[0] - 0.1 && c[0] + c[2] <= body_r + 0.1));
            let pill = layout.body[1] + layout.body[3] - nav;
            let chrome = g.chips.iter().map(|c| c[1] + c[3]).fold(g.card[1], f32::max);
            assert!(chrome <= pill, "chips sit under the pill d={density}");
            assert!(g.name_x + g.name_w <= g.time_x + 0.6);
            assert!(g.time_x + g.time_w <= g.list[0] + g.list[2] + 0.6);
            for r in ROUTES {
                let w = r.name.chars().count() as f32 * thor_logic::GLYPH;
                assert!(w <= g.name_w, "{} is {w} wide, column {} d={density}", r.name, g.name_w);
            }
            for s in ["now", "45 s", "3:25", "1 h 12 m", "Departs 23:59 59:59"] {
                let w = s.chars().count() as f32 * thor_logic::GLYPH;
                assert!(w <= g.time_w - 4.0, "{s} is {w} wide d={density}");
            }
            let day_w = longest_day.chars().count() as f32 * thor_logic::GLYPH;
            assert!(day_w <= g.left[2] + 0.6, "day line {day_w} column {} d={density}", g.left[2]);
            let card = clock_card(&Now { vana: Some(782_991_912), local_hour: 19, local_minute: 45, weather: 0 });
            let when_w = card.when.chars().count() as f32 * thor_logic::GLYPH * WHEN_SCALE;
            assert!(when_w <= g.left[2] + 0.6, "date {} is {when_w} wide, column {} d={density}", card.when, g.left[2]);
            let deps = list_content_h(ROUTES.len(), 0, g.row_h);
            let dep_max = time_scroll(deps, g.list[3], nav);
            let dep_bottom = deps - dep_max;
            assert!(dep_bottom <= g.list[3] - nav + 0.6, "last departure clears the pill d={density}");
            let content = list_content_h(ROUTES.len(), 1 + GUILDS.len(), g.row_h);
            let max = time_scroll(content, g.list[3], nav);
            assert!(max > 0.0, "guilds still scroll d={density}");
            assert!((content - max - (g.list[3] - nav)).abs() < 0.6, "last guild clears the pill d={density}");
        }
    }

    fn glyphs(s: &str) -> f32 {
        super::super::thor_logic::label_width(s)
    }

    /// What `fit_label` keeps: a prefix. Used to show the place is the side that shortens.
    fn prefix(s: &str, max_w: f32) -> String {
        if glyphs(s) <= max_w {
            return s.to_string();
        }
        let mut out = String::new();
        for ch in s.chars() {
            let next = format!("{out}{ch}");
            if glyphs(&next) > max_w {
                break;
            }
            out.push(ch);
        }
        out
    }

    /// Every guild, every hour, on the Thor panel, a portrait phone and a narrow landscape.
    /// The status is one of the whole forms, so the countdown is not a cut-off prefix.
    #[test]
    fn guild_countdowns_stay_whole_on_narrow_panels() {
        use super::super::thor_logic;
        let labels: Vec<&str> = group_chips().into_iter().map(|(_, s)| s).collect();
        let screens = [([1240, 1080], 2.5_f32), ([1080, 1920], 3.0), ([800, 480], 2.0)];
        let cha = guild_rows(&Now { vana: Some(earth_on(0, 3)), local_hour: 0, local_minute: 0, weather: 0 });
        let cha = cha.iter().find(|r| r.place.starts_with("Chaupire")).unwrap();
        assert_eq!(guild_label(cha, glyphs(&cha.status), glyphs), cha.status.as_str());
        assert_eq!(guild_label(cha, glyphs(&cha.status) - 1.0, glyphs), cha.brief.as_str());
        assert_eq!(guild_label(cha, glyphs(&cha.brief) - 1.0, glyphs), cha.wait.as_str());
        assert_eq!(guild_label(cha, 1.0, glyphs), "1 h 4 m");
        for (px, density) in screens {
            let layout = thor_logic::screen_layout(px, density);
            let geom = time_geom(layout.body, layout.target, &labels, true);
            let room = guild_room(geom.list[2]);
            for day in 0..8u8 {
                for hour in 0..24u8 {
                    let t = earth_on(day, hour);
                    let rows = guild_rows(&Now { vana: Some(t), local_hour: 0, local_minute: 0, weather: 0 });
                    assert_eq!(rows.len(), 1 + GUILDS.len());
                    assert!(rows[0].heading && rows[0].status == "Guilds");
                    for (g, row) in GUILDS.iter().zip(rows.iter().skip(1)) {
                        assert_eq!(row.place, g.place);
                        assert!(!row.heading);
                        assert_eq!(shop_text(g, t), format!("{}  {}", row.place, row.status));
                        let shown = guild_label(row, room, glyphs);
                        let whole = if glyphs(&row.status) <= room {
                            row.status.as_str()
                        } else if glyphs(&row.brief) <= room {
                            row.brief.as_str()
                        } else {
                            row.wait.as_str()
                        };
                        assert_eq!(shown, whole, "{} on {px:?} @{density}", row.place);
                        assert!(
                            glyphs(shown) <= room,
                            "{} on {px:?} @{density}: {shown} is {} wide, room {room}",
                            row.place,
                            glyphs(shown)
                        );
                        assert!(shown.ends_with(row.wait.as_str()), "{shown} lost {}", row.wait);
                        assert!(shown.contains(":00"), "{} on {px:?} @{density} dropped the clock: {shown}", row.place);
                        if row.brief != row.status && shown == row.brief {
                            assert!(shown.starts_with("closed  ") && !shown.contains("today"), "{shown}");
                        }
                        let place_room = (room - 4.0 - glyphs(shown)).max(0.0);
                        let place = prefix(row.place, place_room);
                        assert!(row.place.starts_with(&place), "{}", row.place);
                        if glyphs(row.place) > place_room {
                            assert!(place.chars().count() < row.place.chars().count(), "{}", row.place);
                        }
                    }
                }
            }
        }
    }

    /// "Departs HH:MM <wait>" loses words from the left when the column is short. The digits stay.
    #[test]
    fn departure_countdowns_keep_their_digits() {
        use super::super::thor_logic;
        let labels: Vec<&str> = group_chips().into_iter().map(|(_, s)| s).collect();
        // The widths where a right-cut used to turn "Departs 08:00 10:00" into "Departs 08:00 10:".
        assert_eq!(depart_label(8 * 60, 600, 140.0, glyphs), "08:00 10:00");
        assert_eq!(depart_label(8 * 60, 600, 131.0, glyphs), "08:00 10:00");
        assert_eq!(depart_label(8 * 60, 600, 113.0, glyphs), "08:00 10:00");
        assert_eq!(depart_label(8 * 60, 600, glyphs("08:00 10:00") - 1.0, glyphs), "10:00");
        assert_eq!(depart_label(8 * 60, 600, 1.0, glyphs), "10:00");
        assert_eq!(depart_label(23 * 60 + 59, 3599, glyphs("Departs 23:59 59:59"), glyphs), "Departs 23:59 59:59");
        assert_eq!(depart_label(23 * 60 + 59, 3599, glyphs("23:59 59:59"), glyphs), "23:59 59:59");
        assert_eq!(depart_label(23 * 60 + 59, 3599, glyphs("23:59 59:59") - 1.0, glyphs), "59:59");
        let screens = [([1240, 1080], 2.5_f32), ([1080, 1920], 3.0), ([800, 480], 2.0)];
        let stamps = [0u16, 230, 480, 1000, 1400];
        for (px, density) in screens {
            let layout = thor_logic::screen_layout(px, density);
            let geom = time_geom(layout.body, layout.target, &labels, true);
            let room = depart_room(geom.time_w);
            let worst = depart_label(23 * 60 + 59, 3599, room, glyphs);
            assert!(glyphs(&worst) <= room, "{worst} on {px:?} @{density} room {room}");
            assert!(worst.ends_with("59:59"), "{worst}");
            for minute in stamps {
                let rows = departures(minute_earth(minute) as u64, GROUP_ALL);
                assert_eq!(rows.len(), ROUTES.len());
                for row in &rows {
                    let wait = wait_text(row.wait);
                    let at = row.at % DAY_MIN;
                    let full = depart_text(row.at, row.wait);
                    let clock = format!("{:02}:{:02} {wait}", at / 60, at % 60);
                    let shown = depart_label(row.at, row.wait, room, glyphs);
                    let whole = if glyphs(&full) <= room {
                        full.as_str()
                    } else if glyphs(&clock) <= room {
                        clock.as_str()
                    } else {
                        wait.as_str()
                    };
                    assert_eq!(shown, whole, "{} on {px:?} @{density} room {room}", row.name);
                    assert!(glyphs(&shown) <= room, "{} {shown} room {room}", row.name);
                    assert!(shown.ends_with(&wait), "{shown} lost {wait}");
                    if glyphs(&clock) <= room {
                        assert!(shown.contains(&format!("{:02}:{:02}", at / 60, at % 60)), "{shown}");
                    }
                }
            }
        }
    }
}
