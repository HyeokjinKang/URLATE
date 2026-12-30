//! effects.rs
//! Particle data and lifetimes. Mirrors public/modules/factory.js and constants.js.

use super::judge::Judge;
use std::f64::consts::{PI, TAU};

pub const EXPLODE_COUNT: usize = 3;
pub const EXPLODE_SPEED: f64 = 30.0;
pub const EXPLODE_LIFETIME: f64 = 1000.0;
pub const EXPLODE_SIZE: f64 = 6.0;
pub const CLICK_LIFETIME: f64 = 500.0;
pub const NOTE_CLICK_LIFETIME: f64 = 800.0;
pub const NOTE_HIT_LIFETIME: f64 = 990.0;
pub const HOLD_PRESS_LIFETIME: f64 = 300.0;
pub const HOLD_TICK_LIFETIME: f64 = 320.0;
pub const MOTE_INTERVAL: f64 = 70.0;
pub const MOTE_LIFETIME: f64 = 420.0;
pub const JUDGE_LIFETIME: f64 = 700.0;
pub const FINAL_LIFETIME: f64 = 2000.0;

const DUST_COUNT: usize = 12;
const DUST_RISE: f64 = 0.7;
const FLICK_DUST_COUNT: usize = 6;
const FLICK_DUST_CONE: f64 = 0.7;
const SPARK_COUNT: usize = 10;

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }

    /// Uniform in [0, 1).
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, min: f64, max: f64) -> f64 {
        min + self.next() * (max - min)
    }
}

#[derive(Clone, Debug)]
pub struct Explosion {
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    pub created: f64,
}

pub fn explosions(out: &mut Vec<Explosion>, rng: &mut Rng, now: f64, x: f64, y: f64) {
    for _ in 0..EXPLODE_COUNT {
        let angle = rng.range(0.0, TAU);
        let distance = EXPLODE_SPEED * rng.range(0.8, 1.2);
        out.push(Explosion {
            x,
            y,
            dx: angle.cos() * distance,
            dy: angle.sin() * distance,
            created: now,
        });
    }
}

#[derive(Clone, Debug)]
pub struct Dust {
    pub delay: f64,
    pub life: f64,
    pub angle: f64,
    pub speed: f64,
    pub size: f64,
    pub phase: f64,
    pub color: usize,
}

#[derive(Clone, Debug)]
pub struct Spark {
    pub angle: f64,
    pub speed: f64,
    pub length: f64,
    pub delay: f64,
    pub life: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Click,
    Hit,
    Tick,
    Release,
}

#[derive(Clone, Debug)]
pub struct Click {
    pub stage: Stage,
    pub x: f64,
    pub y: f64,
    pub judge: Judge,
    pub kind: u8,
    pub direction: i32,
    pub created: f64,
    pub life: f64,
    pub rise: f64,
    pub dust: Vec<Dust>,
    pub sparks: Vec<Spark>,
}

fn dust(rng: &mut Rng, count: usize, from: f64, to: f64) -> Vec<Dust> {
    (0..count)
        .map(|_| Dust {
            delay: rng.range(0.0, 40.0),
            life: rng.range(600.0, 950.0),
            angle: rng.range(from, to),
            speed: rng.range(3.0, 7.5),
            size: rng.range(0.05, 0.1),
            phase: rng.range(0.0, TAU),
            color: (rng.next() * 3.0) as usize,
        })
        .collect()
}

impl Click {
    fn new(stage: Stage, now: f64, x: f64, y: f64, judge: Judge, kind: u8, life: f64) -> Click {
        Click {
            stage,
            x,
            y,
            judge,
            kind,
            direction: 1,
            created: now,
            life,
            rise: DUST_RISE,
            dust: vec![],
            sparks: vec![],
        }
    }

    pub fn empty(now: f64, x: f64, y: f64) -> Click {
        Click::new(Stage::Click, now, x, y, Judge::Miss, 0, CLICK_LIFETIME)
    }

    pub fn hit(rng: &mut Rng, now: f64, x: f64, y: f64, kind: u8, judge: Judge, direction: i32) -> Click {
        let mut click = Click::new(Stage::Hit, now, x, y, judge, kind, NOTE_HIT_LIFETIME);
        click.direction = direction;
        if judge == Judge::Miss {
            click.life = NOTE_CLICK_LIFETIME;
        } else if kind == 1 {
            let angle = if direction > 0 { -PI / 2.0 } else { PI / 2.0 };
            click.rise = 0.0;
            click.dust = dust(rng, FLICK_DUST_COUNT, angle - FLICK_DUST_CONE, angle + FLICK_DUST_CONE);
        } else if kind == 2 {
            click.life = HOLD_PRESS_LIFETIME;
        } else {
            click.dust = dust(rng, DUST_COUNT, 0.0, TAU);
        }
        click
    }

    pub fn hold_tick(now: f64, x: f64, y: f64, judge: Judge) -> Click {
        Click::new(Stage::Tick, now, x, y, judge, 2, HOLD_TICK_LIFETIME)
    }

    pub fn hold_release(rng: &mut Rng, now: f64, x: f64, y: f64, judge: Judge) -> Click {
        let mut click = Click::new(Stage::Release, now, x, y, judge, 2, NOTE_HIT_LIFETIME);
        click.dust = dust(rng, DUST_COUNT, 0.0, TAU);
        click.sparks = (0..SPARK_COUNT)
            .map(|i| Spark {
                angle: i as f64 / SPARK_COUNT as f64 * TAU + rng.range(-0.2, 0.2),
                speed: rng.range(6.0, 10.0),
                length: rng.range(0.5, 0.9),
                delay: rng.range(0.0, 25.0),
                life: rng.range(300.0, 420.0),
            })
            .collect();
        click
    }
}

#[derive(Clone, Debug)]
pub struct JudgeText {
    pub x: f64,
    pub y: f64,
    pub judge: Judge,
    pub late: Option<bool>,
    pub created: f64,
}

#[derive(Clone, Debug)]
pub struct Mote {
    pub created: f64,
    pub angle: f64,
}
