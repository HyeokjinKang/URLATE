//! sweep.rs
//! Bullet hits along the cursor's path between two moments, independent of the frame rate.
//! Mirrors public/modules/sweep.js.

/// A still mouse sends no events, so a move after a longer silence is taken to start this long before it arrived.
const MAX_MOVE_MS: f64 = 16.0;
/// After a longer stall the path is dropped instead of judged.
const MAX_SWEEP_MS: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A corner of the path; u runs from 0 at its start to 1 at its end.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub u: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy)]
struct Move {
    t: f64,
    x: f64,
    y: f64,
}

#[derive(Default)]
pub struct CursorSweep {
    from: Option<(Move, f64)>,
    moves: Vec<Move>,
}

impl CursorSweep {
    pub fn reset(&mut self) {
        self.from = None;
        self.moves.clear();
    }

    pub fn moved(&mut self, t: f64, x: f64, y: f64) {
        if self.from.is_some() {
            self.moves.push(Move { t, x, y });
        }
    }

    /// Consume the path up to `t`. Returns the song position the path starts at and its corners.
    pub fn advance(&mut self, t: f64, song_ms: f64, cursor: Point) -> Option<(f64, Vec<Corner>)> {
        let (from, from_ms) = match self.from {
            Some((from, ms)) if t - from.t <= MAX_SWEEP_MS => (from, ms),
            _ => {
                self.from = Some((
                    Move {
                        t,
                        x: cursor.x,
                        y: cursor.y,
                    },
                    song_ms,
                ));
                self.moves.clear();
                return None;
            }
        };
        if t <= from.t {
            return None;
        }

        let mut points = vec![from];
        let mut used = 0;
        while used < self.moves.len() && self.moves[used].t <= t {
            let m = self.moves[used];
            let last = points[points.len() - 1];
            let at = m.t.max(last.t);
            if at - last.t > MAX_MOVE_MS {
                points.push(Move {
                    t: at - MAX_MOVE_MS,
                    x: last.x,
                    y: last.y,
                });
            }
            points.push(Move { t: at, x: m.x, y: m.y });
            used += 1;
        }
        self.moves.drain(..used);
        let end = if self.moves.is_empty() {
            cursor
        } else {
            let last = points[points.len() - 1];
            Point { x: last.x, y: last.y }
        };
        points.push(Move { t, x: end.x, y: end.y });

        self.from = Some((Move { t, x: end.x, y: end.y }, song_ms));
        let span = t - from.t;
        Some((
            from_ms,
            points
                .iter()
                .map(|p| Corner {
                    u: (p.t - from.t) / span,
                    x: p.x,
                    y: p.y,
                })
                .collect(),
        ))
    }
}

/// Smallest s in [0, 1] where the point moving from a to b is within `radius` of the origin.
fn enter_circle(ax: f64, ay: f64, bx: f64, by: f64, radius: f64) -> Option<f64> {
    let c = ax * ax + ay * ay - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }
    let (dx, dy) = (bx - ax, by - ay);
    let a = dx * dx + dy * dy;
    let b = ax * dx + ay * dy;
    let disc = b * b - a * c;
    if b >= 0.0 || disc < 0.0 {
        return None;
    }
    let s = (-b - disc.sqrt()) / a;
    (s <= 1.0).then_some(s)
}

/// The part of the path during which a bullet exists and its position at both ends.
pub struct BulletSpan {
    pub u0: f64,
    pub u1: f64,
    pub from: Point,
    pub to: Point,
}

pub struct Hit {
    pub u: f64,
    pub cursor: Point,
    pub bullet: Point,
}

fn lerp(a: Point, b: Point, k: f64) -> Point {
    Point {
        x: a.x + (b.x - a.x) * k,
        y: a.y + (b.y - a.y) * k,
    }
}

/// First moment the cursor path touches a bullet that moves in a straight line.
/// `radius` is in x units and `aspect` is the height of a y unit in x units.
pub fn first_hit(points: &[Corner], span: &BulletSpan, radius: f64, aspect: f64) -> Option<Hit> {
    let bullet_at = |u: f64| {
        let k = if span.u1 > span.u0 {
            (u - span.u0) / (span.u1 - span.u0)
        } else {
            0.0
        };
        lerp(span.from, span.to, k)
    };
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let start = a.u.max(span.u0);
        let end = b.u.min(span.u1);
        if start > end {
            continue;
        }
        let cursor_at = |u: f64| {
            let k = if b.u > a.u { (u - a.u) / (b.u - a.u) } else { 1.0 };
            lerp(Point { x: a.x, y: a.y }, Point { x: b.x, y: b.y }, k)
        };
        let (c0, c1) = (cursor_at(start), cursor_at(end));
        let (b0, b1) = (bullet_at(start), bullet_at(end));
        let Some(s) = enter_circle(
            c0.x - b0.x,
            (c0.y - b0.y) * aspect,
            c1.x - b1.x,
            (c1.y - b1.y) * aspect,
            radius,
        ) else {
            continue;
        };
        let u = start + (end - start) * s;
        return Some(Hit {
            u,
            cursor: cursor_at(u),
            bullet: bullet_at(u),
        });
    }
    None
}
