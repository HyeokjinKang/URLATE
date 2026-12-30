//! app/options.rs
//! Settings.

use super::ui::{Rect, Scroll};
use super::{App, Panel, ui};
use crate::core::judge::Judge;
use crate::gfx::{Base, WHITE, hex, mont};
use crate::i18n::{LANGUAGES, Texts};
use crate::store::HIT_SOUNDS;
use femtovg::{Align, Paint};
use std::sync::Arc;

const TABS: [&str; 5] = ["general", "screen", "sound", "input", "ingame"];
const JUDGES: [(Judge, &str, &str); 5] = [
    (Judge::Perfect, "Perfect", "#57beeb"),
    (Judge::Great, "Great", "#73dfd2"),
    (Judge::Good, "Good", "#cce97c"),
    (Judge::Bad, "Bad", "#edc77d"),
    (Judge::Miss, "Miss", "#f96c5a"),
];
const COMBO_COUNTS: [u32; 5] = [10, 25, 50, 100, 200];
const ALBUM_SIZES: [u32; 3] = [100, 75, 50];
const SONG_RATES: [&str; 3] = ["96kbps", "128kbps", "192kbps"];

#[derive(Default)]
pub struct Options {
    tab: usize,
    scroll: Scroll,
    height: f32,
}

/// Position of the rows while a settings page is laid out.
struct Rows {
    x: f32,
    y: f32,
    w: f32,
    left: f32,
    right: f32,
}

