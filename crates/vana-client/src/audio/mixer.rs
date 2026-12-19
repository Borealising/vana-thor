//! The sound thread: one BGM stream and retail's 20 effect voice slots (up to 100, not retail), with the client's volume ramps (50 Hz ticks)
//! and DirectSound volume curve (FUN_102408b0, FUN_10240090, FUN_1023e290, FUN_1023e3d0, FUN_1023e1f0).

use super::format::Decoder;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};

/// Volume level 0..127 -> linear 0..4096 (FFXiMain 0x1037c338).
pub const LEVEL: [i32; 128] = [
    0, 2340, 2511, 2633, 2727, 2804, 2869, 2925, 2975, 3019, 3060, 3096, 3130, 3161, 3191, 3218, 3243, 3268, 3290,
    3312, 3333, 3352, 3371, 3389, 3406, 3423, 3439, 3454, 3469, 3483, 3497, 3510, 3523, 3536, 3548, 3560, 3572, 3583,
    3594, 3605, 3615, 3625, 3635, 3645, 3654, 3664, 3673, 3682, 3690, 3699, 3707, 3715, 3723, 3731, 3739, 3747, 3754,
    3761, 3769, 3776, 3783, 3790, 3796, 3803, 3809, 3816, 3822, 3829, 3835, 3841, 3847, 3853, 3858, 3864, 3870, 3875,
    3881, 3886, 3892, 3897, 3902, 3908, 3913, 3918, 3923, 3928, 3933, 3937, 3942, 3947, 3951, 3956, 3961, 3965, 3970,
    3974, 3978, 3983, 3987, 3991, 3996, 4000, 4004, 4008, 4012, 4016, 4020, 4024, 4028, 4032, 4035, 4039, 4043, 4047,
    4050, 4054, 4058, 4061, 4065, 4068, 4072, 4075, 4079, 4082, 4085, 4089, 4092, 4096,
];

/// Pan distance from centre -> volume scale (FFXiMain 0x1037c238).
const PAN_SCALE: [i32; 64] = [
    4096, 4094, 4092, 4090, 4088, 4086, 4084, 4082, 4081, 4079, 4077, 4075, 4073, 4071, 4069, 4067, 4065, 4063, 4061,
    4059, 4057, 4055, 4053, 4051, 4050, 4048, 4046, 4044, 4042, 4040, 4038, 4036, 4034, 4032, 4030, 4028, 4026, 4024,
    4022, 4020, 4019, 4017, 4015, 4013, 4011, 4009, 4007, 4005, 4003, 4001, 3999, 3997, 3995, 3993, 3991, 3989, 3988,
    3986, 3984, 3982, 3980, 3978, 3976, 3974,
];

/// Effect voice slots: retail's mixer has 20 (the Config tool's 0029 allows up to 20 at once, FUN_10037510 gates on
/// it). Ours keeps room for 100 (not retail: the Sound Effect Channels row past 20); `Cmd::Slots` sets how many are
/// in use, so a retail setting still steals at 20 as retail does.
pub const VOICES: usize = 100;
/// Retail's slot count, the default and the floor of `Cmd::Slots`.
pub const RETAIL_VOICES: usize = 20;

/// Linear 0..4096 and pan 0..127 (0x40 centre) -> DirectSound (volume, pan) in centibels (FUN_1023e1f0).
pub fn dsound(vol: i32, pan: u8) -> (i32, i32) {
    let p = (pan & 0x7f) as i32;
    let (pan_cb, idx) = if p == 0x40 {
        (0, 0x3f)
    } else if p < 0x40 {
        (-((((p & 0x3f) ^ 0x3f) * 10000) / 0x3f), p)
    } else {
        (((p & 0x3f) * 10000) / 0x3f, 0x7f - p)
    };
    let vol_cb = ((((PAN_SCALE[idx as usize] * vol) >> 12) * 10000) >> 12) - 10000;
    (vol_cb.clamp(-10000, 0), pan_cb.clamp(-10000, 10000))
}

/// DirectSound gains for (left, right) from centibels.
fn gains(vol_cb: i32, pan_cb: i32) -> (f32, f32) {
    let a = |cb: i32| 10f32.powf(cb as f32 / 2000.0);
    let g = if vol_cb <= -10000 { 0.0 } else { a(vol_cb) };
    let l = if pan_cb > 0 { a(-pan_cb) } else { 1.0 };
    let r = if pan_cb < 0 { a(pan_cb) } else { 1.0 };
    (g * l, g * r)
}

/// A level change over 60 Hz ticks becomes 50 Hz steps (`ticks * 50 / 60`).
fn steps(ticks60: i32) -> i32 {
    ticks60 * 0x32 / 0x3c
}

/// The client's fixed-point ramp: value << 12, steps left, step.
#[derive(Clone, Copy, Default)]
struct Ramp {
    cur: i32,
    left: i32,
    delta: i32,
}

impl Ramp {
    fn set(&mut self, level: u8, ticks60: i32) {
        let target = LEVEL[(level & 0x7f) as usize];
        let n = steps(ticks60);
        if n == 0 {
            *self = Ramp { cur: target << 12, left: 1, delta: 0 };
        } else {
            self.left = n;
            self.delta = ((target * 0x1000 - self.cur) + 0x800) / n;
        }
    }

    /// 0..4096 now.
    fn value(&self) -> i32 {
        self.cur >> 12
    }

    /// One 50 Hz step; true when this step finished the ramp.
    fn tick(&mut self) -> bool {
        if self.left > 0 {
            self.left -= 1;
            self.cur += self.delta;
            return self.left < 1;
        }
        false
    }
}

