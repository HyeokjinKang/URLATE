//! app/info.rs
//! The overall ranking, the story of the game and the credits.

use super::ui::{Rect, Scroll};
use super::{App, Panel};
use crate::core::judge::to_fixed;
use crate::gfx::game::group_digits;
use crate::gfx::{BLACK, Base, black, hex, metro, mont};
use crate::net::{API, SITE, open_page};
use femtovg::{Align, Paint};

#[derive(Default)]
pub struct Info {
    ranking: Scroll,
    about: Scroll,
    about_height: f32,
    credits: Scroll,
    credits_height: f32,
}

struct Credit {
    title: &'static str,
    note: &'static str,
    people: &'static [(&'static str, &'static str)],
}

const CREDITS: [Credit; 4] = [
    Credit {
        title: "Producer",
        note: "Game directed, developed, operated by",
        people: &[("coupy", "Coupy")],
    },
    Credit {
        title: "Designer",
        note: "Game designed by",
        people: &[("altari", "Altari")],
    },
    Credit {
        title: "Contributors",
        note: "(ex- Team Croissant)",
        people: &[
            ("sihyeon", "Sihyeon"),
            ("greenstar", "Greenstar"),
            ("ranol", "RanolP"),
            ("kiwiyou", "kiwiyou"),
        ],
    },
    Credit {
        title: "Thanks to",
        note: "",
        people: &[
            ("hanukoon", "Hanu"),
            ("geoplex", "Geoplex"),
            ("alkmerlin", "ALK"),
            ("", "..and You"),
        ],
    },
];

const ABOUT: [(&str, &[&str]); 5] = [
    ("info_game_title", &["info_game_p1", "info_game_p2", "info_game_p3"]),
    (
        "info_lite_title",
        &[
            "info_lite_p1",
            "info_lite_p2",
            "info_lite_p3",
            "info_lite_p4",
            "info_lite_p5",
        ],
    ),
    ("info_source_title", &["info_source_p1"]),
    ("info_news_title", &[]),
    (
        "info_upkeep_title",
        &["info_upkeep_p1", "info_upkeep_p2", "info_upkeep_p3"],
    ),
];

const LINKS: [(&str, &str, &str); 3] = [
    (
        "info_source_title",
        "info_source_front",
        "https://github.com/HyeokjinKang/URLATE",
    ),
    (
        "info_source_title",
        "info_source_back",
        "https://github.com/HyeokjinKang/URLATE-v3l-backend",
    ),
    ("info_news_title", "info_news_mirai", "https://mirai.urlate.coupy.dev"),
];

fn commas(value: i64) -> String {
    group_digits(value).trim_start_matches(['0', ',']).to_string()
}

impl App {
    fn scissor(&mut self, area: Rect) {
        self.g.cv.save();
        self.g.cv.intersect_scissor(area.x, area.y, area.w, area.h);
        self.ui.clip = Some(area);
    }

    fn end_scissor(&mut self) {
        self.ui.clip = None;
        self.g.cv.restore();
    }

    /* ---- Ranking ------------------------------------------------------------ */

    pub(super) fn ranking_opened(&mut self) {
        let url = format!("{API}/ranking/DESC/50");
        self.failed.remove(&url);
        self.net.request(&url, crate::net::Kind::Json);
    }

