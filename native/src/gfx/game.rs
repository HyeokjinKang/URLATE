//! gfx/game.rs
//! Drawing of a play. Mirrors public/modules/renderer.js.

use super::skin::{Part, Skin};
use super::{BLACK, Base, Font, Gfx, Picture, WHITE, arc, black, fade, hex, mont, white};
use crate::core::effects::*;
use crate::core::judge::{Judge, PRESS_WINDOW_FRAMES, RELEASE_LATE_FRAMES, js_round, round_to};
use crate::core::pattern::{BulletPos, Note, TextTrigger, is_offscreen};
use crate::core::play::{Finale, Hold, KeyJudge, Play};
use crate::core::sweep::Point;
use femtovg::{Align, Color, LineCap, LineJoin, Paint, Path};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

const NOTE_WIDTH: f64 = 25.0;
const RELEASE_ANIM: f64 = 100.0;
const DIFF_COLORS: [&str; 3] = ["#31A97E", "#F0C21D", "#FF774B"];
const TEST_COLOR: &str = "#6021ff";
const FAST_COLOR: &str = "#6FB7FF";
const LATE_COLOR: &str = "#FF8A6F";
const UP_COLOR: &str = "#FF8A5C";
const DOWN_COLOR: &str = "#5CC8FF";

/* ---- Easing ------------------------------------------------------------- */

pub fn in_quad(x: f64) -> f64 {
    x * x
}
pub fn out_quad(x: f64) -> f64 {
    1.0 - (1.0 - x).powi(2)
}
pub fn out_cubic(x: f64) -> f64 {
    1.0 - (1.0 - x).powi(3)
}
pub fn out_quart(x: f64) -> f64 {
    1.0 - (1.0 - x).powi(4)
}
fn out_expo(x: f64) -> f64 {
    if x >= 1.0 { 1.0 } else { 1.0 - 2f64.powf(-10.0 * x) }
}
fn out_sine(x: f64) -> f64 {
    (x * PI / 2.0).sin()
}

/* ---- View --------------------------------------------------------------- */

/// What the play screen shows besides the play itself.
pub struct View {
    pub album: Option<Picture>,
    /// 0: EZ, 1: MID, 2: HARD, 3: anything else
    pub difficulty: usize,
    pub fps: Option<u32>,
    pub judge_skin: bool,
    /// Judgement texts to hide, in the order of `Judge`.
    pub hidden: [bool; 5],
    pub combo_alert: bool,
    pub hide_text: bool,
    pub cursor_zoom: f64,
    pub resume_point: Option<Point>,
}

#[derive(Default)]
struct ScoreAnim {
    current: f64,
    start: f64,
    target: f64,
    since: f64,
}

struct Change {
    value: Option<f64>,
    direction: f64,
    since: f64,
}

impl Default for Change {
    fn default() -> Change {
        Change {
            value: None,
            direction: 0.0,
            since: f64::NEG_INFINITY,
        }
    }
}

impl Change {
    /// How recently the value changed, 1 right after and fading to 0, with the direction.
    fn update(&mut self, value: f64, now: f64) -> (f64, f64) {
        if let Some(old) = self.value
            && old != value
        {
            self.direction = (value - old).signum();
            self.since = now;
        }
        self.value = Some(value);
        ((1.0 - (now - self.since) / 800.0).max(0.0), self.direction)
    }
}

struct FinaleLayers {
    kind: Finale,
    background: Picture,
    background_pad: f64,
    outline: Picture,
    main: Picture,
}

struct Style {
    judge: Judge,
    part: Part,
    a: Color,
    b: Color,
    scale: f64,
}

pub struct GameRenderer {
    pub skin: Skin,
    plain: Skin,
    w: f64,
    h: f64,
    score: ScoreAnim,
    combo: (u32, f64),
    speed: Change,
    bpm: Change,
    cursors: HashMap<i64, Picture>,
    combo_layer: Option<(u32, Picture)>,
    finale: Option<FinaleLayers>,
}