pub enum Cmd {
    /// Start music (cmd 7): ignored while the same id plays. `ticks` fades in from level 1.
    /// The decoder is made off the audio callback (the loader).
    PlayBgm {
        id: u32,
        dec: Box<Decoder>,
        level: u8,
        ticks: i32,
    },
    /// Ramp the music to a level (cmd 8).
    BgmVolume {
        level: u8,
        ticks: i32,
    },
    /// Ramp to level 1 and stop (cmd 9; 0 ticks = silence now).
    BgmFadeOut {
        ticks: i32,
    },
    BgmStop,
    /// Remember where the music is, for when it comes back (cmd 10).
    SavePosition,
    /// Forget saved positions: one id or all (cmd 11).
    ClearPositions(Option<u32>),
    /// Start an effect (cmd 2); `handle` (0 = none) names the voice for the commands below.
    /// `limit`: busy voices above which a new one steals instead of taking a free slot (0 = every slot).
    PlaySe {
        dec: Box<Decoder>,
        level: u8,
        pan: u8,
        priority: i32,
        handle: u32,
        limit: u8,
    },
    /// Cmd 4 / 3: a voice's level / pan, at once.
    SeLevel {
        handle: u32,
        level: u8,
    },
    SePan {
        handle: u32,
        pan: u8,
    },
    /// Cmd 0 (ticks 0, stop now) / cmd 5 (fade to level 1 over ticks, then stop).
    SeStop {
        handle: u32,
        ticks: i32,
    },
    /// How many voice slots new sounds may take (RETAIL_VOICES..=VOICES; not retail past 20). Voices already in a slot
    /// past a lowered count play to their end.
    Slots(usize),
    /// Ours, not retail's: the limit the Lua mods' sounds play under has changed. Their voices past half of the new
    /// one stop, oldest first, and end as taken (`Mixer::trim_mods`).
    ModShare {
        limit: u8,
    },
}

struct Source {
    dec: Box<Decoder>,
    /// Read position in source frames (fractional) and the two frames around it.
    frac: f64,
    step: f64,
    prev: [f32; 2],
    next: [f32; 2],
    done: bool,
}

impl Source {
    fn new(dec: Box<Decoder>, out_rate: u32) -> Self {
        let step = dec.header.rate as f64 / out_rate as f64;
        let mut s = Self { dec, frac: 0.0, step, prev: [0.0; 2], next: [0.0; 2], done: false };
        s.advance();
        s.advance();
        s
    }

    fn advance(&mut self) {
        self.prev = self.next;
        let mut f = [0i16; 2];
        let ch = self.dec.channels();
        if self.dec.read(&mut f[..ch]) == 0 {
            self.next = [0.0; 2];
            self.done = true;
            return;
        }
        let l = f[0] as f32 / 32768.0;
        self.next = if ch == 2 { [l, f[1] as f32 / 32768.0] } else { [l, l] };
    }

    /// One output frame, linearly interpolated.
    fn frame(&mut self) -> [f32; 2] {
        let t = self.frac as f32;
        let out = [self.prev[0] + (self.next[0] - self.prev[0]) * t, self.prev[1] + (self.next[1] - self.prev[1]) * t];
        self.frac += self.step;
        while self.frac >= 1.0 {
            self.frac -= 1.0;
            self.advance();
        }
        out
    }

    fn finished(&self) -> bool {
        self.done && self.dec.ended()
    }
}

struct Bgm {
    id: u32,
    src: Source,
    ramp: Ramp,
    stop_after: bool,
    file_level: u8,
}

struct Voice {
    src: Source,
    ramp: Ramp,
    pan: u8,
    priority: i32,
    started: u64,
    handle: u32,
    stop_after: bool,
    /// Flag-0x20 files (the ambient loops): +0xd0 = 0x40, never stolen (FUN_1024a2c0).
    kept: bool,
}

/// Room kept in the handle lists the mixer publishes into (`Status::taken`, `Status::stolen`) and gathers in
/// (`taken_now`, `stolen_now`), so that publishing never allocates in the audio callback.
const ROOM: usize = 64;

/// Shared with the game thread: what the mixer is doing (for tests and the music logic).
pub struct Status {
    /// Music id playing + 1 (0 = none).
    pub bgm: AtomicU32,
    pub voices: AtomicU32,
    /// Handles of the voices still playing (FUN_1023ba50's list), refreshed every mix.
    pub alive: std::sync::Mutex<Vec<u32>>,
    /// Handles whose play request the mixer (or the loader, on a failed read) has taken, since the last read.
    pub taken: std::sync::Mutex<Vec<u32>>,
    /// Handles of the Lua mods' sounds (MOD_HANDLES) the mixer ended itself, since the last read (`take_stolen`),
    /// each with whether it was never played: false for a voice a new sound took the place of or the share took
    /// back, true for a request that found no voice. Ours, for the mods' `sound_end`: retail tells nobody. Only
    /// the mods' are listed, as nobody asks about the game's, so the game's steals (a busy fight, the lobby's
    /// effect engines) put nothing here.
    pub stolen: std::sync::Mutex<Vec<(u32, bool)>>,
}

impl Default for Status {
    /// The lists start with their room: the mixer fills them from the audio callback.
    fn default() -> Self {
        Self {
            bgm: AtomicU32::new(0),
            voices: AtomicU32::new(0),
            alive: std::sync::Mutex::new(Vec::with_capacity(VOICES)),
            taken: std::sync::Mutex::new(Vec::with_capacity(ROOM)),
            stolen: std::sync::Mutex::new(Vec::with_capacity(ROOM)),
        }
    }
}

impl Status {
    /// The stolen handles since the last call. The shared list keeps its room (drained, not swapped for an empty
    /// one), so the mixer's next publish does not allocate.
    pub fn take_stolen(&self) -> Vec<(u32, bool)> {
        self.stolen.lock().map(|mut s| s.drain(..).collect()).unwrap_or_default()
    }
}

