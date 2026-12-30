//! play.rs
//! State of one play: judging, scoring, bullet hits and the replay log. Mirrors public/js/player.js.
//!
//! Every time is in milliseconds on one monotonic clock, and song positions are passed in by the caller.

use super::autoplay::{Planner, Scale, Target};
use super::effects::{self, Click, Explosion, JudgeText, Mote, Rng};
use super::judge::*;
use super::pattern::{BulletPos, Note, Pattern, TextTrigger, Timing, lower_bound, upper_bound};
use super::sweep::{BulletSpan, CursorSweep, Point, first_hit};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MAX_PAUSES: u32 = 5; // must match MAX_PAUSES in URLATE-v3l-backend src/replay-check.ts
pub const NOTE_RADIUS_RATIO: f64 = 1.0 / 40.0;
pub const BULLET_RADIUS_RATIO: f64 = 1.0 / 80.0;
const BULLET_BEATS: f64 = 32.0;
const KEY_HISTORY: usize = 12;
/// Faster bullets are teleporting, in screen percent per second of song time, and hit nothing on the way.
const TELEPORT_SPEED: f64 = 1000.0;
const REPLAY_VERSION: u32 = 2;
const CURSOR_HZ: f64 = 30.0;
const CURSOR_SCALE: f64 = 10.0;