pub fn group_digits(value: i64) -> String {
    let digits = format!("{value:09}");
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn beat_pulse(beats: f64) -> f64 {
    (1.0 - (beats - beats.floor())).powi(2)
}

fn px(value: f64) -> f64 {
    value.round()
}

impl GameRenderer {
    pub fn new(skin: Skin) -> GameRenderer {
        GameRenderer {
            skin,
            plain: Skin::default(),
            w: 0.0,
            h: 0.0,
            score: ScoreAnim::default(),
            combo: (0, f64::NEG_INFINITY),
            speed: Change::default(),
            bpm: Change::default(),
            cursors: HashMap::new(),
            combo_layer: None,
            finale: None,
        }
    }

    pub fn restart(&mut self) {
        self.score = ScoreAnim::default();
        self.combo = (0, f64::NEG_INFINITY);
        self.speed = Change::default();
        self.bpm = Change::default();
    }

    pub fn dispose(&mut self, g: &mut Gfx) {
        for (_, picture) in self.cursors.drain() {
            g.delete(picture);
        }
        if let Some((_, picture)) = self.combo_layer.take() {
            g.delete(picture);
        }
        if let Some(layers) = self.finale.take() {
            for picture in [layers.background, layers.outline, layers.main] {
                g.delete(picture);
            }
        }
    }

    fn pos(&self, x: f64, y: f64) -> (f64, f64) {
        (
            (self.w / 200.0 * (x + 100.0)).trunc(),
            (self.h / 200.0 * (y + 100.0)).trunc(),
        )
    }

    fn note_width(&self) -> f64 {
        px(self.w / 1000.0 * NOTE_WIDTH)
    }

    fn line_width(&self, part: &Part) -> f32 {
        (self.w / 1000.0 * part.width as f64).trunc().max(1.0) as f32
    }

    fn cursor_size(&self, zoom: f64) -> f64 {
        px(self.w / 1000.0 * (100.0 / 7.0) * zoom)
    }

    /// Radius of the point to click to resume, in pixels.
    pub fn resume_radius(width: f64, zoom: f64) -> f64 {
        px(width / 1000.0 * (100.0 / 7.0) * zoom)
    }

    pub fn draw(&mut self, g: &mut Gfx, play: &Play, song_ms: f64, now: f64, view: &View) {
        if (self.w, self.h) != (g.w as f64, g.h as f64) {
            self.dispose(g);
            self.w = g.w as f64;
            self.h = g.h as f64;
        }
        let beats = play.visual_beats(song_ms);
        let opacity = play.timing.opacity_at(beats);

        if view.combo_alert
            && let Some((count, at)) = play.combo_alert
        {
            self.combo_alert(g, count, now - at);
        }

        g.alpha(opacity);
        if !view.hide_text {
            for text in play.texts(beats) {
                self.trigger_text(g, text);
            }
        }
        self.notes(g, play, beats, opacity);
        g.alpha(opacity);
        for bullet in play.visible_bullets(beats) {
            if !is_offscreen(bullet.x, bullet.y) {
                self.bullet(g, bullet);
            }
        }
        self.explosions(g, &play.explosions, now);
        for (&i, hold) in &play.holds {
            let note = &play.pattern.notes[i];
            self.hold(g, hold, note, beats - note.beat, now, view.judge_skin);
        }
        self.clicks(g, &play.clicks, now, view);
        self.judges(g, play, now, view);
        self.key_inputs(g, play, now);
        g.alpha(opacity);
        self.score_panel(g, play, now, view);
        self.system_info(g, play, beats, now, view.fps);
        self.progress_bar(g, play.progress(song_ms), beats);
        if let Some(point) = view.resume_point {
            self.resume_point(g, point, now, view.cursor_zoom);
        }
        g.alpha(opacity);
        self.cursor(g, play, now, view.cursor_zoom);
        if let Some((kind, at)) = play.finale {
            self.finale(g, kind, now - at);
        }
        if let Some(at) = play.new_record_at {
            self.new_record(g, now - at);
        }
        g.alpha(1.0);
    }

    /* ---- Notes -------------------------------------------------------------- */

    fn notes(&self, g: &mut Gfx, play: &Play, beats: f64, opacity: f64) {
        let span = 5.0 / play.pattern.info.speed;
        for i in play.visible_notes(beats).rev() {
            let note = &play.pattern.notes[i];
            let mut progress = (1.0 - (note.beat - beats) / span) * 100.0;
            let tail = (beats - note.beat) / note.duration * 100.0;
            let mut end = (1.0 - (note.beat + note.duration - beats) / span) * 100.0;
            let grabbed = play.grabbed.contains(&i);
            if progress > 100.0 && (!play.destroyed_notes.contains(&i) || play.missed_notes.contains(&i)) {
                progress = 100.0 + play.frames_from(note.beat, beats) / PRESS_WINDOW_FRAMES * 30.0;
            }
            if grabbed && end > 100.0 {
                end = 100.0 + play.frames_from(note.beat + note.duration, beats) / RELEASE_LATE_FRAMES * 30.0;
            }
            self.note(g, note, progress, tail, end, grabbed, opacity);
        }
    }

    /// `progress` reaches 100 on the beat of the note and 130 when it is gone.
    pub fn note(&self, g: &mut Gfx, note: &Note, progress: f64, tail: f64, end: f64, grabbed: bool, opacity: f64) {
        let hold = note.kind == 2;
        if (if hold { end } else { progress }) >= 130.0 {
            return;
        }
        let (cx, cy) = self.pos(note.x, note.y);
        let p = progress.max(0.0);
        let w = self.note_width();
        let fade_out = |v: f64| (130.0 - v).max(0.0) / 30.0;
        let visible = match (hold, p >= 100.0) {
            (_, false) => 1.0,
            (false, true) => fade_out(p),
            (true, true) if !grabbed => fade_out(p),
            (true, true) if tail >= 100.0 => fade_out(end),
            _ => 1.0,
        };
        let alpha = visible * opacity;
        let part = self.skin.note.get(note.kind as usize).unwrap_or(&self.skin.note[0]);
        let indicator = part.indicator.as_deref().unwrap_or(part);
        let fill = part.paint(w as f32);
        let line = indicator.paint(w as f32);
        let line_width = self.line_width(indicator);
        let base_alpha = alpha * 0.2 * (p * 2.0).min(100.0) / 100.0;
        let top = 1.5 * PI;

        g.cv.save();
        g.cv.translate(cx as f32, cy as f32);
        g.alpha(alpha);
        match note.kind {
            1 => {
                let w = w * 0.9;
                let fifth = PI / 5.0;
                let p1 = if p <= 20.0 { p * 5.0 } else { 100.0 };
                let p2 = if p > 20.0 { ((p - 20.0) * 1.66).min(100.0) } else { 0.0 };
                let p3 = if p > 80.0 { ((p - 80.0) * 5.0).min(100.0) } else { 0.0 };
                let (tip_x, tip_y, tail_y) = (w * fifth.cos(), -w * fifth.sin(), -1.5 * w);
                g.cv.scale(note.direction as f32, note.direction as f32);

                let mut path = Path::new();
                path.move_to(0.0, tail_y as f32);
                path.line_to(
                    (tip_x / 100.0 * p1) as f32,
                    (tail_y + (tip_y - tail_y) / 100.0 * p1) as f32,
                );
                if p2 > 0.0 {
                    arc(&mut path, 0.0, 0.0, w, -fifth, -fifth + fifth * 7.0 / 100.0 * p2);
                }
                if p3 > 0.0 {
                    path.line_to(
                        (-tip_x + tip_x / 100.0 * p3) as f32,
                        (tip_y + (tail_y - tip_y) / 100.0 * p3) as f32,
                    );
                }
                g.stroke(&path, &line, line_width);

                let drop = |w: f64| {
                    let mut path = Path::new();
                    path.move_to(0.0, (-1.5 * w) as f32);
                    arc(&mut path, 0.0, 0.0, w, -fifth, fifth * 6.0);
                    path.line_to(0.0, (-1.5 * w) as f32);
                    path
                };
                if p > 0.5 {
                    let path = drop(w / 100.0 * p);
                    g.fill(&path, &fill);
                    if let Some(outline) = &part.outline {
                        g.stroke(&path, &outline.paint(w as f32), self.line_width(outline));
                    }
                }
                let shade = part.outline.as_deref().unwrap_or(indicator).paint(w as f32);
                g.alpha(base_alpha);
                g.fill(&drop(w), &shade);
            }
            2 => {
                let mut circle = Path::new();
                circle.circle(0.0, 0.0, w as f32);
                if p <= 100.0 {
                    let sweep = top + p / 50.0 * PI;
                    let mut pie = Path::new();
                    pie.move_to(0.0, 0.0);
                    arc(&mut pie, 0.0, 0.0, w, top, sweep);
                    pie.line_to(0.0, 0.0);
                    g.fill(&pie, &fill);
                    let mut edge = Path::new();
                    arc(&mut edge, 0.0, 0.0, w, top, sweep);
                    g.stroke(&edge, &line, line_width);
                } else if !grabbed {
                    g.fill(&circle, &fill);
                    g.stroke(&circle, &line, line_width);
                } else {
                    if tail < 100.0 {
                        let mut pie = Path::new();
                        pie.move_to(0.0, 0.0);
                        arc(&mut pie, 0.0, 0.0, w, top + tail / 50.0 * PI, top + TAU);
                        pie.line_to(0.0, 0.0);
                        g.fill(&pie, &fill);
                    }
                    g.stroke(&circle, &line, line_width);
                }
                g.alpha(base_alpha);
                g.fill(&circle, &line);
            }
            _ => {
                let mut edge = Path::new();
                arc(&mut edge, 0.0, 0.0, w, top, top + p / 50.0 * PI);
                g.stroke(&edge, &line, line_width);
                if p > 0.5 {
                    let mut path = Path::new();
                    path.circle(0.0, 0.0, (w / 100.0 * p) as f32);
                    g.fill(&path, &fill);
                    if let Some(outline) = &part.outline {
                        g.stroke(&path, &outline.paint(w as f32), self.line_width(outline));
                    }
                }
                let shade = part.outline.as_deref().unwrap_or(indicator).paint(w as f32);
                g.alpha(base_alpha);
                g.circle(0.0, 0.0, w as f32, &shade);
            }
        }
        g.cv.restore();
    }

    /* ---- Bullets ------------------------------------------------------------ */

    fn bullet(&self, g: &mut Gfx, bullet: BulletPos) {
        let (cx, cy) = self.pos(bullet.x, bullet.y);
        let w = self.w / 80.0;
        let rad = bullet.angle.to_radians();
        let angle = (rad.sin() * self.h).atan2(rad.cos() * self.w);
        let mut path = Path::new();
        arc(&mut path, 0.0, 0.0, w, 0.5 * PI, 1.5 * PI);
        path.line_to((w * 2.0) as f32, 0.0);
        path.close();
        g.cv.save();
        g.cv.translate(cx as f32, cy as f32);
        g.cv.rotate(angle as f32);
        g.fill(&path, &self.skin.bullet.paint(w as f32));
        if let Some(outline) = &self.skin.bullet.outline {
            g.stroke(&path, &outline.paint(w as f32), self.line_width(outline));
        }
        g.cv.restore();
    }

    fn explosions(&self, g: &mut Gfx, particles: &[Explosion], now: f64) {
        let largest = px(self.w / 1000.0 * EXPLODE_SIZE);
        for p in particles.iter().rev() {
            let ease = out_quart(((now - p.created) / EXPLODE_LIFETIME).clamp(0.0, 1.0));
            let (x, y) = (p.x + p.dx * ease, p.y + p.dy * ease);
            let size = largest * (1.0 - ease);
            if is_offscreen(x, y) || size < 0.5 {
                continue;
            }
            let (cx, cy) = self.pos(x, y);
            g.cv.save();
            g.cv.translate(cx as f32, cy as f32);
            g.circle(0.0, 0.0, size as f32, &self.skin.bullet.paint(size as f32));
            g.cv.restore();
        }
    }

    /* ---- Hit effects -------------------------------------------------------- */

    fn style(&self, judge: Judge, judge_skin: bool) -> Style {
        let skin = if judge_skin { &self.skin } else { &self.plain };
        let part = skin.judge(judge).clone();
        let (a, b) = part.colors();
        let reach = match judge {
            Judge::Perfect => 1.0,
            Judge::Great => 0.78,
            Judge::Good => 0.58,
            Judge::Bad => 0.4,
            Judge::Miss => 1.0,
        };
        Style {
            judge,
            part,
            a,
            b,
            scale: 0.7 + 0.3 * reach,
        }
    }

    fn clicks(&self, g: &mut Gfx, clicks: &[Click], now: f64, view: &View) {
        for p in clicks.iter().rev() {
            let elapsed = (now - p.created).max(0.0);
            if p.stage == Stage::Click || p.judge == Judge::Miss {
                self.click(g, p, elapsed, view.cursor_zoom);
                continue;
            }
            let style = self.style(p.judge, view.judge_skin);
            let (cx, cy) = self.pos(p.x, p.y);
            g.cv.save();
            g.lighter();
            match (p.stage, p.kind) {
                (Stage::Tick, _) => {
                    g.cv.translate(cx as f32, cy as f32);
                    self.hit_ring(g, &style, elapsed, HOLD_TICK_LIFETIME, 1.0, 0.7, 3.0, 0.8);
                }
                (Stage::Hit, 1) => self.flick_hit(g, p, &style, cx, cy, elapsed),
                (Stage::Hit, 2) => self.hold_press(g, &style, cx, cy, elapsed),
                _ => {
                    let boost = if p.stage == Stage::Release { 1.25 } else { 1.0 };
                    self.hit_scanline(g, &style, cx, cy, elapsed);
                    self.hit_glow(g, &style, cx, cy, elapsed, 1.5 * boost);
                    g.cv.translate(cx as f32, cy as f32);
                    self.hit_ring(g, &style, elapsed, 500.0, 0.9, 1.3 * boost, 5.0, 1.0);
                    self.hit_dust(g, p, &style, elapsed);
                    self.hit_sparks(g, p, &style, elapsed);
                }
            }
            g.cv.restore();
        }
    }

    /// The ring of a click that hit nothing.
    fn click(&self, g: &mut Gfx, p: &Click, elapsed: f64, zoom: f64) {
        let progress = elapsed / p.life;
        let unit = self.w / 1000.0;
        let ease = out_quad(progress);
        let note = p.stage != Stage::Click;
        let strength = if note { 1.0 } else { 0.2 };
        let part = if note {
            self.skin.note.get(p.kind as usize).unwrap_or(&self.skin.note[0])
        } else {
            self.skin.cursor.outline.as_deref().unwrap_or(&self.skin.cursor)
        };
        let radius = self.cursor_size(zoom) + px(unit * 2.5) + px(unit * 40.0) * ease;
        let line = (1.0 - ease) * px(unit * 15.0);
        let alpha = strength * (1.0 - in_quad(progress));
        if line < 0.5 || alpha <= 0.0 {
            return;
        }
        let (cx, cy) = self.pos(p.x, p.y);
        g.cv.save();
        g.cv.translate(cx as f32, cy as f32);
        g.alpha(alpha);
        g.ring(0.0, 0.0, radius as f32, line as f32, &part.paint(radius as f32));
        g.cv.restore();
    }

    fn flick_hit(&self, g: &mut Gfx, p: &Click, style: &Style, cx: f64, cy: f64, elapsed: f64) {
        let unit = self.w / 1000.0;
        let w = self.note_width();
        let up = if p.direction > 0 { -1.0 } else { 1.0 };
        self.hit_scanline(g, style, cx, cy, elapsed);
        self.hit_glow(g, style, cx, cy, elapsed, 1.15);

        // Beam
        if elapsed < 300.0 {
            let t = elapsed / 300.0;
            let head = w * (1.0 + 2.6 * style.scale * out_expo(t));
            let tail = w * (0.4 + 2.6 * style.scale * out_quad(t));
            if head - tail >= 1.0 {
                let (from, to) = ((cy + up * tail) as f32, (cy + up * head) as f32);
                let x = cx as f32;
                let paint = Paint::linear_gradient_stops(
                    x,
                    from,
                    x,
                    to,
                    [(0.0, fade(style.b, 0.0)), (1.0, fade(style.a, 0.9))],
                )
                .with_line_cap(LineCap::Round);
                let mut path = Path::new();
                path.move_to(x, from);
                path.line_to(x, to);
                g.alpha(1.0 - in_quad(t));
                g.stroke(&path, &paint, (3.5 * unit * (1.0 - 0.4 * t)) as f32);
            }
        }

        g.cv.translate(cx as f32, cy as f32);

        // Chevrons
        let count = match style.judge {
            Judge::Perfect => 4,
            Judge::Great => 3,
            Judge::Good => 2,
            _ => 1,
        };
        for i in 0..count {
            let n = i as f64;
            let t = (elapsed - n * 45.0) / 460.0;
            if t <= 0.0 || t >= 1.0 {
                continue;
            }
            let e = out_cubic(t);
            let distance = w * (0.6 + (2.0 + n * 0.35) * style.scale * e);
            let half = (w * (0.55 + 0.35 * e) * (1.0 - n * 0.06)) as f32;
            let paint = if i == 0 {
                Paint::color(WHITE)
            } else {
                style.part.paint(w as f32)
            }
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round);
            let mut path = Path::new();
            path.move_to(-half, half * 0.6);
            path.line_to(0.0, 0.0);
            path.line_to(half, half * 0.6);
            g.cv.save();
            g.cv.scale(1.0, p.direction as f32);
            g.cv.translate(0.0, -distance as f32);
            g.alpha((1.0 - in_quad(t)) * if i == 0 { 1.0 } else { 0.8 - n * 0.1 });
            g.stroke(&path, &paint, (5.0 * unit * (1.0 - 0.4 * t)) as f32);
            g.cv.restore();
        }

        self.hit_dust(g, p, style, elapsed);
    }

    fn hold_press(&self, g: &mut Gfx, style: &Style, cx: f64, cy: f64, elapsed: f64) {
        let w = self.note_width();
        self.hit_glow(g, style, cx, cy, elapsed, 1.2);
        if elapsed < 260.0 {
            let t = elapsed / 260.0;
            g.cv.translate(cx as f32, cy as f32);
            g.alpha((t * 4.0).min(1.0) * (1.0 - in_quad(t)));
            let radius = w * (2.3 - (2.3 - 1.05) * out_cubic(t));
            let line = (1.5 + 3.0 * t) * self.w / 1000.0;
            g.ring(
                0.0,
                0.0,
                radius as f32,
                line as f32,
                &style.part.paint(px(w * 3.0) as f32),
            );
        }
    }

    fn hit_scanline(&self, g: &mut Gfx, style: &Style, cx: f64, cy: f64, elapsed: f64) {
        if style.judge != Judge::Perfect || elapsed >= 240.0 {
            return;
        }
        let t = elapsed / 240.0;
        let height = (1.5 * self.w / 1000.0 + 0.6) * (1.0 - 0.5 * t);
        let half = self.w * 0.6 * (0.6 + 0.4 * out_cubic(t));
        let x0 = (cx - half).max(0.0);
        let x1 = (cx + half).min(self.w);
        if x1 - x0 <= 1.0 {
            return;
        }
        let middle = ((cx - x0) / (x1 - x0)).clamp(0.0, 1.0) as f32;
        let paint = Paint::linear_gradient_stops(
            x0 as f32,
            0.0,
            x1 as f32,
            0.0,
            [(0.0, fade(style.b, 0.0)), (middle, WHITE), (1.0, fade(style.a, 0.0))],
        );
        g.alpha(0.28 * (1.0 - in_quad(t)));
        g.rect(
            x0 as f32,
            (cy - height / 2.0) as f32,
            (x1 - x0) as f32,
            height as f32,
            &paint,
        );
    }

    fn hit_glow(&self, g: &mut Gfx, style: &Style, cx: f64, cy: f64, elapsed: f64, scale: f64) {
        if elapsed >= 300.0 {
            return;
        }
        let t = elapsed / 300.0;
        let radius = (self.note_width() * scale * style.scale * (0.85 + 0.15 * out_quad(t))) as f32;
        let (cx, cy) = (cx as f32, cy as f32);
        let paint = Paint::radial_gradient_stops(
            cx,
            cy,
            0.0,
            radius,
            [(0.0, WHITE), (0.45, fade(style.a, 0.5)), (1.0, fade(style.b, 0.0))],
        );
        g.alpha(0.65 * (1.0 - t).powf(1.5));
        g.circle(cx, cy, radius, &paint);
    }

    fn hit_ring(
        &self,
        g: &mut Gfx,
        style: &Style,
        elapsed: f64,
        life: f64,
        start: f64,
        spread: f64,
        line: f64,
        opacity: f64,
    ) {
        if elapsed >= life {
            return;
        }
        let w = self.note_width();
        let t = elapsed / life;
        let swell = if t < 0.35 {
            out_quad(t / 0.35)
        } else {
            1.0 - in_quad((t - 0.35) / 0.65)
        };
        let line = line * self.w / 1000.0 * swell;
        if line <= 0.3 {
            return;
        }
        let radius = w * (start + spread * style.scale * out_cubic(t));
        g.alpha(opacity * (1.0 - t.powi(3)));
        g.ring(
            0.0,
            0.0,
            radius as f32,
            line as f32,
            &style.part.paint(px(w * 3.0) as f32),
        );
    }

    fn hit_dust(&self, g: &mut Gfx, p: &Click, style: &Style, elapsed: f64) {
        let w = self.note_width();
        let colors = [style.a, style.b, WHITE];
        for dust in &p.dust {
            let age = elapsed - dust.delay;
            if age <= 0.0 || age >= dust.life {
                continue;
            }
            let t = age / dust.life;
            let sec = age / 1000.0;
            let grow = if t < 0.15 { out_quad(t / 0.15) } else { 1.0 - 0.4 * t };
            let radius = w * dust.size * grow;
            if radius <= 0.3 {
                continue;
            }
            let distance = w * dust.speed * style.scale * (1.0 - (-5.0 * sec).exp()) / 5.0;
            g.alpha((1.0 - t) * (0.6 + 0.4 * (sec * 30.0 + dust.phase).sin()));
            g.circle(
                (dust.angle.cos() * distance) as f32,
                (dust.angle.sin() * distance - w * p.rise * sec) as f32,
                radius as f32,
                &Paint::color(colors[dust.color.min(2)]),
            );
        }
    }

    fn hit_sparks(&self, g: &mut Gfx, p: &Click, style: &Style, elapsed: f64) {
        let w = self.note_width();
        for spark in &p.sparks {
            let age = elapsed - spark.delay;
            if age <= 0.0 || age >= spark.life {
                continue;
            }
            let t = age / spark.life;
            let sec = age / 1000.0;
            let head = w * (0.8 + spark.speed * style.scale * (1.0 - (-7.0 * sec).exp()) / 7.0);
            let tail = (w * 0.8).max(head - w * spark.length * (1.0 - t));
            let (ux, uy) = (spark.angle.cos(), spark.angle.sin());
            let (x0, y0, x1, y1) = (
                (ux * tail) as f32,
                (uy * tail) as f32,
                (ux * head) as f32,
                (uy * head) as f32,
            );
            let paint = Paint::linear_gradient_stops(x0, y0, x1, y1, [(0.0, fade(style.b, 0.0)), (1.0, WHITE)])
                .with_line_cap(LineCap::Round);
            let mut path = Path::new();
            path.move_to(x0, y0);
            path.line_to(x1, y1);
            g.alpha(1.0 - in_quad(t));
            g.stroke(&path, &paint, ((1.8 * self.w / 1000.0 + 0.4) * (1.0 - t)) as f32);
        }
    }

    /// The effect around a hold note while it is being held.
    fn hold(&self, g: &mut Gfx, hold: &Hold, note: &Note, held: f64, now: f64, judge_skin: bool) {
        let style = self.style(hold.judge, judge_skin);
        let w = self.note_width();
        let (cx, cy) = self.pos(note.x, note.y);
        let at = |angle: f64, r: f64| ((cx + angle.cos() * r) as f32, (cy + angle.sin() * r) as f32);
        g.cv.save();
        g.lighter();

        // Motes
        for mote in &hold.motes {
            let t = (now - mote.created) / MOTE_LIFETIME;
            if t <= 0.0 || t >= 1.0 {
                continue;
            }
            let (x, y) = at(mote.angle, w * (2.3 - 1.2 * in_quad(t)));
            g.alpha((PI * t).sin() * 0.9);
            g.circle(
                x,
                y,
                (w * 0.065) as f32,
                &Paint::color(if t > 0.5 { WHITE } else { style.a }),
            );
        }

        // Orbit
        let flash = hold.last_tick.map_or(0.0, |tick| (-(now - tick) / 160.0).exp());
        let radius = w * 1.32;
        let half = (2.6 * self.w / 1000.0 + 0.4) / 2.0;
        let trail: f64 = match hold.judge {
            Judge::Perfect => 150.0,
            Judge::Good => 75.0,
            Judge::Bad => 37.5,
            _ => 112.5,
        };
        let trail = trail.to_radians();
        let angle = -PI / 2.0 + held / 2.0 * TAU;
        const STEPS: usize = 48;
        for h in 0..2 {
            let head = angle + h as f64 * PI;
            let start = head - trail;
            let f = (trail / TAU) as f32;
            let paint = Paint::conic_gradient_stops_with_angle(
                cx as f32,
                cy as f32,
                start as f32,
                [
                    (0.0, fade(style.b, 0.0)),
                    (f * 0.55, fade(style.b, 0.35)),
                    (f * 0.85, fade(style.a, 0.85)),
                    (f, WHITE),
                    (f + 0.001, fade(style.b, 0.0)),
                ],
            );
            let mut path = Path::new();
            for k in 0..=STEPS {
                let u = k as f64 / STEPS as f64;
                let (x, y) = at(start + u * trail, radius + half * u.sqrt());
                if k == 0 { path.move_to(x, y) } else { path.line_to(x, y) }
            }
            for k in (0..=STEPS).rev() {
                let u = k as f64 / STEPS as f64;
                let (x, y) = at(start + u * trail, radius - half * u.sqrt());
                path.line_to(x, y);
            }
            path.close();
            g.alpha(0.6 + 0.4 * flash);
            g.fill(&path, &paint);
            g.alpha(1.0);
            let (x, y) = at(head, radius);
            g.circle(x, y, (w * (0.09 + 0.05 * flash)) as f32, &Paint::color(WHITE));
        }
        g.cv.restore();
    }

    /* ---- Judgement text ----------------------------------------------------- */

    fn judges(&self, g: &mut Gfx, play: &Play, now: f64, view: &View) {
        const STAGGER: f64 = 22.0;
        let size = (self.h / 30.0).trunc();
        let unit = self.h / 1000.0;
        let exit_start = JUDGE_LIFETIME * 0.62;
        let exit_duration = JUDGE_LIFETIME * 0.3;
        let font = mont(600, size as f32);

        for p in play.judges.iter().rev() {
            if view.hidden[p.judge as usize] {
                continue;
            }
            let miss = p.judge == Judge::Miss;
            let elapsed = now - p.created;
            let letters: Vec<String> = p.judge.name().chars().map(String::from).collect();
            let widths: Vec<f64> = letters.iter().map(|c| g.measure(c, font) as f64).collect();
            let count = letters.len() as f64;
            let spacing = if miss {
                size * 0.12
            } else {
                size * 0.06 * (1.0 - out_cubic((elapsed / 360.0).clamp(0.0, 1.0)))
            };
            let mut x = -(widths.iter().sum::<f64>() + spacing * (count - 1.0)) / 2.0;
            let last_delay = (count - 1.0) * STAGGER;
            let skin = if view.judge_skin { &self.skin } else { &self.plain };
            let paint = skin.judge(p.judge).paint(50.0);
            let (cx, cy) = self.pos(p.x, p.y);

            g.cv.save();
            g.cv.translate(cx as f32, cy as f32);
            for (c, (letter, width)) in letters.iter().zip(&widths).enumerate() {
                let letter_x = x + width / 2.0;
                x += width + spacing;
                let local = elapsed - c as f64 * STAGGER;
                if local <= 0.0 {
                    continue;
                }
                let (y, alpha, whiten) = if miss {
                    let t = (local / (JUDGE_LIFETIME - last_delay)).min(1.0);
                    (unit * 55.0 * in_quad(t), 1.0 - in_quad(t), 0.0)
                } else {
                    let exit = in_quad(((local - exit_start) / exit_duration).clamp(0.0, 1.0));
                    let rise = 10.0 * (1.0 - out_cubic((local / 220.0).min(1.0)));
                    (
                        unit * (rise - 14.0 * exit),
                        (local / 50.0).min(1.0) * (1.0 - exit),
                        0.6 * (1.0 - (local / 160.0).min(1.0)),
                    )
                };
                if alpha <= 0.0 {
                    continue;
                }
                let (lx, ly) = (letter_x as f32, y as f32);
                g.alpha(alpha);
                g.text_paint(letter, lx, ly, font, Align::Center, Base::Middle, &paint);
                if whiten > 0.0 {
                    g.alpha(alpha * whiten);
                    g.text(letter, lx, ly, font, Align::Center, Base::Middle, WHITE);
                }
            }

            if let Some(late) = p.late
                && !miss
                && p.judge != Judge::Perfect
            {
                let exit = in_quad(((elapsed - exit_start) / exit_duration).clamp(0.0, 1.0));
                let alpha = ((elapsed - last_delay - 80.0) / 100.0).clamp(0.0, 1.0) * (1.0 - exit);
                if alpha > 0.0 {
                    let small = px(size * 0.4).max(8.0) as f32;
                    let (text, color) = if late {
                        ("LATE", LATE_COLOR)
                    } else {
                        ("FAST", FAST_COLOR)
                    };
                    g.alpha(alpha);
                    g.text(
                        text,
                        small * 0.07,
                        (size * 0.8) as f32,
                        mont(700, small).spaced(small * 0.14),
                        Align::Center,
                        Base::Middle,
                        hex(color),
                    );
                }
            }
            g.cv.restore();
        }
    }

    fn trigger_text(&self, g: &mut Gfx, text: &TextTrigger) {
        let size = match text.size.split_once("vh") {
            Some((size, _)) => size.trim().parse().unwrap_or(5.0) * self.h / 100.0,
            None => text.size.trim_end_matches("px").trim().parse().unwrap_or(16.0),
        };
        let align = match text.align.as_str() {
            "center" => Align::Center,
            "right" | "end" => Align::Right,
            _ => Align::Left,
        };
        let base = match text.valign.as_str() {
            "top" | "hanging" => Base::Top,
            "middle" => Base::Middle,
            "bottom" | "ideographic" => Base::Bottom,
            _ => Base::Alphabetic,
        };
        let (cx, cy) = self.pos(text.x, text.y);
        g.text(
            &text.text,
            cx as f32,
            cy as f32,
            mont(text.weight as u16, size as f32),
            align,
            base,
            WHITE,
        );
    }

    /* ---- Cursor ------------------------------------------------------------- */

    fn cursor(&mut self, g: &mut Gfx, play: &Play, now: f64, zoom: f64) {
        let grow = px(self.w / 1000.0 * 2.5);
        let since = now - play.clicked_at;
        let extra = if play.clicked.is_some() {
            grow
        } else if (0.0..RELEASE_ANIM).contains(&since) {
            grow * (1.0 - since / RELEASE_ANIM)
        } else {
            0.0
        };
        let radius = (self.cursor_size(zoom) + extra).round();
        let (cx, cy) = self.pos(play.cursor.x, play.cursor.y);
        self.draw_cursor(g, cx, cy, radius);
    }

    pub fn draw_cursor(&mut self, g: &mut Gfx, cx: f64, cy: f64, radius: f64) {
        let sprite = match self.cursors.get(&(radius as i64)) {
            Some(sprite) => *sprite,
            None => {
                let Some(sprite) = self.cursor_sprite(g, radius) else {
                    return;
                };
                self.cursors.insert(radius as i64, sprite);
                sprite
            }
        };
        g.image(
            sprite,
            (cx as f32) - sprite.w / 2.0,
            (cy as f32) - sprite.h / 2.0,
            sprite.w,
            sprite.h,
        );
    }

    fn cursor_sprite(&self, g: &mut Gfx, radius: f64) -> Option<Picture> {
        let part = self.skin.cursor.clone();
        let blur = g.w as f64 / 100.0;
        let line = part
            .outline
            .as_ref()
            .map_or(0.0, |o| (g.w as f64 / 1000.0 * o.width as f64).trunc().max(1.0));
        let half = (radius + line + blur * 2.0).ceil() as f32;
        g.layer(half * 2.0, half * 2.0, |g, _, _| {
            g.cv.translate(half, half);
            g.circle(0.0, 0.0, radius as f32, &part.paint(radius as f32));
            if let Some(outline) = &part.outline {
                g.cv.set_shadow_color(outline.colors().0);
                g.cv.set_shadow_blur(blur as f32);
                g.ring(0.0, 0.0, radius as f32, line as f32, &outline.paint(radius as f32));
                g.cv.set_shadow_color(black(0.0));
            }
        })
    }

    fn resume_point(&self, g: &mut Gfx, point: Point, now: f64, zoom: f64) {
        let (cx, cy) = self.pos(point.x, point.y);
        let (cx, cy) = (cx as f32, cy as f32);
        let radius = self.cursor_size(zoom);
        let pulse = ((now / 200.0).sin() + 1.0) / 2.0;
        let line = (self.w / 400.0) as f32;
        g.alpha(0.35);
        g.ring(cx, cy, radius as f32, line * 2.2, &Paint::color(BLACK));
        g.alpha(1.0);
        g.ring(cx, cy, radius as f32, line, &Paint::color(WHITE));
        g.alpha(0.6 * (1.0 - pulse));
        g.ring(
            cx,
            cy,
            (radius * (1.0 + pulse * 0.4)) as f32,
            line,
            &Paint::color(WHITE),
        );
    }

    /* ---- Large text --------------------------------------------------------- */

    fn combo_alert(&mut self, g: &mut Gfx, count: u32, elapsed: f64) {
        if !(0.0..1000.0).contains(&elapsed) {
            return;
        }
        let opacity = if elapsed < 400.0 {
            elapsed / 1200.0
        } else if elapsed < 600.0 {
            0.33
        } else {
            (1000.0 - elapsed) / 1200.0
        };
        let scale = out_sine(elapsed / 1000.0) as f32;
        if self.combo_layer.is_none_or(|(cached, _)| cached != count) {
            if let Some((_, old)) = self.combo_layer.take() {
                g.delete(old);
            }
            let size = (self.h / 5.0).trunc() as f32;
            let font = mont(700, size);
            let text = count.to_string();
            let width = g.measure(&text, font);
            let layer = g.layer(width + size * 0.4, size * 1.4, |g, w, h| {
                g.text(
                    &text,
                    w / 2.0,
                    h / 2.0,
                    font,
                    Align::Center,
                    Base::Middle,
                    Color::rgb(200, 200, 200),
                );
            });
            self.combo_layer = layer.map(|layer| (count, layer));
        }
        let Some((_, layer)) = self.combo_layer else { return };
        g.alpha(opacity);
        self.centered(g, layer, scale);
    }

    fn centered(&self, g: &mut Gfx, layer: Picture, scale: f32) {
        let (w, h) = (layer.w * scale, layer.h * scale);
        g.image(layer, (g.w - w) / 2.0, (g.h - h) / 2.0, w, h);
    }

    fn finale(&mut self, g: &mut Gfx, kind: Finale, elapsed: f64) {
        let p = out_quart((elapsed / FINAL_LIFETIME).clamp(0.0, 1.0));
        let alpha = (elapsed / 200.0)
            .min(((FINAL_LIFETIME - 500.0 - elapsed) / 500.0).min(1.0))
            .max(0.0);
        if alpha <= 0.0 {
            return;
        }
        if self.finale.as_ref().is_none_or(|layers| layers.kind != kind) {
            self.finale = self.finale_layers(g, kind);
        }
        let Some(layers) = &self.finale else { return };
        let (unit_x, unit_y) = (self.w / 1000.0, self.h / 1000.0);
        let x = (px(unit_x * 200.0) + (px(unit_x * 50.0) - px(unit_x * 200.0)) * p).trunc();
        let y = px(unit_y * 50.0);
        let pad = layers.background_pad;
        let background = layers.background;
        g.alpha(alpha);
        g.image(
            background,
            (-x - pad) as f32,
            (-y - pad) as f32,
            background.w,
            background.h,
        );
        g.image(
            background,
            (self.w + x + pad) as f32 - background.w,
            (self.h + y - px(unit_y * 195.0) - pad) as f32,
            background.w,
            background.h,
        );
        g.alpha(alpha / 3.0);
        self.centered(g, layers.outline, (1.0 + (195.0 / 250.0 - 1.0) * p) as f32);
        g.alpha(alpha);
        self.centered(g, layers.main, (1.0 + (140.0 / 195.0 - 1.0) * p) as f32);
    }

    fn finale_layers(&self, g: &mut Gfx, kind: Finale) -> Option<FinaleLayers> {
        let text = if kind == Finale::AllPerfect {
            "ALL PERFECT"
        } else {
            "FULL COMBO"
        };
        let (unit_x, unit_y) = (self.w / 1000.0, self.h / 1000.0);
        let size = px(unit_y * 195.0) as f32;
        let font = mont(800, size);
        let pad = (size * 0.2).trunc();
        let width = g.measure(text, font);
        let background = g.layer(width + pad * 2.0, size + pad * 2.0, |g, _, _| {
            let paint = Paint::linear_gradient_stops(0.0, pad, 0.0, pad + size, [(0.0, white(0.2)), (1.0, white(0.0))]);
            g.text_paint(text, pad, pad, font, Align::Left, Base::Top, &paint);
        })?;

        let outlined = |g: &mut Gfx, size: f32, line: f32, span: f32, filled: bool| {
            let font = mont(800, size);
            let pad = line + size * 0.2;
            let width = g.measure(text, font);
            g.layer(width + pad * 2.0, size + pad * 2.0, |g, w, h| {
                let paint = if kind == Finale::AllPerfect {
                    let top = (h - span) / 2.0;
                    Paint::linear_gradient_stops(
                        0.0,
                        top,
                        0.0,
                        top + span,
                        [(0.0, hex("#f581ff")), (0.5, hex("#77B6F4")), (1.0, hex("#43DDA6"))],
                    )
                } else {
                    Paint::color(hex("#F0C21D"))
                };
                g.text_line(text, w / 2.0, h / 2.0, font, Align::Center, Base::Middle, line, &paint);
                g.cv.global_composite_operation(femtovg::CompositeOperation::DestinationOut);
                g.text(text, w / 2.0, h / 2.0, font, Align::Center, Base::Middle, WHITE);
                g.cv.global_composite_operation(femtovg::CompositeOperation::SourceOver);
                if filled {
                    g.text(text, w / 2.0, h / 2.0, font, Align::Center, Base::Middle, WHITE);
                }
            })
        };
        let outline_size = px(unit_y * 250.0) as f32;
        let outline_line = (px(unit_x * 3.0) * 250.0 / 195.0) as f32;
        let main_line = (px(unit_x * 6.0) * 195.0 / 140.0) as f32;
        Some(FinaleLayers {
            kind,
            background,
            background_pad: pad as f64,
            outline: outlined(g, outline_size, outline_line, outline_size, false)?,
            main: outlined(g, size, main_line, size * 195.0 / 140.0, true)?,
        })
    }

    fn new_record(&self, g: &mut Gfx, elapsed: f64) {
        if !(0.0..10000.0).contains(&elapsed) {
            return;
        }
        let (w, h) = (g.w, g.h);
        let p1 = out_quad((elapsed / 500.0).min(1.0)) as f32;
        let p2 = out_quad(((elapsed - 300.0) / 500.0).clamp(0.0, 1.0)) as f32;
        let (top, height) = (h * 0.2, h * 0.06);
        let shown = w * 0.145 * p2;
        g.alpha(if elapsed > 5000.0 {
            1.0 - (elapsed - 5000.0) / 5000.0
        } else {
            1.0
        });
        g.cv.save();
        g.cv.scissor(w - shown, top, shown, height);
        g.rect(w * 0.85, top, w * 0.15, height, &Paint::color(WHITE));
        g.text(
            "NEW RECORD!",
            w * 0.87,
            h * 0.23,
            mont(600, h / 40.0).italic(),
            Align::Left,
            Base::Middle,
            BLACK,
        );
        g.cv.restore();
        let bar = (w * 0.15 * p1 - shown).max(0.0);
        g.rect(w - w * 0.15 * p1, top, bar, height, &Paint::color(hex("#35C692")));
    }

    /* ---- HUD ---------------------------------------------------------------- */

    fn key_inputs(&self, g: &mut Gfx, play: &Play, now: f64) {
        let Some(last) = play.key_inputs.last() else { return };
        let idle = now - last.time;
        let alpha = if idle < 3000.0 {
            1.0
        } else {
            1.0 - (idle - 3000.0) / 1000.0
        };
        if alpha <= 0.0 {
            return;
        }
        let (w, h) = (self.w, self.h);
        let step = w / 100.0 + w / 200.0;
        let since = now - play.key_input_time;
        let shift = if since <= 100.0 {
            1.0 - out_quart((since / 100.0).max(0.0))
        } else {
            0.0
        };
        let size = w / 100.0;
        let count = play.key_inputs.len();
        for (i, input) in play.key_inputs.iter().enumerate() {
            let slot = i + 13 - count;
            let part = if slot < 8 { (slot as f64 + shift) / 8.0 } else { 1.0 };
            let color = match input.judge {
                KeyJudge::Note(Judge::Perfect) => "#57BEEB",
                KeyJudge::Note(Judge::Great) => "#73DFD2",
                KeyJudge::Note(Judge::Good) => "#CCE97C",
                KeyJudge::Note(Judge::Bad) => "#EDC77D",
                KeyJudge::Note(Judge::Miss) => "#F96C5A",
                KeyJudge::Bullet => "#E8A0A0",
                KeyJudge::Empty => "#00000000",
            };
            let x = w * 0.08 - h / 15.0 + ((count - i - 1) as f64 - shift) * step;
            let y = h * 0.05;
            g.alpha(alpha * part);
            let mut path = Path::new();
            path.rounded_rect(x as f32, y as f32, size as f32, size as f32, (w / 700.0) as f32);
            g.fill(&path, &Paint::color(hex(color)));
            g.stroke(&path, &Paint::color(WHITE), (w / 800.0) as f32);
            if let Some(key) = input.key.chars().next() {
                g.text(
                    &key.to_string(),
                    (x + size / 2.0) as f32,
                    (y + size + h / 200.0) as f32,
                    mont(600, px(h * 0.03) as f32),
                    Align::Center,
                    Base::Top,
                    WHITE,
                );
            }
        }
    }

    fn progress_bar(&self, g: &mut Gfx, progress: f64, beats: f64) {
        let (w, h) = (self.w, self.h);
        let unit = h / 1080.0;
        let height = px(4.0 * unit).max(2.0);
        let head = w * progress.clamp(0.0, 1.0);
        let pulse = beat_pulse(beats);
        let (headf, hf) = (head as f32, h as f32);

        // Track
        g.alpha(0.16);
        g.rect(0.0, (h - height) as f32, w as f32, height as f32, &Paint::color(WHITE));

        // Fill
        g.alpha(1.0);
        let fill = Paint::linear_gradient_stops(0.0, 0.0, headf.max(1.0), 0.0, [(0.0, white(0.35)), (1.0, WHITE)]);
        g.rect(0.0, (h - height) as f32, headf, height as f32, &fill);

        // Playhead
        let radius = (54.0 * unit) as f32;
        let glow = Paint::radial_gradient_stops(
            headf,
            hf,
            0.0,
            radius,
            [(0.0, WHITE), (0.35, white(0.28)), (1.0, white(0.0))],
        );
        g.alpha(0.22 + 0.4 * pulse);
        g.rect(headf - radius, hf - radius, radius * 2.0, radius, &glow);
        let (line, tall) = ((3.0 * unit).max(2.0) as f32, ((9.0 + 5.0 * pulse) * unit) as f32);
        g.alpha(1.0);
        g.rect(headf - line / 2.0, hf - tall, line, tall, &Paint::color(WHITE));
    }

    fn score_panel(&mut self, g: &mut Gfx, play: &Play, now: f64, view: &View) {
        let s = &mut self.score;
        let target = play.score as f64;
        if target != s.target {
            s.start = s.current;
            s.target = target;
            s.since = now;
        }
        let elapsed = now - s.since;
        s.current = if elapsed < 500.0 {
            s.start + (s.target - s.start) * out_quart((elapsed / 500.0).max(0.0))
        } else {
            s.target
        };
        if play.combo > self.combo.0 {
            self.combo.1 = now;
        }
        self.combo.0 = play.combo;
        let pop = (now - self.combo.1).max(0.0);
        let pop = if pop < 500.0 {
            (1.0 - out_quart(pop / 500.0)).max(0.0)
        } else {
            0.0
        };

        let (unit_x, unit_y) = (self.w / 1000.0, self.h / 1000.0);
        let x = px(unit_x * 920.0) as f32;
        let y = px(unit_y * 50.0) as f32;
        let size = px(unit_y * 200.0 / 3.0) as f32;
        let padding = px(unit_x * 4.0) as f32;
        let margin = px(unit_x * 10.0) as f32;
        let border = px(unit_x * 2.0) as f32;
        let font_size = px(unit_y * 40.0) as f32;
        let color = DIFF_COLORS.get(view.difficulty).copied().unwrap_or(TEST_COLOR);

        g.rect(x, y, size + padding, size + padding, &Paint::color(hex(color)));
        g.rect(
            x - border,
            y - border,
            size + padding,
            size + padding,
            &Paint::color(WHITE),
        );
        if let Some(album) = view.album {
            g.image(album, x, y, size, size);
        }
        let score = group_digits(self.score.current as i64);
        g.text(
            &score,
            x - margin,
            y,
            mont(700, font_size),
            Align::Right,
            Base::Top,
            WHITE,
        );
        let weight = [400, 500, 600][js_round(pop * 2.0).clamp(0.0, 2.0) as usize];
        g.cv.save();
        g.cv.translate(x - margin, y + font_size);
        g.cv.scale(1.0 + pop as f32, 1.0 + pop as f32);
        g.text(
            &format!("{}x", play.combo),
            0.0,
            0.0,
            mont(weight, px(unit_y * 30.0) as f32),
            Align::Right,
            Base::Top,
            WHITE,
        );
        g.cv.restore();
    }

    fn system_info(&mut self, g: &mut Gfx, play: &Play, beats: f64, now: f64, fps: Option<u32>) {
        let (w, h) = (self.w, self.h);
        let value_size = px(h / 45.0);
        let margin = px(h / 45.0);
        let speed = round_to(play.timing.speed_at(beats), 2);
        let bpm = round_to(play.timing.bpm_at(beats), 2);

        // Speed & BPM (bottom left)
        let bar = px(h / 400.0).max(2.0);
        let tall = value_size * 1.5;
        g.alpha(0.35 + 0.6 * beat_pulse(beats));
        g.rect(
            margin as f32,
            (h - margin - tall) as f32,
            bar as f32,
            tall as f32,
            &Paint::color(WHITE),
        );
        let x = margin + bar + value_size * 0.45;
        let speed_text = if speed.fract() == 0.0 {
            format!("{speed:.1}")
        } else {
            speed.to_string()
        };
        let change = self.speed.update(speed, now);
        self.stat(g, x, "speed", &speed_text, Some(change), Align::Left);
        let change = self.bpm.update(bpm, now);
        self.stat(
            g,
            x + value_size * 3.4,
            "bpm",
            &bpm.to_string(),
            Some(change),
            Align::Left,
        );

        // FPS (bottom right)
        if let Some(fps) = fps {
            self.stat(g, w - margin, "fps", &fps.to_string(), None, Align::Right);
        }

        // Auto play (top center)
        if play.options.auto {
            g.alpha(0.5);
            let font = mont(600, (h / 60.0).trunc() as f32);
            let y = h * 0.05 + w / 200.0;
            g.text(
                "AUTO PLAY",
                (w / 2.0) as f32,
                y as f32,
                font,
                Align::Center,
                Base::Middle,
                WHITE,
            );
        }
    }

    fn stat(&self, g: &mut Gfx, x: f64, label: &str, value: &str, change: Option<(f64, f64)>, align: Align) {
        let h = self.h;
        let value_size = px(h / 45.0);
        let label_size = px(h / 90.0).max(9.0);
        let value_y = h - px(h / 45.0);
        let label_y = value_y - value_size * 0.95;
        let label_font: Font = mont(500, label_size as f32);
        g.alpha(0.6);
        g.text(
            label,
            x as f32,
            label_y as f32,
            label_font,
            align,
            Base::Alphabetic,
            WHITE,
        );
        if let Some((highlight, direction)) = change
            && highlight > 0.0
        {
            let size = label_size * 0.36;
            let arrow_x = x + g.measure(label, label_font) as f64 + label_size * 0.85;
            let arrow_y = label_y - label_size * 0.32;
            let tip = size * 0.7 * direction;
            let mut path = Path::new();
            path.move_to((arrow_x - size) as f32, (arrow_y + tip) as f32);
            path.line_to((arrow_x + size) as f32, (arrow_y + tip) as f32);
            path.line_to(arrow_x as f32, (arrow_y - tip) as f32);
            path.close();
            g.alpha(highlight);
            g.fill(
                &path,
                &Paint::color(hex(if direction > 0.0 { UP_COLOR } else { DOWN_COLOR })),
            );
        }
        g.alpha(0.85 + 0.15 * change.map_or(0.0, |c| c.0));
        g.text(
            value,
            x as f32,
            value_y as f32,
            mont(700, value_size as f32),
            align,
            Base::Alphabetic,
            WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::group_digits;

    #[test]
    fn digits() {
        assert_eq!(group_digits(0), "000,000,000");
        assert_eq!(group_digits(12_345_678), "012,345,678");
        assert_eq!(group_digits(100_000_000), "100,000,000");
    }
}