    pub(super) fn draw_ranking(&mut self) {
        self.draw_paper("option-art", "rank_title", Panel::Ranking);
        let d = self.dim();
        let (left, right) = (d.vw(10.0), d.vw(90.0));
        let columns = [
            left + d.vw(2.0),
            left + d.vw(7.0),
            right - d.vw(27.0),
            right - d.vw(12.0),
            right - d.vw(2.0),
        ];
        let head = d.vh(19.0);
        let keys = ["", "profile", "average_accuracy", "score_sum", "rating"];
        for (i, x) in columns.into_iter().enumerate() {
            let label = if i == 0 { "#".to_string() } else { self.text(keys[i]) };
            let align = if i < 2 { Align::Left } else { Align::Right };
            self.g
                .text(&label, x, head, mont(600, d.vh(2.0)), align, Base::Middle, BLACK);
        }
        self.g.rect(left, d.vh(22.0), right - left, 1.0, &Paint::color(BLACK));

        let area = Rect::new(left, d.vh(22.2), right - left, d.vh(75.0));
        let data = self.data.get(&format!("{API}/ranking/DESC/50")).cloned();
        let Some(rows) = data.as_deref().and_then(|v| v["results"].as_array()) else {
            if self.net.is_busy() {
                self.spinner(d.w / 2.0, d.h / 2.0, hex("#1788de"));
            } else {
                let message = self.text("loading_failed");
                let font = mont(500, d.vh(2.2));
                self.g.text(
                    &message,
                    d.w / 2.0,
                    d.h / 2.0,
                    font,
                    Align::Center,
                    Base::Middle,
                    hex("#555"),
                );
            }
            return;
        };
        let row = d.vh(6.6);
        let scrolled = self.info.ranking.update(&self.ui, area, row * rows.len() as f32);
        self.scissor(area);
        for (i, entry) in rows.iter().enumerate() {
            let top = area.y + row * i as f32 - scrolled;
            if top + row < area.y || top > area.bottom() {
                continue;
            }
            let y = top + row / 2.0;
            let number = |key: &str| {
                entry[key]
                    .as_f64()
                    .or(entry[key].as_str().and_then(|s| s.parse().ok()))
                    .unwrap_or(0.0)
            };
            let (normal, bold) = (mont(400, d.vh(2.0)), mont(700, d.vh(2.0)));
            self.g.text(
                &(i + 1).to_string(),
                columns[0],
                y,
                bold,
                Align::Left,
                Base::Middle,
                BLACK,
            );
            let size = d.vh(4.0);
            self.g
                .circle(columns[1] + size / 2.0, y, size / 2.0, &Paint::color(hex("#e4e4e4")));
            let explicit = number("explicit") % 2.0 == 1.0;
            if let Some(url) = entry["picture"]
                .as_str()
                .filter(|url| url.starts_with("https://") && !explicit)
                && let Some(picture) = self.image(url)
            {
                self.g
                    .image_cover(picture, columns[1], y - size / 2.0, size, size, size / 2.0);
            }
            let name = entry["nickname"].as_str().unwrap_or_default();
            self.g.text(
                name,
                columns[1] + size + d.vh(1.2),
                y,
                normal,
                Align::Left,
                Base::Middle,
                BLACK,
            );
            let accuracy = format!("{}%", to_fixed(number("accuracy"), 2));
            self.g
                .text(&accuracy, columns[2], y, normal, Align::Right, Base::Middle, BLACK);
            self.g.text(
                &commas(number("scoreSum") as i64),
                columns[3],
                y,
                normal,
                Align::Right,
                Base::Middle,
                BLACK,
            );
            let rating = to_fixed(number("rating") / 100.0, 2);
            self.g
                .text(&rating, columns[4], y, bold, Align::Right, Base::Middle, BLACK);
            self.g
                .rect(left, top + row - 1.0, right - left, 1.0, &Paint::color(hex("#ddd")));
        }
        self.end_scissor();
    }

    /* ---- About -------------------------------------------------------------- */

    pub(super) fn draw_about(&mut self) {
        self.draw_paper("about-art", "", Panel::About);
        let d = self.dim();
        let area = Rect::new(0.0, 0.0, d.vw(85.0), d.h);
        let scrolled = self
            .info
            .about
            .update(&self.ui, Rect::new(0.0, 0.0, d.w, d.h), self.info.about_height);
        self.scissor(area);
        let (x, width) = (d.vw(20.0), d.vw(60.0));
        let mut y = d.vh(8.0) - scrolled;
        let font = mont(500, d.vh(2.0));
        for (title, paragraphs) in ABOUT {
            y += d.vh(3.0);
            let heading = self.text(title);
            self.g
                .text(&heading, x, y, mont(700, d.vh(3.0)), Align::Left, Base::Middle, BLACK);
            y += d.vh(4.4);
            for (_, label, url) in LINKS.into_iter().filter(|(section, ..)| *section == title) {
                let label = self.text(label);
                let w = self.g.measure(&label, font);
                self.g
                    .text(&label, x, y, font, Align::Left, Base::Middle, hex("#2196f3"));
                if self.ui.click(Rect::new(x, y - d.vh(1.6), w, d.vh(3.2))) {
                    open_page(url);
                }
                y += d.vh(4.0);
            }
            for key in paragraphs {
                let text = self.text(key);
                for line in self.g.wrap(&text, font, width) {
                    self.g.text(&line, x, y, font, Align::Left, Base::Middle, BLACK);
                    y += d.vh(4.0);
                }
            }
        }
        self.info.about_height = y + scrolled + d.vh(4.0);
        self.end_scissor();
    }

