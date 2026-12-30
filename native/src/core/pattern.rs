//! pattern.rs
//! Chart data and beat/time/speed curves. Mirrors public/modules/pattern.js.

use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct Info {
    pub track: String,
    pub producer: String,
    pub author: String,
    pub comment: String,
    pub bpm: f64,
    pub speed: f64,
    pub offset: f64,
}

/// kind: 0 tap, 1 wheel, 2 hold
#[derive(Clone, Debug)]
pub struct Note {
    pub beat: f64,
    pub kind: u8,
    pub direction: i32,
    pub duration: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug)]
pub struct Bullet {
    pub beat: f64,
    pub left: bool,
    pub location: f64,
    pub angle: f64,
    pub speed: f64,
}

/// kind: 0 remove one bullet, 1 remove all, 2 bpm, 3 opacity, 4 speed, 5 text, 6 end
#[derive(Clone, Debug)]
pub struct Trigger {
    pub beat: f64,
    pub kind: u8,
    pub num: i64,
    pub amount: f64,
    pub duration: f64,
    pub text: Option<TextTrigger>,
}

#[derive(Clone, Debug)]
pub struct TextTrigger {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub align: String,
    pub valign: String,
    pub size: String,
    pub weight: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Pattern {
    pub info: Info,
    pub notes: Vec<Note>,
    pub bullets: Vec<Bullet>,
    pub triggers: Vec<Trigger>,
}

fn num(v: &Value, fallback: f64) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(fallback),
        Value::String(s) => s.trim().parse().unwrap_or(fallback),
        Value::Bool(b) => *b as u8 as f64,
        _ => fallback,
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn list<'a>(root: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    root[key]
        .as_array()
        .ok_or_else(|| format!("Invalid pattern: {key} is missing"))
}

impl Pattern {
    pub fn parse(data: &str) -> Result<Pattern, String> {
        let root: Value = serde_json::from_str(data).map_err(|e| format!("Invalid pattern: {e}"))?;
        let info = &root["information"];
        let version = if info["version"].is_null() {
            "1.0".to_string()
        } else {
            text(&info["version"])
        };
        let mut parts = version.split('.');
        let major: i32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(1);
        let minor: i32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        if major != 1 {
            return Err(format!("Unsupported pattern version: {version}"));
        }

        let notes = list(&root, "patterns")?
            .iter()
            .map(|n| Note {
                beat: num(&n["beat"], 0.0),
                kind: num(&n["value"], 0.0) as u8,
                direction: if num(&n["direction"], 1.0) < 0.0 { -1 } else { 1 },
                duration: num(&n["duration"], 0.0),
                x: num(&n["x"], 0.0),
                y: num(&n["y"], 0.0),
            })
            .collect();
        let bullets = list(&root, "bullets")?
            .iter()
            .map(|b| Bullet {
                beat: num(&b["beat"], 0.0),
                left: b["direction"].as_str() == Some("L"),
                location: num(&b["location"], 0.0),
                angle: num(&b["angle"], 0.0),
                speed: num(&b["speed"], 1.0),
            })
            .collect();
        let triggers = list(&root, "triggers")?
            .iter()
            .map(|t| {
                let kind = num(&t["value"], 0.0) as u8;
                let amount = match kind {
                    2 => num(&t["bpm"], 0.0),
                    3 => num(&t["opacity"], 1.0),
                    4 => num(&t["speed"], 1.0),
                    _ => 0.0,
                };
                let gradual = (2..=4).contains(&kind);
                let duration = num(&t["duration"], 0.0);
                Trigger {
                    beat: num(&t["beat"], 0.0),
                    kind,
                    num: num(&t["num"], -1.0) as i64,
                    amount,
                    duration: if !gradual {
                        duration
                    } else if minor >= 1 {
                        duration.max(0.0)
                    } else {
                        0.0
                    },
                    text: (kind == 5).then(|| TextTrigger {
                        text: text(&t["text"]),
                        x: num(&t["x"], 0.0),
                        y: num(&t["y"], 0.0),
                        align: text(&t["align"]),
                        valign: text(&t["valign"]),
                        size: text(&t["size"]),
                        weight: num(&t["weight"], 400.0),
                    }),
                }
            })
            .collect();

        Ok(Pattern {
            info: Info {
                track: text(&info["track"]),
                producer: text(&info["producer"]),
                author: text(&info["author"]),
                comment: text(&info["comment"]),
                bpm: num(&info["bpm"], 120.0),
                speed: num(&info["speed"], 1.0),
                offset: num(&info["offset"], 0.0),
            },
            notes,
            bullets,
            triggers,
        })
    }

