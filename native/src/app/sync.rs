//! app/sync.rs
//! Tuning of the audio offset by tapping, and of the picture against the sound.

use super::ui::Rect;
use super::{App, Panel, svg, ui};
use crate::gfx::{Base, WHITE, hex, metro, mont};
use crate::net::CDN;
use femtovg::{Align, Paint, Path, Solidity};
use std::f32::consts::PI;
use std::time::Instant;

const BEAT_MS: f64 = 60000.0 / 110.0; // of offset.ogg
const TAPS: usize = 10;
const TAP_JUMP_MS: f64 = 50.0;
const RATES: [f64; 4] = [0.5, 1.0, 1.5, 2.0];

pub struct Sync {
    input: bool,
    was_input: bool,
    taps: Vec<f64>,
    rate: f64,
}

impl Default for Sync {
    fn default() -> Sync {
        Sync {
            input: false,
            was_input: false,
            taps: vec![],
            rate: 1.0,
        }
    }
}

impl Sync {
    pub fn key(&mut self, down: bool) {
        self.input = down;
    }
}

/// Distance from the nearest beat, in ms of real time. Late is positive.
fn beat_distance(song_ms: f64, rate: f64) -> f64 {
    let position = song_ms.rem_euclid(BEAT_MS);
    (if position <= BEAT_MS / 1.5 {
        position
    } else {
        position - BEAT_MS
    }) / rate
}

impl App {
    pub(super) fn sync_opened(&mut self) {
        self.sync = Sync::default();
    }

    fn sync_song_ms(&mut self) -> f64 {
        self.audio.song_ms(Instant::now())
    }

    fn keep_sync_music(&mut self) {
        let url = format!("{CDN}/tracks/offset.ogg");
        let rate = self.sync.rate;
        if let Some(clip) = self.clip(&url, rate) {
            let key = format!("{url}#{rate}");
            if self.playing_music.as_ref() != Some(&key) {
                self.audio.play(clip, 0.0, true, 0.0);
                self.playing_music = Some(key.clone());
            }
            self.music = Some(key);
        }
    }

    /// Brings back the music of the menus.
    pub(super) fn end_sync(&mut self) {
        self.music = Some(match self.select.song {
            Some(i) => format!("{CDN}/tracks/preview/{}.ogg", self.tracks[i].file),
            None => self.theme_url(),
        });
    }

    fn tap(&mut self, remain: f64) {
        let taps = &mut self.sync.taps;
        if taps.last().is_some_and(|last| (last - remain).abs() >= TAP_JUMP_MS) {
            taps.clear();
        }
        taps.push(remain.trunc());
        let recent = &taps[taps.len().saturating_sub(TAPS)..];
        let average = recent.iter().sum::<f64>() / recent.len() as f64;
        self.store.settings.sound.offset = average.trunc();
    }

    /* ---- Shared layout ------------------------------------------------------ */

