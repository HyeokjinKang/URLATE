//! app/home.rs
//! Start-up screens, the main menu and the invitation to the tutorial.

use super::ui::Rect;
use super::{Answer, App, Page, Panel, Track, svg, ui};
use crate::gfx::{BLACK, Base, WHITE, hex, metro, mont};
use crate::net::{API, SITE, open_page};
use femtovg::{Align, Paint};

const WARNING_MS: f64 = 3000.0;
const LOADING_MS: f64 = 700.0;
const MENU_ANIM_MS: f64 = 1000.0;

#[derive(Default)]
pub struct Home {
    warned: bool,
}

pub fn tracks_url() -> String {
    format!("{API}/tracks")
}

fn parse_tracks(value: &serde_json::Value) -> Vec<Track> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let entries = value["tracks"].as_array().map_or(&[][..], |list| list);
    let mut tracks: Vec<Track> = entries
        .iter()
        .map(|v| Track {
            name: text(&v["name"]),
            original_name: text(&v["originalName"]),
            file: text(&v["fileName"]),
            producer: text(&v["producer"]),
            bpm: v["bpm"].as_f64().unwrap_or(0.0),
            levels: v["difficulty"]
                .as_str()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_default(),
        })
        .filter(|t| !t.file.is_empty() && t.file.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)))
        .collect();
    tracks.sort_by_key(|t| t.name.to_lowercase());
    tracks
}

impl App {
    fn notice_url(&self) -> String {
        format!("{API}/notices/{}?limit=1", self.store.settings.general.lang)
    }

    pub(super) fn home_requests(&mut self) {
        self.json(&tracks_url());
        self.json(&self.notice_url());
        let theme = self.theme_url();
        self.clip(&theme, 1.0);
    }

    /* ---- Warning ------------------------------------------------------------ */

    pub(super) fn leave_warning(&mut self) {
        if self.now - self.page_since >= WARNING_MS && !self.home.warned {
            self.home.warned = true;
            self.go(Page::Loading);
        }
    }

    pub(super) fn draw_warning(&mut self) {
        let d = self.dim();
        let time = self.now - self.page_since;
        let shown = ((time - 300.0) / 300.0).clamp(0.0, 1.0) as f32;
        let ready = ((time - WARNING_MS) / 300.0).clamp(0.0, 1.0) as f32;
        let font = mont(400, d.vh(2.5));
        let lines = self.g.wrap(&self.text("warning_body"), font, d.vw(80.0));
        let height = lines.len() as f32 * d.vh(3.75);
        let top = (d.h - height) / 2.0;
        let title = self.text("warning");
        self.g.opacity = shown;
        self.g.alpha(1.0);
        self.g.text(
            &title,
            d.w / 2.0,
            top - d.vh(7.0),
            mont(700, d.vh(4.0)),
            Align::Center,
            Base::Middle,
            hex("#f1d94d"),
        );
        for (i, line) in lines.iter().enumerate() {
            let y = top + (i as f32 + 0.5) * d.vh(3.75);
            self.g
                .text(line, d.w / 2.0, y, font, Align::Center, Base::Middle, WHITE);
        }
        self.g.opacity = ready;
        self.g.alpha(1.0);
        let bottom = top + height + d.vh(5.0);
        self.g.rect(
            d.vw(15.0),
            bottom,
            d.vw(70.0),
            d.vh(0.1).max(1.0),
            &Paint::color(hex("#555")),
        );
        let prompt = self.text("press_anywhere");
        let small = mont(400, d.vh(2.0));
        self.g.text(
            &prompt,
            d.w / 2.0,
            bottom + d.vh(5.0),
            small,
            Align::Center,
            Base::Middle,
            hex("#aaa"),
        );
        self.g.opacity = 1.0;
        self.g.alpha(1.0);
        if self.ui.click_anywhere() {
            self.leave_warning();
        }
    }

    /* ---- Loading ------------------------------------------------------------ */

