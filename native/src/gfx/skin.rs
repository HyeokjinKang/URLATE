//! gfx/skin.rs
//! Skin colours, in the JSON format of the web client.

use super::hex;
use crate::core::judge::Judge;
use femtovg::{Color, Paint};
use serde::Deserialize;

pub const DEFAULT: &str = include_str!("../../assets/Default.json");

#[derive(Clone, Debug, Deserialize)]
pub struct Stop {
    pub percentage: f32,
    pub color: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Part {
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    stops: Vec<Stop>,
    #[serde(default)]
    pub width: f32,
    pub outline: Option<Box<Part>>,
    pub indicator: Option<Box<Part>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Judges {
    pub perfect: Part,
    pub great: Part,
    pub good: Part,
    pub bad: Part,
    pub miss: Part,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Skin {
    pub cursor: Part,
    pub note: Vec<Part>,
    pub bullet: Part,
    pub judges: Judges,
}

impl Skin {
    pub fn parse(data: &str) -> Option<Skin> {
        serde_json::from_str(data).ok()
    }

    pub fn judge(&self, judge: Judge) -> &Part {
        match judge {
            Judge::Perfect => &self.judges.perfect,
            Judge::Great => &self.judges.great,
            Judge::Good => &self.judges.good,
            Judge::Bad => &self.judges.bad,
            Judge::Miss => &self.judges.miss,
        }
    }
}

impl Default for Skin {
    fn default() -> Skin {
        Skin::parse(DEFAULT).expect("embedded skin")
    }
}

impl Part {
    /// First and last colours.
    pub fn colors(&self) -> (Color, Color) {
        match (self.stops.first(), self.stops.last(), &self.color) {
            (Some(a), Some(b), _) => (hex(&a.color), hex(&b.color)),
            (_, _, Some(color)) => (hex(color), hex(color)),
            _ => (super::WHITE, super::WHITE),
        }
    }

    /// Paint of a shape of this half size drawn around the origin.
    pub fn paint(&self, size: f32) -> Paint {
        if self.stops.is_empty() {
            return Paint::color(self.colors().0);
        }
        Paint::linear_gradient_stops(
            -size,
            -size,
            size,
            size,
            self.stops.iter().map(|s| (s.percentage / 100.0, hex(&s.color))),
        )
    }
}