impl App {
    /// White panel with the art, the title and the close button shared by the settings screens.
    pub(super) fn draw_paper(&mut self, art: &str, title: &str, panel: Panel) {
        let d = self.dim();
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(WHITE));
        self.cover(art);
        if !title.is_empty() {
            let title = self.text(title);
            self.g.text(
                &title,
                d.vw(5.0),
                d.vh(8.0),
                mont(800, d.vh(5.0)),
                Align::Left,
                Base::Middle,
                hex("#333"),
            );
        }
        if self.close_button(false) {
            self.close(panel);
        }
    }

    pub(super) fn draw_options(&mut self) {
        self.draw_paper("option-art", "settings", Panel::Options);
        let d = self.dim();
        for (i, key) in TABS.into_iter().enumerate() {
            let r = Rect::new(d.vw(5.0), d.vh(16.0) + i as f32 * d.vh(7.4), d.vw(14.0), d.vh(6.6));
            let selected = self.options.tab == i;
            if self.ui.click(r) && !selected {
                self.options = Options {
                    tab: i,
                    ..Options::default()
                };
            }
            if selected {
                self.shadow(r, d.vh(1.0), 0.25);
                self.g
                    .round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(hex("#373737")));
            } else if self.ui.hover(r) {
                self.g
                    .round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(crate::gfx::black(0.04)));
            }
            let ink = if selected { WHITE } else { hex("#9b9b9b") };
            let (_, cy) = r.center();
            let number = format!("0{}", i + 1);
            self.g.text(
                &number,
                r.x + d.vh(2.0),
                cy + d.vh(0.35),
                mont(700, d.vh(1.5)),
                Align::Left,
                Base::Middle,
                ink,
            );
            let label = self.text(key);
            let font = mont(if selected { 800 } else { 600 }, d.vh(2.6));
            self.g
                .text(&label, r.x + d.vh(5.5), cy, font, Align::Left, Base::Middle, ink);
        }

        let area = Rect::new(d.vw(22.0), d.vh(16.0), d.w - d.vw(22.0), d.vh(84.0));
        let scrolled = self.options.scroll.update(&self.ui, area, self.options.height);
        self.g.cv.save();
        self.g.cv.intersect_scissor(area.x, area.y, area.w, area.h);
        self.ui.clip = Some(area);
        let width = d.vh(96.0).min(d.vw(71.0));
        let x = area.x + d.vw(2.0);
        let mut rows = Rows {
            x,
            y: area.y - scrolled,
            w: width,
            left: x + d.vh(3.9),
            right: x + width - d.vh(3.9),
        };
        let title = self.text(TABS[self.options.tab]);
        let y = rows.y + d.vh(3.4);
        self.g.text(
            &title,
            rows.x,
            y,
            mont(800, d.vh(3.6)),
            Align::Left,
            Base::Middle,
            hex("#333"),
        );
        rows.y += d.vh(8.0);
        match self.options.tab {
            0 => self.general_page(&mut rows),
            1 => self.screen_page(&mut rows),
            2 => self.sound_page(&mut rows),
            3 => self.input_page(&mut rows),
            _ => self.game_page(&mut rows),
        }
        self.options.height = rows.y - area.y + scrolled + d.vh(4.0);
        self.ui.clip = None;
        self.g.cv.restore();
    }

    /* ---- Rows --------------------------------------------------------------- */

    fn card(&mut self, rows: &mut Rows, title: &str, note: Option<&str>, count: usize, extra: f32) {
        let d = self.dim();
        rows.y += d.vh(2.4);
        let height = d.vh(8.0) + d.vh(7.2) * count as f32 + extra;
        let r = Rect::new(rows.x, rows.y - d.vh(2.4), rows.w, height);
        self.shadow(r, d.vh(1.0), 0.08);
        self.g
            .round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(crate::gfx::white(0.92)));
        let title = self.text(title);
        let font = mont(700, d.vh(2.4));
        let y = r.y + d.vh(4.0);
        self.g
            .text(&title, rows.left, y, font, Align::Left, Base::Middle, hex("#404040"));
        if let Some(note) = note {
            let x = rows.left + self.g.measure(&title, font) + d.vh(1.8);
            let small = mont(500, d.vh(1.6));
            let note = self.g.fit(&self.text(note), small, rows.right - x);
            self.g.text(
                &note,
                x,
                y + d.vh(0.3),
                small,
                Align::Left,
                Base::Middle,
                hex("#9b9b9b"),
            );
        }
        rows.y = r.y + d.vh(7.0);
    }

    fn end_card(&self, rows: &mut Rows) {
        rows.y += self.dim().vh(3.4);
    }

    /// Draws the line and the label of a row. Returns the middle of the row.
    fn row(&mut self, rows: &mut Rows, label: &str, hint: Option<(&str, bool)>) -> f32 {
        let d = self.dim();
        self.g.rect(
            rows.left,
            rows.y,
            rows.right - rows.left,
            1.0,
            &Paint::color(hex("#efefef")),
        );
        let cy = rows.y + d.vh(3.6);
        rows.y += d.vh(7.2);
        let shift = if hint.is_some() { d.vh(1.2) } else { 0.0 };
        let label = self.text(label);
        self.g.text(
            &label,
            rows.left,
            cy - shift,
            mont(500, d.vh(2.0)),
            Align::Left,
            Base::Middle,
            hex("#606060"),
        );
        if let Some((hint, warns)) = hint {
            let ink = if warns { hex("#e5533d") } else { hex("#aaa") };
            let hint = self.text(hint);
            self.g.text(
                &hint,
                rows.left,
                cy + d.vh(1.4),
                mont(500, d.vh(1.5)),
                Align::Left,
                Base::Middle,
                ink,
            );
        }
        cy
    }

    fn row_choice(&mut self, rows: &mut Rows, label: &'static str, options: &[String], at: usize) -> Option<usize> {
        let cy = self.row(rows, label, None);
        self.choice_at(rows, label, cy, options, at)
    }

    fn choice_at(&mut self, rows: &Rows, id: &'static str, cy: f32, options: &[String], at: usize) -> Option<usize> {
        let d = self.dim();
        let r = Rect::new(rows.right - d.vh(21.3), cy - d.vh(2.4), d.vh(21.3), d.vh(4.8));
        self.choose(id, r, options, at)
    }

    fn row_toggle(&mut self, rows: &mut Rows, label: &'static str, hint: Option<(&str, bool)>, on: bool) -> bool {
        let cy = self.row(rows, label, hint);
        self.toggle(label, rows.right, cy, on)
    }

    fn row_link(&mut self, rows: &mut Rows, label: &str, value: &str) -> bool {
        let cy = self.row(rows, label, None);
        let d = self.dim();
        self.arrow_button(
            Rect::new(rows.right - d.vh(21.3), cy - d.vh(2.4), d.vh(21.3), d.vh(4.8)),
            value,
        )
    }

    fn row_slider(
        &mut self,
        rows: &mut Rows,
        label: &'static str,
        hint: Option<(&str, bool)>,
        value: f32,
        (low, high, step): (f32, f32, f32),
        shown: String,
    ) -> Option<f32> {
        let cy = self.row(rows, label, hint);
        let d = self.dim();
        let pill = Rect::new(rows.right - d.vh(8.0), cy - d.vh(1.8), d.vh(8.0), d.vh(3.6));
        self.g
            .round_rect(pill.x, pill.y, pill.w, pill.h, d.vh(0.6), &Paint::color(hex("#f2f2f2")));
        let font = mont(600, d.vh(1.8));
        self.g.text(
            &shown,
            pill.center().0,
            cy,
            font,
            Align::Center,
            Base::Middle,
            hex("#404040"),
        );
        let width = d.vh(32.0).min(rows.w * 0.4);
        let area = Rect::new(pill.x - d.vh(2.2) - width, cy - d.vh(1.5), width, d.vh(3.0));
        self.slider(label, area, value, low, high, step)
    }

    fn texts(&self, keys: &[&str]) -> Vec<String> {
        keys.iter().map(|key| self.text(key)).collect()
    }

    /* ---- Pages -------------------------------------------------------------- */

    fn general_page(&mut self, rows: &mut Rows) {
        self.card(rows, "language", None, 2, 0.0);
        let languages: Vec<String> = LANGUAGES.iter().map(|(_, name)| name.to_string()).collect();
        let at = LANGUAGES
            .iter()
            .position(|(code, _)| *code == self.store.settings.general.lang)
            .unwrap_or(0);
        if let Some(i) = self.row_choice(rows, "language_general", &languages, at) {
            self.store.settings.general.lang = LANGUAGES[i].0.to_string();
            self.texts = Arc::new(Texts::new(LANGUAGES[i].0));
        }
        let names = self.texts(&["show_original", "show_english"]);
        let at = (self.store.settings.general.detail_lang != "original") as usize;
        if let Some(i) = self.row_choice(rows, "music_artist", &names, at) {
            self.store.settings.general.detail_lang = ["original", "english"][i].to_string();
        }
        self.end_card(rows);

        self.card(rows, "tutorial", None, 1, 0.0);
        let label = self.text("tutorial_move");
        if self.row_link(rows, "tutorial_restart", &label) {
            self.start_tutorial();
        }
        self.end_card(rows);
    }

    fn screen_page(&mut self, rows: &mut Rows) {
        self.card(rows, "resolution", None, 2, 0.0);
        let fullscreen = self.store.settings.display.fullscreen;
        let modes = self.texts(&["fullscreen", "window"]);
        if let Some(i) = self.row_choice(rows, "screen", &modes, !fullscreen as usize) {
            self.set_fullscreen(i == 0);
        }
        let sizes = ALBUM_SIZES.map(|size| format!("{size}%"));
        let at = ALBUM_SIZES
            .iter()
            .position(|&s| s == self.store.settings.display.album_res)
            .unwrap_or(1);
        if let Some(i) = self.row_choice(rows, "album_art", &sizes, at) {
            self.store.settings.display.album_res = ALBUM_SIZES[i];
        }
        self.end_card(rows);

        self.card(rows, "details", None, 2, 0.0);
        let vsync = self.store.settings.display.vsync;
        if self.row_toggle(rows, "vsync", None, vsync) {
            self.store.settings.display.vsync = !vsync;
        }
        let offset = format!("{}ms", self.store.settings.display.offset);
        if self.row_link(rows, "sync", &offset) {
            self.open(Panel::VisualSync);
        }
        self.end_card(rows);
    }

    fn sound_page(&mut self, rows: &mut Rows) {
        self.card(rows, "volume", Some("sound_volume_tip"), 4, 0.0);
        let volume = self.store.settings.sound.volume.clone();
        let sliders = [
            ("volume_all", volume.master),
            ("volume_song", volume.music),
            ("volume_hitsound", volume.hit_sound),
            ("volume_effect", volume.effect),
        ];
        for (i, (label, value)) in sliders.into_iter().enumerate() {
            let percent = (value * 100.0).round() as f32;
            if let Some(new) = self.row_slider(rows, label, None, percent, (0.0, 100.0, 1.0), format!("{percent}%")) {
                let volume = &mut self.store.settings.sound.volume;
                *[
                    &mut volume.master,
                    &mut volume.music,
                    &mut volume.hit_sound,
                    &mut volume.effect,
                ][i] = new as f64 / 100.0;
                self.apply_volume();
            }
        }
        self.end_card(rows);

        self.card(rows, "customize", None, 1, 0.0);
        let keys = ["punch", "tick", "metal", "hihat", "clap", "blip"].map(|name| format!("hitsound_{name}"));
        let names: Vec<String> = keys.iter().map(|key| self.text(key)).collect();
        let at = HIT_SOUNDS
            .iter()
            .position(|s| *s == self.store.settings.sound.hit_sound)
            .unwrap_or(0);
        let d = self.dim();
        let cy = self.row(rows, "hitsound", None);
        let preview = Rect::new(rows.right - d.vh(4.8), cy - d.vh(2.4), d.vh(4.8), d.vh(4.8));
        let list = Rect::new(preview.x - d.vh(22.5), preview.y, d.vh(21.3), d.vh(4.8));
        let picked = self.choose("hitsound", list, &names, at);
        if let Some(i) = picked {
            self.store.settings.sound.hit_sound = HIT_SOUNDS[i].to_string();
            self.load_sounds();
        }
        if (self.button(preview, "▶", ui::DARK) || picked.is_some())
            && let Some((_, sounds)) = &self.sounds
        {
            self.audio
                .effect(&sounds.hit, self.store.settings.sound.volume.hit_sound);
        }
        self.end_card(rows);

        self.card(rows, "details", None, 2, 0.0);
        let rates = SONG_RATES.map(String::from);
        let at = SONG_RATES
            .iter()
            .position(|r| *r == self.store.settings.sound.res)
            .unwrap_or(1);
        if let Some(i) = self.row_choice(rows, "resolution", &rates, at) {
            self.store.settings.sound.res = SONG_RATES[i].to_string();
        }
        let offset = format!("{}ms", self.store.settings.sound.offset);
        if self.row_link(rows, "offset", &offset) {
            self.open(Panel::Offset);
        }
        self.end_card(rows);
    }

    fn input_page(&mut self, rows: &mut Rows) {
        self.card(rows, "mouse", None, 3, 0.0);
        let sens = self.store.settings.input.sens;
        let hint = Some(("sensitivity_warning", false));
        let shown = format!("{}x", (sens * 100.0).round() / 100.0);
        if let Some(new) = self.row_slider(
            rows,
            "sensitivity",
            hint,
            sens as f32 * 100.0,
            (25.0, 300.0, 5.0),
            shown,
        ) {
            self.store.settings.input.sens = (new as f64).round() / 100.0;
        }
        let raw = self.store.settings.input.raw_input;
        if self.row_toggle(rows, "raw_input", Some(("raw_input_hint", false)), raw) {
            self.store.settings.input.raw_input = !raw;
        }
        let wheels = self.texts(&["wheel_forward", "wheel_reverse"]);
        let at = self.store.settings.input.wheel_reverse as usize;
        if let Some(i) = self.row_choice(rows, "wheel", &wheels, at) {
            self.store.settings.input.wheel_reverse = i == 1;
        }
        self.end_card(rows);

        self.card(rows, "keyboard", None, 2, 0.0);
        let keys = self.texts(&["all_key", "alphabet_key", "zx_key"]);
        if let Some(i) = self.row_choice(rows, "input_key", &keys, self.store.settings.input.keys.min(2) as usize) {
            self.store.settings.input.keys = i as u32;
        }
        let mouse = self.store.settings.input.mouse;
        if self.row_toggle(rows, "click_with_mouse", None, mouse) {
            self.store.settings.input.mouse = !mouse;
        }
        self.end_card(rows);
    }

    fn game_page(&mut self, rows: &mut Rows) {
        let d = self.dim();
        self.card(rows, "visual", None, 2, 0.0);
        let size = self.store.settings.game.size;
        let hint = Some(("cursor_size_warning", false));
        let shown = format!("{}x", (size * 10.0).round() / 10.0);
        if let Some(new) = self.row_slider(rows, "cursor_size", hint, size as f32 * 10.0, (5.0, 20.0, 1.0), shown) {
            self.store.settings.game.size = (new as f64).round() / 10.0;
        }
        let skin = self.store.settings.game.judge_skin;
        if self.row_toggle(rows, "apply_to_judge", None, skin) {
            self.store.settings.game.judge_skin = !skin;
        }
        self.end_card(rows);

        self.card(rows, "hide_judge", None, 1, 0.0);
        self.g.rect(
            rows.left,
            rows.y,
            rows.right - rows.left,
            1.0,
            &Paint::color(hex("#efefef")),
        );
        let mut x = rows.left;
        let cy = rows.y + d.vh(3.8);
        for (i, (_, name, color)) in JUDGES.into_iter().enumerate() {
            let hidden = self.store.settings.game.hidden_judges[i];
            let font = mont(700, d.vh(1.7));
            let width = self.g.measure(name, font) + d.vh(5.6);
            let r = Rect::new(x, cy - d.vh(2.1), width, d.vh(4.2));
            let (fill, _, ink): ui::Tone = if hidden { ui::DARK } else { ui::GRAY };
            self.g
                .round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(hex(fill)));
            self.g.circle(r.x + d.vh(2.2), cy, d.vh(0.5), &Paint::color(hex(color)));
            let left = r.x + d.vh(3.6);
            self.g.text(name, left, cy, font, Align::Left, Base::Middle, hex(ink));
            if hidden {
                self.g
                    .rect(left, cy, width - d.vh(5.6), d.vh(0.15), &Paint::color(WHITE));
            }
            if self.ui.click(r) {
                self.store.settings.game.hidden_judges[i] = !hidden;
            }
            x += width + d.vh(1.0);
        }
        rows.y += d.vh(7.2);
        self.end_card(rows);

        self.card(rows, "ingame_info", None, 3, 0.0);
        let counter = self.store.settings.game.counter;
        if self.row_toggle(rows, "frame_counter", None, counter) {
            self.store.settings.game.counter = !counter;
        }
        let alert = self.store.settings.game.combo_alert;
        if self.row_toggle(rows, "combo_alert", None, alert) {
            self.store.settings.game.combo_alert = !alert;
        }
        let counts = COMBO_COUNTS.map(|count| format!("{count}x"));
        let at = COMBO_COUNTS
            .iter()
            .position(|&c| c == self.store.settings.game.combo_count)
            .unwrap_or(2);
        if let Some(i) = self.row_choice(rows, "alert_interval", &counts, at) {
            self.store.settings.game.combo_count = COMBO_COUNTS[i];
        }
        self.end_card(rows);
    }
}
