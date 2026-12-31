//! app/play.rs
//! One song from its loading screen to its result.

use super::ui::Rect;
use super::{Answer, App, Page, Panel, What, svg};
use crate::audio::Clip;
use crate::backdrop::LEAVE;
use crate::core::pattern::Pattern;
use crate::core::play::{MAX_PAUSES, Options, Play, Press};
use crate::core::sweep::Point;
use crate::gfx::game::{GameRenderer, View, group_digits};
use crate::gfx::skin::Skin;
use crate::gfx::{BLACK, Base, WHITE, black, hex, mont, white};
use crate::net::{API, CDN, Kind, key};
use crate::store::Record;
use femtovg::{Align, Paint, Path};
use std::sync::Arc;
use std::time::Instant;

const DIFFICULTIES: [&str; 3] = ["EZ", "MID", "HARD"];
const TUTORIAL: usize = 3; // in place of a difficulty
const MENU_DELAY_MS: f64 = 1000.0;
const SONG_DELAY_MS: f64 = 2000.0;
const FADE_MS: f64 = 1000.0;
const RETRY_MS: f64 = 100.0;
const RESULT_CANVAS_MS: f64 = 500.0;
const FPS_INTERVAL_MS: f64 = 500.0;
const LONGEST_FRAME_MS: f64 = 100.0;
const DEFAULT_SKIN: &str = include_str!("../../assets/Default.json");

struct Finish {
    at: f64,
    /// Whether the song went on after the last note, which shows the result sooner.
    song_playing: bool,
    song_ms: f64,
}

pub struct Playing {
    file: String,
    title: String,
    difficulty: usize,
    level: u32,
    auto: bool,
    rate: f64,
    pattern_url: String,
    song_url: String,
    song: Option<Arc<Clip>>,
    pub play: Option<Play>,
    renderer: GameRenderer,
    failed: bool,

    entered: f64,
    ready_at: Option<f64>,
    started_at: Option<f64>,
    song_started: bool,
    menu: bool,
    paused: bool,
    resume_point: Option<Point>,
    retry_at: Option<f64>,
    finish: Option<Finish>,

    frames: u32,
    frames_since: f64,
    fps: u32,
    longest_frame: f64,
    last_frame: f64,
    frame_count: u64,
}

impl Playing {
    /// Whether frames matter more than power.
    pub fn is_running(&self) -> bool {
        self.started_at.is_some() && !self.menu && self.finish.is_none()
    }

    fn is_tutorial(&self) -> bool {
        self.difficulty == TUTORIAL
    }
}

impl App {
    /* ---- Entering ----------------------------------------------------------- */

    pub(super) fn prepare_play(&mut self, file: &str, difficulty: usize, auto: bool) {
        let track = self.tracks.iter().find(|t| t.file == file);
        let original = self.store.settings.general.detail_lang == "original";
        let title = track
            .map(|t| if original { &t.original_name } else { &t.name }.clone())
            .unwrap_or_default();
        let level = track.map_or(0, |t| t.levels[difficulty]);
        let song_url = format!("{CDN}/tracks/{}/{file}.ogg", self.store.settings.sound.res);
        let pattern_url = format!("{CDN}/URLATE-patterns/{file}/{difficulty}.json");
        self.prepare(file.to_string(), title, difficulty, level, auto, song_url, pattern_url);
    }

    pub(super) fn start_tutorial(&mut self) {
        let lang = self.store.settings.general.lang.clone();
        self.prepare(
            "tutorial".to_string(),
            "Tutorial".to_string(),
            TUTORIAL,
            0,
            false,
            format!("{CDN}/tracks/192kbps/tutorial.ogg"),
            format!("{CDN}/URLATE-patterns/tutorial/0_{lang}.json"),
        );
        self.enter_play();
    }

    fn prepare(
        &mut self,
        file: String,
        title: String,
        difficulty: usize,
        level: u32,
        auto: bool,
        song_url: String,
        pattern_url: String,
    ) {
        let rate = if difficulty == TUTORIAL {
            1.0
        } else {
            self.store.settings.choices.rate
        };
        self.end_play();
        self.data.remove(&pattern_url);
        self.failed.remove(&pattern_url);
        self.failed.remove(&key(&song_url, &Kind::Sound(rate)));
        self.net.request(&pattern_url, Kind::Json);
        self.clip(&song_url, rate);
        let skin = Skin::parse(DEFAULT_SKIN).unwrap_or_default();
        self.play = Some(Playing {
            file,
            title,
            difficulty,
            level,
            auto,
            rate,
            pattern_url,
            song_url,
            song: None,
            play: None,
            renderer: GameRenderer::new(skin),
            failed: false,
            entered: self.now,
            ready_at: None,
            started_at: None,
            song_started: false,
            menu: false,
            paused: false,
            resume_point: None,
            retry_at: None,
            finish: None,
            frames: 0,
            frames_since: self.now,
            fps: 0,
            longest_frame: 0.0,
            last_frame: 0.0,
            frame_count: 0,
        });
    }

    pub(super) fn enter_play(&mut self) {
        if let Some(playing) = &mut self.play {
            playing.entered = self.now;
        }
        self.panels.clear();
        self.music = None;
        self.playing_music = None;
        self.audio.stop(300.0);
        self.go(Page::Play);
    }

    /// Starts a song without going through the menus.
    pub(super) fn start_play(&mut self, file: &str, difficulty: usize, auto: bool) {
        self.prepare_play(file, difficulty, auto);
        self.enter_play();
    }

    pub(super) fn end_play(&mut self) {
        if let Some(mut playing) = self.play.take() {
            playing.renderer.dispose(&mut self.g);
            self.save_replay_log(&playing);
        }
    }