#[derive(Clone, Debug)]
pub struct Options {
    /// Offset of the audio, in ms.
    pub sync: f64,
    /// Offset of the picture, in ms.
    pub visual_sync: f64,
    pub sens: f64,
    pub rate: f64,
    pub auto: bool,
    pub combo_count: u32,
    pub song_ms: f64,
    pub width: f64,
    pub height: f64,
    pub best: i64,
    pub seed: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    Hit,
    HoldTick,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press<'a> {
    Button(&'a str, &'a str),
    /// 1: up, -1: down
    Wheel(i32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyJudge {
    Note(Judge),
    Bullet,
    Empty,
}

#[derive(Clone, Debug)]
pub struct KeyInput {
    pub judge: KeyJudge,
    pub key: String,
    pub time: f64,
}

#[derive(Clone, Debug)]
pub struct Hold {
    total: u32,
    next: u32,
    key: String,
    pub judge: Judge,
    pub motes: Vec<Mote>,
    pub pressed_at: f64,
    pub last_tick: Option<f64>,
    next_mote: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub perfect: u32,
    pub great: u32,
    pub good: u32,
    pub bad: u32,
    pub miss: u32,
    pub bullet: u32,
}

impl Counts {
    pub fn total(&self) -> u32 {
        self.perfect + self.great + self.good + self.bad + self.miss + self.bullet
    }

    /// Accuracy with one decimal, as shown on the result screen.
    pub fn accuracy(&self) -> String {
        if self.total() == 0 {
            return "0.0".to_string();
        }
        let earned = self.perfect as f64
            + self.great as f64 / 10.0 * 8.0
            + self.good as f64 / 10.0 * 4.0
            + self.bad as f64 / 10.0;
        to_fixed(earned / self.total() as f64 * 100.0, 1)
    }

    pub fn full_combo(&self) -> bool {
        self.bad == 0 && self.miss == 0 && self.bullet == 0
    }

    pub fn all_perfect(&self) -> bool {
        self.perfect != 0 && self.great == 0 && self.good == 0 && self.full_combo()
    }

    pub fn rank(&self) -> &'static str {
        let accuracy: f64 = self.accuracy().parse().unwrap_or(0.0);
        match accuracy {
            a if a >= 98.0 && self.full_combo() => "SS",
            a if a >= 95.0 => "S",
            a if a >= 90.0 => "A",
            a if a >= 80.0 => "B",
            a if a >= 70.0 => "C",
            _ => "F",
        }
    }

    /// 7: all perfect, 3: full combo, 1: clear, 0: failed
    pub fn medal(&self) -> u8 {
        if self.rank() == "F" {
            0
        } else if self.all_perfect() {
            7
        } else if self.full_combo() {
            3
        } else {
            1
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finale {
    AllPerfect,
    FullCombo,
}

struct LogRow {
    seek: f64,
    wall: f64,
    kind: &'static str,
    index: i64,
    x: f64,
    y: f64,
    judge: &'static str,
    key: String,
}

pub struct Play {
    source: Pattern,
    pub pattern: Pattern,
    pub timing: Timing,
    pub options: Options,
    pub cursor: Point,
    pub score: i64,
    pub combo: u32,
    pub max_combo: u32,
    pub counts: Counts,
    /// 1: all perfect is still possible, 0: full combo is, -1: neither
    pub medal: i32,
    pub finished: bool,
    pub pauses: u32,
    pub started: Option<f64>,

    pub destroyed_notes: HashSet<usize>,
    pub missed_notes: HashSet<usize>,
    pub grabbed: HashSet<usize>,
    released: HashSet<usize>,
    pub holds: BTreeMap<usize, Hold>,
    pub destroyed_bullets: HashSet<usize>,
    exploding: HashSet<usize>,
    created_bullets: HashSet<usize>,
    trigger_index: usize,
    note_max_duration: f64,
    pub end_beat: Option<f64>,

    pub explosions: Vec<Explosion>,
    pub clicks: Vec<Click>,
    pub judges: Vec<JudgeText>,
    pub key_inputs: Vec<KeyInput>,
    pub key_input_time: f64,
    pub combo_alert: Option<(u32, f64)>,
    pub overlay_at: Option<f64>,
    pub finale: Option<(Finale, f64)>,
    pub last_note_at: Option<f64>,
    pub new_record_at: Option<f64>,
    pub miss_points: Vec<f64>,
    pub clicked: Option<String>,
    pub clicked_at: f64,
    pub sounds: Vec<Sound>,

    key_presses: HashMap<String, usize>,
    pressing: HashMap<String, String>,
    sweep: CursorSweep,
    log: Vec<LogRow>,
    cursor_track: Vec<[i64; 4]>,
    next_sample: f64,
    planner: Option<Planner>,
    auto_holds: Vec<usize>,
    rng: Rng,
}

fn scale_of(options: &Options) -> Scale {
    Scale {
        sx: options.width / 200.0,
        sy: options.height / 200.0,
        bullet_radius: options.width * BULLET_RADIUS_RATIO,
        note_radius: options.width * NOTE_RADIUS_RATIO,
    }
}

impl Play {
    pub fn new(pattern: Pattern, options: Options) -> Play {
        let longest = pattern.notes.iter().map(|n| n.duration).fold(0.0, f64::max);
        Play {
            timing: Timing::new(&pattern),
            end_beat: pattern.end_beat(),
            planner: options.auto.then(|| Planner::new(scale_of(&options), options.rate)),
            rng: Rng::new(options.seed),
            source: pattern.clone(),
            pattern,
            cursor: Point { x: 0.0, y: 0.0 },
            score: 0,
            combo: 0,
            max_combo: 0,
            counts: Counts::default(),
            medal: 1,
            finished: false,
            pauses: 0,
            started: None,
            destroyed_notes: HashSet::new(),
            missed_notes: HashSet::new(),
            grabbed: HashSet::new(),
            released: HashSet::new(),
            holds: BTreeMap::new(),
            destroyed_bullets: HashSet::new(),
            exploding: HashSet::new(),
            created_bullets: HashSet::new(),
            trigger_index: 0,
            note_max_duration: longest + 4.0,
            explosions: vec![],
            clicks: vec![],
            judges: vec![],
            key_inputs: vec![],
            key_input_time: 0.0,
            combo_alert: None,
            overlay_at: None,
            finale: None,
            last_note_at: None,
            new_record_at: None,
            miss_points: vec![],
            clicked: None,
            clicked_at: f64::NEG_INFINITY,
            sounds: vec![],
            key_presses: HashMap::new(),
            pressing: HashMap::new(),
            sweep: CursorSweep::default(),
            log: vec![],
            cursor_track: vec![],
            next_sample: 0.0,
            auto_holds: vec![],
            options,
        }
    }

    /// A fresh play of the same chart that keeps the cursor where it is.
    pub fn restarted(&self) -> Play {
        let mut play = Play::new(self.source.clone(), self.options.clone());
        play.cursor = self.cursor;
        play
    }

    pub fn resize(&mut self, width: f64, height: f64) {
        self.options.width = width;
        self.options.height = height;
        let scale = scale_of(&self.options);
        if let Some(planner) = &mut self.planner {
            planner.set_scale(scale);
        }
    }

    pub fn beats(&self, song_ms: f64) -> f64 {
        to_precision_10(
            self.timing
                .beat_at(song_ms - (self.pattern.info.offset + self.options.sync)),
        )
    }

    pub fn visual_beats(&self, song_ms: f64) -> f64 {
        self.beats(song_ms + self.options.visual_sync)
    }

    pub fn frames_from(&self, target: f64, beats: f64) -> f64 {
        ms_to_frames((self.timing.ms_at(beats) - self.timing.ms_at(target)) / self.options.rate)
    }

    pub fn progress(&self, song_ms: f64) -> f64 {
        match self.end_beat {
            Some(end) => (self.visual_beats(song_ms) / end).min(1.0),
            None => (song_ms + self.options.visual_sync) / self.options.song_ms,
        }
    }

    pub fn pause_limited(&self) -> bool {
        !self.options.auto
    }

    pub fn resume_blocked(&self) -> bool {
        self.pause_limited() && self.pauses > MAX_PAUSES
    }

    /* ---- Song events -------------------------------------------------------- */

    pub fn start(&mut self, now: f64) {
        if self.started.is_none() {
            self.started = Some(now);
            self.cursor_track.clear();
            self.next_sample = 0.0;
        }
    }

    pub fn pause(&mut self, now: f64, song_ms: f64) {
        self.pauses += 1;
        self.log(now, song_ms, "pause", None, "", "", self.cursor);
        self.sweep.reset();
    }

    pub fn resume(&mut self, now: f64, song_ms: f64) {
        if self.started.is_some() {
            self.log(now, song_ms, "resume", None, "", "", self.cursor);
        }
        self.sweep.reset();
    }

    /* ---- Input -------------------------------------------------------------- */

    pub fn place_cursor(&mut self, t: f64, x: f64, y: f64) {
        self.cursor = Point {
            x: x.clamp(-100.0, 100.0),
            y: y.clamp(-100.0, 100.0),
        };
        self.sweep.moved(t, self.cursor.x, self.cursor.y);
    }

    /// Moves the cursor by a distance in pixels.
    pub fn move_cursor(&mut self, t: f64, dx: f64, dy: f64) {
        let Options {
            sens, width, height, ..
        } = self.options;
        self.place_cursor(
            t,
            self.cursor.x + dx / width * 200.0 * sens,
            self.cursor.y + dy / height * 200.0 * sens,
        );
    }

    /// A press while the song plays.
    pub fn press(&mut self, t: f64, song_ms: f64, press: Press) {
        if self.options.auto {
            return;
        }
        let (key, label, wheel) = match press {
            Press::Button(key, label) => {
                if self.clicked.as_deref() == Some(key) {
                    return;
                }
                self.clicked = Some(key.to_string());
                self.pressing.insert(key.to_string(), label.to_string());
                (key.to_string(), label.to_string(), None)
            }
            Press::Wheel(direction) => (
                String::new(),
                (if direction == 1 { "↑" } else { "↓" }).to_string(),
                Some(direction),
            ),
        };
        self.clicked_at = t;
        let beats = self.beats(song_ms);
        self.sweep_bullets(t, song_ms);
        if let Some(i) = self.note_under_cursor(beats, wheel.is_some()) {
            if wheel.is_some_and(|direction| direction != self.pattern.notes[i].direction) {
                return;
            }
            self.hit_note(t, song_ms, i, &key, &label, beats);
            return;
        }
        self.key_input(t, KeyJudge::Empty, &label);
        self.log(t, song_ms, "empty", None, "", &label, self.cursor);
        self.clicks.push(Click::empty(t, self.cursor.x, self.cursor.y));
    }

    /// Button feedback while the song is stopped.
    pub fn press_idle(&mut self, t: f64) {
        self.clicked_at = t;
        self.clicks.push(Click::empty(t, self.cursor.x, self.cursor.y));
    }

    pub fn release(&mut self, t: f64, song_ms: f64, playing: bool, key: &str, label: &str) {
        let beats = self.beats(song_ms);
        if playing {
            if !self.options.auto {
                self.sweep_bullets(t, song_ms);
            }
            let label = self.pressing.get(key).cloned().unwrap_or_else(|| label.to_string());
            self.log(t, song_ms, "up", None, "", &label, self.cursor);
        }
        self.clicked = None;
        self.clicked_at = t;
        self.pressing.remove(key);
        let Some(i) = self.key_presses.remove(key) else { return };
        if !self.grabbed.contains(&i) || self.released.contains(&i) {
            return;
        }
        let note = &self.pattern.notes[i];
        let judge = judge_release_timing(self.frames_from(note.beat + note.duration, beats));
        self.release_hold(t, song_ms, i, judge, beats);
    }

    pub fn release_all(&mut self, t: f64, song_ms: f64, playing: bool) {
        let keys: Vec<String> = self.pressing.keys().chain(self.key_presses.keys()).cloned().collect();
        for key in keys {
            if self.pressing.contains_key(&key) || self.key_presses.contains_key(&key) {
                self.release(t, song_ms, playing, &key, &key);
            }
        }
    }

    fn on_note(&self, x: f64, y: f64) -> bool {
        let dx = (self.cursor.x - x) * self.options.width / 200.0;
        let dy = (self.cursor.y - y) * self.options.height / 200.0;
        let radius = self.options.width * NOTE_RADIUS_RATIO;
        dx * dx + dy * dy <= radius * radius
    }

    fn note_under_cursor(&self, beats: f64, wheel: bool) -> Option<usize> {
        let notes = &self.pattern.notes;
        let end = upper_bound(notes, beats + 2.5 / self.pattern.info.speed);
        (lower_bound(notes, beats - self.note_max_duration)..end).find(|&i| {
            let note = &notes[i];
            !self.destroyed_notes.contains(&i)
                && (note.kind == 1) == wheel
                && self.frames_from(note.beat, beats).abs() <= PRESS_WINDOW_FRAMES
                && self.on_note(note.x, note.y)
        })
    }

    /* ---- Frame -------------------------------------------------------------- */

    /// Advances the play to a frame. `playing` is false while the song is stopped.
    pub fn frame(&mut self, now: f64, song_ms: f64, playing: bool) {
        let beats = self.visual_beats(song_ms);
        if playing {
            self.auto_step(now, song_ms, beats);
            self.sample_cursor(now, song_ms);
            self.sweep_bullets(now, song_ms);
        } else {
            self.sweep.reset();
        }
        self.run_triggers(beats);
        self.miss_notes(now, song_ms, beats);
        self.update_holds(now, song_ms, beats);
        self.update_bullets(now, beats);

        self.explosions.retain(|p| now - p.created < effects::EXPLODE_LIFETIME);
        self.clicks.retain(|p| now - p.created < p.life);
        self.judges.retain(|p| now - p.created < effects::JUDGE_LIFETIME);
        for hold in self.holds.values_mut() {
            hold.motes.retain(|m| now - m.created < effects::MOTE_LIFETIME);
            if now >= hold.next_mote {
                hold.next_mote = now + effects::MOTE_INTERVAL;
                let angle = self.rng.range(0.0, std::f64::consts::TAU);
                hold.motes.push(Mote { created: now, angle });
            }
        }
    }

    /// Notes in reach of the screen at this beat, first to last.
    pub fn visible_notes(&self, beats: f64) -> std::ops::Range<usize> {
        let notes = &self.pattern.notes;
        let start = lower_bound(notes, beats - self.note_max_duration);
        start..upper_bound(notes, beats + 5.0 / self.pattern.info.speed).max(start)
    }

    pub fn visible_bullets(&self, beats: f64) -> impl Iterator<Item = BulletPos> + '_ {
        let bullets = &self.pattern.bullets;
        (lower_bound(bullets, beats - BULLET_BEATS)..upper_bound(bullets, beats))
            .filter(|i| !self.destroyed_bullets.contains(i))
            .map(move |i| bullets[i].at(beats, &self.timing))
    }

    pub fn texts(&self, beats: f64) -> impl Iterator<Item = &TextTrigger> {
        let triggers = &self.pattern.triggers;
        triggers[lower_bound(triggers, beats - BULLET_BEATS)
            ..upper_bound(triggers, beats).max(lower_bound(triggers, beats - BULLET_BEATS))]
            .iter()
            .filter(move |t| t.beat <= beats && beats <= t.beat + t.duration)
            .filter_map(|t| t.text.as_ref())
    }

    fn run_triggers(&mut self, beats: f64) {
        while let Some(trigger) = self.pattern.triggers.get(self.trigger_index)
            && trigger.beat <= beats
        {
            let (kind, num, beat) = (trigger.kind, trigger.num, trigger.beat);
            match kind {
                0 if num >= 0 => {
                    if self.destroyed_bullets.insert(num as usize) {
                        self.exploding.insert(num as usize);
                    }
                }
                1 => self.destroy_all(beat),
                6 => self.finished = true,
                _ => {}
            }
            self.trigger_index += 1;
        }
    }

    fn destroy_all(&mut self, beat: f64) {
        for i in 0..upper_bound(&self.pattern.bullets, beat) {
            if self.destroyed_bullets.insert(i) {
                self.exploding.insert(i);
            }
        }
    }

    fn miss_notes(&mut self, now: f64, song_ms: f64, beats: f64) {
        for i in self.visible_notes(beats).rev() {
            let Note { beat, kind, x, y, .. } = self.pattern.notes[i];
            if self.destroyed_notes.contains(&i) || self.frames_from(beat, beats) <= PRESS_WINDOW_FRAMES {
                continue;
            }
            self.missed_notes.insert(i);
            self.destroyed_notes.insert(i);
            self.add_score(now, Judge::Miss, 1.0, false);
            self.check_last_note(now, i);
            self.judges.push(JudgeText {
                x,
                y,
                judge: Judge::Miss,
                late: None,
                created: now,
            });
            self.counts.miss += if kind == 2 { 2 } else { 1 };
            self.overlay_at = Some(now);
            self.miss_points.push(song_ms + self.options.visual_sync);
            self.log(now, song_ms, "miss", Some(i), "Miss", "", self.cursor);
            self.key_input(now, KeyJudge::Note(Judge::Miss), "-");
        }
    }

    fn update_holds(&mut self, now: f64, song_ms: f64, beats: f64) {
        for i in self.holds.keys().copied().collect::<Vec<_>>() {
            let note = &self.pattern.notes[i];
            if self.frames_from(note.beat + note.duration, beats) > RELEASE_LATE_FRAMES {
                self.release_hold(now, song_ms, i, Judge::Bad, beats);
            } else {
                self.advance_hold(now, i, beats);
            }
        }
    }

    fn update_bullets(&mut self, now: f64, beats: f64) {
        let bullets = &self.pattern.bullets;
        for i in lower_bound(bullets, beats - BULLET_BEATS)..upper_bound(bullets, beats) {
            let exploding = self.exploding.contains(&i);
            if !exploding && (self.destroyed_bullets.contains(&i) || !self.created_bullets.insert(i)) {
                continue;
            }
            let pos = bullets[i].at(beats, &self.timing);
            effects::explosions(&mut self.explosions, &mut self.rng, now, pos.x, pos.y);
        }
        self.exploding.clear();
    }

    /* ---- Bullet hits -------------------------------------------------------- */

    /// Beat at which each trigger that has not run yet removes a bullet, or all of them.
    fn pending_removals(&self, beats: f64) -> Vec<(Option<usize>, f64)> {
        self.pattern.triggers[self.trigger_index..]
            .iter()
            .take_while(|t| t.beat <= beats)
            .filter(|t| t.kind <= 1)
            .map(|t| ((t.kind == 0).then_some(t.num as usize), t.beat))
            .collect()
    }

    /// Judges the bullets the cursor touched since the last call.
    fn sweep_bullets(&mut self, now: f64, song_ms: f64) {
        let Some((from_ms, points)) = self.sweep.advance(now, song_ms, self.cursor) else {
            return;
        };
        let from_beats = self.visual_beats(from_ms);
        let to_beats = self.visual_beats(song_ms);
        let span = to_beats - from_beats;
        let mut cuts = vec![from_beats];
        cuts.extend(self.timing.speed_changes(from_beats, to_beats));
        cuts.push(to_beats);
        let removals = self.pending_removals(to_beats);
        let radius = 200.0 * BULLET_RADIUS_RATIO;
        let aspect = self.options.height / self.options.width;
        let bounds = |f: fn(&super::sweep::Corner) -> f64, pad: f64| {
            let (min, max) = points
                .iter()
                .map(f)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), v| {
                    (min.min(v), max.max(v))
                });
            (min - pad, max + pad)
        };
        let (min_x, max_x) = bounds(|p| p.x, radius);
        let (min_y, max_y) = bounds(|p| p.y, radius / aspect);

        let mut hits = Vec::new();
        let bullets = &self.pattern.bullets;
        for i in lower_bound(bullets, to_beats - BULLET_BEATS)..upper_bound(bullets, to_beats) {
            if self.destroyed_bullets.contains(&i) {
                continue;
            }
            let bullet = &bullets[i];
            let removed = removals
                .iter()
                .filter(|(num, beat)| num.map_or(bullet.beat <= *beat, |num| num == i))
                .map(|r| r.1)
                .fold(f64::INFINITY, f64::min);

            for cut in cuts.windows(2) {
                let start = cut[0].max(bullet.beat);
                let end = cut[1].min(removed);
                if span > 0.0 && start > end {
                    continue;
                }
                let from = bullet.at(start, &self.timing);
                let to = bullet.at(end, &self.timing);
                if from.x.max(to.x) < min_x || from.x.min(to.x) > max_x {
                    continue;
                }
                if from.y.max(to.y) < min_y || from.y.min(to.y) > max_y {
                    continue;
                }
                let (u0, u1) = if span > 0.0 {
                    ((start - from_beats) / span, (end - from_beats) / span)
                } else {
                    (0.0, 1.0)
                };
                let seconds = ((song_ms - from_ms) * (u1 - u0)).abs() / 1000.0;
                if (to.x - from.x).hypot(to.y - from.y) > TELEPORT_SPEED * seconds {
                    continue;
                }
                let path = BulletSpan {
                    u0,
                    u1,
                    from: Point { x: from.x, y: from.y },
                    to: Point { x: to.x, y: to.y },
                };
                if let Some(hit) = first_hit(&points, &path, radius, aspect) {
                    hits.push((i, hit));
                    break;
                }
            }
        }
        hits.sort_by(|a, b| a.1.u.total_cmp(&b.1.u));
        for (i, hit) in hits {
            let at = from_ms + (song_ms - from_ms) * hit.u;
            self.counts.bullet += 1;
            self.miss_points.push(at + self.options.visual_sync);
            self.combo = 0;
            self.medal = -1;
            effects::explosions(&mut self.explosions, &mut self.rng, now, hit.bullet.x, hit.bullet.y);
            self.destroyed_bullets.insert(i);
            self.overlay_at = Some(now);
            self.log(now, at, "bullet", Some(i), "", "", hit.cursor);
            self.key_input(now, KeyJudge::Bullet, "-");
        }
    }

    /* ---- Notes and score ---------------------------------------------------- */

    fn hit_note(&mut self, now: f64, song_ms: f64, i: usize, key: &str, label: &str, beats: f64) {
        let Note {
            beat,
            kind,
            direction,
            x,
            y,
            ..
        } = self.pattern.notes[i];
        let frames = self.frames_from(beat, beats);
        let judge = if kind == 1 {
            judge_wheel_timing(frames)
        } else {
            judge_timing(frames)
        };
        let late = beats >= beat;
        self.count(now, judge);
        if kind == 2 {
            self.grabbed.insert(i);
            self.key_presses.insert(key.to_string(), i);
            self.press_hold(now, judge, i, beats, label);
        } else {
            self.destroyed_notes.insert(i);
            self.pattern.notes[i].beat = beats;
            self.add_score(now, judge, 1.0, false);
            self.check_last_note(now, i);
        }
        self.clicks
            .push(Click::hit(&mut self.rng, now, x, y, kind, judge, direction));
        self.judges.push(JudgeText {
            x,
            y,
            judge,
            late: Some(late),
            created: now,
        });
        self.log(now, song_ms, "press", Some(i), judge.name(), label, self.cursor);
        self.key_input(now, KeyJudge::Note(judge), label);
    }

    fn count(&mut self, now: f64, judge: Judge) {
        match judge {
            Judge::Perfect => self.counts.perfect += 1,
            Judge::Great => self.counts.great += 1,
            Judge::Good => self.counts.good += 1,
            Judge::Bad => self.counts.bad += 1,
            Judge::Miss => {
                self.counts.miss += 1;
                self.overlay_at = Some(now);
            }
        }
    }

    fn add_score(&mut self, now: f64, judge: Judge, weight: f64, silent: bool) {
        if judge == Judge::Miss {
            self.medal = -1;
            self.combo = 0;
            return;
        }
        if !silent {
            self.sounds.push(Sound::Hit);
        }
        self.combo += 1;
        self.max_combo = self.max_combo.max(self.combo);
        let basic = 100_000_000.0 / self.pattern.notes.len() as f64 * weight;
        let combo = self.combo as f64;
        let factor = rate_factor(self.options.rate);
        let earned = match judge {
            Judge::Perfect => basic + combo * 5.0,
            Judge::Great => basic * 0.8 + combo * 5.0,
            Judge::Good => basic * 0.4 + combo * 3.0,
            _ => basic * 0.1,
        };
        self.score += js_round(earned * factor) as i64;
        if judge != Judge::Perfect {
            self.medal = self.medal.min(0);
        }
        if judge == Judge::Bad {
            self.combo = 0;
            self.medal = -1;
        }
        if self.combo != 0 && self.options.combo_count != 0 && self.combo.is_multiple_of(self.options.combo_count) {
            self.combo_alert = Some((self.combo, now));
        }
    }

    fn check_last_note(&mut self, now: f64, i: usize) {
        if i + 1 != self.pattern.notes.len() {
            return;
        }
        if !self.options.auto && self.options.best < self.score {
            self.new_record_at = Some(now);
        }
        if let Some(beat) = self.pattern.bullets.last().map(|b| b.beat) {
            self.destroy_all(beat);
        }
        self.last_note_at = Some(now);
        self.finale = if self.counts.all_perfect() {
            Some((Finale::AllPerfect, now))
        } else if self.counts.full_combo() {
            Some((Finale::FullCombo, now))
        } else {
            None
        };
    }

    fn press_hold(&mut self, now: f64, judge: Judge, i: usize, beats: f64, label: &str) {
        let note = &self.pattern.notes[i];
        let total = hold_tick_count(note.duration);
        let mut next = 1;
        while next < total - 1 && note.beat + next as f64 <= beats {
            next += 1;
        }
        self.holds.insert(
            i,
            Hold {
                total,
                next,
                key: label.to_string(),
                judge,
                motes: vec![],
                pressed_at: now,
                last_tick: None,
                next_mote: 0.0,
            },
        );
        self.destroyed_notes.insert(i);
        self.add_score(now, judge, 2.0 / total as f64, false);
    }

    fn advance_hold(&mut self, now: f64, i: usize, beats: f64) {
        let Note { beat, x, y, .. } = self.pattern.notes[i];
        let Some(hold) = self.holds.get_mut(&i) else { return };
        let (total, from, judge) = (hold.total, hold.next, hold.judge);
        while hold.next < total - 1 && beat + hold.next as f64 <= beats {
            hold.next += 1;
        }
        let ticks = hold.next - from;
        if ticks == 0 {
            return;
        }
        hold.last_tick = Some(now);
        for _ in 0..ticks {
            self.add_score(now, Judge::Perfect, 2.0 / total as f64, true);
        }
        self.sounds.push(Sound::HoldTick);
        self.clicks.push(Click::hold_tick(now, x, y, judge));
    }

    fn release_hold(&mut self, now: f64, song_ms: f64, i: usize, judge: Judge, beats: f64) {
        self.advance_hold(now, i, beats);
        let Some(hold) = self.holds.remove(&i) else { return };
        self.grabbed.remove(&i);
        self.released.insert(i);
        let Note {
            beat, duration, x, y, ..
        } = self.pattern.notes[i];
        self.count(now, judge);
        if judge == Judge::Miss {
            self.miss_points.push(song_ms);
        } else {
            self.clicks.push(Click::hold_release(&mut self.rng, now, x, y, judge));
        }
        let late = beats >= beat + duration;
        self.pattern.notes[i].beat = beats - duration;
        self.add_score(now, judge, 2.0 / hold.total as f64, false);
        self.judges.push(JudgeText {
            x,
            y,
            judge,
            late: Some(late),
            created: now,
        });
        self.log(now, song_ms, "release", Some(i), judge.name(), &hold.key, self.cursor);
        self.key_input(now, KeyJudge::Note(judge), &hold.key);
        self.check_last_note(now, i);
    }

    fn key_input(&mut self, now: f64, judge: KeyJudge, key: &str) {
        self.key_inputs.push(KeyInput {
            judge,
            key: key.to_string(),
            time: now,
        });
        if self.key_inputs.len() > KEY_HISTORY {
            self.key_inputs.drain(..self.key_inputs.len() - KEY_HISTORY);
        }
        self.key_input_time = now;
    }

    /* ---- Auto play ---------------------------------------------------------- */

    fn auto_target(&self, beats: f64) -> Option<Target> {
        let notes = &self.pattern.notes;
        (lower_bound(notes, beats - self.note_max_duration)..notes.len())
            .find(|i| !self.destroyed_notes.contains(i))
            .map(|index| {
                let Note { beat, x, y, .. } = notes[index];
                Target {
                    index,
                    beat,
                    at: Point { x, y },
                }
            })
    }

    fn auto_step(&mut self, now: f64, song_ms: f64, visual_beats: f64) {
        let Some(mut planner) = self.planner.take() else { return };
        let beats = self.beats(song_ms);
        for i in std::mem::take(&mut self.auto_holds) {
            let note = &self.pattern.notes[i];
            if self.is_due(note.beat + note.duration, beats) {
                self.release(now, song_ms, true, &format!("auto{i}"), "•");
            } else {
                self.auto_holds.push(i);
            }
        }

        let mut target = self.auto_target(visual_beats);
        let due = target.is_some_and(|t| self.is_due(t.beat, beats));
        let bullets = &self.pattern.bullets;
        let position = planner.step(visual_beats, &self.timing, self.cursor, target, due, &|beats| {
            (lower_bound(bullets, beats - BULLET_BEATS)..upper_bound(bullets, beats))
                .filter(|i| !self.destroyed_bullets.contains(i))
                .map(|i| bullets[i].at(beats, &self.timing))
                .collect()
        });
        self.cursor = position;

        while let Some(t) = target
            && self.is_due(t.beat, beats)
            && planner.in_note(position, t.at)
        {
            planner.hit();
            let Note { kind, direction, .. } = self.pattern.notes[t.index];
            self.clicked_at = now;
            let label = match (kind, direction) {
                (1, 1) => "↑",
                (1, _) => "↓",
                _ => "•",
            };
            if kind == 2 {
                self.auto_holds.push(t.index);
                self.clicked = Some("auto".to_string());
            }
            self.hit_note(now, song_ms, t.index, &format!("auto{}", t.index), label, beats);
            target = self.auto_target(visual_beats);
        }
        self.planner = Some(planner);
    }

    fn is_due(&self, beat: f64, beats: f64) -> bool {
        self.frames_from(beat, beats) >= -0.5
    }

    /* ---- Replay log --------------------------------------------------------- */

    fn log(
        &mut self,
        now: f64,
        seek: f64,
        kind: &'static str,
        index: Option<usize>,
        judge: &'static str,
        key: &str,
        cursor: Point,
    ) {
        self.log.push(LogRow {
            seek,
            wall: now - self.started.unwrap_or(now),
            kind,
            index: index.map_or(-1, |i| i as i64),
            x: cursor.x,
            y: cursor.y,
            judge,
            key: key.to_string(),
        });
    }

    fn sample_cursor(&mut self, now: f64, song_ms: f64) {
        let Some(started) = self.started else { return };
        let wall = now - started;
        if wall < self.next_sample {
            return;
        }
        let interval = 1000.0 / CURSOR_HZ;
        self.next_sample = ((wall / interval).floor() + 1.0) * interval;
        self.cursor_track.push(
            [
                wall,
                song_ms,
                self.cursor.x * CURSOR_SCALE,
                self.cursor.y * CURSOR_SCALE,
            ]
            .map(|v| js_round(v) as i64),
        );
    }

    /// Replay log in the format URLATE-v3l-backend judges, see src/replay-judge.ts.
    pub fn replay_log(&self) -> Value {
        let events: Vec<Value> = self
            .log
            .iter()
            .map(|r| {
                json!([
                    round_to(r.seek, 2),
                    round_to(r.wall, 1),
                    r.kind,
                    r.index,
                    round_to(r.x, 2),
                    round_to(r.y, 2),
                    r.judge,
                    r.key
                ])
            })
            .collect();
        let mut previous = [0; 4];
        let mut track = Vec::with_capacity(self.cursor_track.len() * 4);
        for sample in &self.cursor_track {
            track.extend(sample.iter().zip(previous).map(|(v, p)| v - p));
            previous = *sample;
        }
        json!({
            "v": REPLAY_VERSION,
            "client": concat!("native-", env!("CARGO_PKG_VERSION")),
            "settings": {
                "soundOffset": self.options.sync,
                "displayOffset": self.options.visual_sync,
                "sens": self.options.sens,
                "canvasWidth": self.options.width,
                "canvasHeight": self.options.height,
                "songMs": js_round(self.options.song_ms),
            },
            "events": events,
            "cursor": { "hz": CURSOR_HZ, "scale": CURSOR_SCALE, "data": track },
        })
    }
}