    fn try_enter_home(&mut self) {
        if self.tracks.is_empty()
            && let Some(value) = self.json(&tracks_url())
        {
            self.tracks = parse_tracks(&value);
            self.select_loaded();
        }
        if !self.tracks.is_empty() && self.now - self.page_since > LOADING_MS {
            self.go(Page::Home);
            if !self.store.settings.choices.tutorial_done {
                self.open(Panel::Tutorial);
            }
        }
    }

    pub(super) fn draw_loading(&mut self) {
        let d = self.dim();
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(WHITE));
        self.cover("loading");
        if let Some(logo) = self.pictures.get("logo").copied() {
            let w = d.vw(25.0);
            let h = w * logo.h / logo.w;
            self.g.image(logo, (d.w - w) / 2.0, (d.h - h) / 2.0, w, h);
        }
        if self.failed.contains(&tracks_url()) {
            let message = self.text("loading_failed");
            let font = mont(600, d.vh(2.2));
            self.g.text(
                &message,
                d.w / 2.0,
                d.h - d.vh(18.0),
                font,
                Align::Center,
                Base::Middle,
                hex("#e5533d"),
            );
            let label = self.text("retry_loading");
            let r = Rect::new((d.w - d.vh(20.0)) / 2.0, d.h - d.vh(14.0), d.vh(20.0), d.vh(5.0));
            if self.button(r, &label, ui::DARK) {
                self.failed.clear();
                self.home_requests();
            }
        } else {
            self.spinner(d.w - d.vw(3.0), d.h - d.vh(5.0), hex("#1788de"));
        }
        self.try_enter_home();
    }

    pub(super) fn spinner(&mut self, x: f32, y: f32, color: femtovg::Color) {
        let r = self.dim().vh(1.6);
        let turn = (self.now / 400.0 % 1.0) as f32 * std::f32::consts::TAU;
        let mut path = femtovg::Path::new();
        path.arc(x, y, r, turn, turn + 1.6, femtovg::Solidity::Hole);
        self.g.stroke(
            &path,
            &Paint::color(color).with_line_cap(femtovg::LineCap::Round),
            r * 0.25,
        );
    }

    /* ---- Main menu ---------------------------------------------------------- */

    pub(super) fn draw_home(&mut self) {
        let d = self.dim();
        if self.music.is_none() {
            self.music = Some(self.theme_url());
        }
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(WHITE));
        self.cover("main");

        let shown = (((self.now - self.page_since) / MENU_ANIM_MS).clamp(0.0, 1.0)) as f32;
        let eased = 1.0 - (1.0 - shown).powi(3);
        self.g.opacity = eased;
        self.g.alpha(1.0);
        self.home_menu(0.9 + 0.1 * eased);
        self.home_header();
        self.home_footer();
        self.g.opacity = 1.0;
        self.g.alpha(1.0);
    }

    fn home_menu(&mut self, scale: f32) {
        let d = self.dim();
        const ITEMS: [(&str, &str, &str, &str); 4] = [
            ("play", "play-active", "play_title", "play_subtitle"),
            ("editor", "editor-active", "editor_title", "editor_subtitle"),
            ("rank", "rank-active", "rank_title", "rank_subtitle"),
            ("info", "info-active", "about_title", "about_subtitle"),
        ];
        let step = d.vw(15.0).max(d.vh(20.0)) * scale;
        let size = d.vh(18.0) * scale;
        let top = d.h / 2.0 - d.vh(12.5) * scale;
        for (i, (icon, active, title, subtitle)) in ITEMS.into_iter().enumerate() {
            let cx = d.w / 2.0 + (i as f32 - 1.5) * step;
            let r = Rect::new(cx - size / 2.0, top, size, size);
            let area = Rect::new(r.x, r.y, r.w, d.vh(25.0) * scale);
            let over = self.ui.hover(area);
            let clicked = self.ui.click(area);
            if let Some(picture) = self.pictures.get(icon).copied() {
                self.g.image(picture, r.x, r.y, r.w, r.h);
            }
            let glow = self.ui.ease(icon, if over { 1.0 } else { 0.0 }, 200.0);
            if glow > 0.0
                && let Some(picture) = self.pictures.get(active).copied()
            {
                self.g.alpha(glow as f64);
                self.g.image(picture, r.x, r.y, r.w, r.h);
                self.g.alpha(1.0);
            }
            let (title, subtitle) = (self.text(title), self.text(subtitle));
            let y = r.bottom() + d.vh(2.4) * scale;
            self.g.text(
                &title,
                cx,
                y,
                mont(700, d.vh(3.0) * scale),
                Align::Center,
                Base::Middle,
                BLACK,
            );
            let small = mont(300, d.vh(2.0) * scale);
            self.g.text(
                &subtitle,
                cx,
                y + d.vh(2.7) * scale,
                small,
                Align::Center,
                Base::Middle,
                BLACK,
            );
            if clicked {
                match i {
                    0 => self.open(Panel::Select),
                    1 => {
                        self.toast(self.text("editor_browser"));
                        open_page(&format!("{SITE}/editor"));
                    }
                    2 => self.open(Panel::Ranking),
                    _ => self.open(Panel::About),
                }
            }
        }
    }

    fn home_header(&mut self) {
        let d = self.dim();
        let size = d.vh(3.0);
        let y = d.vh(7.5) - size / 2.0;
        let mut x = d.w - d.vw(5.0) - size;
        let icons = [svg!("xmark-circle-000000"), svg!("settings"), svg!("info-circle")];
        for (i, icon) in icons.into_iter().enumerate() {
            let r = Rect::new(x, y, size, size);
            let clicked = self.ui.click(r.grow(d.vh(0.8)));
            self.draw_icon(icon, r.x, r.y, size);
            if clicked {
                match i {
                    0 => self.open_dialog("confirm_exit", Answer::Quit),
                    1 => self.open(Panel::Options),
                    _ => self.open(Panel::Info),
                }
            }
            x -= d.vh(0.8);
            self.g
                .rect(x, y + size * 0.15, d.vh(0.18), size * 0.7, &Paint::color(hex("#bbb")));
            x -= size + d.vh(0.6);
        }
        let Some(value) = self.json(&self.notice_url()) else {
            return;
        };
        let entry = &value["data"][0];
        let (Some(title), Some(date), Some(url)) =
            (entry["title"].as_str(), entry["date"].as_str(), entry["url"].as_str())
        else {
            return;
        };
        let font = mont(500, d.vh(1.9));
        let label = format!("{} | {title}", date.get(..10).unwrap_or(date).replace('-', ". "));
        let label = self.g.fit(&label, font, d.vw(45.0));
        let width = self.g.measure(&label, font);
        let right = x + size - d.vh(0.2);
        let r = Rect::new(right - width, y, width, size);
        self.g.text(
            &label,
            right,
            y + size / 2.0,
            font,
            Align::Right,
            Base::Middle,
            hex("#333"),
        );
        if self.ui.click(r) {
            open_page(url);
        }
    }

    fn home_footer(&mut self) {
        let d = self.dim();
        let y = d.h - d.vh(5.0);
        let size = d.vh(3.0);
        self.draw_icon(svg!("cursor-pointer"), d.vw(5.0), y - size / 2.0, size);
        let x = d.vw(5.0) + size + d.vh(1.0);
        let (normal, bold) = (mont(400, d.vh(2.0)), mont(700, d.vh(2.0)));
        self.g.text("Click to ", x, y, normal, Align::Left, Base::Middle, BLACK);
        let width = self.g.measure("Click to ", normal) + d.vh(0.55);
        self.g
            .text("Select", x + width, y, bold, Align::Left, Base::Middle, BLACK);

        let name = self.song_name();
        let font = mont(700, d.vh(3.0));
        let name = self.g.fit(&name, font, d.vw(30.0));
        let half = self.g.measure(&name, font) / 2.0;
        self.g.text(
            &name,
            d.w / 2.0 + d.vh(1.4),
            y - d.vh(1.3),
            font,
            Align::Center,
            Base::Middle,
            BLACK,
        );
        if let Some(note) = self.pictures.get("note").copied() {
            let h = d.vh(2.4);
            let w = h * note.w / note.h;
            self.g
                .image(note, d.w / 2.0 - half - w + d.vh(0.6), y - d.vh(1.3) - h / 2.0, w, h);
        }
        let small = mont(700, d.vh(1.5));
        self.g.text(
            "URLATE",
            d.w / 2.0,
            y + d.vh(1.6),
            small,
            Align::Center,
            Base::Middle,
            BLACK,
        );

        let font = mont(400, d.vh(1.6));
        let version = concat!("URLATE for Windows ", env!("CARGO_PKG_VERSION"));
        let right = d.w - d.vw(5.0);
        self.g
            .text(version, right, y - d.vh(1.0), font, Align::Right, Base::Middle, BLACK);
        let copyright = "All contents cannot be copied without permission.";
        self.g
            .text(copyright, right, y + d.vh(1.0), font, Align::Right, Base::Middle, BLACK);
    }

    /* ---- Tutorial ----------------------------------------------------------- */

    pub(super) fn draw_tutorial(&mut self) {
        let d = self.dim();
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(WHITE));
        let (light, bold) = (metro(400, d.vh(5.0)), metro(700, d.vh(5.0)));
        let gap = d.vh(1.4);
        let (first, second) = (self.g.measure("Welcome to", light), self.g.measure("URLATE!", bold));
        let x = (d.w - first - second - gap) / 2.0;
        self.g
            .text("Welcome to", x, d.vh(7.0), light, Align::Left, Base::Middle, BLACK);
        self.g.text(
            "URLATE!",
            x + first + gap,
            d.vh(7.0),
            bold,
            Align::Left,
            Base::Middle,
            BLACK,
        );
        let font = metro(500, d.vh(2.2));
        let lines = self.g.wrap(&self.text("tutorial_prompt"), font, d.vw(80.0));
        for (i, line) in lines.iter().enumerate() {
            let y = d.vh(18.0) + i as f32 * d.vh(3.4);
            self.g
                .text(line, d.w / 2.0, y, font, Align::Center, Base::Middle, BLACK);
        }
        if let Some(picture) = self.pictures.get("elements").copied() {
            let h = d.vh(14.0);
            let w = h * picture.w / picture.h;
            self.g.image(picture, (d.w - w) / 2.0, (d.h - h) / 2.0, w, h);
        }
        let (accept, skip) = (self.text("tutorial_accept"), self.text("tutorial_skip"));
        let r = Rect::new((d.w - d.vh(24.0)) / 2.0, d.vh(79.0), d.vh(24.0), d.vh(6.0));
        if self.button(r, &accept, ui::DARK) {
            self.start_tutorial();
            return;
        }
        let font = metro(500, d.vh(1.9));
        let width = self.g.measure(&skip, font);
        let y = d.vh(89.0);
        self.g
            .text(&skip, d.w / 2.0, y, font, Align::Center, Base::Middle, hex("#222"));
        let line = Paint::color(hex("#222"));
        self.g
            .rect((d.w - width) / 2.0, y + d.vh(1.2), width, d.vh(0.12).max(1.0), &line);
        if self
            .ui
            .click(Rect::new((d.w - width) / 2.0, y - d.vh(1.5), width, d.vh(3.0)))
        {
            self.open_dialog("tutorial_skip_confirm", Answer::SkipTutorial);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_with_unsafe_names_are_dropped() {
        let value = serde_json::json!({"tracks": [
            {"name": "b", "fileName": "b", "producer": "p", "bpm": 120, "difficulty": "[1,0,3]", "originalName": "비"},
            {"name": "A", "fileName": "a-1", "producer": "p", "bpm": 120, "difficulty": "broken", "originalName": "A"},
            {"name": "x", "fileName": "../x", "producer": "p", "bpm": 120, "difficulty": "[1,1,1]", "originalName": "x"},
        ]});
        let tracks = parse_tracks(&value);
        assert_eq!(tracks.iter().map(|t| t.file.as_str()).collect::<Vec<_>>(), ["a-1", "b"]);
        assert_eq!(tracks[1].levels, [1, 0, 3]);
        assert_eq!(tracks[0].levels, [0, 0, 0]);
    }
}