    pub(super) fn leave_play(&mut self) {
        let tutorial = self.play.as_ref().is_some_and(|p| p.is_tutorial());
        self.unlock();
        self.end_play();
        self.audio.stop(300.0);
        self.dialog = None;
        self.go(Page::Home);
        self.select.come_back();
        if !tutorial {
            self.open(Panel::Select);
            if let Some(open) = self.panels.last_mut() {
                open.since = f64::NEG_INFINITY;
            }
        }
        self.end_sync();
    }

    fn save_replay_log(&self, playing: &Playing) {
        let (Some(path), Some(play)) = (&self.launch.replay_log, &playing.play) else {
            return;
        };
        let counts = &play.counts;
        let log = serde_json::json!({
            "file": playing.file,
            "difficulty": playing.difficulty,
            "rate": playing.rate,
            "score": play.score,
            "maxCombo": play.max_combo,
            "counts": [counts.perfect, counts.great, counts.good, counts.bad, counts.miss, counts.bullet],
            "record": play.replay_log(),
        });
        if let Err(error) = std::fs::write(path, log.to_string()) {
            eprintln!("Failed to save the replay log: {error}");
        }
    }

    /// Builds the play once the chart and the song are here.
    fn try_ready(&mut self) {
        let Some(playing) = &self.play else { return };
        if playing.play.is_some() || playing.failed {
            return;
        }
        let (pattern_url, song_url, rate) = (playing.pattern_url.clone(), playing.song_url.clone(), playing.rate);
        let song_key = key(&song_url, &Kind::Sound(rate));
        if self.failed.contains(&pattern_url) || self.failed.contains(&song_key) {
            if let Some(playing) = &mut self.play {
                playing.failed = true;
            }
            return;
        }
        let song = self.clip(&song_url, rate);
        let chart = self.data.get(&pattern_url).cloned();
        let (Some(song), Some(chart)) = (song, chart) else {
            return;
        };
        let (w, h) = (self.g.w as f64, self.g.h as f64);
        let Some(playing) = &mut self.play else { return };
        let pattern = match Pattern::parse(&chart.to_string()) {
            Ok(pattern) => pattern,
            Err(error) => {
                eprintln!("{pattern_url}: {error}");
                playing.failed = true;
                return;
            }
        };
        let settings = &self.store.settings;
        let best = if playing.auto || playing.is_tutorial() {
            i64::MAX
        } else {
            self.store.record(&playing.file, playing.difficulty).record
        };
        let options = Options {
            sync: settings.sound.offset,
            visual_sync: settings.display.offset,
            sens: settings.input.sens,
            rate,
            auto: playing.auto,
            combo_count: settings.game.combo_count,
            song_ms: song.duration_ms(),
            width: w,
            height: h,
            best,
            seed: self.now.to_bits(),
        };
        if playing.title.is_empty() {
            playing.title = pattern.info.track.clone();
        }
        playing.play = Some(Play::new(pattern, options));
        playing.song = Some(song);
        playing.ready_at = Some(self.now);
        self.clips.retain(|(name, _)| *name == song_key);
    }

    /* ---- Flow --------------------------------------------------------------- */

    fn begin_play(&mut self) {
        let now = self.now;
        let Some(playing) = &mut self.play else { return };
        if playing.ready_at.is_some() && playing.started_at.is_none() {
            playing.started_at = Some(now);
            self.lock();
        }
    }

    fn start_song(&mut self, t: f64) {
        let Some(playing) = &mut self.play else { return };
        let (Some(song), Some(play)) = (&playing.song, &mut playing.play) else {
            return;
        };
        playing.song_started = true;
        play.start(t);
        self.audio.play(song.clone(), 0.0, false, 0.0);
    }

    fn open_menu(&mut self, at: Instant) {
        let t = self.ms(at);
        let song_ms = self.audio.song_ms(at);
        let was_playing = self.audio.playing();
        let Some(playing) = &mut self.play else { return };
        let Some(play) = &mut playing.play else { return };
        if was_playing {
            play.release_all(t, song_ms, true);
            play.pause(t, song_ms);
            self.audio.pause(at);
        }
        if !playing.paused {
            playing.resume_point = Some(play.cursor);
        }
        playing.paused = true;
        playing.menu = true;
        self.unlock();
        self.ui.release();
    }

    /// Closes the menu. The song goes on once the point where it stopped is clicked.
    fn close_menu(&mut self, at: Instant) {
        let Some(playing) = &mut self.play else { return };
        if playing.play.as_ref().is_none_or(|p| p.resume_blocked()) {
            return;
        }
        playing.menu = false;
        let auto = playing.auto;
        self.lock();
        if auto {
            self.unpause(at);
        }
    }

    fn unpause(&mut self, at: Instant) {
        let t = self.ms(at);
        let song_ms = self.audio.song_ms(at);
        let Some(playing) = &mut self.play else { return };
        let Some(play) = &mut playing.play else { return };
        if play.resume_blocked() {
            return;
        }
        play.resume(t, song_ms);
        playing.paused = false;
        playing.resume_point = None;
        if playing.song_started {
            self.audio.resume();
        } else {
            self.start_song(t);
        }
    }

    fn retry(&mut self) {
        let now = self.now;
        let Some(playing) = &mut self.play else { return };
        if playing.retry_at.is_none_or(|at| now - at > RETRY_MS) {
            playing.retry_at = Some(now);
            self.lock();
        }
    }

    fn restart(&mut self, t: f64) {
        self.audio.stop(0.0);
        let best = self
            .play
            .as_ref()
            .map(|p| self.store.record(&p.file, p.difficulty.min(2)).record)
            .unwrap_or(0);
        let Some(playing) = &mut self.play else { return };
        let Some(play) = &mut playing.play else { return };
        *play = play.restarted();
        if !playing.auto && playing.difficulty != TUTORIAL {
            play.options.best = best;
        }
        playing.renderer.restart();
        playing.finish = None;
        playing.menu = false;
        playing.paused = false;
        playing.resume_point = None;
        self.start_song(t);
    }

