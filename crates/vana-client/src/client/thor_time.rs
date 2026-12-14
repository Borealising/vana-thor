//! The Time tab. Vana'diel time, the day's element, the moon and the zone weather come from the
//! clock and the zone packet. The client is not sent a boat, airship or guild timetable, so the
//! departures and guild hours below are the fixed times (numbers only). Airship minutes are the
//! clock minute when LandSandBoat starts that run's departing phase.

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

/// The minute `VanaParts` shows at `earth` seconds past a Vana'diel midnight.
/// One Vana hour is 144 Earth seconds. The minute truncates, as `(t % 144) * 60 / 144`.
const fn clock_minute(earth: u32) -> u16 {
    let sec = earth % 3456;
    let hour = (sec / 144) as u16;
    let minute = ((sec % 144) * 60 / 144) as u16;
    hour * 60 + minute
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

/// Minutes until the next departure. Zero when `now` is a departure. Wraps past midnight.
pub fn next_wait(now: u16, at: &[u16]) -> Option<u16> {
    let now = now % DAY_MIN;
    let mut best: Option<u16> = None;
    for &m in at {
        let m = m % DAY_MIN;
        let wait = if m >= now { m - now } else { DAY_MIN - now + m };
        best = Some(best.map_or(wait, |b| b.min(wait)));
    }
    best
}

/// The departure column. Zero is boarding ("now"). Under an hour the unit stays ("45 min").
/// Hours and minutes are "2 h 23", with no leading "in".
pub fn wait_text(mins: u16) -> String {
    if mins == 0 {
        return "now".into();
    }
    let (h, m) = (mins / 60, mins % 60);
    if h == 0 {
        format!("{m} min")
    } else if m == 0 {
        format!("{h} h")
    } else {
        format!("{h} h {m}")
    }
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Departure {
    pub name: &'static str,
    pub wait: u16,
    pub group: u8,
}

/// Soonest first. Equal waits keep the order the routes are defined in, so the row does not jump.
pub fn departures(minute: u16, group: u8) -> Vec<Departure> {
    let group = normalize_group(group);
    let mut rows: Vec<(usize, Departure)> = ROUTES
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let g = route_group(r.name)?;
            if group != GROUP_ALL && g != group {
                return None;
            }
            let wait = next_wait(minute, r.at)?;
            Some((i, Departure { name: r.name, wait, group: g }))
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

/// "23 h 59" is the longest column, plus a pad so the glyphs sit inside it.
pub fn time_column_w() -> f32 {
    7.0 * super::thor_logic::GLYPH + 8.0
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

pub fn shop_text(g: &Guild, weekday: u8, hour: u8) -> String {
    match shop_state(g.open, g.shut, g.holiday, weekday, hour) {
        Shop::Holiday => format!("{}  closed today", g.place),
        Shop::Open => format!("{}  open until {}:00", g.place, g.shut),
        Shop::Closed => format!("{}  opens {}:00", g.place, g.open),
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

/// Changes once a Vana'diel minute and once a local minute, and when the weather changes.
/// Seconds are not part of it, so a frame does not redraw the tab.
pub fn minute_key(now: &Now) -> u64 {
    let mut k = (now.weather as u64) << 48;
    k |= (now.local_hour as u64 & 31) << 40;
    k |= (now.local_minute as u64 & 63) << 32;
    if let Some(t) = now.vana {
        let p = VanaParts::of(t);
        k |= 1 << 63;
        k |= (p.weekday as u64 & 15) << 24;
        k |= (p.hour as u64 & 31) << 16;
        k |= (p.minute as u64 & 63) << 8;
        k |= (p.day as u64) & 0xff;
    }
    k
}

fn head(text: &str) -> Line {
    Line { text: text.into(), ink: YELLOW }
}

/// Guild heading and each shop. Empty until the clock is in. The page draws this under All.
pub fn guild_lines(now: &Now) -> Vec<Line> {
    let Some(t) = now.vana else { return Vec::new() };
    let p = VanaParts::of(t);
    let day = p.weekday.min(7) as u8;
    let hour = p.hour.clamp(0, 23) as u8;
    let mut out = Vec::with_capacity(1 + GUILDS.len());
    out.push(head("Guilds"));
    for g in GUILDS {
        let ink = if shop_state(g.open, g.shut, g.holiday, day, hour) == Shop::Open { OPEN } else { GREY };
        out.push(Line { text: shop_text(g, day, hour), ink });
    }
    out
}

/// The full dump: the card's lines, then departures in route order, then the guilds.
pub fn lines(now: &Now) -> Vec<Line> {
    let mut out = Vec::with_capacity(16 + ROUTES.len() + GUILDS.len());
    out.push(head("Vana'diel"));
    let card = clock_card(now);
    let Some(minute) = vana_minute(now) else {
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
        let Some(wait) = next_wait(minute, r.at) else { continue };
        out.push(Line { text: format!("{}   {}", r.name, wait_text(wait)), ink: WHITE });
    }
    out.extend(guild_lines(now));
    out
}

/// Local hour and minute. Seconds are dropped so the tab does not redraw every second.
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
    fn the_key_changes_on_a_vana_minute_not_within_one() {
        let base = Now { vana: Some(782_991_912), local_hour: 19, local_minute: 45, weather: 6 };
        let same = Now { vana: Some(782_991_912 + 1), ..base };
        assert_eq!(minute_key(&base), minute_key(&same), "one Earth second is still the same Vana minute");
        // This timestamp sits at remainder 120 of 144. Three seconds later the minute field steps.
        let next = Now { vana: Some(782_991_912 + 3), ..base };
        assert_ne!(minute_key(&base), minute_key(&next));
        let rain = Now { weather: 7, ..base };
        assert_ne!(minute_key(&base), minute_key(&rain));
        let later = Now { local_minute: 46, ..base };
        assert_ne!(minute_key(&base), minute_key(&later));
    }

    #[test]
    fn next_departure_wraps_the_day() {
        assert_eq!(next_wait(230, &[0, 360, 720, 1080]), Some(130));
        assert_eq!(next_wait(230, &[0, 480, 960]), Some(250));
        assert_eq!(next_wait(480, &[0, 480, 960]), Some(0));
        assert_eq!(next_wait(1400, &[0, 480, 960]), Some(40));
        assert_eq!(next_wait(1000, &[0, 480, 960]), Some(440));
        assert_eq!(wait_text(0), "now");
        assert_eq!(wait_text(45), "45 min");
        assert_eq!(wait_text(143), "2 h 23");
        assert_eq!(wait_text(130), "2 h 10");
        assert_eq!(wait_text(40), "40 min");
        assert_eq!(wait_text(120), "2 h");
        let rows = lines(&Now { vana: Some(782_991_912), local_hour: 0, local_minute: 0, weather: 0 });
        assert!(rows.iter().any(|l| l.text == "Selbina-Mhaura ferry   4 h 10"));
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
        assert_eq!(next_wait(230, &SANDORIA_JEUNO), Some(25));
        let rows = lines(&Now { vana: Some(782_991_912), local_hour: 0, local_minute: 0, weather: 0 });
        assert!(rows.iter().any(|l| l.text == "San d'Oria → Jeuno   25 min"));
        assert!(rows.iter().any(|l| l.text == "Jeuno → Bastok   25 min"));
        assert!(rows.iter().any(|l| l.text == "Windurst → Jeuno   1 h 57"));
        let marks = crate::dat::font::encode_sjis("→");
        assert!(!marks.contains(&b'?'), "the route arrow is in the game font");
    }

    #[test]
    fn guilds_open_close_and_take_their_holiday() {
        assert_eq!(shop_state(8, 23, 2, 1, 8), Shop::Open);
        assert_eq!(shop_state(8, 23, 2, 1, 7), Shop::Closed);
        assert_eq!(shop_state(8, 23, 2, 1, 23), Shop::Closed);
        assert_eq!(shop_state(8, 23, 2, 2, 12), Shop::Holiday);
        // The example clock is Firesday (0) at 3:00, before the 6:00 open.
        let g = &GUILDS.iter().find(|g| g.place.starts_with("Chaupire")).unwrap();
        assert_eq!(shop_text(g, 0, 3), "Chaupire, Northern San d'Oria  closed today");
        assert_eq!(shop_text(g, 1, 10), "Chaupire, Northern San d'Oria  open until 21:00");
        assert_eq!(shop_text(g, 1, 3), "Chaupire, Northern San d'Oria  opens 6:00");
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
        let rows = departures(230, GROUP_ALL);
        assert!(rows.windows(2).all(|w| w[0].wait <= w[1].wait));
        assert_eq!(rows.len(), ROUTES.len());
        let san = rows.iter().position(|r| r.name == "San d'Oria → Jeuno").unwrap();
        let bastok = rows.iter().position(|r| r.name == "Jeuno → Bastok").unwrap();
        assert_eq!(rows[san].wait, 25);
        assert_eq!(rows[bastok].wait, 25);
        assert!(san < bastok, "the same wait keeps definition order");
        let late = departures(1400, GROUP_ALL);
        assert!(late.windows(2).all(|w| w[0].wait <= w[1].wait));
        let ferry = late.iter().find(|r| r.name == "Selbina-Mhaura ferry").unwrap();
        assert_eq!(ferry.wait, 40);
        let boarding = departures(480, GROUP_FERRY);
        assert_eq!(boarding[0].name, "Selbina-Mhaura ferry");
        assert_eq!(boarding[0].wait, 0);
        assert_eq!(boarding[1].name, "Whitegate-Nashmau ferry");
        assert_eq!(boarding[1].wait, 0);
        assert_eq!(wait_text(boarding[0].wait), "now");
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
            for s in ["now", "45 min", "2 h 23", "23 h 59"] {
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
}