    /// Draws the preview card. Returns the frame of the picture and the area of the control card.
    fn sync_layout(&mut self, title: [&str; 3], note: &str) -> (Rect, Rect) {
        let d = self.dim();
        let (left, right) = (d.vw(5.0), d.vw(95.0));
        let gap = d.vw(2.0);
        let wide = (right - left - gap) * 0.6;
        let pad = d.vw(2.2);
        let frame = Rect::new(left + pad, d.vh(28.0), wide - pad * 2.0, (wide - pad * 2.0) / 3.0);
        let card = Rect::new(left, d.vh(16.0), wide, frame.bottom() + d.vh(3.0) - d.vh(16.0));
        let controls = Rect::new(card.right() + gap, card.y, right - card.right() - gap, d.vh(46.0));
        for r in [card, controls] {
            self.shadow(r, d.vh(1.0), 0.1);
            self.g.round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(WHITE));
        }
        let mut x = frame.x;
        for (i, key) in title.into_iter().enumerate().filter(|(_, key)| !key.is_empty()) {
            let font = mont(if i == 1 { 700 } else { 500 }, d.vh(2.4));
            let text = self.text(key);
            self.g.text(
                &text,
                x,
                card.y + d.vh(4.0),
                font,
                Align::Left,
                Base::Middle,
                hex("#404040"),
            );
            x += self.g.measure(&text, font) + if text.ends_with(' ') { d.vh(0.6) } else { 0.0 };
        }
        let note = self.text(note);
        let small = mont(500, d.vh(1.6));
        self.g.text(
            &note,
            frame.x,
            card.y + d.vh(7.4),
            small,
            Align::Left,
            Base::Middle,
            hex("#9b9b9b"),
        );
        self.g
            .rect(frame.x, card.y + d.vh(9.6), frame.w, 1.0, &Paint::color(hex("#efefef")));
        self.g.round_rect(
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            d.vh(1.0),
            &Paint::color(hex("#f5f5f5")),
        );
        (frame, controls)
    }

    /// Draws the value, the steppers and the reset button. Returns the change of the value, or `None` to reset.
    fn sync_controls(&mut self, r: Rect, value: &str, label: &str, step: f64, tappable: bool) -> Option<f64> {
        let d = self.dim();
        let pad = d.vw(2.2);
        let big = Rect::new(r.x + pad, r.y + pad, r.w - pad * 2.0, d.vh(13.0));
        let fill = if tappable && self.ui.hover(big) {
            "#222222"
        } else {
            "#373737"
        };
        self.g
            .round_rect(big.x, big.y, big.w, big.h, d.vh(1.0), &Paint::color(hex(fill)));
        let (cx, cy) = big.center();
        self.g
            .text(value, cx, cy, metro(700, d.vh(5.0)), Align::Center, Base::Middle, WHITE);
        if tappable {
            self.ui.click(big);
            if self.ui.is_held(big) {
                self.sync.input = true;
            } else if self.sync.was_input && self.ui.hover(big) {
                self.sync.input = false;
            }
        }

        let mut change = Some(0.0);
        let size = d.vh(4.8);
        let mut y = big.bottom() + d.vh(1.0);
        for (row, label) in [label, "speed"].into_iter().enumerate() {
            self.g.rect(big.x, y, big.w, 1.0, &Paint::color(hex("#efefef")));
            let cy = y + d.vh(3.6);
            let label = self.text(label);
            let font = mont(500, d.vh(2.0));
            self.g
                .text(&label, big.x, cy, font, Align::Left, Base::Middle, hex("#606060"));
            let plus = Rect::new(big.right() - size, cy - size / 2.0, size, size);
            let between = if row == 1 { d.vh(8.0) } else { d.vh(1.0) };
            let minus = plus.at(plus.x - size - between, plus.y);
            for (b, icon, sign) in [(minus, svg!("minus"), -1.0), (plus, svg!("plus"), 1.0)] {
                let fill = if self.ui.hover(b) { "#e6e6e6" } else { "#f2f2f2" };
                self.g
                    .round_rect(b.x, b.y, b.w, b.h, d.vh(1.0), &Paint::color(hex(fill)));
                self.draw_icon(icon, b.x + size * 0.25, b.y + size * 0.25, size * 0.5);
                if self.ui.click(b) {
                    if row == 0 {
                        change = Some(step * sign);
                    } else {
                        let at = RATES.iter().position(|r| *r == self.sync.rate).unwrap_or(1) as f64 + sign;
                        self.sync.rate = RATES[at.clamp(0.0, RATES.len() as f64 - 1.0) as usize];
                        self.sync.taps.clear();
                    }
                }
            }
            if row == 1 {
                let shown = format!("{}x", self.sync.rate);
                let x = (minus.right() + plus.x) / 2.0;
                self.g.text(
                    &shown,
                    x,
                    cy,
                    mont(700, d.vh(1.8)),
                    Align::Center,
                    Base::Middle,
                    hex("#404040"),
                );
            }
            y += d.vh(7.2);
        }
        let reset = self.text("reset");
        if self.button(Rect::new(big.x, y + d.vh(1.6), big.w, d.vh(4.8)), &reset, ui::RED) {
            change = None;
        }
        change
    }

    /* ---- Offset ------------------------------------------------------------- */

    pub(super) fn draw_offset(&mut self) {
        self.keep_sync_music();
        self.draw_paper("option-art", "offset_setting", Panel::Offset);
        let titles = [
            "offset_description_before",
            "offset_description_strong",
            "offset_description_after",
        ];
        let (frame, controls) = self.sync_layout(titles, "offset_sub_description");
        let offset = self.store.settings.sound.offset;
        let value = if offset == 0.0 {
            "TAP".to_string()
        } else {
            format!("{offset}ms")
        };
        match self.sync_controls(controls, &value, "offset", 5.0, true) {
            Some(change) => self.store.settings.sound.offset += change,
            None => {
                self.store.settings.sound.offset = 0.0;
                self.sync.taps.clear();
            }
        }
        let remain = beat_distance(self.sync_song_ms(), self.sync.rate);
        if self.sync.input && !self.sync.was_input && self.audio.playing() {
            self.tap(remain);
        }
        self.sync.was_input = self.sync.input;

        let offset = self.store.settings.sound.offset;
        let big = frame.h * 0.26;
        let small = frame.h * 0.09;
        let y = frame.y + frame.h * 0.42;
        let x = frame.x + frame.w * 0.28;
        let (input, label) = (self.text("input"), self.text("offset"));
        self.sync_circle(x - big * 1.2, y, big, self.sync.input, &input, frame.h);
        self.sync_circle(x + big * 1.2, y, big, (remain - offset).abs() <= 25.0, &label, frame.h);
        for (i, ms) in [-50.0, 0.0, 50.0].into_iter().enumerate() {
            let x = frame.x + frame.w * 0.72 + (i as f32 - 1.0) * small * 3.6;
            self.sync_circle(x, y, small, (remain - ms).abs() <= 25.0, &format!("{ms}ms"), frame.h);
        }
    }

    fn sync_circle(&mut self, x: f32, y: f32, r: f32, filled: bool, label: &str, height: f32) {
        let color = if filled { hex("#373737") } else { WHITE };
        self.g.circle(x, y, r, &Paint::color(color));
        self.g
            .ring(x, y, r, (height * 0.01).max(2.0), &Paint::color(hex("#373737")));
        let font = mont(600, (height * 0.06).round());
        self.g.text(
            label,
            x,
            y + r + height * 0.1,
            font,
            Align::Center,
            Base::Middle,
            hex("#606060"),
        );
    }

    /* ---- Visual sync -------------------------------------------------------- */

    pub(super) fn visual_sync_key(&mut self, code: &str) {
        match code {
            "ArrowUp" => self.store.settings.display.offset += 1.0,
            "ArrowDown" => self.store.settings.display.offset -= 1.0,
            _ => {}
        }
    }

    pub(super) fn draw_visual_sync(&mut self) {
        self.keep_sync_music();
        self.draw_paper("option-art", "visual_sync_setting", Panel::VisualSync);
        let titles = ["", "visual_sync_description_strong", "visual_sync_description_after"];
        let (frame, controls) = self.sync_layout(titles, "visual_sync_sub_description");
        let value = format!("{}ms", self.store.settings.display.offset);
        match self.sync_controls(controls, &value, "sync", 10.0, false) {
            Some(change) => self.store.settings.display.offset += change,
            None => self.store.settings.display.offset = 0.0,
        }
        let seek = self.sync_song_ms() + self.store.settings.display.offset * self.sync.rate;
        let cycle = BEAT_MS * 2.0;
        let progress = (seek.rem_euclid(cycle) / cycle * 100.0).clamp(0.0, 100.0) as f32;

        let (cx, cy) = frame.center();
        let r = frame.h * 0.2;
        let paint = Paint::color(hex("#373737"));
        let mut path = Path::new();
        path.arc(cx, cy, r, 1.5 * PI, 1.5 * PI + progress / 50.0 * PI, Solidity::Hole);
        self.g.stroke(&path, &paint, (r * 0.12).max(2.0));
        self.g.circle(cx, cy, r / 100.0 * progress, &paint);
        self.g.alpha(0.2 * (progress as f64 * 2.0).min(100.0) / 100.0);
        self.g.circle(cx, cy, r, &paint);
        self.g.alpha(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_is_signed() {
        assert_eq!(beat_distance(BEAT_MS * 4.0 + 30.0, 1.0).round(), 30.0);
        assert_eq!(beat_distance(BEAT_MS * 4.0 - 30.0, 1.0).round(), -30.0);
        assert_eq!(beat_distance(BEAT_MS * 4.0 - 30.0, 2.0).round(), -15.0);
    }
}