    fn finish_play(&mut self, song_playing: bool, song_ms: f64) {
        let now = self.now;
        let Some(playing) = &mut self.play else { return };
        let Some(play) = &playing.play else { return };
        if playing.finish.is_some() {
            return;
        }
        playing.finish = Some(Finish {
            at: now,
            song_playing,
            song_ms,
        });
        let result = Record {
            record: play.score,
            rank: play.counts.rank().to_string(),
            medal: play.counts.medal(),
            max_combo: play.max_combo,
            accuracy: play.counts.accuracy(),
        };
        let (file, difficulty, auto) = (playing.file.clone(), playing.difficulty, playing.auto);
        self.unlock();
        self.ui.release();
        if !song_playing {
            self.audio.stop(0.0);
            if let Some(clip) = self.clip(&format!("{CDN}/tracks/result.mp3"), 1.0) {
                self.audio.effect(&clip, self.store.settings.sound.volume.effect);
            }
        }
        if difficulty == TUTORIAL {
            self.store.settings.choices.tutorial_done = true;
            self.store.save();
        } else if auto {
            self.toast(self.text("auto_medal"));
        } else if let Err(error) = self.store.add_record(&file, difficulty, result) {
            self.toast(format!("{} ({error})", self.text("record_failed")));
        }
    }

    pub(super) fn play_resized(&mut self) {
        let (w, h) = (self.g.w as f64, self.g.h as f64);
        if let Some(play) = self.play.as_mut().and_then(|p| p.play.as_mut()) {
            play.resize(w, h);
        }
        if let Some(script) = &mut self.script {
            script.resize(w as f32, h as f32);
        }
    }

    /// The window lost the keyboard.
    pub(super) fn play_blurred(&mut self, at: Instant) {
        let now = self.now;
        let Some(playing) = &self.play else { return };
        if self.page == Page::Play
            && !playing.menu
            && playing.finish.is_none()
            && playing.started_at.is_some_and(|t| now - t >= MENU_DELAY_MS)
        {
            self.open_menu(at);
        }
    }

    /* ---- Input -------------------------------------------------------------- */

    /// Handles input of the play screen. Returns false for what the widgets should get.
    pub(super) fn play_event(&mut self, at: Instant, what: &What) -> bool {
        if self.dialog.is_some() {
            if let What::Key {
                code,
                label,
                down: true,
                repeat,
                ..
            } = what
            {
                self.key(code, label, *repeat);
            }
            return false;
        }
        let now = self.now;
        let Some(playing) = &self.play else { return false };
        let is_escape = matches!(what, What::Key { code, down: true, repeat: false, .. } if code == "Escape");
        let is_press = matches!(
            what,
            What::Key {
                down: true,
                repeat: false,
                ..
            } | What::Button { down: true, .. }
        );

        if playing.finish.is_some() {
            if is_escape {
                self.leave_play();
            }
            return false;
        }
        let Some(started) = playing.started_at else {
            if is_escape {
                self.leave_play();
            } else if is_press && playing.ready_at.is_some() {
                self.begin_play();
                return true;
            }
            return false;
        };
        let menu_allowed = now - started >= MENU_DELAY_MS;
        if is_escape {
            if playing.menu {
                self.close_menu(at);
            } else if menu_allowed {
                self.open_menu(at);
            }
            return true;
        }
        if playing.menu {
            return false;
        }
        self.game_event(at, what, menu_allowed);
        true
    }

    fn game_event(&mut self, at: Instant, what: &What, allowed: bool) {
        let t = self.ms(at);
        let running = self.audio.playing();
        let song_ms = self.audio.song_ms(at);
        let input = self.store.settings.input.clone();
        let zoom = self.store.settings.game.size;
        let Some(playing) = &mut self.play else { return };
        let (auto, paused, resume_point) = (playing.auto, playing.paused, playing.resume_point);
        let Some(play) = &mut playing.play else { return };

        let mut press = |code: &str, label: &str, typed: bool| -> bool {
            if !allowed {
                return false;
            }
            if paused {
                let Some(point) = resume_point else { return true };
                let radius = GameRenderer::resume_radius(play.options.width, zoom);
                let dx = (play.cursor.x - point.x) * play.options.width / 200.0;
                let dy = (play.cursor.y - point.y) * play.options.height / 200.0;
                return dx * dx + dy * dy <= radius * radius;
            }
            if auto || (!typed && !input.mouse) {
                return false;
            }
            if running {
                play.press(t, song_ms, Press::Button(code, label));
            } else {
                play.press_idle(t);
            }
            false
        };

        match what {
            What::Motion(dx, dy) if !auto || !running => play.move_cursor(t, *dx, *dy),
            What::Key {
                code,
                label,
                down: true,
                repeat: false,
                ..
            } => {
                let is_letter = label.len() == 1 && label.chars().all(|c| c.is_ascii_alphabetic());
                if match input.keys {
                    1 => !is_letter,
                    2 => code != "KeyZ" && code != "KeyX",
                    _ => false,
                } {
                    return;
                }
                if press(code, label, true) {
                    self.unpause(at);
                }
            }
            What::Button { number, down: true } => {
                let name = format!("{number}mouse");
                if press(&name, &name, false) {
                    self.unpause(at);
                }
            }
            What::Key {
                code,
                label,
                down: false,
                ..
            } => play.release(t, song_ms, running, code, label),
            What::Button { number, down: false } => {
                let name = format!("{number}mouse");
                play.release(t, song_ms, running, &name, &name);
            }
            What::Wheel(delta) if !auto && !paused && allowed && *delta != 0.0 => {
                if t - self.last_wheel < super::WHEEL_INTERVAL_MS {
                    return;
                }
                self.last_wheel = t;
                let up = (*delta > 0.0) != input.wheel_reverse;
                if running {
                    play.press(t, song_ms, Press::Wheel(if up { 1 } else { -1 }));
                } else {
                    play.press_idle(t);
                }
            }
            _ => {}
        }
    }