    pub fn end_beat(&self) -> Option<f64> {
        self.triggers.iter().find(|t| t.kind == 6).map(|t| t.beat)
    }
}

pub trait Beat {
    fn beat(&self) -> f64;
}

impl Beat for Note {
    fn beat(&self) -> f64 {
        self.beat
    }
}
impl Beat for Bullet {
    fn beat(&self) -> f64 {
        self.beat
    }
}
impl Beat for Trigger {
    fn beat(&self) -> f64 {
        self.beat
    }
}

/// First index whose beat is at or after `value`.
pub fn lower_bound<T: Beat>(items: &[T], value: f64) -> usize {
    let value = value.max(0.0);
    let (mut low, mut high) = (0, items.len());
    while low < high {
        let mid = (low + high) / 2;
        if value <= items[mid].beat() {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    low
}

/// First index whose beat is after `value`.
pub fn upper_bound<T: Beat>(items: &[T], value: f64) -> usize {
    let (mut low, mut high) = (0, items.len());
    while low < high {
        let mid = (low + high) / 2;
        if value >= items[mid].beat() {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low
}

/* ---- Timing ------------------------------------------------------------- */

#[derive(Clone, Debug)]
struct Segment {
    beat: f64,
    from: f64,
    to: f64,
    duration: f64,
    ms: f64,
    area: f64,
}

impl Segment {
    fn value(&self, beat: f64) -> f64 {
        if self.duration <= 0.0 || beat >= self.beat + self.duration {
            return self.to;
        }
        self.from + (self.to - self.from) * (beat - self.beat) / self.duration
    }

    fn area_to(&self, beat: f64) -> f64 {
        let span = beat - self.beat;
        if self.duration <= 0.0 {
            return span * self.to;
        }
        if span <= self.duration {
            return span * (self.from + self.value(beat)) / 2.0;
        }
        self.duration * (self.from + self.to) / 2.0 + (span - self.duration) * self.to
    }

    fn ms_to(&self, beat: f64) -> f64 {
        let span = beat - self.beat;
        if self.duration <= 0.0 {
            return span * 60000.0 / self.to;
        }
        let ramp_span = span.min(self.duration);
        let slope = (self.to - self.from) / self.duration;
        let ramp_ms = if slope == 0.0 {
            ramp_span * 60000.0 / self.from
        } else {
            60000.0 / slope * (self.value(self.beat + ramp_span) / self.from).ln()
        };
        ramp_ms + (span - self.duration).max(0.0) * 60000.0 / self.to
    }

    fn beat_at(&self, ms: f64) -> f64 {
        let elapsed = ms - self.ms;
        if self.duration > 0.0 {
            let ramp_ms = self.ms_to(self.beat + self.duration);
            if elapsed < ramp_ms {
                let slope = (self.to - self.from) / self.duration;
                if slope == 0.0 {
                    return self.beat + elapsed * self.from / 60000.0;
                }
                return self.beat + self.from * (elapsed * slope / 60000.0).exp_m1() / slope;
            }
            return self.beat + self.duration + (elapsed - ramp_ms) * self.to / 60000.0;
        }
        self.beat + elapsed * self.to / 60000.0
    }
}

fn last_at_or_before(segments: &[Segment], value: f64, key: impl Fn(&Segment) -> f64) -> Option<usize> {
    segments.partition_point(|s| key(s) <= value).checked_sub(1)
}

fn build_curve(triggers: &[Trigger], kind: u8, base: f64) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for t in triggers.iter().filter(|t| t.kind == kind) {
        segments.push(Segment {
            beat: t.beat,
            from: segments.last().map_or(base, |p| p.value(t.beat)),
            to: t.amount,
            duration: t.duration.max(0.0),
            ms: 0.0,
            area: 0.0,
        });
    }
    segments
}

#[derive(Clone, Debug)]
pub struct Timing {
    base_bpm: f64,
    base_speed: f64,
    bpms: Vec<Segment>,
    opacities: Vec<Segment>,
    speeds: Vec<Segment>,
}

impl Timing {
    pub fn new(pattern: &Pattern) -> Timing {
        let base_bpm = pattern.info.bpm;
        let base_speed = pattern.info.speed;
        let mut bpms = build_curve(&pattern.triggers, 2, base_bpm);
        let mut speeds = build_curve(&pattern.triggers, 4, base_speed);

        let mut ms = 0.0;
        for i in 0..bpms.len() {
            ms += if i > 0 {
                bpms[i - 1].ms_to(bpms[i].beat)
            } else {
                bpms[i].beat * 60000.0 / base_bpm
            };
            bpms[i].ms = ms;
        }
        let mut area = 0.0;
        for i in 0..speeds.len() {
            area += if i > 0 {
                speeds[i - 1].area_to(speeds[i].beat)
            } else {
                speeds[i].beat * base_speed
            };
            speeds[i].area = area;
        }
        Timing {
            base_bpm,
            base_speed,
            bpms,
            opacities: build_curve(&pattern.triggers, 3, 1.0),
            speeds,
        }
    }

    fn value_at(segments: &[Segment], beat: f64, base: f64) -> f64 {
        last_at_or_before(segments, beat, |s| s.beat).map_or(base, |i| segments[i].value(beat))
    }

    pub fn bpm_at(&self, beat: f64) -> f64 {
        Self::value_at(&self.bpms, beat, self.base_bpm)
    }

    pub fn opacity_at(&self, beat: f64) -> f64 {
        Self::value_at(&self.opacities, beat, 1.0)
    }

    pub fn speed_at(&self, beat: f64) -> f64 {
        Self::value_at(&self.speeds, beat, self.base_speed)
    }

    pub fn ms_at(&self, beat: f64) -> f64 {
        match last_at_or_before(&self.bpms, beat, |s| s.beat) {
            None => beat * 60000.0 / self.base_bpm,
            Some(i) => self.bpms[i].ms + self.bpms[i].ms_to(beat),
        }
    }

    pub fn beat_at(&self, ms: f64) -> f64 {
        match last_at_or_before(&self.bpms, ms, |s| s.ms) {
            None => ms * self.base_bpm / 60000.0,
            Some(i) => self.bpms[i].beat_at(ms),
        }
    }

    fn area_at(&self, beat: f64) -> f64 {
        match last_at_or_before(&self.speeds, beat, |s| s.beat) {
            None => beat * self.base_speed,
            Some(i) => self.speeds[i].area + self.speeds[i].area_to(beat),
        }
    }

    /// Beats between two beats, both excluded, where the bullet speed jumps or a gradual change starts or ends.
    pub fn speed_changes(&self, from: f64, to: f64) -> Vec<f64> {
        let mut beats = Vec::new();
        let start = last_at_or_before(&self.speeds, from, |s| s.beat).unwrap_or(0);
        for i in start..self.speeds.len() {
            let Segment { beat, duration, .. } = self.speeds[i];
            if beat >= to {
                break;
            }
            if beat > from {
                beats.push(beat);
            }
            let end = beat + duration;
            let next = self.speeds.get(i + 1).map_or(f64::INFINITY, |s| s.beat);
            if duration > 0.0 && end > from && end < to.min(next) {
                beats.push(end);
            }
        }
        beats
    }

    pub fn distance(&self, from: f64, to: f64) -> f64 {
        self.area_at(to) - self.area_at(from)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BulletPos {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}

impl Bullet {
    pub fn at(&self, beat: f64, timing: &Timing) -> BulletPos {
        let p = timing.distance(self.beat, beat) * self.speed / 0.15;
        let angle = if self.left { self.angle } else { self.angle + 180.0 };
        let rad = angle * (std::f64::consts::PI / 180.0);
        BulletPos {
            x: (if self.left { -100.0 } else { 100.0 }) + rad.cos() * p,
            y: self.location + rad.sin() * p,
            angle,
        }
    }
}

const OFFSCREEN_LIMIT: f64 = 120.0; // the screen edges are at -100 and 100

pub fn is_offscreen(x: f64, y: f64) -> bool {
    x.abs() > OFFSCREEN_LIMIT || y.abs() > OFFSCREEN_LIMIT
}