    /* ---- Credits ------------------------------------------------------------ */

    pub(super) fn draw_info(&mut self) {
        let d = self.dim();
        self.draw_paper("option-art", "", Panel::Info);
        let screen = Rect::new(0.0, 0.0, d.w, d.h);
        let scrolled = self.info.credits.update(&self.ui, screen, self.info.credits_height);
        self.scissor(Rect::new(0.0, d.vh(11.0), d.w, d.h - d.vh(11.0)));
        let cx = d.w / 2.0;
        let mut y = d.vh(13.0) - scrolled;
        if let Some(logo) = self.pictures.get("logo").copied() {
            let h = d.vh(13.5);
            let w = h * logo.w / logo.h;
            self.g.image(logo, cx - w / 2.0, y, w, h);
        }
        y += d.vh(19.0);
        let ink = hex("#333");
        self.g.text(
            "URLATE is under the AGPLv3 License.",
            cx,
            y,
            metro(700, d.vh(3.0)),
            Align::Center,
            Base::Middle,
            ink,
        );
        y += d.vh(5.5);
        let font = metro(400, d.vh(2.3));
        let notices = [
            "Copyright notices for resources included in the game are located at urlate.coupy.dev/info.",
            "Excluding some music and images, URLATE resources are copyrighted by Coupy.",
        ];
        for (i, line) in notices.into_iter().enumerate() {
            self.g.text(line, cx, y, font, Align::Center, Base::Middle, ink);
            let w = self.g.measure(line, font);
            if i == 0 && self.ui.click(Rect::new(cx - w / 2.0, y - d.vh(1.6), w, d.vh(3.2))) {
                open_page(&format!("{SITE}/info"));
            }
            y += d.vh(3.6);
        }
        y += d.vh(5.0);
        for credit in CREDITS {
            self.g.text(
                credit.title,
                cx,
                y,
                metro(700, d.vh(3.0)),
                Align::Center,
                Base::Middle,
                ink,
            );
            y += d.vh(3.4);
            if !credit.note.is_empty() {
                self.g.text(
                    credit.note,
                    cx,
                    y,
                    metro(500, d.vh(2.0)),
                    Align::Center,
                    Base::Middle,
                    hex("#aaa"),
                );
                y += d.vh(3.4);
            }
            let size = d.vh(14.0);
            let step = size + d.vh(3.4);
            for (i, (picture, name)) in credit.people.iter().enumerate() {
                let x = cx + (i as f32 - (credit.people.len() as f32 - 1.0) / 2.0) * step - size / 2.0;
                let r = Rect::new(x, y, size, size);
                self.shadow(r, d.vh(1.0), 0.1);
                self.g
                    .round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(crate::gfx::WHITE));
                if let Some(picture) = self.pictures.get(picture).copied() {
                    self.g.image_cover(picture, r.x, r.y, r.w, r.h, d.vh(1.0));
                }
                let middle = r.center().0;
                self.g.text(
                    name,
                    middle,
                    r.bottom() + d.vh(2.4),
                    metro(600, d.vh(2.0)),
                    Align::Center,
                    Base::Middle,
                    ink,
                );
            }
            y += size + d.vh(9.0);
        }
        self.g.rect(
            cx - d.vw(2.0),
            y - d.vh(1.0),
            d.vw(4.0),
            d.vh(0.2),
            &Paint::color(black(0.8)),
        );
        y += d.vh(4.0);
        let font = metro(400, d.vh(1.8));
        for line in [
            "Fonts: Montserrat, Metropolis, Pretendard",
            "Built with femtovg, wgpu, winit, cpal and Symphonia",
        ] {
            self.g.text(line, cx, y, font, Align::Center, Base::Middle, hex("#777"));
            y += d.vh(3.0);
        }
        self.info.credits_height = y + scrolled + d.vh(5.0);
        self.end_scissor();
    }
}