    /* ---- Update ------------------------------------------------------------- */

    pub(super) fn update_play(&mut self, at: Instant) {
        self.try_ready();
        let now = self.now;
        self.clip(&format!("{CDN}/tracks/result.mp3"), 1.0);
        let Some(playing) = &self.play else { return };
        if let Some(retry) = playing.retry_at
            && now - retry >= RETRY_MS
            && (playing.menu || playing.finish.is_some())
        {
            self.restart(now);
        }
        let Some(playing) = &self.play else { return };
        if let Some(started) = playing.started_at
            && !playing.song_started
            && !playing.paused
            && now - started >= SONG_DELAY_MS
        {
            self.start_song(now);
        }

        let song_ms = self.audio.song_ms(at);
        let is_playing = self.audio.playing();
        let Some(playing) = &mut self.play else { return };
        if playing.finish.as_ref().is_some_and(|f| now - f.at > RESULT_CANVAS_MS) || playing.started_at.is_none() {
            if is_playing && playing.song.as_ref().is_some_and(|s| song_ms >= s.duration_ms()) {
                self.audio.stop(0.0);
            }
            return;
        }
        let Some(play) = &mut playing.play else { return };
        let ended = is_playing && song_ms >= play.options.song_ms;
        play.frame(now, song_ms, is_playing && !ended && playing.finish.is_none());
        if play.finished || ended {
            self.finish_play(!ended, song_ms.min(self.audio.song_duration()));
        }
    }

    fn count_frame(&mut self) {
        let now = self.now;
        let Some(playing) = &mut self.play else { return };
        if playing.song_started && !playing.paused {
            let elapsed = now - playing.last_frame;
            if playing.last_frame > 0.0 && elapsed < LONGEST_FRAME_MS * 100.0 {
                playing.longest_frame = playing.longest_frame.max(elapsed);
            }
            playing.last_frame = now;
            playing.frame_count += 1;
        } else {
            playing.last_frame = 0.0;
        }
        playing.frames += 1;
        let elapsed = now - playing.frames_since;
        if elapsed >= FPS_INTERVAL_MS {
            playing.fps = (playing.frames as f64 * 1000.0 / elapsed).round() as u32;
            playing.frames = 0;
            playing.frames_since = now;
        }
    }

    pub(super) fn report_play(&self) {
        let Some(playing) = &self.play else { return };
        let Some(play) = &playing.play else { return };
        println!(
            "song: {} {}\nfinished: {}\nscore: {} combo: {} accuracy: {}% rank: {}\ncounts: {:?}\nframes: {} fps: {} longest frame: {:.1} ms",
            playing.file,
            playing.difficulty,
            playing.finish.is_some(),
            play.score,
            play.max_combo,
            play.counts.accuracy(),
            play.counts.rank(),
            play.counts,
            playing.frame_count,
            playing.fps,
            playing.longest_frame,
        );
    }

    /* ---- Drawing ------------------------------------------------------------ */

