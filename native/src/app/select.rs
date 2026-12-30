//! app/select.rs
//! Song selection with the album backdrop, the visualizer and the online ranking of a song.

use super::ui::{Rect, Scroll};
use super::{Answer, App, svg};
use crate::backdrop::{IDLE, LEAVE};
use crate::gfx::{BLACK, Base, Picture, WHITE, hex, metro, white};
use crate::net::{API, CDN};
use femtovg::{Align, Paint, Path};

const SETTLE_MS: f64 = 200.0;
const CROSSFADE_MS: f64 = 150.0;
const LEAVE_MS: f64 = 2000.0;
const RANK_FADE_MS: f32 = 300.0;
const GUEST: &str = "-----"; // stands in the ranking address where the web game sends the name of the player

const BARS: usize = 178;
const BAR_MIN_HZ: f32 = 20.0;
const BAR_MAX_HZ: f32 = 4186.0;
const BAR_FLOOR_DB: f32 = -75.0;
const BAR_CEIL_DB: f32 = -30.0;
const BAR_RELEASE_MS: f32 = 120.0;
const BAR_OPACITY: f32 = 0.1236;
const SPECTRUM_BINS: usize = 256;
const BIN_HZ: f32 = 48000.0 / 2048.0;

#[derive(Default)]
pub struct Select {
    pub song: Option<usize>,
    selected_at: f64,
    settled: bool,
    scroll: Scroll,
    rank_scroll: Scroll,
    rank_open: bool,
    leaving: Option<f64>,
    levels: Vec<f32>,
    last_bars: f64,
    shown: Option<(Picture, Picture)>,
    previous: Option<Picture>,
    shown_at: f64,
}

impl Select {
    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    /// Comes back from a song.
    pub fn come_back(&mut self) {
        self.leaving = None;
    }

    pub fn close_rank(&mut self) -> bool {
        std::mem::take(&mut self.rank_open)
    }
}

fn density(value: &serde_json::Value, key: &str) -> [f64; 3] {
    let text = value["info"][0][key].as_str().unwrap_or_default();
    serde_json::from_str(text).unwrap_or_default()
}

