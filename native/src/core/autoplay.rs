//! autoplay.rs
//! Cursor path planner of the auto play. Mirrors public/modules/autoplay.js.

use super::pattern::{BulletPos, Timing};
use super::sweep::Point;
use std::f64::consts::{PI, TAU};

const SAMPLE_MS: f64 = 8.0;
const HORIZON_MS: f64 = 3000.0;
const REPLAN_MS: f64 = 400.0;
const LEAD_MS: f64 = 35.0;
const REACTION_MS: f64 = 150.0;
const DIRECTIONS: usize = 16;
const RINGS: usize = 12;
const BENDS: [f64; 7] = [0.0, 0.2, -0.2, 0.45, -0.45, 0.8, -0.8];
const WAYPOINT_RADII: [f64; 3] = [3.0, 5.0, 8.0];
const WAYPOINT_ANGLES: usize = 8;

fn ease_out(u: f64) -> f64 {
    1.0 - (1.0 - u).powi(3)
}

fn clamp_point(x: f64, y: f64) -> Point {
    Point {
        x: x.clamp(-100.0, 100.0),
        y: y.clamp(-100.0, 100.0),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scale {
    pub sx: f64,
    pub sy: f64,
    pub bullet_radius: f64,
    pub note_radius: f64,
}

#[derive(Clone)]
struct Leg {
    from: Point,
    to: Point,
    start: f64,
    end: f64,
    nx: f64,
    ny: f64,
    bend: f64,
}

#[derive(Clone)]
struct Path {
    origin: Point,
    legs: Vec<Leg>,
    scale: Scale,
}

impl Path {
    fn at(&self, t: f64) -> Point {
        let mut p = self.origin;
        for s in &self.legs {
            if t < s.start {
                return p;
            }
            if t < s.end {
                let e = ease_out((t - s.start) / (s.end - s.start));
                let off = s.bend * (PI * e).sin();
                return clamp_point(
                    s.from.x + (s.to.x - s.from.x) * e + s.nx * off / self.scale.sx,
                    s.from.y + (s.to.y - s.from.y) * e + s.ny * off / self.scale.sy,
                );
            }
            p = s.to;
        }
        p
    }
}

struct Plan {
    target: Option<usize>,
    path: Path,
    check_at: f64,
}

struct Candidate {
    path: Path,
    penalty: f64,
}

struct Outcome {
    path: Path,
    cost: f64,
    fail_at: Option<f64>,
}

/// The note the cursor heads for.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub index: usize,
    pub beat: f64,
    pub at: Point,
}

pub struct Planner {
    plan: Option<Plan>,
    last: Option<Point>,
    rate: f64,
    scale: Scale,
}

impl Planner {
    pub fn new(scale: Scale, rate: f64) -> Planner {
        Planner {
            plan: None,
            last: None,
            rate,
            scale,
        }
    }

    pub fn set_scale(&mut self, scale: Scale) {
        if self.scale != scale {
            self.scale = scale;
            self.plan = None;
        }
    }

    pub fn hit(&mut self) {
        self.plan = None;
    }

    pub fn in_note(&self, point: Point, note: Point) -> bool {
        self.dist_sq(point, note) <= (self.scale.note_radius * 0.9).powi(2)
    }

    pub fn step(
        &mut self,
        beats: f64,
        timing: &Timing,
        cursor: Point,
        target: Option<Target>,
        due: bool,
        bullets_at: &dyn Fn(f64) -> Vec<BulletPos>,
    ) -> Point {
        let now = timing.ms_at(beats);
        let moved = self.last.is_none_or(|last| self.dist_sq(last, cursor) > 1.0);
        let index = target.map(|t| t.index);
        if moved
            || self
                .plan
                .as_ref()
                .is_none_or(|p| p.target != index || now >= p.check_at)
        {
            self.plan = Some(self.make_plan(now, timing, cursor, target, bullets_at));
        }

        let mut point = self.plan.as_ref().map_or(cursor, |p| p.path.at(now));
        let due_note = target.filter(|_| due).map(|t| t.at);
        if let Some(note) = due_note
            && !self.in_note(point, note)
        {
            point = note;
        }
        point = self.escape(point, &bullets_at(beats), due_note);
        self.last = Some(point);
        point
    }

    /* ---- Planning ---------------------------------------------------------- */

    fn make_plan(
        &self,
        now: f64,
        timing: &Timing,
        start: Point,
        target: Option<Target>,
        bullets_at: &dyn Fn(f64) -> Vec<BulletPos>,
    ) -> Plan {
        let goal = target.map_or(start, |t| t.at);
        let end = target.map_or(now + HORIZON_MS * self.rate, |t| timing.ms_at(t.beat).max(now));
        let horizon = end.min(now + HORIZON_MS * self.rate);

        let mut times = Vec::new();
        let mut t = now;
        while t < horizon {
            times.push(t);
            t += SAMPLE_MS * self.rate;
        }
        times.push(horizon);

        let r = self.scale.bullet_radius;
        let margin = (self.dist_sq(start, goal).sqrt() * 0.8).max(r * 8.0) + r * 4.0;
        let (mx, my) = (margin / self.scale.sx, margin / self.scale.sy);
        let (min_x, max_x) = (start.x.min(goal.x) - mx, start.x.max(goal.x) + mx);
        let (min_y, max_y) = (start.y.min(goal.y) - my, start.y.max(goal.y) + my);
        let bullets: Vec<Vec<BulletPos>> = times
            .iter()
            .map(|&t| {
                let mut list = bullets_at(timing.beat_at(t));
                list.retain(|b| b.x >= min_x && b.x <= max_x && b.y >= min_y && b.y <= max_y);
                list
            })
            .collect();

        let mut best: Option<Outcome> = None;
        for candidate in self.candidates(start, goal, now, end) {
            if let Some(result) = self.evaluate(candidate, &times, &bullets, best.as_ref())
                && Self::better(&result, best.as_ref())
            {
                best = Some(result);
            }
        }

        let (path, fail_at) = match best {
            Some(best) => (best.path, best.fail_at),
            None => (self.path(start, &[]), None),
        };
        let check_at = match fail_at {
            Some(fail) => (fail - REPLAN_MS * self.rate).max(now + REPLAN_MS / 2.0 * self.rate),
            None if horizon < end || target.is_none() => horizon - REPLAN_MS * self.rate,
            None => f64::INFINITY,
        };
        Plan {
            target: target.map(|t| t.index),
            path,
            check_at,
        }
    }

    fn candidates(&self, start: Point, goal: Point, now: f64, end: f64) -> Vec<Candidate> {
        let mut list = Vec::new();
        let span = end - now;
        let lead = (LEAD_MS * self.rate).min(span * 0.3);
        let arrive = end - lead;
        let length = self.dist_sq(start, goal).sqrt();
        let reach = length.max(self.scale.bullet_radius * 4.0);
        let base = self.duration(start, goal);

        let react = (REACTION_MS * self.rate).min(span * 0.2);
        let room = (arrive - now - react).max(0.0);
        let durations = [(room, 0.0), ((base * 1.5).min(room), 0.05), (base.min(room), 0.1)];
        for delay in [0.0, 0.25, 0.5, 1.0] {
            for (d, pace) in durations {
                let s = now + react + (room - d) * delay;
                for bend in BENDS {
                    list.push(Candidate {
                        path: self.path(start, &[(start, goal, s, s + d, bend * reach)]),
                        penalty: bend.abs() * 0.6 + delay * 0.4 + pace,
                    });
                }
            }
        }

        let r = self.scale.bullet_radius;
        for center in [goal, start] {
            for radius in WAYPOINT_RADII {
                for a in 0..WAYPOINT_ANGLES {
                    let angle = a as f64 / WAYPOINT_ANGLES as f64 * TAU;
                    let w = clamp_point(
                        center.x + angle.cos() * radius * r / self.scale.sx,
                        center.y + angle.sin() * radius * r / self.scale.sy,
                    );
                    let d1 = self.duration(start, w);
                    let d2 = self.duration(w, goal);
                    let detour = (self.dist_sq(start, w).sqrt() + self.dist_sq(w, goal).sqrt() - length) / (r * 80.0);
                    let room = arrive - now;
                    let k = if d1 + d2 > room { room / (d1 + d2) } else { 1.0 };
                    let s2 = arrive - d2 * k;
                    for leave_late in [false, true] {
                        let s1 = if leave_late {
                            now.max(s2 - d1 * k)
                        } else {
                            (now + REACTION_MS * self.rate).min(s2 - d1 * k)
                        };
                        list.push(Candidate {
                            path: self.path(start, &[(start, w, s1, s1 + d1 * k, 0.0), (w, goal, s2, arrive, 0.0)]),
                            penalty: 0.8 + detour + if leave_late { 0.0 } else { 0.05 },
                        });
                    }
                }
            }
        }
        list
    }

    fn evaluate(
        &self,
        candidate: Candidate,
        times: &[f64],
        bullets: &[Vec<BulletPos>],
        best: Option<&Outcome>,
    ) -> Option<Outcome> {
        let r = self.scale.bullet_radius;
        let hard_sq = (r * 1.3).powi(2);
        let safe = r * 3.5;
        let limit = best.filter(|b| b.fail_at.is_none()).map_or(f64::INFINITY, |b| b.cost);
        let mut cost = candidate.penalty;
        for (&t, list) in times.iter().zip(bullets) {
            let d2 = self.nearest_sq(candidate.path.at(t), list);
            if d2 <= hard_sq {
                return Some(Outcome {
                    path: candidate.path,
                    cost,
                    fail_at: Some(t),
                });
            }
            if d2 < safe * safe {
                cost += ((safe - d2.sqrt()) / safe).powi(2) * 0.05;
            }
            if cost >= limit {
                return None;
            }
        }
        Some(Outcome {
            path: candidate.path,
            cost,
            fail_at: None,
        })
    }

    fn better(a: &Outcome, b: Option<&Outcome>) -> bool {
        let Some(b) = b else { return true };
        match (a.fail_at, b.fail_at) {
            (None, Some(_)) => true,
            (Some(_), None) => false,
            (Some(x), Some(y)) if x != y => x > y,
            _ => a.cost < b.cost,
        }
    }

    fn duration(&self, from: Point, to: Point) -> f64 {
        let d = self.dist_sq(from, to).sqrt() / (self.scale.bullet_radius * 80.0);
        if d < 0.002 {
            0.0
        } else {
            (120.0 + 380.0 * d.sqrt()) * self.rate
        }
    }

    fn path(&self, origin: Point, legs: &[(Point, Point, f64, f64, f64)]) -> Path {
        let legs = legs
            .iter()
            .map(|&(from, to, start, end, bend)| {
                let px = (to.x - from.x) * self.scale.sx;
                let py = (to.y - from.y) * self.scale.sy;
                let len = px.hypot(py);
                let len = if len == 0.0 { 1.0 } else { len };
                Leg {
                    from,
                    to,
                    start,
                    end,
                    nx: -py / len,
                    ny: px / len,
                    bend,
                }
            })
            .collect();
        Path {
            origin,
            legs,
            scale: self.scale,
        }
    }

    /* ---- Fallback ---------------------------------------------------------- */

    fn escape(&self, point: Point, bullets: &[BulletPos], note: Option<Point>) -> Point {
        let hard_sq = (self.scale.bullet_radius * 1.15).powi(2);
        if self.nearest_sq(point, bullets) > hard_sq {
            return point;
        }
        let limit = note.map_or(f64::INFINITY, |_| self.scale.note_radius * 0.9);
        let center = note.unwrap_or(point);
        let step = self.scale.bullet_radius * 0.6;
        for ring in 1..=RINGS {
            let reach = ring as f64 * step;
            if reach > limit {
                break;
            }
            for d in 0..DIRECTIONS {
                let angle = d as f64 / DIRECTIONS as f64 * TAU;
                let p = clamp_point(
                    center.x + angle.cos() * reach / self.scale.sx,
                    center.y + angle.sin() * reach / self.scale.sy,
                );
                if self.nearest_sq(p, bullets) > hard_sq {
                    return p;
                }
            }
        }
        point
    }

    fn dist_sq(&self, a: Point, b: Point) -> f64 {
        let dx = (a.x - b.x) * self.scale.sx;
        let dy = (a.y - b.y) * self.scale.sy;
        dx * dx + dy * dy
    }

    fn nearest_sq(&self, point: Point, list: &[BulletPos]) -> f64 {
        list.iter()
            .map(|b| self.dist_sq(point, Point { x: b.x, y: b.y }))
            .fold(f64::INFINITY, f64::min)
    }
}