    pub(super) fn draw_play(&mut self, at: Instant) {
        self.count_frame();
        let d = self.dim();
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(BLACK));
        let Some(playing) = &self.play else { return };
        let file = if playing.is_tutorial() {
            "urlate".to_string()
        } else {
            playing.file.clone()
        };
        let album = self.album_url(&file);
        if let Some((_, leave)) = self.backdrop(&album) {
            self.draw_backdrop(leave, LEAVE.scale, LEAVE.light);
        }
        self.draw_canvas(at, &album);
        self.draw_loading_screen(&album);
        self.draw_menu(at);
        self.draw_result(&album);
        self.draw_flashes();
    }

    fn draw_canvas(&mut self, at: Instant, album: &str) {
        let now = self.now;
        let song_ms = self.audio.song_ms(at);
        let picture = self.image(album);
        let settings = self.store.settings.game.clone();
        let hide_text = self.store.settings.choices.disable_text;
        let Some(playing) = &mut self.play else { return };
        let (Some(started), Some(play)) = (playing.started_at, &playing.play) else {
            return;
        };
        let mut opacity = ((now - started) / FADE_MS).clamp(0.0, 1.0);
        let mut song_ms = song_ms;
        if let Some(finish) = &playing.finish {
            let delay = if finish.song_playing { 0.0 } else { 500.0 };
            opacity = 1.0 - ((now - finish.at - delay) / 700.0).clamp(0.0, 1.0);
            song_ms = finish.song_ms;
        }
        if opacity <= 0.0 {
            return;
        }
        let view = View {
            album: picture,
            difficulty: playing.difficulty,
            fps: settings.counter.then_some(playing.fps),
            judge_skin: settings.judge_skin,
            hidden: settings.hidden_judges,
            combo_alert: settings.combo_alert,
            hide_text: hide_text && playing.difficulty != TUTORIAL,
            cursor_zoom: settings.size,
            resume_point: playing.resume_point.filter(|_| playing.paused && !playing.menu),
        };
        self.g.opacity = opacity as f32;
        self.g.alpha(1.0);
        self.g.cv.save();
        playing.renderer.draw(&mut self.g, play, song_ms, now, &view);
        self.g.cv.restore();
        let (medal, prompts) = (play.medal, view.resume_point.is_some());
        self.g.alpha(1.0);
        self.draw_medals(medal);
        if prompts {
            self.draw_resume_prompt();
        }
        self.g.opacity = 1.0;
        self.g.alpha(1.0);
    }

    fn draw_medals(&mut self, medal: i32) {
        let d = self.dim();
        let size = d.vh(2.5);
        for (icon, at) in [(svg!("fc"), 0), (svg!("ap"), 1)] {
            let lost = self.ui.ease(icon.0, if medal >= at { 0.0 } else { 1.0 }, 1000.0);
            if lost >= 1.0 {
                continue;
            }
            let Some(picture) = self.icon(icon, size) else { continue };
            let eased = 1.0 - (1.0 - lost).powi(3);
            let x = d.w - d.vw(8.0) + d.vh(6.5) - picture.w / 2.0 + d.vw(1.0) * eased;
            let y = d.vh(5.0) - d.vw(0.4) + picture.h / 2.0 + d.vh(2.0) * eased;
            self.g.saved(|g| {
                g.alpha(1.0 - eased as f64);
                g.cv.translate(x, y);
                g.cv.rotate(50f32.to_radians() * eased);
                g.image(picture, -picture.w / 2.0, -picture.h / 2.0, picture.w, picture.h);
            });
        }
    }

    fn draw_resume_prompt(&mut self) {
        let d = self.dim();
        let label = self.text("resume_prompt");
        let font = mont(600, d.vh(3.0));
        let w = self.g.measure(&label, font) + d.vh(3.0);
        let h = d.vh(6.6);
        let swing = -((self.now / 1000.0 * std::f64::consts::PI).cos() as f32) * d.vh(2.0);
        let (x, y) = ((d.w - w) / 2.0, (d.h - h) / 2.0 + swing);
        self.g.round_rect(x, y, w, h, d.vh(0.6), &Paint::color(white(0.8)));
        self.g
            .text(&label, d.w / 2.0, y + h / 2.0, font, Align::Center, Base::Middle, BLACK);
    }

    /* ---- Loading screen ----------------------------------------------------- */

    fn draw_loading_screen(&mut self, album: &str) {
        let now = self.now;
        let d = self.dim();
        let Some(playing) = &self.play else { return };
        let opacity = match playing.started_at {
            Some(started) => 1.0 - (now - started) / FADE_MS,
            None => (now - playing.entered) / 500.0,
        };
        if opacity <= 0.0 || playing.finish.is_some() {
            return;
        }
        let info = playing.play.as_ref().map(|p| p.pattern.info.clone());
        let (title, tutorial, failed) = (playing.title.clone(), playing.is_tutorial(), playing.failed);
        let ready_at = playing.ready_at.filter(|_| playing.started_at.is_none());
        let (kind, level) = if tutorial {
            ("Tutorial", "Mode".to_string())
        } else {
            (DIFFICULTIES[playing.difficulty], playing.level.to_string())
        };
        self.g.opacity = opacity.clamp(0.0, 1.0) as f32;
        self.g.alpha(1.0);
        self.g
            .rect(0.0, 0.0, d.w, d.h, &Paint::color(crate::gfx::fade(hex("#333333"), 0.2)));

        // Album
        let side = d.vw(28.0).min(d.vh(50.0));
        let line = d.vh(0.28).max(2.0);
        let r = Rect::new((d.w - side) / 2.0, d.h / 2.0 - side / 2.0 - d.vh(8.0), side, side);
        self.shadow(r, 0.0, 0.5);
        self.g.rect(
            r.x - line,
            r.y - line,
            side + line * 2.0,
            side + line * 2.0,
            &Paint::color(WHITE),
        );
        if let Some(picture) = self.image(album) {
            self.g.image_cover(picture, r.x, r.y, r.w, r.h, 0.0);
        }
        let strip = d.vh(3.8);
        self.g.rect(r.x, r.bottom() - strip, side, strip, &Paint::color(WHITE));
        let cy = r.bottom() - strip / 2.0;
        let (normal, bold) = (mont(400, d.vh(1.8)), mont(800, d.vh(1.8)));
        let pad = d.vh(1.0);
        if let Some(info) = &info {
            let label = "Pattern by -";
            self.g
                .text(label, r.x + pad, cy, normal, Align::Left, Base::Middle, BLACK);
            let x = r.x + pad + self.g.measure(label, normal) + d.vh(0.6);
            self.g.text(&info.author, x, cy, bold, Align::Left, Base::Middle, BLACK);
        }
        self.g
            .text(&level, r.right() - pad, cy, bold, Align::Right, Base::Middle, BLACK);
        let x = r.right() - pad - self.g.measure(&level, bold) - d.vh(0.6);
        self.g.text(kind, x, cy, normal, Align::Right, Base::Middle, BLACK);

        // Texts
        let y = r.bottom() + d.vh(6.6);
        let font = mont(800, d.vh(5.0));
        let title = self.g.fit(&title, font, d.vw(80.0));
        self.g
            .text(&title, d.w / 2.0, y, font, Align::Center, Base::Middle, WHITE);
        if let Some(info) = &info {
            let font = mont(600, d.vh(3.0));
            let producer = self.g.fit(&info.producer, font, d.vw(80.0));
            self.g.text(
                &producer,
                d.w / 2.0,
                y + d.vh(4.8),
                font,
                Align::Center,
                Base::Middle,
                white(0.7),
            );
        }
        let font = mont(600, d.vh(2.2));
        let y = y + d.vh(11.4);
        if failed {
            let message = self.text("loading_failed");
            self.g.text(
                &message,
                d.w / 2.0,
                y,
                font,
                Align::Center,
                Base::Middle,
                hex("#ff8a75"),
            );
            let back = Rect::new((d.w - d.vh(26.0)) / 2.0, y + d.vh(3.0), d.vh(26.0), d.vh(5.0));
            let label = self.text("back_to_main");
            if self.button(back, &label, super::ui::GRAY) {
                self.leave_play();
                return;
            }
        } else if let Some(ready) = ready_at {
            let pulse = 0.7 + 0.3 * ((now - ready) / 1200.0 * std::f64::consts::PI).cos() as f32;
            let message = self.text("click_to_start");
            self.g
                .text(&message, d.w / 2.0, y, font, Align::Center, Base::Middle, white(pulse));
        } else if self.play.as_ref().is_some_and(|p| p.started_at.is_none()) {
            self.spinner(d.w / 2.0, y, WHITE);
        }
        let font = mont(800, d.vh(1.6));
        self.g.text(
            "URLATE",
            d.w - d.vw(2.0),
            d.h - d.vh(3.0),
            font,
            Align::Right,
            Base::Middle,
            WHITE,
        );
        if let Some(info) = info.filter(|_| !tutorial) {
            self.draw_author(&info.author, &info.comment);
        }
        self.g.opacity = 1.0;
        self.g.alpha(1.0);
    }

    fn draw_author(&mut self, author: &str, comment: &str) {
        let d = self.dim();
        let size = d.vh(5.0);
        let (x, y) = (d.vw(2.0), d.h - d.vh(2.0) - size);
        let is_plain = !author.is_empty() && author.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
        let answer = if is_plain {
            self.json(&format!("{API}/profilePic/{author}"))
        } else {
            None
        };
        let url = answer
            .as_deref()
            .and_then(|v| v["picture"].as_str())
            .filter(|url| url.starts_with("https://"));
        let picture = url.map(str::to_string).and_then(|url| self.image(&url));
        self.g
            .circle(x + size / 2.0, y + size / 2.0, size / 2.0, &Paint::color(white(0.3)));
        if let Some(picture) = picture {
            self.g.image_cover(picture, x, y, size, size, size / 2.0);
        }
        self.g
            .ring(x + size / 2.0, y + size / 2.0, size / 2.0, 1.0, &Paint::color(WHITE));
        if comment.is_empty() {
            return;
        }
        let font = mont(500, d.vh(1.6));
        let comment = self.g.fit(comment, font, d.vw(60.0));
        let w = self.g.measure(&comment, font) + d.vh(2.0);
        let h = d.vh(3.6);
        let (left, cy) = (x + size + d.vh(1.8), y + size / 2.0);
        let paint = Paint::color(white(0.8));
        self.g.round_rect(left, cy - h / 2.0, w, h, d.vh(0.7), &paint);
        let mut path = Path::new();
        path.move_to(left - d.vh(0.9), cy);
        path.line_to(left, cy - d.vh(0.8));
        path.line_to(left, cy + d.vh(0.8));
        path.close();
        self.g.fill(&path, &paint);
        self.g
            .text(&comment, left + w / 2.0, cy, font, Align::Center, Base::Middle, BLACK);
    }

    /* ---- Pause menu --------------------------------------------------------- */

    fn draw_menu(&mut self, at: Instant) {
        let Some(playing) = &self.play else { return };
        if !playing.menu {
            return;
        }
        let Some(play) = &playing.play else { return };
        let (limited, blocked, pauses) = (play.pause_limited(), play.resume_blocked(), play.pauses);
        let tutorial = playing.is_tutorial();
        let d = self.dim();
        self.g
            .rect(0.0, 0.0, d.w, d.h, &Paint::color(crate::gfx::fade(hex("#111111"), 0.8)));
        let x = d.vw(10.0);
        self.g.text(
            "Paused",
            x,
            d.vh(24.0),
            mont(800, d.vh(4.0)),
            Align::Left,
            Base::Middle,
            WHITE,
        );
        let height = d.vh(5.4);
        let width = d.vh(38.0);
        let top = d.h / 2.0 - height * 1.5;
        let mut chosen = None;
        for (i, label) in ["Resume", "Retry", "Back to home"].into_iter().enumerate() {
            let r = Rect::new(x, top + i as f32 * (height + d.vh(0.5)), width, height);
            let disabled = i == 0 && blocked;
            if self.ui.hover(r) && !disabled {
                self.g.rect(r.x, r.y, r.w, r.h, &Paint::color(white(0.13)));
            }
            let ink = if disabled { white(0.27) } else { WHITE };
            let (font, cy) = (mont(400, d.vh(3.0)), r.center().1);
            self.g
                .text(label, x + d.vh(1.5), cy, font, Align::Left, Base::Middle, ink);
            if i == 0 && limited {
                let left = (MAX_PAUSES + 1).saturating_sub(pauses);
                let count = format!("({left}/{MAX_PAUSES})");
                let cx = x + d.vh(2.4) + self.g.measure(label, font);
                self.g
                    .text(&count, cx, cy, mont(400, d.vh(2.25)), Align::Left, Base::Middle, ink);
            }
            if self.ui.click(r) && !disabled {
                chosen = Some(i);
            }
        }
        let font = mont(600, d.vh(2.0));
        let volume = self.text("menu_volume");
        self.g
            .text(&volume, x, d.vh(75.0), font, Align::Left, Base::Middle, white(0.47));
        if limited {
            let limit = self.text("menu_pause_limit");
            self.g
                .text(&limit, x, d.vh(78.4), font, Align::Left, Base::Middle, white(0.47));
        }
        match chosen {
            Some(0) => self.close_menu(at),
            Some(1) => self.retry(),
            Some(_) if tutorial && !self.store.settings.choices.tutorial_done => {
                self.open_dialog("tutorial_skip_confirm", Answer::LeaveTutorial);
            }
            Some(_) => self.leave_play(),
            None => {}
        }
    }

    /* ---- Result ------------------------------------------------------------- */

    fn draw_result(&mut self, album: &str) {
        let now = self.now;
        let d = self.dim();
        let Some(playing) = &self.play else { return };
        let (Some(finish), Some(play)) = (&playing.finish, &playing.play) else {
            return;
        };
        let (arrow_at, title_at, score_at) = if finish.song_playing {
            (0.0, 300.0, 1000.0)
        } else {
            (1000.0, 1300.0, 2000.0)
        };
        let since = now - finish.at;
        let shown = |delay: f64| {
            let p = ((since - delay) / 1000.0).clamp(0.0, 1.0) as f32;
            1.0 - (1.0 - p).powi(2)
        };
        let (arrow, heading, score) = (shown(arrow_at), shown(title_at), shown(score_at));
        let counts = play.counts;
        let song_ms = playing.song.as_ref().map_or(1.0, |s| s.duration_ms());
        let misses: Vec<f32> = play
            .miss_points
            .iter()
            .map(|ms| (ms / song_ms).clamp(0.0, 1.0) as f32)
            .collect();
        let producer = play.pattern.info.producer.clone();
        let (title, tutorial, auto) = (playing.title.clone(), playing.is_tutorial(), playing.auto);
        let level = if tutorial {
            "Tutorial".to_string()
        } else {
            playing.level.to_string()
        };
        let kind = if tutorial {
            "Mode"
        } else {
            DIFFICULTIES[playing.difficulty]
        };
        let (points, combo) = (play.score, play.max_combo);

        if score > 0.0 {
            self.g.opacity = score;
            self.g.alpha(1.0);
            self.result_background(album);
            self.result_song(album, &title, &producer, (&level, kind, auto), &misses);
            self.result_score(points, combo, &counts);
            self.ui.enabled &= score >= 0.3;
            let next = self.result_buttons();
            self.g.opacity = 1.0;
            self.g.alpha(1.0);
            match next {
                Some(true) => {
                    self.leave_play();
                    return;
                }
                Some(false) => self.retry(),
                None => {}
            }
        }
        let font = mont(600, d.vh(5.0));
        self.g.alpha(heading as f64);
        let y = d.vh(10.0) * heading + d.vh(2.8);
        self.g.text(
            "RESULT",
            d.w / 2.0,
            y,
            font,
            Align::Center,
            Base::Middle,
            hex("#f3f3f3"),
        );
        self.g.alpha(arrow as f64);
        let size = d.vh(5.0);
        self.draw_icon(
            svg!("nav-arrow-down-solid"),
            (d.w - size) / 2.0,
            d.vh(5.0) + d.vh(10.0) * arrow,
            size,
        );
        self.g.alpha(1.0);
    }

    fn result_background(&mut self, album: &str) {
        let d = self.dim();
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(hex("#222")));
        if let Some((_, blurred)) = self.backdrop(album) {
            self.draw_backdrop(blurred, 1.05, 0.15);
        }
        if let Some(art) = self.pictures.get("result-art").copied() {
            self.g.saved(|g| {
                g.lighter();
                g.alpha(0.3);
                g.image_cover(art, 0.0, 0.0, d.w, d.h, 0.0);
            });
        }
    }

    fn result_song(
        &mut self,
        album: &str,
        title: &str,
        producer: &str,
        (level, kind, auto): (&str, &str, bool),
        misses: &[f32],
    ) {
        let d = self.dim();
        let (frame, side) = (d.vh(24.0), d.vh(22.0));
        self.g.rect(d.vh(3.0), d.vh(3.0), frame, frame, &Paint::color(WHITE));
        if let Some(picture) = self.image(album) {
            self.g.image_cover(picture, d.vh(4.0), d.vh(4.0), side, side, 0.0);
        }
        let x = d.vh(29.0);
        let font = mont(600, d.vh(5.0));
        let title = self.g.fit(title, font, d.vw(34.0));
        self.g
            .text(&title, x, d.vh(6.6), font, Align::Left, Base::Middle, WHITE);
        let font = mont(600, d.vh(3.0));
        let producer = self.g.fit(producer, font, d.vw(34.0));
        self.g.text(
            &producer,
            x,
            d.vh(10.5),
            font,
            Align::Left,
            Base::Middle,
            hex("#f3f3f3"),
        );
        let (bold, normal) = (mont(700, d.vh(2.5)), mont(400, d.vh(2.5)));
        self.g
            .text(level, x, d.vh(13.3), bold, Align::Left, Base::Middle, hex("#bebebe"));
        let kind = if auto {
            format!("{kind} · AUTO")
        } else {
            kind.to_string()
        };
        let left = x + self.g.measure(level, bold) + d.vh(0.7);
        self.g.text(
            &kind,
            left,
            d.vh(13.3),
            normal,
            Align::Left,
            Base::Middle,
            hex("#bebebe"),
        );

        // Where combos broke
        let (y, w) = (d.vh(20.5), d.vw(20.0));
        self.g.rect(x, y - d.vh(0.14), w, d.vh(0.28), &Paint::color(WHITE));
        for miss in misses {
            self.g.circle(x + w * miss, y, d.vh(0.62), &Paint::color(WHITE));
            self.g
                .circle(x + w * miss, y, d.vh(0.46), &Paint::color(hex("#ff0000")));
        }
        if misses.is_empty() {
            let font = mont(500, d.vh(1.6));
            self.g.text(
                "Perfect!",
                x + w - d.vh(0.6),
                y - d.vh(1.5),
                font,
                Align::Right,
                Base::Middle,
                WHITE,
            );
        }
        let font = mont(300, d.vh(2.0)).italic();
        self.g
            .text("Miss Point", x, y + d.vh(2.3), font, Align::Left, Base::Middle, WHITE);
    }

    fn result_score(&mut self, points: i64, combo: u32, counts: &crate::core::play::Counts) {
        let d = self.dim();
        let middle = d.vh(52.5);

        // Rank
        let rank = counts.rank().to_lowercase();
        let name = |suffix: &str| format!("rank-{rank}{suffix}");
        if let Some(back) = self.pictures.get(name("-back").as_str()).copied() {
            let h = d.vh(45.0);
            let w = h * 0.77;
            self.g.alpha(0.12);
            self.g.image(back, (d.w - w) / 2.0, middle - h / 2.0, w, h);
            self.g.alpha(1.0);
        }
        if let Some(letter) = self.pictures.get(name("").as_str()).copied() {
            let h = d.vh(40.0);
            let w = h * letter.w / letter.h;
            self.g
                .image(letter, (d.w - w) / 2.0, middle - h / 2.0 - d.vh(2.2), w, h);
        }

        // Score
        let half = d.vh(17.3) + d.vw(2.0);
        let right = d.w / 2.0 - half;
        let score = group_digits(points).trim_start_matches(['0', ',']).to_string();
        let score = if score.is_empty() { "0".to_string() } else { score };
        let rows = [
            ("Total Score", score),
            ("Max Combo", format!("{combo}x")),
            ("Accuracy", format!("{}%", counts.accuracy())),
        ];
        for (i, (label, value)) in rows.into_iter().enumerate() {
            let y = middle + (i as f32 - 1.0) * d.vh(10.0);
            self.g.text(
                label,
                right,
                y - d.vh(2.5),
                mont(400, d.vh(3.0)),
                Align::Right,
                Base::Middle,
                WHITE,
            );
            self.g.text(
                &value,
                right,
                y + d.vh(1.6),
                mont(600, d.vh(5.0)),
                Align::Right,
                Base::Middle,
                WHITE,
            );
        }

        // Judgements
        let left = d.w / 2.0 + half;
        let rows = [
            ("Perfect", "#57d147", counts.perfect),
            ("Great", "#57d147", counts.great),
            ("Good", "#43a7e0", counts.good),
            ("Bad", "#b0675a", counts.bad),
            ("Miss", "#ed4e32", counts.miss),
            ("Bullet", "#d4d4d4", counts.bullet),
        ];
        let font = mont(600, d.vh(4.0));
        let end = left + d.vh(14.6) + d.vw(7.0);
        for (i, (label, color, count)) in rows.into_iter().enumerate() {
            let y = middle + (i as f32 - 2.5) * d.vh(4.8);
            let paint = if i == 0 {
                let width = self.g.measure(label, font);
                Paint::linear_gradient(left, 0.0, left + width, 0.0, hex("#57d147"), hex("#43a7e0"))
            } else {
                Paint::color(hex(color))
            };
            self.g
                .text_paint(label, left, y, font, Align::Left, Base::Middle, &paint);
            self.g
                .text(&count.to_string(), end, y, font, Align::Right, Base::Middle, WHITE);
        }
        self.g.text(
            "URLATE",
            d.w / 2.0,
            d.h - d.vh(4.8),
            mont(500, d.vh(3.0)),
            Align::Center,
            Base::Middle,
            white(0.35),
        );
    }

    /// Draws the buttons. Returns true to go on and false to play again.
    fn result_buttons(&mut self) -> Option<bool> {
        let d = self.dim();
        let h = d.vh(5.0);
        let y = d.h - d.vh(3.0) - h;
        let next = Rect::new(d.w - d.vw(2.0) - d.vh(14.0), y, d.vh(14.0), h);
        let hover = if self.ui.hover(next) { 0.85 } else { 1.0 };
        self.g
            .round_rect(next.x, next.y, next.w, next.h, h / 2.0, &Paint::color(white(hover)));
        let font = mont(800, d.vh(2.5));
        let (_, cy) = next.center();
        let width = self.g.measure("Next", font);
        let x = next.x + (next.w - width - d.vh(3.8)) / 2.0;
        self.g.text("Next", x, cy, font, Align::Left, Base::Middle, BLACK);
        let size = d.vh(2.9);
        self.draw_icon(svg!("next"), x + width + d.vh(0.9), cy - size * 0.24, size);

        let retry = Rect::new(next.x - d.vw(0.5) - h, y, h, h);
        let (rx, ry) = retry.center();
        if self.ui.hover(retry) {
            self.g.circle(rx, ry, h / 2.0, &Paint::color(white(0.2)));
        }
        self.g
            .ring(rx, ry, h / 2.0 - d.vh(0.1), d.vh(0.2), &Paint::color(WHITE));
        let size = d.vh(3.3);
        self.draw_icon(svg!("retry"), rx - size / 2.0, ry - size / 2.0, size);
        if self.ui.click(next) {
            return Some(true);
        }
        self.ui.click(retry).then_some(false)
    }

    /* ---- Flashes ------------------------------------------------------------ */

    fn draw_flashes(&mut self) {
        let now = self.now;
        let d = self.dim();
        let Some(playing) = &self.play else { return };
        if let Some(at) = playing.play.as_ref().and_then(|p| p.overlay_at) {
            let alpha = 0.2 * (1.0 - ((now - at - 100.0) / 500.0).clamp(0.0, 1.0));
            if alpha > 0.0 {
                let color = crate::gfx::fade(hex("#ff6464"), alpha as f32);
                self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(color));
            }
        }
        if let Some(at) = playing.retry_at {
            let since = now - at;
            let alpha = if since < RETRY_MS {
                since / RETRY_MS
            } else {
                1.0 - (since - RETRY_MS) / FADE_MS
            };
            if alpha > 0.0 {
                self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(black(alpha as f32)));
            }
        }
    }
}