fn plain(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

impl App {
    fn title_of(&self, i: usize) -> String {
        let track = &self.tracks[i];
        if self.store.settings.general.detail_lang == "original" {
            &track.original_name
        } else {
            &track.name
        }
        .clone()
    }

    pub(super) fn song_name(&self) -> String {
        self.select
            .song
            .map_or("URLATE Theme".to_string(), |i| self.title_of(i))
    }

    /* ---- Choices ------------------------------------------------------------ */

    pub(super) fn select_loaded(&mut self) {
        self.sort_tracks();
    }

    fn sort_tracks(&mut self) {
        let selected = self.select.song.map(|i| self.tracks[i].file.clone());
        let choices = &self.store.settings.choices;
        let difficulty = choices.difficulty;
        self.tracks.sort_by_key(|t| t.name.to_lowercase());
        match choices.sort {
            1 => self.tracks.sort_by_key(|t| t.producer.to_lowercase()),
            2 => self.tracks.sort_by_key(|t| t.levels[difficulty]),
            3 => self.tracks.sort_by(|a, b| a.bpm.total_cmp(&b.bpm)),
            _ => {}
        }
        self.select.song = selected.and_then(|file| self.tracks.iter().position(|t| t.file == file));
        self.reveal_song();
    }

    fn reveal_song(&mut self) {
        let row = self.dim().vh(10.0);
        if let Some(i) = self.select.song {
            self.select
                .scroll
                .reveal(row * i as f32, row * (i + 1) as f32, self.dim().vh(68.0));
        }
    }

    pub(super) fn select_opened(&mut self) {
        self.select.leaving = None;
        self.select.rank_open = false;
        if self.select.song.is_none() && !self.tracks.is_empty() {
            let saved = &self.store.settings.choices.song;
            let index = self.tracks.iter().position(|t| t.file == *saved);
            let playable = || self.tracks.iter().position(|t| t.levels.iter().any(|&l| l > 0));
            self.select_song(index.or_else(playable).unwrap_or(0));
            self.select.scroll.jump();
        }
    }

    fn select_song(&mut self, i: usize) {
        if self.select.leaving.is_some() {
            return;
        }
        if self.select.song == Some(i) {
            self.play_selected();
            return;
        }
        self.select.song = Some(i);
        self.select.selected_at = self.now;
        self.select.settled = false;
        self.select.rank_scroll = Scroll::default();
        self.store.settings.choices.song = self.tracks[i].file.clone();
        self.reveal_song();
    }

    fn play_selected(&mut self) {
        let Some(i) = self.select.song else { return };
        if self.tracks[i].levels[self.store.settings.choices.difficulty] == 0 {
            self.open_dialog("not_available", Answer::None);
            return;
        }
        self.select.leaving = Some(self.now);
        self.select.rank_open = false;
        self.music = None;
        self.store.save();
        let auto = self.store.settings.choices.auto_play;
        let file = self.tracks[i].file.clone();
        self.prepare_play(&file, self.store.settings.choices.difficulty, auto);
    }

    fn set_difficulty(&mut self, difficulty: usize) {
        self.store.settings.choices.difficulty = difficulty;
        self.select.rank_scroll = Scroll::default();
        if self.store.settings.choices.sort == 2 {
            self.sort_tracks();
        }
    }

    fn set_rate(&mut self, rate: f64) {
        self.store.settings.choices.rate = (rate.clamp(0.5, 2.0) * 10.0).round() / 10.0;
    }

    pub(super) fn select_key(&mut self, code: &str, label: &str, repeat: bool) {
        if self.select.leaving.is_some() {
            return;
        }
        let last = self.tracks.len().saturating_sub(1);
        match (code, self.select.song) {
            ("ArrowUp", Some(i)) if i > 0 => self.select_song(i - 1),
            ("ArrowDown", Some(i)) if i < last => self.select_song(i + 1),
            _ if repeat => {}
            ("Tab", _) => self.set_difficulty((self.store.settings.choices.difficulty + 1) % 3),
            ("Enter" | "NumpadEnter", Some(_)) => self.play_selected(),
            ("F2", _) => self.select.rank_open = !self.select.rank_open,
            ("Slash", _) => self.open_dialog("medal_description", Answer::None),
            _ if label == "?" => self.open_dialog("medal_description", Answer::None),
            _ => {}
        }
    }

    fn ranking_url(&self) -> Option<String> {
        let track = &self.tracks[self.select.song?];
        let difficulty = self.store.settings.choices.difficulty + 1;
        Some(format!("{API}/records/{}/{difficulty}/record/DESC/{GUEST}", track.file))
    }

    /// Loads what the selected song needs once the selection rests.
    fn update_select(&mut self) {
        let Some(i) = self.select.song else { return };
        if self.now - self.select.selected_at >= SETTLE_MS && !self.select.settled {
            self.select.settled = true;
        }
        let file = self.tracks[i].file.clone();
        if self.select.settled && self.select.leaving.is_none() {
            self.music = Some(format!("{CDN}/tracks/preview/{file}.ogg"));
        }
        if self.select.settled
            && let Some(url) = self.ranking_url()
            && self.tracks[i].levels[self.store.settings.choices.difficulty] > 0
        {
            self.json(&url);
        }
        let album = self.album_url(&file);
        if let Some(pictures) = self.backdrop(&album)
            && self.select.shown != Some(pictures)
        {
            self.select.previous = self.select.shown.map(|p| p.0);
            self.select.shown = Some(pictures);
            self.select.shown_at = self.now;
        }
    }

    /* ---- Backdrop ----------------------------------------------------------- */

    pub(super) fn draw_backdrop(&mut self, picture: Picture, scale: f32, light: f32) {
        let d = self.dim();
        let (w, h) = (d.w * scale, d.h * scale);
        self.g.alpha(light as f64);
        self.g.image(picture, (d.w - w) / 2.0, (d.h - h) / 2.0, w, h);
        self.g.alpha(1.0);
    }

    fn draw_select_backdrop(&mut self) -> f32 {
        let d = self.dim();
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(BLACK));
        let Some((idle, leave)) = self.select.shown else {
            return 1.0;
        };
        if let Some(at) = self.select.leaving {
            let p = ((self.now - at) / LEAVE_MS).clamp(0.0, 1.0) as f32;
            let p = 1.0 - (1.0 - p).powi(5);
            let light = (IDLE.light + (1.0 - IDLE.light) * p) * LEAVE.light;
            self.draw_backdrop(leave, IDLE.scale + (LEAVE.scale - IDLE.scale) * p, light);
            return 1.0 - p;
        }
        let fade = ((self.now - self.select.shown_at) / CROSSFADE_MS).clamp(0.0, 1.0) as f32;
        if fade < 1.0
            && let Some(previous) = self.select.previous
        {
            self.draw_backdrop(previous, IDLE.scale, IDLE.light * (1.0 - fade));
        }
        self.draw_backdrop(idle, IDLE.scale, IDLE.light * fade);
        1.0
    }

    fn draw_bars(&mut self, opacity: f32) {
        let d = self.dim();
        let spectrum = self.audio.spectrum(SPECTRUM_BINS);
        let volume = self.store.settings.sound.volume.music.max(1e-3) as f32;
        let offset = 20.0 * volume.log10();
        let decay = (-(self.now - self.select.last_bars) as f32 / BAR_RELEASE_MS).exp();
        self.select.last_bars = self.now;
        self.select.levels.resize(BARS, 0.0);
        let width = d.w / BARS as f32;
        let tall = d.h / 4.0;
        let mut path = Path::new();
        for (i, level) in self.select.levels.iter_mut().enumerate() {
            let hz = BAR_MIN_HZ + (BAR_MAX_HZ - BAR_MIN_HZ) / BARS as f32 * (i as f32 + 0.5);
            let bin = (hz / BIN_HZ).min(SPECTRUM_BINS as f32 - 2.0);
            let low = bin as usize;
            let ratio = |db: f32| ((db - offset - BAR_FLOOR_DB) / (BAR_CEIL_DB - BAR_FLOOR_DB)).clamp(0.0, 1.0);
            let value = ratio(spectrum[low]) + (ratio(spectrum[low + 1]) - ratio(spectrum[low])) * (bin - low as f32);
            *level = (value * value).max(*level * decay);
            let height = *level * tall + 0.01;
            let x = width * (i as f32 + 0.5);
            path.move_to(x, 0.0);
            path.line_to(x, height);
            path.move_to(d.w - x, d.h);
            path.line_to(d.w - x, d.h - height);
        }
        let paint = Paint::color(white(BAR_OPACITY * opacity)).with_line_cap(femtovg::LineCap::Round);
        self.g.stroke(&path, &paint, width / 2.0);
    }

    /* ---- Screen ------------------------------------------------------------- */

    pub(super) fn draw_select(&mut self) {
        self.update_select();
        let bars = self.draw_select_backdrop();
        self.draw_bars(bars);
        if let Some(at) = self.select.leaving {
            let p = ((self.now - at) / LEAVE_MS) as f32;
            self.ui.enabled = false;
            self.g.opacity = (1.0 - p * 1.6).clamp(0.0, 1.0).powi(2);
            self.g.alpha(1.0);
            self.draw_select_contents();
            self.g.opacity = 1.0;
            self.g.alpha(1.0);
            if p >= 1.0 {
                self.enter_play();
            }
            return;
        }
        self.draw_select_contents();
    }

    fn draw_select_contents(&mut self) {
        let d = self.dim();
        let enabled = self.ui.enabled;
        let rank = self.ui.ease(
            "rank-panel",
            if self.select.rank_open { 1.0 } else { 0.0 },
            RANK_FADE_MS,
        );
        let panel = Rect::new(d.vw(6.0), d.vh(12.0), d.vw(48.0), d.vh(64.0));
        self.ui.enabled = enabled && !(self.select.rank_open && panel.contains(self.ui.mouse));

        if let Some(tracks) = self.pictures.get("tracks").copied() {
            let h = d.vh(5.0);
            let w = h * tracks.w / tracks.h;
            self.g.image(tracks, d.vw(5.0), d.vh(4.5), w, h);
            let x = d.vw(5.0) + w + d.vh(1.0);
            self.g.rect(x, d.vh(7.1), d.vh(0.2), d.vh(2.0), &Paint::color(WHITE));
            let (bold, normal) = (metro(700, d.vh(2.0)), metro(400, d.vh(2.0)));
            let y = d.vh(8.1);
            self.g
                .text("Official", x + d.vh(1.1), y, bold, Align::Left, Base::Middle, WHITE);
            let width = self.g.measure("Official", bold);
            self.g.text(
                "Pattern",
                x + d.vh(1.6) + width,
                y,
                normal,
                Align::Left,
                Base::Middle,
                WHITE,
            );
        }
        if self.close_button(true) {
            self.close(super::Panel::Select);
        }
        if let Some(i) = self.select.song {
            self.draw_song(i);
        }
        self.draw_song_list();
        self.ui.enabled = enabled;
        if rank > 0.0 {
            let before = self.g.opacity;
            self.g.opacity = before * rank;
            self.g.alpha(1.0);
            self.draw_song_ranking(panel);
            self.g.opacity = before;
            self.g.alpha(1.0);
        }
        if self.net.is_busy() && self.select.leaving.is_none() {
            self.spinner(d.w - d.vw(3.0), d.h - d.vh(4.5), white(0.8));
        }
    }

    fn draw_song(&mut self, i: usize) {
        let d = self.dim();
        let difficulty = self.store.settings.choices.difficulty;
        let (file, producer, levels, track_bpm) = {
            let track = &self.tracks[i];
            (track.file.clone(), track.producer.clone(), track.levels, track.bpm)
        };
        let record = self.store.record(&file, difficulty);
        let (left, split, right) = (d.vw(6.0), d.vw(34.8), d.vw(54.0));

        // Title and score
        let title = self.title_of(i);
        let mut size = d.vh(5.0);
        while self.g.measure(&title, metro(400, size)) > d.vw(27.0) && size > d.vh(2.0) {
            size -= d.vh(0.5);
        }
        self.g.text(
            &title,
            left,
            d.vh(17.0),
            metro(400, size),
            Align::Left,
            Base::Middle,
            WHITE,
        );
        let font = metro(500, d.vh(3.0));
        let producer = self.g.fit(&producer, font, d.vw(27.0));
        self.g
            .text(&producer, left, d.vh(21.8), font, Align::Left, Base::Middle, WHITE);
        self.g.text(
            "SCORE",
            right,
            d.vh(16.6),
            metro(600, d.vh(3.0)),
            Align::Right,
            Base::Middle,
            WHITE,
        );
        let score = crate::gfx::game::group_digits(record.record);
        self.g.text(
            &score,
            right,
            d.vh(21.4),
            metro(700, d.vh(5.0)),
            Align::Right,
            Base::Middle,
            WHITE,
        );

        // Album
        let side = d.vh(42.0).min(d.vw(28.0));
        let album = Rect::new(
            (left + split - side) / 2.0,
            d.vh(26.4) + (d.vh(42.4) - side) / 2.0,
            side,
            side,
        );
        let line = d.vh(0.2).max(1.0);
        self.g.round_rect_line(
            album.x - line,
            album.y - line,
            side + line * 2.0,
            side + line * 2.0,
            0.0,
            line,
            &Paint::color(WHITE),
        );
        let url = self.album_url(&file);
        if let Some(picture) = self.image(&url) {
            self.g.image_cover(picture, album.x, album.y, album.w, album.h, 0.0);
        }
        self.g.rect(
            album.x,
            album.bottom() - d.vh(5.0),
            side,
            d.vh(5.0),
            &Paint::color(crate::gfx::black(0.45)),
        );
        let stars: String = (0..10)
            .map(|n| if n < levels[difficulty] { '★' } else { '☆' })
            .collect();
        let (cx, _) = album.center();
        self.g.text(
            &stars,
            cx,
            album.bottom() - d.vh(2.5),
            metro(400, d.vh(2.5)),
            Align::Center,
            Base::Middle,
            WHITE,
        );

        self.draw_song_details(
            &file,
            track_bpm,
            Rect::new(split, d.vh(29.4), right - split, d.vh(40.0)),
        );
        self.draw_song_choices(&file, levels, record.medal);
    }

    fn draw_song_details(&mut self, file: &str, track_bpm: f64, area: Rect) {
        let d = self.dim();
        let difficulty = self.store.settings.choices.difficulty;
        let url = format!("{API}/trackInfo/{file}");
        let info = if self.select.settled {
            self.json(&url)
        } else {
            self.data.get(&url).cloned()
        };
        let empty = serde_json::Value::Null;
        let info = info.as_deref().unwrap_or(&empty);
        let bpm = info["info"][0]["bpm"].as_f64().unwrap_or(track_bpm);
        let speed = density(info, "speed")[difficulty];
        let bullets = density(info, "bullet_density")[difficulty];
        let notes = density(info, "note_density")[difficulty];

        let (cx, _) = area.center();
        let head = Rect::new(cx - area.w * 0.45, area.y, area.w * 0.9, d.vh(3.4));
        self.g.rect(head.x, head.y, head.w, head.h, &Paint::color(WHITE));
        let bold = metro(700, d.vh(2.0));
        self.g.text(
            "TRACK STATISTICS",
            cx,
            head.center().1,
            bold,
            Align::Center,
            Base::Middle,
            BLACK,
        );

        let (x, w) = (cx - area.w * 0.35, area.w * 0.7);
        let mut y = head.bottom() + d.vh(1.5);
        let font = metro(500, d.vh(2.0));
        let rows = [
            (self.text("bullet_density"), plain(bullets), bullets / 100.0),
            (self.text("note_density"), plain(notes), notes / 100.0),
            ("BPM".to_string(), plain(bpm), bpm / 300.0),
            (self.text("speed"), plain(speed), speed / 5.0),
        ];
        for (n, (label, value, ratio)) in rows.into_iter().enumerate() {
            let cy = y + d.vh(1.2);
            self.g.text(&label, x, cy, font, Align::Left, Base::Middle, WHITE);
            self.g.text(&value, x + w, cy, font, Align::Right, Base::Middle, WHITE);
            let bar = d.vh(0.46);
            let top = y + d.vh(2.9);
            self.g.rect(x, top, w, bar, &Paint::color(crate::gfx::black(0.31)));
            let shown = self.ui.ease(
                ["bar0", "bar1", "bar2", "bar3"][n],
                (ratio as f32).clamp(0.0, 1.0),
                400.0,
            );
            self.g.rect(x, top, w * shown, bar, &Paint::color(WHITE));
            y += d.vh(4.86);
        }

        // Mods
        y += d.vh(0.4);
        self.g
            .text("MODS", cx, y + d.vh(1.5), bold, Align::Center, Base::Middle, WHITE);
        let line = d.vh(0.2).max(1.0);
        let wide = head.w * 0.33;
        self.g.rect(head.x, y + d.vh(1.4), wide, line, &Paint::color(WHITE));
        self.g
            .rect(head.right() - wide, y + d.vh(1.4), wide, line, &Paint::color(WHITE));
        y += d.vh(4.5);
        let choices = self.store.settings.choices.clone();
        let yes = |on: bool| if on { "Yes" } else { "No" }.to_string();
        let mods = [
            (
                self.text("playback_rate"),
                format!("{:.1}", choices.rate),
                choices.rate != 1.0,
            ),
            (
                self.text("disable_text"),
                yes(choices.disable_text),
                choices.disable_text,
            ),
            (self.text("auto_play"), yes(choices.auto_play), choices.auto_play),
        ];
        for (n, (label, value, on)) in mods.into_iter().enumerate() {
            let pill = Rect::new(x + w - d.vh(8.0), y, d.vh(8.0), d.vh(3.2));
            let cy = pill.center().1;
            let label = self.g.fit(&label, font, w - pill.w - d.vh(1.0));
            self.g.text(&label, x, cy, font, Align::Left, Base::Middle, WHITE);
            let lit = self
                .ui
                .ease(["mod0", "mod1", "mod2"][n], if on { 1.0 } else { 0.0 }, 200.0);
            self.g.round_rect(
                pill.x,
                pill.y,
                pill.w,
                pill.h,
                pill.h / 2.0,
                &Paint::color(white(0.1 + 0.9 * lit)),
            );
            self.g
                .round_rect_line(pill.x, pill.y, pill.w, pill.h, pill.h / 2.0, line, &Paint::color(WHITE));
            let ink = if lit > 0.5 { BLACK } else { WHITE };
            self.g
                .text(&value, pill.center().0, cy, bold, Align::Center, Base::Middle, ink);
            if n == 0 {
                for (sign, step, px) in [("−", -0.1, pill.x + d.vh(1.6)), ("+", 0.1, pill.right() - d.vh(1.6))] {
                    self.g.text(sign, px, cy, bold, Align::Center, Base::Middle, ink);
                    if self.ui.click(Rect::new(px - d.vh(1.6), pill.y, d.vh(3.2), pill.h)) {
                        self.set_rate(choices.rate + step);
                    }
                }
                if self.ui.hover(pill) && self.ui.wheel != 0.0 {
                    self.set_rate(choices.rate + 0.1 * self.ui.wheel.signum() as f64);
                }
            } else if self.ui.click(pill) {
                let choices = &mut self.store.settings.choices;
                let value = if n == 1 {
                    &mut choices.disable_text
                } else {
                    &mut choices.auto_play
                };
                *value = !*value;
            }
            y += d.vh(4.4);
        }
    }

    fn draw_song_choices(&mut self, file: &str, levels: [u32; 3], medal: u8) {
        let d = self.dim();
        let top = d.vh(76.0);
        let head = metro(600, d.vh(3.0));
        let mut x = d.vw(6.0);

        // Difficulty
        self.g
            .text("DIFFICULTY", x, top, head, Align::Left, Base::Middle, WHITE);
        let width = self.g.measure("DIFFICULTY", head);
        self.key_cap(
            Rect::new(x + width + d.vh(1.0), top - d.vh(1.6), d.vh(5.6), d.vh(3.0)),
            "TAB",
            white(0.6),
            white(0.8),
        );
        let step = d.vh(6.6);
        for (n, name) in ["EZ", "MID", "HARD"].into_iter().enumerate() {
            let r = Rect::new(x + step * n as f32, top + d.vh(2.4), step, d.vh(7.4));
            let selected = n == self.store.settings.choices.difficulty;
            let target = if selected {
                1.0
            } else if self.ui.hover(r) {
                0.5
            } else {
                0.3
            };
            let shown = self.ui.ease(name, target, 300.0);
            let weight = if selected { 800 } else { 400 };
            self.g.text(
                &levels[n].to_string(),
                r.x,
                r.y + d.vh(2.4),
                metro(weight, d.vh(3.5)),
                Align::Left,
                Base::Middle,
                white(shown),
            );
            self.g.text(
                name,
                r.x,
                r.y + d.vh(5.6),
                metro(800, d.vh(2.0)),
                Align::Left,
                Base::Middle,
                white(shown),
            );
            if self.ui.click(r) {
                self.set_difficulty(n);
            }
        }

        // Rank
        x += (width + d.vh(6.6)).max(step * 3.0) + d.vw(3.0);
        self.g.text("RANK", x, top, head, Align::Left, Base::Middle, WHITE);
        let width = self.g.measure("RANK", head);
        self.key_cap(
            Rect::new(x + width + d.vh(1.0), top - d.vh(1.6), d.vh(5.6), d.vh(3.0)),
            "F2",
            white(0.6),
            white(0.8),
        );
        let rank = self.store.record(file, self.store.settings.choices.difficulty).rank;
        let rank = if rank.is_empty() { "-".to_string() } else { rank };
        self.g.text(
            &rank,
            x,
            top + d.vh(6.2),
            metro(400, d.vh(6.0)),
            Align::Left,
            Base::Middle,
            WHITE,
        );
        if self
            .ui
            .click(Rect::new(x, top - d.vh(2.0), width + d.vh(7.0), d.vh(12.0)))
        {
            self.select.rank_open = !self.select.rank_open;
        }

        // Medal
        x += width + d.vh(6.6) + d.vw(3.0);
        self.g.text("MEDAL", x, top, head, Align::Left, Base::Middle, WHITE);
        let width = self.g.measure("MEDAL", head);
        self.key_cap(
            Rect::new(x + width + d.vh(1.0), top - d.vh(1.6), d.vh(5.6), d.vh(3.0)),
            "?",
            white(0.6),
            white(0.8),
        );
        for (n, (icon, bit)) in [(svg!("ap"), 4), (svg!("fc"), 2), (svg!("clear"), 1)]
            .into_iter()
            .enumerate()
        {
            self.g.alpha(if medal & bit != 0 { 1.0 } else { 0.1 });
            self.draw_icon(icon, x + n as f32 * d.vh(4.3), top + d.vh(3.4), d.vh(4.2));
            self.g.alpha(1.0);
        }
        if self
            .ui
            .click(Rect::new(x, top - d.vh(2.0), width + d.vh(7.0), d.vh(12.0)))
        {
            self.open_dialog("medal_description", Answer::None);
        }
    }

    fn draw_song_list(&mut self) {
        let d = self.dim();
        let right = d.vw(94.0);
        let y = d.vh(20.0);

        // Order
        let mut x = right - d.vh(1.0);
        self.g
            .text("LIST", x, y, metro(700, d.vh(3.5)), Align::Right, Base::Middle, WHITE);
        x -= self.g.measure("LIST", metro(700, d.vh(3.5))) + d.vh(1.0);
        self.g
            .text("TRACK", x, y, metro(400, d.vh(3.5)), Align::Right, Base::Middle, WHITE);
        x -= self.g.measure("TRACK", metro(400, d.vh(3.5))) + d.vh(1.2);
        self.g
            .rect(x, y - d.vh(0.9), d.vh(0.16), d.vh(1.8), &Paint::color(WHITE));
        x -= d.vh(1.3);
        let keys = ["sort_as_name", "sort_as_producer", "sort_as_difficulty", "sort_as_bpm"];
        for (n, key) in keys.into_iter().enumerate().rev() {
            let selected = self.store.settings.choices.sort == n;
            let font = metro(if selected { 800 } else { 500 }, d.vh(2.0));
            let label = self.text(key);
            let width = self.g.measure(&label, font);
            let ink = if selected { WHITE } else { hex("#ccc") };
            self.g
                .text(&label, x, y + d.vh(0.4), font, Align::Right, Base::Middle, ink);
            if self.ui.click(Rect::new(x - width, y - d.vh(1.5), width, d.vh(3.4))) {
                self.store.settings.choices.sort = n;
                self.sort_tracks();
            }
            x -= width + d.vh(0.9);
        }

        // Songs
        let row = d.vh(10.0);
        let area = Rect::new(d.vw(54.0), d.vh(24.0), right - d.vw(54.0), d.vh(68.0));
        let scrolled = self
            .select
            .scroll
            .update(&self.ui, area, row * self.tracks.len() as f32);
        self.g.cv.save();
        self.g.cv.intersect_scissor(area.x, area.y, area.w, area.h);
        self.ui.clip = Some(area);
        let mut clicked = None;
        let first = (scrolled / row) as usize;
        for i in first..self.tracks.len().min(first + 9) {
            let r = Rect::new(area.x, area.y + row * i as f32 - scrolled, area.w, row);
            if r.y > area.bottom() {
                break;
            }
            self.draw_song_row(i, r);
            if self.ui.click(r) {
                clicked = Some(i);
            }
        }
        self.ui.clip = None;
        self.g.cv.restore();
        if let Some(i) = clicked {
            self.select_song(i);
        }
    }

    fn draw_song_row(&mut self, i: usize, r: Rect) {
        let d = self.dim();
        let selected = self.select.song == Some(i);
        let over = self.ui.hover(r);
        let (from, light) = if selected {
            (0.3, 0.5)
        } else {
            (0.65, if over { 0.22 } else { 0.0 })
        };
        if light > 0.0 {
            let paint = Paint::linear_gradient(r.x + r.w * from, 0.0, r.right(), 0.0, white(0.0), white(light));
            self.g.rect(r.x + r.w * from, r.y, r.w * (1.0 - from), r.h, &paint);
        }
        let (_, cy) = r.center();
        let difficulty = self.store.settings.choices.difficulty;
        let rank = self.store.record(&self.tracks[i].file, difficulty).rank;
        let (letter, color) = match rank.as_str() {
            "SS" | "S" => (rank.as_str(), hex("#faeb1f")),
            "A" => ("A", hex("#42e24f")),
            "B" => ("B", hex("#22c7f0")),
            "C" => ("C", hex("#f14b66")),
            "F" => ("F", hex("#c0c0c0")),
            _ => ("?", white(0.2)),
        };
        let rank_x = r.right() - d.vh(4.4);
        self.g.text(
            letter,
            rank_x,
            cy,
            metro(800, d.vh(5.0)),
            Align::Center,
            Base::Middle,
            color,
        );
        let x = r.right() - d.vh(8.8);
        let width = r.w - d.vh(9.0);
        let muted = if self.tracks[i].levels[difficulty] == 0 {
            0.45
        } else {
            1.0
        };
        let title = self.title_of(i);
        if selected {
            let font = metro(800, d.vh(3.5));
            let title = self.g.fit(&title, font, width);
            self.g
                .text(&title, x, cy, font, Align::Right, Base::Middle, white(muted));
            return;
        }
        let font = metro(400, d.vh(3.5));
        let title = self.g.fit(&title, font, width);
        self.g.text(
            &title,
            x,
            cy - d.vh(1.7),
            font,
            Align::Right,
            Base::Middle,
            white(muted),
        );
        let font = metro(600, d.vh(2.5));
        let producer = self.g.fit(&self.tracks[i].producer, font, width);
        self.g.text(
            &producer,
            x,
            cy + d.vh(2.0),
            font,
            Align::Right,
            Base::Middle,
            white(muted),
        );
    }

    fn draw_song_ranking(&mut self, r: Rect) {
        let d = self.dim();
        self.g.round_rect(
            r.x,
            r.y,
            r.w,
            r.h,
            d.vh(0.6),
            &Paint::color(crate::gfx::fade(hex("#2a2a2a"), 0.96)),
        );
        let left = r.x + d.vw(2.0);
        let y = r.y + d.vh(4.8);
        let font = metro(500, d.vh(3.0)).spaced(d.vh(0.9));
        self.g.text("RANKING", left, y, font, Align::Left, Base::Middle, WHITE);
        let size = d.vh(3.0);
        let close = Rect::new(r.right() - d.vw(2.0) - size, y - size / 2.0, size, size);
        self.draw_icon(svg!("xmark-circle-ffffff"), close.x, close.y, size);
        if self.ui.click(close.grow(d.vh(0.8))) {
            self.select.rank_open = false;
        }
        let columns = [left, left + d.vw(4.0), left + d.vw(26.0)];
        let guide = metro(700, d.vh(2.4));
        let y = r.y + d.vh(11.5);
        for (x, label) in columns.into_iter().zip(["#", "NAME", "SCORE"]) {
            self.g.text(label, x, y, guide, Align::Left, Base::Middle, white(0.7));
        }

        let area = Rect::new(r.x, r.y + d.vh(14.0), r.w, r.h - d.vh(16.0));
        let results = self.ranking_url().and_then(|url| self.data.get(&url).cloned());
        let rows = results
            .as_deref()
            .and_then(|v| v["results"].as_array())
            .cloned()
            .unwrap_or_default();
        if rows.is_empty() {
            let message = self.text("nothing_here");
            let (cx, cy) = area.center();
            self.g.text(
                &message,
                cx,
                cy,
                metro(500, d.vh(2.4)),
                Align::Center,
                Base::Middle,
                white(0.6),
            );
            return;
        }
        let row = d.vh(5.6);
        let scrolled = self.select.rank_scroll.update(&self.ui, area, row * rows.len() as f32);
        self.g.cv.save();
        self.g.cv.intersect_scissor(area.x, area.y, area.w, area.h);
        let (mut place, mut last) = (0, None);
        for (i, entry) in rows.iter().enumerate() {
            let score = entry["record"]
                .as_i64()
                .or(entry["record"].as_str().and_then(|s| s.parse().ok()))
                .unwrap_or(0);
            if last != Some(score) {
                place = i + 1;
                last = Some(score);
            }
            let y = area.y + row * (i as f32 + 0.5) - scrolled;
            if y < area.y - row || y > area.bottom() + row {
                continue;
            }
            let name = entry["nickname"].as_str().unwrap_or_default();
            let digits = score.to_string();
            let score = if digits.len() > 3 {
                crate::gfx::game::group_digits(score)
                    .trim_start_matches(['0', ','])
                    .to_string()
            } else {
                digits
            };
            self.g.text(
                &place.to_string(),
                columns[0],
                y,
                metro(700, d.vh(2.7)),
                Align::Left,
                Base::Middle,
                WHITE,
            );
            self.g.text(
                name,
                columns[1],
                y,
                metro(600, d.vh(2.7)),
                Align::Left,
                Base::Middle,
                WHITE,
            );
            self.g.text(
                &score,
                columns[2],
                y,
                metro(500, d.vh(2.7)),
                Align::Left,
                Base::Middle,
                WHITE,
            );
        }
        self.g.cv.restore();
    }
}