pub struct Mixer {
    /// Play requests taken this mix, published to `Status::taken`.
    taken_now: Vec<u32>,
    /// The mods' sounds ended here since the last publish, for `Status::stolen`. No more than its room are kept: at
    /// half of it the publish waits for the lists, and commands are taken only while a full table's worth of steals
    /// still fits, so none is lost. What the shared list has no room for stays here until it has.
    stolen_now: Vec<(u32, bool)>,
    rx: Receiver<Cmd>,
    rate: u32,
    bgm: Option<Bgm>,
    voices: Vec<Option<Voice>>,
    /// Slots new sounds may take (Cmd::Slots).
    slots: usize,
    /// Saved music positions by id (units), cmd 10 / 11.
    resume: Vec<u64>,
    tick_len: u32,
    tick_left: u32,
    serial: u64,
    status: Arc<Status>,
    /// Where ended voices and music go to be freed, off the callback (`bin`).
    trash: Option<SyncSender<Box<Decoder>>>,
}

fn is_mod(handle: u32) -> bool {
    crate::audio::MOD_HANDLES.contains(&handle)
}

/// The voices the Lua mods' sounds may hold together under a limit: half of it, at least one.
fn mod_share(limit: u8) -> usize {
    (limit as usize / 2).max(1)
}

/// A decoder done with, freed off the audio callback (its buffers and the file's bytes, megabytes for music); in
/// place only when the trash is full or gone.
fn bin(trash: &Option<SyncSender<Box<Decoder>>>, dec: Box<Decoder>) {
    if let Some(t) = trash {
        let _ = t.try_send(dec);
    }
}

impl Mixer {
    pub fn new(rx: Receiver<Cmd>, rate: u32, status: Arc<Status>) -> Self {
        let (trash, bin_rx) = std::sync::mpsc::sync_channel::<Box<Decoder>>(64);
        let trash = std::thread::Builder::new()
            .name("audio-free".into())
            .spawn(move || {
                for d in bin_rx {
                    drop(d)
                }
            })
            .ok()
            .map(|_| trash);
        let tick_len = (rate / 50).max(1);
        Self {
            rx,
            rate,
            bgm: None,
            voices: (0..VOICES).map(|_| None).collect(),
            slots: RETAIL_VOICES,
            resume: vec![0; 0x400],
            tick_len,
            tick_left: tick_len,
            serial: 0,
            status,
            taken_now: Vec::with_capacity(ROOM),
            stolen_now: Vec::with_capacity(ROOM),
            trash,
        }
    }

    fn drop_bgm(&mut self) {
        if let Some(b) = self.bgm.take() {
            bin(&self.trash, b.src.dec);
        }
    }

    fn command(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::PlayBgm { id, mut dec, level, ticks } => {
                if self.bgm.as_ref().is_some_and(|b| b.id == id && id != 0x400) {
                    return bin(&self.trash, dec);
                }
                let slot = (id as usize) & 0x3ff;
                if self.resume[slot] != 0 {
                    dec.seek_unit(self.resume[slot]);
                    self.resume[slot] = 0;
                }
                let target = LEVEL[(level & 0x7f) as usize];
                let n = steps(ticks);
                let ramp = if n == 0 {
                    Ramp { cur: target << 12, left: 1, delta: 0 }
                } else {
                    Ramp { cur: LEVEL[1] << 12, left: n, delta: (((target - LEVEL[1]) * 0x1000) | 0x800) / n }
                };
                let file_level = dec.header.volume & 0x7f;
                self.drop_bgm();
                self.bgm = Some(Bgm { id, src: Source::new(dec, self.rate), ramp, stop_after: false, file_level });
            }
            Cmd::BgmVolume { level, ticks } => {
                if let Some(b) = &mut self.bgm {
                    b.ramp.set(level, ticks);
                }
            }
            Cmd::BgmFadeOut { ticks } => {
                if let Some(b) = &mut self.bgm {
                    let n = steps(ticks);
                    if n == 0 {
                        b.ramp = Ramp { cur: LEVEL[0] << 12, left: 1, delta: 0 };
                    } else {
                        b.ramp.left = n;
                        b.ramp.delta = ((LEVEL[1] * 0x1000 - b.ramp.cur) + 0x800) / n;
                    }
                    b.stop_after = true;
                }
            }
            Cmd::BgmStop => self.drop_bgm(),
            Cmd::SavePosition => {
                if let Some(b) = &self.bgm
                    && b.id < 0x400
                {
                    self.resume[b.id as usize] = b.src.dec.unit_position();
                }
            }
            Cmd::ClearPositions(id) => match id {
                None => self.resume.iter_mut().for_each(|r| *r = 0),
                Some(i) if i < 0x400 => self.resume[i as usize] = 0,
                _ => {}
            },
            Cmd::SeLevel { handle, level } => {
                for v in self.voices.iter_mut().flatten().filter(|v| v.handle == handle && handle != 0) {
                    v.ramp.set(level, 0);
                }
            }
            Cmd::SePan { handle, pan } => {
                for v in self.voices.iter_mut().flatten().filter(|v| v.handle == handle && handle != 0) {
                    v.pan = pan;
                }
            }
            Cmd::SeStop { handle, ticks } => {
                for slot in
                    self.voices.iter_mut().filter(|v| v.as_ref().is_some_and(|v| v.handle == handle && handle != 0))
                {
                    let n = steps(ticks);
                    let v = slot.as_mut().unwrap();
                    if n == 0 {
                        if let Some(v) = slot.take() {
                            bin(&self.trash, v.src.dec);
                        }
                    } else {
                        v.ramp.left = n;
                        v.ramp.delta = ((LEVEL[1] * 0x1000 - v.ramp.cur) + 0x800) / n;
                        v.stop_after = true;
                    }
                }
            }
            Cmd::Slots(n) => self.slots = n.clamp(RETAIL_VOICES, VOICES),
            Cmd::ModShare { limit } => {
                if limit != 0 {
                    self.trim_mods(limit);
                }
            }
            Cmd::PlaySe { dec, level, pan, priority, handle, limit } => {
                if handle != 0 {
                    self.taken_now.push(handle);
                }
                let flags = dec.header.flags;
                let mut ramp = Ramp { cur: LEVEL[(level & 0x7f) as usize] << 12, left: 0, delta: 0 };
                if flags & 0x20 != 0 && flags & 0x80 == 0 {
                    // Fade in over 150 steps (FUN_10240090).
                    ramp = Ramp {
                        cur: LEVEL[1] << 12,
                        left: 0x96,
                        delta: (((LEVEL[(level & 0x7f) as usize] - LEVEL[1]) * 0x1000) | 0x800) / 0x96,
                    };
                }
                // Flag 0x20 (ambient loops): priority 20000 and kept from stealing.
                let kept = flags & 0x20 != 0;
                let priority = if kept { 20000 } else { priority };
                // Ours, not retail's: the Lua mods' sounds (MOD_HANDLES) together hold no more than half of the
                // limit they play under, at least one voice. At that share a new one takes the oldest mod sound's
                // voice, free slots or not. A game effect cannot take a mod sound's voice (MOD_PRIORITY), so
                // without the share a table full of mod sounds would leave every effect unheard.
                let is_mod = limit != 0 && is_mod(handle);
                if is_mod {
                    self.trim_mods(limit);
                }
                // Ours: new sounds take only the first `slots` voices (Cmd::Slots, the channel setting).
                let slots = self.slots;
                let slot = if is_mod && self.mods().count() >= mod_share(limit) {
                    self.oldest_mod()
                } else {
                    // A free voice from the end (FUN_1023fc40) while under the limit, else the lowest priority below
                    // ours, oldest first (FUN_1023fb90).
                    let busy = self.voices.iter().flatten().count();
                    let free = limit == 0 || busy < limit as usize;
                    (0..slots)
                        .rev()
                        .find(|&i| free && self.voices[i].is_none())
                        .or_else(|| {
                            (0..slots)
                                .filter(|&i| self.voices[i].as_ref().is_some_and(|v| !v.kept && v.priority <= priority))
                                .min_by_key(|&i| {
                                    let v = self.voices[i].as_ref().unwrap();
                                    (v.priority, v.started)
                                })
                        })
                        // Ours: a mod sound under its share that found neither (the limit is reached by voices
                        // nothing may take, the kept ambient loops) takes a free voice past the limit, so the
                        // mods' one voice is theirs at a limit of 1 in a zone with an ambient loop too.
                        .or_else(|| (0..slots).rev().find(|&i| is_mod && self.voices[i].is_none()))
                };
                let Some(i) = slot else {
                    // No voice at all: a mod's sound is told of as never played, not left to look finished.
                    if is_mod {
                        self.tell(handle, true);
                    }
                    return bin(&self.trash, dec);
                };
                {
                    self.serial += 1;
                    if let Some(old) = self.voices[i].take() {
                        self.tell(old.handle, false);
                        bin(&self.trash, old.src.dec);
                    }
                    self.voices[i] = Some(Voice {
                        src: Source::new(dec, self.rate),
                        ramp,
                        pan,
                        priority,
                        started: self.serial,
                        handle,
                        stop_after: false,
                        kept,
                    });
                }
            }
        }
    }

    /// The voices of the Lua mods' sounds.
    fn mods(&self) -> impl Iterator<Item = usize> + '_ {
        (0..VOICES).filter(|&i| self.voices[i].as_ref().is_some_and(|v| is_mod(v.handle)))
    }

    fn oldest_mod(&self) -> Option<usize> {
        self.mods().min_by_key(|&i| self.voices[i].as_ref().unwrap().started)
    }

    /// A mod's sound the mixer ended itself goes on the list for its `sound_end` (`Status::stolen`); the game's
    /// are not listed. Into the list's room only: this runs in the audio callback.
    fn tell(&mut self, handle: u32, unplayed: bool) {
        if is_mod(handle) && self.stolen_now.len() < self.stolen_now.capacity() {
            self.stolen_now.push((handle, unplayed));
        }
    }

    /// Ours, not retail's: the mods' voices past their share of `limit` stop, oldest first, and end as taken. The
    /// share is otherwise only looked at when a mod sound arrives, so a limit that drops under sounds already
    /// playing (an event that raised it to 20 ends, the player lowers Sound Effect Channels) would leave the mods
    /// more than half of it for as long as those sounds last.
    fn trim_mods(&mut self, limit: u8) {
        while self.mods().count() > mod_share(limit)
            && let Some(old) = self.oldest_mod().and_then(|i| self.voices[i].take())
        {
            self.tell(old.handle, false);
            bin(&self.trash, old.src.dec);
        }
    }

    fn tick(&mut self) {
        if let Some(b) = &mut self.bgm
            && b.ramp.tick()
            && b.stop_after
        {
            self.drop_bgm();
        }
        for slot in self.voices.iter_mut() {
            if let Some(v) = slot
                && v.ramp.tick()
                && v.stop_after
                && let Some(v) = slot.take()
            {
                bin(&self.trash, v.src.dec);
            }
        }
    }

    /// Mixes interleaved stereo f32 frames.
    pub fn render(&mut self, out: &mut [f32]) {
        // Commands are taken while the handle lists have room for what one more can add (a taken handle; a mod
        // voice told of for each voice in the table): the rest wait a mix, so a burst of plays (a mod asking for a
        // hundred sounds in one frame) neither grows a list here, in the audio callback, nor loses a sound's end.
        // vana-thor: one command tells of at most every mod voice playing and its own (only mod voices are told of);
        // with VOICES at 100 (more slots than retail) a whole table's worth would never fit the lists' room. An empty
        // list always takes one, so the commands never stall.
        while self.taken_now.len() < self.taken_now.capacity()
            && (self.stolen_now.is_empty()
                || self.stolen_now.len() + self.mods().count() + 1 < self.stolen_now.capacity())
            && let Ok(cmd) = self.rx.try_recv()
        {
            self.command(cmd);
        }
        out.fill(0.0);
        let mut at = 0;
        let frames = out.len() / 2;
        while at < frames {
            let run = (self.tick_left as usize).min(frames - at);
            let buf = &mut out[at * 2..(at + run) * 2];
            if let Some(b) = &mut self.bgm {
                let v = (LEVEL[b.file_level as usize] * b.ramp.value()) >> 12;
                let (cb, pan) = dsound(v, 0x40);
                let (gl, gr) = gains(cb, pan);
                for f in buf.as_chunks_mut::<2>().0 {
                    let s = b.src.frame();
                    f[0] += s[0] * gl;
                    f[1] += s[1] * gr;
                }
                if b.src.finished() {
                    self.drop_bgm();
                }
            }
            for slot in self.voices.iter_mut() {
                let Some(v) = slot else { continue };
                let (cb, pan) = dsound(v.ramp.value(), v.pan);
                let (gl, gr) = gains(cb, pan);
                for f in buf.as_chunks_mut::<2>().0 {
                    let s = v.src.frame();
                    f[0] += s[0] * gl;
                    f[1] += s[1] * gr;
                }
                if v.src.finished()
                    && let Some(v) = slot.take()
                {
                    bin(&self.trash, v.src.dec);
                }
            }
            at += run;
            self.tick_left -= run as u32;
            if self.tick_left == 0 {
                self.tick_left = self.tick_len;
                self.tick();
            }
        }
        for s in out.iter_mut() {
            *s = s.clamp(-1.0, 1.0);
        }
        self.status.bgm.store(self.bgm.as_ref().map_or(0, |b| b.id + 1), Ordering::Relaxed);
        self.status.voices.store(self.voices.iter().flatten().count() as u32, Ordering::Relaxed);
        // Never waiting on the game thread here: a busy list is published next mix (taken only after alive, so a
        // taken handle is always in the list it is checked against; taken_now keeps them until then).
        // Past half of taken_now's room (missed publishes piling up), it waits for the lists once rather than let the
        // Vec grow here (an allocation in the callback).
        let wait = self.taken_now.len() >= self.taken_now.capacity() / 2
            || self.stolen_now.len() >= self.stolen_now.capacity() / 2;
        let alive = if wait { self.status.alive.lock().ok() } else { self.status.alive.try_lock().ok() };
        if let Some(mut a) = alive {
            // The stolen handles go out before the list loses them, and are read after it (Audio::alive, then
            // Audio::stolen): whoever sees a handle gone already has why. With their list busy, or without room
            // for all of them, the alive list waits a mix with them.
            let told = self.stolen_now.is_empty() || {
                let s = if wait { self.status.stolen.lock().ok() } else { self.status.stolen.try_lock().ok() };
                // Into the room their list has and no further (never an allocation here): what does not fit stays
                // in stolen_now for the next mix, and the alive list keeps those handles until it has gone out.
                // stolen_now cannot grow meanwhile past its own room: commands wait while it is near full.
                s.is_some_and(|mut s| {
                    let n = (s.capacity() - s.len()).min(self.stolen_now.len());
                    s.extend(self.stolen_now.drain(..n));
                    self.stolen_now.is_empty()
                })
            };
            if told {
                a.clear();
                a.extend(self.voices.iter().flatten().map(|v| v.handle).filter(|&h| h != 0));
                drop(a);
                let taken = if wait { self.status.taken.lock().ok() } else { self.status.taken.try_lock().ok() };
                if let Some(mut t) = taken {
                    t.extend(self.taken_now.drain(..));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_level_centre_is_about_minus_3_db() {
        // 3974 * 4096 >> 12 = 3974; 3974 * 10000 >> 12 = 9702 -> -298 cB.
        assert_eq!(dsound(4096, 0x40), (-298, 0));
        assert_eq!(dsound(0, 0x40).0, -10000);
        assert_eq!(dsound(4096, 0).1, -10000);
        assert_eq!(dsound(4096, 0x7f).1, 10000);
    }

    /// A sound that ends in a mix leaves its decoder to the trash (freed off the callback), and its handle is taken.
    #[test]
    fn ended_voices_leave_the_callback() {
        let mut wav = Vec::new();
        let samples = 100u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec()] {
            wav.extend_from_slice(&v);
        }
        wav.extend_from_slice(&48000u32.to_le_bytes());
        wav.extend_from_slice(&96000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(samples * 2).to_le_bytes());
        for _ in 0..samples {
            wav.extend_from_slice(&8000i16.to_le_bytes());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let (trash, bin) = std::sync::mpsc::sync_channel(4);
        m.trash = Some(trash);
        let dec = Box::new(Decoder::new(Arc::from(wav)).unwrap());
        tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority: 0, handle: 7, limit: 0 }).unwrap();
        let mut out = vec![0f32; 2 * 4800];
        m.render(&mut out);
        assert!(out.iter().any(|s| *s != 0.0));
        assert!(bin.try_recv().is_ok(), "the ended voice's decoder went to the trash");
        assert_eq!(*m.status.taken.lock().unwrap(), vec![7]);
    }

    /// A mono 16-bit WAV of `samples` frames at 48 kHz.
    fn wav(samples: u32) -> Box<Decoder> {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec()] {
            wav.extend_from_slice(&v);
        }
        wav.extend_from_slice(&48000u32.to_le_bytes());
        wav.extend_from_slice(&96000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(samples * 2).to_le_bytes());
        for _ in 0..samples {
            wav.extend_from_slice(&8000i16.to_le_bytes());
        }
        Box::new(Decoder::new(Arc::from(wav)).unwrap())
    }

    fn play(m: &mut Mixer, handle: u32, limit: u8) {
        m.command(Cmd::PlaySe { dec: wav(48000), level: 127, pan: 0x40, priority: 0, handle, limit });
    }

    fn handles(m: &Mixer) -> Vec<u32> {
        let mut v: Vec<u32> = m.voices.iter().flatten().map(|v| v.handle).collect();
        v.sort();
        v
    }

    /// Retail's 20 slots by default: a 21st sound steals the oldest. More slots (not retail) hold them all; fewer
    /// again leave the ones past the new count playing, and new sounds steal within it.
    #[test]
    fn slots_follow_the_channel_setting() {
        let (_tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        for h in 1..=21 {
            play(&mut m, h, 0);
        }
        assert_eq!(handles(&m), (2..=21).collect::<Vec<_>>(), "the oldest went");
        m.command(Cmd::Slots(32));
        for h in 22..=33 {
            play(&mut m, h, 0);
        }
        assert_eq!(m.voices.iter().flatten().count(), 32);
        assert_eq!(handles(&m), (2..=33).collect::<Vec<_>>(), "12 more fit, the 33rd stole the oldest");
        m.command(Cmd::Slots(1));
        assert_eq!(m.slots, RETAIL_VOICES, "never fewer than retail's");
        play(&mut m, 34, 0);
        assert_eq!(m.voices.iter().flatten().count(), 32, "a steal inside the first 20 slots");
        assert!(handles(&m).contains(&34));
        m.command(Cmd::Slots(1000));
        assert_eq!(m.slots, VOICES);
    }

    /// A sound refused for want of a slot leaves no handle behind: stopping it later stops nothing else (VanaCore
    /// found retail's handle -1 there stops every sound). Handle 0 (none) never reaches a voice either.
    #[test]
    fn a_refused_sound_stops_nothing() {
        let (_tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        for h in 1..=3 {
            play(&mut m, h, 0);
        }
        m.command(Cmd::PlaySe { dec: wav(48000), level: 127, pan: 0x40, priority: 0, handle: 0, limit: 0 });
        // Limit 3 with 3 busy: steal only a lower priority; none is lower than -1's, so it is refused.
        m.command(Cmd::PlaySe { dec: wav(48000), level: 127, pan: 0x40, priority: -1, handle: 9, limit: 3 });
        let before = m.voices.iter().flatten().count();
        assert!(!handles(&m).contains(&9));
        m.command(Cmd::SeStop { handle: 9, ticks: 0 });
        m.command(Cmd::SeStop { handle: 0, ticks: 0 });
        m.command(Cmd::SeStop { handle: u32::MAX, ticks: 0 });
        assert_eq!(m.voices.iter().flatten().count(), before);
    }

    /// A silent WAV of `samples` frames.
    fn silence(samples: u32) -> Box<Decoder> {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec()] {
            wav.extend_from_slice(&v);
        }
        wav.extend_from_slice(&48000u32.to_le_bytes());
        wav.extend_from_slice(&96000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(samples * 2).to_le_bytes());
        wav.resize(wav.len() + samples as usize * 2, 0);
        Box::new(Decoder::new(Arc::from(wav)).unwrap())
    }

    fn held(m: &Mixer) -> Vec<u32> {
        let mut h: Vec<u32> = m.voices.iter().flatten().map(|v| v.handle).collect();
        h.sort();
        h
    }

    /// On a full table a game effect (priority 0) takes the oldest effect's voice, not a mod's sound (MOD_PRIORITY)
    /// that is older still; a mod's sound takes an effect's. Only a mod's stolen voice is told of, and before the
    /// alive list loses it.
    #[test]
    fn effects_do_not_take_a_mod_sound() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let play = |priority, handle| {
            tx.send(Cmd::PlaySe { dec: silence(480_000), level: 127, pan: 0x40, priority, handle, limit: 4 }).unwrap()
        };
        let line = |n: u32| play(crate::audio::MOD_PRIORITY, crate::audio::MOD_HANDLES.start + n);
        let l = |n: u32| crate::audio::MOD_HANDLES.start + n;
        let mut out = vec![0f32; 2 * 480];
        line(0); // the line, the oldest voice
        play(0, 1);
        play(0, 2);
        play(0, 3);
        m.render(&mut out);
        assert_eq!(held(&m), vec![1, 2, 3, l(0)]);
        play(0, 4); // the table is at its limit: effect 1 goes
        play(0, 5); // then effect 2
        m.render(&mut out);
        assert_eq!(held(&m), vec![3, 4, 5, l(0)]);
        // The game's own steals are not listed: nobody asks about them.
        assert_eq!(m.status.take_stolen(), vec![]);
        line(1); // a second line takes an effect's voice, not the first line's
        m.render(&mut out);
        assert_eq!(held(&m), vec![4, 5, l(0), l(1)]);
        assert_eq!(m.status.take_stolen(), vec![]);
        // While the game thread has the stolen list, the alive list is not rewritten: it never loses a handle
        // before why is there to read.
        let status = m.status.clone();
        let busy = status.stolen.lock().unwrap();
        line(2); // a third is past the mods' share (half of 4): the first line goes
        m.render(&mut out);
        assert_eq!(held(&m), vec![4, 5, l(1), l(2)]);
        let listed = |m: &Mixer| {
            let mut a = m.status.alive.lock().unwrap().clone();
            a.sort();
            a
        };
        assert_eq!(listed(&m), vec![4, 5, l(0), l(1)]);
        drop(busy);
        m.render(&mut out);
        assert_eq!(listed(&m), vec![4, 5, l(1), l(2)]);
        assert_eq!(m.status.take_stolen(), vec![(l(0), false)]);
        // With the mods at their share an effect still finds a voice: the oldest effect's.
        play(0, 6);
        m.render(&mut out);
        assert_eq!(held(&m), vec![5, 6, l(1), l(2)]);
    }

    /// The mods' sounds hold half of the limit at most, with free voices or without: past it the oldest mod sound
    /// gives way, which leaves the rest of the limit to the game's effects.
    #[test]
    fn mod_sounds_keep_to_half_the_limit() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let play = |priority, handle, limit| {
            tx.send(Cmd::PlaySe { dec: silence(480_000), level: 127, pan: 0x40, priority, handle, limit }).unwrap()
        };
        let l = |n: u32| crate::audio::MOD_HANDLES.start + n;
        let mut out = vec![0f32; 2 * 480];
        for n in 0..6 {
            play(crate::audio::MOD_PRIORITY, l(n), 8);
        }
        m.render(&mut out);
        assert_eq!(held(&m), vec![l(2), l(3), l(4), l(5)]);
        assert_eq!(m.status.take_stolen(), vec![(l(0), false), (l(1), false)]);
        for h in 1..=5 {
            play(0, h, 8);
        }
        m.render(&mut out);
        assert_eq!(held(&m), vec![2, 3, 4, 5, l(2), l(3), l(4), l(5)]);
        // A limit of 1 leaves the mods the one voice.
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        for n in 0..2 {
            let dec = silence(480_000);
            let (priority, handle) = (crate::audio::MOD_PRIORITY, l(n));
            tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority, handle, limit: 1 }).unwrap();
        }
        m.render(&mut out);
        assert_eq!(held(&m), vec![l(1)]);
    }

    /// The share is kept when the limit drops under sounds already playing (an event that raised it to 20 ends):
    /// the mods' oldest voices past half of the new limit stop and are told of as taken, and the game's effects
    /// then have their half.
    #[test]
    fn mod_share_follows_the_limit_down() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let play = |priority, handle, limit| {
            tx.send(Cmd::PlaySe { dec: silence(480_000), level: 127, pan: 0x40, priority, handle, limit }).unwrap()
        };
        let l = |n: u32| crate::audio::MOD_HANDLES.start + n;
        let mut out = vec![0f32; 2 * 480];
        for n in 0..10 {
            play(crate::audio::MOD_PRIORITY, l(n), 20);
        }
        m.render(&mut out);
        assert_eq!(held(&m), (0..10).map(l).collect::<Vec<_>>());
        // The same limit again, or a higher one, takes nothing.
        tx.send(Cmd::ModShare { limit: 20 }).unwrap();
        m.render(&mut out);
        assert_eq!(held(&m).len(), 10);
        assert_eq!(m.status.take_stolen(), vec![]);
        tx.send(Cmd::ModShare { limit: 12 }).unwrap();
        m.render(&mut out);
        assert_eq!(held(&m), (4..10).map(l).collect::<Vec<_>>());
        assert_eq!(m.status.take_stolen(), (0..4).map(|n| (l(n), false)).collect::<Vec<_>>());
        for h in 1..=6 {
            play(0, h, 12);
        }
        m.render(&mut out);
        assert_eq!(held(&m).len(), 12);
        assert_eq!(held(&m)[..6], [1, 2, 3, 4, 5, 6]);
        // A mod sound that arrives with a lower limit than the last one told of trims too (the limit's command
        // and the sound's are sent apart).
        play(crate::audio::MOD_PRIORITY, l(10), 4);
        m.render(&mut out);
        assert_eq!(held(&m)[6..], [l(9), l(10)]);
        // The lowest limit leaves the mods one voice.
        tx.send(Cmd::ModShare { limit: 1 }).unwrap();
        m.render(&mut out);
        assert_eq!(held(&m)[6..], [l(10)]);
    }

    /// A kept voice (an ambient loop, flag 0x20) at a limit of 1 does not shut the mods out: a mod sound under its
    /// share takes a free voice past the limit. With no voice free at all it is told of as never played, so it ends
    /// as "failed" and not as "finished".
    #[test]
    fn mod_sound_without_a_voice_is_told_unplayed() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let l = |n: u32| crate::audio::MOD_HANDLES.start + n;
        let kept = |handle| {
            let mut dec = silence(480_000);
            dec.header.flags = 0x20;
            tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority: 0, handle, limit: 0 }).unwrap()
        };
        let line = |n: u32| {
            let (dec, priority) = (silence(480_000), crate::audio::MOD_PRIORITY);
            tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority, handle: l(n), limit: 1 }).unwrap()
        };
        let mut out = vec![0f32; 2 * 480];
        kept(1);
        line(0);
        m.render(&mut out);
        assert_eq!(held(&m), vec![1, l(0)]);
        // A game effect at that limit is still refused a voice, as before.
        tx.send(Cmd::PlaySe { dec: silence(480_000), level: 127, pan: 0x40, priority: 0, handle: 2, limit: 1 })
            .unwrap();
        m.render(&mut out);
        assert_eq!(held(&m), vec![1, l(0)]);
        // The second line takes the first's voice (the share is one).
        line(1);
        m.render(&mut out);
        assert_eq!(held(&m), vec![1, l(1)]);
        assert_eq!(m.status.take_stolen(), vec![(l(0), false)]);
        // Every voice kept: no voice for a mod's sound.
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        // vana-thor: the table new sounds may take is the slots (retail's 20 by default), not every VOICES.
        for h in 1..=RETAIL_VOICES as u32 {
            let mut dec = silence(480_000);
            dec.header.flags = 0x20;
            tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority: 0, handle: h, limit: 0 }).unwrap();
        }
        let (dec, priority) = (silence(480_000), crate::audio::MOD_PRIORITY);
        tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority, handle: l(0), limit: 1 }).unwrap();
        m.render(&mut out);
        assert_eq!(held(&m).len(), RETAIL_VOICES);
        assert!(!held(&m).contains(&l(0)));
        assert_eq!(m.status.take_stolen(), vec![(l(0), true)]);
        assert!(m.status.taken.lock().unwrap().contains(&l(0)));
    }

    /// More plays in one mix than the handle lists have room for: the mixer takes what fits and the rest a mix
    /// later, so its lists do not grow in the audio callback and every sound's end is told of.
    #[test]
    fn a_burst_of_plays_waits_for_room() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let l = |n: u32| crate::audio::MOD_HANDLES.start + n;
        let (room, n) = (m.taken_now.capacity(), 3 * ROOM as u32);
        for k in 0..n {
            let (dec, priority) = (silence(480_000), crate::audio::MOD_PRIORITY);
            tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority, handle: l(k), limit: 2 }).unwrap();
        }
        let mut out = vec![0f32; 2 * 480];
        let (mut taken, mut ended) = (Vec::new(), Vec::new());
        for _ in 0..n {
            m.render(&mut out);
            assert_eq!((m.taken_now.capacity(), m.stolen_now.capacity()), (room, room));
            taken.extend(m.status.taken.lock().unwrap().drain(..));
            ended.extend(m.status.take_stolen());
        }
        // Each was taken in turn, and each but the last (the share is one voice) was told of as its voice went.
        assert_eq!(taken, (0..n).map(l).collect::<Vec<_>>());
        assert_eq!(ended, (0..n - 1).map(|k| (l(k), false)).collect::<Vec<_>>());
        assert_eq!(held(&m), vec![l(n - 1)]);
    }

    /// Reading the stolen handles leaves the shared list its room, and the mixer never puts more in it than that:
    /// publishing must not allocate in the audio callback. The steals past that room wait for it, with the alive
    /// list and the commands, and none is lost: each ends as taken once the list is read again.
    #[test]
    fn stolen_list_keeps_its_room() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let l = |n: u32| crate::audio::MOD_HANDLES.start + n;
        let room = m.status.stolen.lock().unwrap().capacity();
        assert!(room >= ROOM);
        let mut out = vec![0f32; 2 * 480];
        // Nobody reads for more steals than the list has room for: one mod sound after another at a share of one.
        let n = 3 * ROOM as u32;
        for k in 0..n {
            let (dec, priority) = (silence(480_000), crate::audio::MOD_PRIORITY);
            tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority, handle: l(k), limit: 2 }).unwrap();
            m.render(&mut out);
        }
        assert_eq!(m.status.stolen.lock().unwrap().len(), room);
        assert_eq!(m.status.stolen.lock().unwrap().capacity(), room);
        assert_eq!(m.stolen_now.capacity(), ROOM);
        // The game still counts the handles that did not fit as playing: in the alive list, or (started since it
        // was held back) not yet published as taken, so still on their way (Audio::alive).
        let alive = m.status.alive.lock().unwrap().clone();
        let taken = m.status.taken.lock().unwrap().clone();
        assert!(!m.stolen_now.is_empty());
        assert!(m.stolen_now.iter().all(|(h, _)| alive.contains(h) || !taken.contains(h)));
        let mut ended = m.status.take_stolen();
        assert_eq!(m.status.stolen.lock().unwrap().capacity(), room);
        for _ in 0..n {
            m.render(&mut out);
            ended.extend(m.status.take_stolen());
        }
        assert_eq!(ended, (0..n - 1).map(|k| (l(k), false)).collect::<Vec<_>>());
        assert_eq!(*m.status.alive.lock().unwrap(), vec![l(n - 1)]);
    }

    /// A hundred mod sounds asked for in one frame at the default limit, with two mixes between the game's reads
    /// (as at 60 fps): more steals than the shared list's room between two reads. Every sound that leaves the alive
    /// list has its steal there by the read that sees it gone, so none ends as "finished".
    #[test]
    fn steals_past_the_room_wait_for_the_next_read() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::new(rx, 48000, Arc::new(Status::default()));
        let l = |n: u32| crate::audio::MOD_HANDLES.start + n;
        let n = 100;
        for k in 0..n {
            let (dec, priority) = (silence(480_000), crate::audio::MOD_PRIORITY);
            tx.send(Cmd::PlaySe { dec, level: 127, pan: 0x40, priority, handle: l(k), limit: 12 }).unwrap();
        }
        let mut out = vec![0f32; 2 * 480];
        let (mut seen, mut ended) = (Vec::new(), Vec::new());
        for _ in 0..n {
            m.render(&mut out);
            m.render(&mut out);
            // The game's read, in Audio's order: taken, alive, then stolen.
            seen.extend(m.status.taken.lock().unwrap().drain(..));
            let alive = m.status.alive.lock().unwrap().clone();
            ended.extend(m.status.take_stolen());
            for h in &seen {
                assert!(alive.contains(h) || ended.contains(&(*h, false)), "{h:#x} gone without why");
            }
        }
        assert_eq!(seen, (0..n).map(l).collect::<Vec<_>>());
        assert_eq!(ended, (0..n - 6).map(|k| (l(k), false)).collect::<Vec<_>>());
        assert_eq!(held(&m), (n - 6..n).map(l).collect::<Vec<_>>());
    }

    #[test]
    fn ramp_reaches_target() {
        let mut r = Ramp { cur: LEVEL[1] << 12, left: 0, delta: 0 };
        r.set(127, 60);
        let mut n = 0;
        while !r.tick() {
            n += 1;
        }
        assert_eq!(n + 1, 50);
        assert!((r.value() - 4096).abs() <= 1);
    }
}
