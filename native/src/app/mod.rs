//! app/mod.rs
//! The game thread: frames, input, shared resources and the switch between screens.

mod home;
mod info;
mod options;
mod play;
mod script;
mod select;
mod sync;
mod ui;

use crate::audio::{Audio, Clip};
use crate::gfx::gpu::Gpu;
use crate::gfx::{Base, Gfx, Picture, WHITE, black, hex, mont, white};
use crate::i18n::Texts;
use crate::net::{self, CDN, Kind, Net, Payload};
use crate::store::Store;
use femtovg::{Align, Paint};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use ui::{Rect, Ui};

const PANEL_FADE_MS: f64 = 300.0;
const MAX_CLIPS: usize = 6;
const MAX_FPS: f64 = 1000.0;
const IDLE_WAIT: Duration = Duration::from_millis(16);
const MUSIC_FADE_MS: f64 = 500.0;
const VOLUME_STEP: f64 = 0.05;
const VOLUME_OVERLAY_MS: f64 = 1500.0;
const WHEEL_INTERVAL_MS: f64 = 50.0;
const TOAST_MS: f64 = 5000.0;

/* ---- Messages ----------------------------------------------------------- */

/// What the window tells the game.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// `code` is the physical key and `label` the character it types, named as in a browser.
    Key {
        code: String,
        label: String,
        down: bool,
        repeat: bool,
        alt: bool,
    },
    /// 0: left, 1: middle, 2: right
    Button {
        number: u8,
        down: bool,
    },
    Pointer(f32, f32),
    /// Movement of the mouse while the pointer is locked, in pixels.
    Motion(f64, f64),
    /// Above 0 away from the user.
    Wheel(f32),
    Resize(u32, u32),
    /// Refresh rate of the monitor, in Hz.
    Refresh(f64),
    Focus(bool),
    Close,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub at: Instant,
    pub what: What,
}

/// What the game asks of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Lock { raw: bool },
    Unlock,
    Hand(bool),
    Fullscreen(bool),
    Quit,
}

pub type Ask = Box<dyn Fn(Request) + Send>;

#[derive(Default)]
pub struct Launch {
    pub script: Option<std::path::PathBuf>,
    pub replay_log: Option<std::path::PathBuf>,
}

/* ---- Screens ------------------------------------------------------------ */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Warning,
    Loading,
    Home,
    Play,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    Select,
    Options,
    Offset,
    VisualSync,
    Ranking,
    About,
    Info,
    Tutorial,
}

struct Open {
    panel: Panel,
    since: f64,
    closed: Option<f64>,
}

impl Open {
    fn opacity(&self, now: f64) -> f64 {
        match self.closed {
            Some(at) => 1.0 - (now - at) / PANEL_FADE_MS,
            None => (now - self.since) / PANEL_FADE_MS,
        }
        .clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Answer {
    Quit,
    SkipTutorial,
    LeaveTutorial,
    None,
}

struct Dialog {
    text: String,
    answer: Answer,
}

pub struct Track {
    pub name: String,
    pub original_name: String,
    pub file: String,
    pub producer: String,
    pub bpm: f64,
    pub levels: [u32; 3],
}

enum Art {
    Waiting,
    Missing,
    Ready(Picture),
}

struct Sounds {
    hit: Arc<Clip>,
    hold_tick: Arc<Clip>,
}

pub struct App {
    g: Gfx,
    gpu: Gpu,
    audio: Audio,
    net: Net,
    store: Store,
    texts: Arc<Texts>,
    ui: Ui,
    events: Receiver<Event>,
    ask: Ask,
    epoch: Instant,
    now: f64,
    refresh: f64,
    focused: bool,
    shift: bool,
    locked: bool,
    last_wheel: f64,
    quit: bool,

    page: Page,
    page_since: f64,
    panels: Vec<Open>,
    dialog: Option<Dialog>,
    toasts: Vec<(String, f64)>,
    volume_until: f64,

    images: HashMap<String, Art>,
    backdrops: HashMap<String, Option<(Picture, Picture)>>,
    data: HashMap<String, Arc<serde_json::Value>>,
    failed: HashSet<String>,
    clips: Vec<(String, Arc<Clip>)>,
    pictures: HashMap<&'static str, Picture>,
    loading_pictures: Receiver<(&'static str, image::RgbaImage)>,
    vsync: bool,
    costs: Costs,
    /// Song of the menus that should be heard, and the one that is.
    music: Option<String>,
    playing_music: Option<String>,
    sounds: Option<(String, Sounds)>,

    tracks: Vec<Track>,
    home: home::Home,
    select: select::Select,
    options: options::Options,
    sync: sync::Sync,
    info: info::Info,
    play: Option<play::Playing>,
    script: Option<script::Script>,
    launch: Launch,
}

/* ---- Embedded pictures -------------------------------------------------- */

macro_rules! pictures {
    ($($name:literal: $path:literal),* $(,)?) => {
        const PICTURES: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../../../public/images/", $path)))),*];
    };
}

pictures! {
    "loading": "backgrounds/loading.webp",
    "logo": "brand/logo-lite-mark.webp",
    "main": "backgrounds/main.webp",
    "play": "nav/play.webp",
    "play-active": "nav/play-active.webp",
    "editor": "nav/editor.webp",
    "editor-active": "nav/editor-active.webp",
    "rank": "nav/rank.webp",
    "rank-active": "nav/rank-active.webp",
    "info": "nav/info.webp",
    "info-active": "nav/info-active.webp",
    "note": "icons/note.webp",
    "tracks": "ui/tracks.webp",
    "elements": "ui/elements.webp",
    "option-art": "backgrounds/decorations-option.webp",
    "about-art": "backgrounds/decorations-advanced.webp",
    "result-art": "backgrounds/decorations.webp",
    "rank-ss": "ranks/ss.webp",
    "rank-s": "ranks/s.webp",
    "rank-a": "ranks/a.webp",
    "rank-b": "ranks/b.webp",
    "rank-c": "ranks/c.webp",
    "rank-f": "ranks/f.webp",
    "rank-ss-back": "ranks/ss-back.webp",
    "rank-s-back": "ranks/s-back.webp",
    "rank-a-back": "ranks/a-back.webp",
    "rank-b-back": "ranks/b-back.webp",
    "rank-c-back": "ranks/c-back.webp",
    "rank-f-back": "ranks/f-back.webp",
    "coupy": "credits/coupy.webp",
    "altari": "credits/altari.webp",
    "sihyeon": "credits/sihyeon.webp",
    "greenstar": "credits/greenstar.webp",
    "ranol": "credits/ranol.webp",
    "kiwiyou": "credits/kiwiyou.webp",
    "hanukoon": "credits/hanukoon.webp",
    "geoplex": "credits/geoplex.webp",
    "alkmerlin": "credits/alkmerlin.webp",
}

fn decode_pictures() -> Receiver<(&'static str, image::RgbaImage)> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let next = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4);
    for _ in 0..threads {
        let (sender, next) = (sender.clone(), next.clone());
        std::thread::spawn(move || {
            while let Some(&(name, data)) = PICTURES.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                if let Ok(picture) = image::load_from_memory(data) {
                    let _ = sender.send((name, picture.to_rgba8()));
                }
            }
        });
    }
    receiver
}

macro_rules! svg {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!("../../../public/images/icons/", $name, ".svg")).as_slice(),
        )
    };
}
use svg;

macro_rules! hit_sound {
    ($name:literal) => {
        (
            include_bytes!(concat!("../../../public/sounds/hitsounds/", $name, ".wav")),
            include_bytes!(concat!("../../../public/sounds/holdticks/", $name, ".wav")),
        )
    };
}

fn hit_sound_files(name: &str) -> (&'static [u8], &'static [u8]) {
    match name {
        "tick" => hit_sound!("tick"),
        "metal" => hit_sound!("metal"),
        "hihat" => hit_sound!("hihat"),
        "clap" => hit_sound!("clap"),
        "blip" => hit_sound!("blip"),
        _ => hit_sound!("default"),
    }
}

/* ---- App ---------------------------------------------------------------- */

/// Size of the screen with the units the web styles use.
#[derive(Clone, Copy)]
struct Dim {
    w: f32,
    h: f32,
}

impl Dim {
    fn vw(self, value: f32) -> f32 {
        self.w * value / 100.0
    }

    fn vh(self, value: f32) -> f32 {
        self.h * value / 100.0
    }
}

/// Where the time of frames went since the last report.
#[derive(Default)]
struct Costs {
    frames: u32,
    wait: Duration,
    draw: Duration,
    present: Duration,
}

impl App {
    pub fn new(gpu: Gpu, size: (u32, u32), store: Store, events: Receiver<Event>, ask: Ask, launch: Launch) -> App {
        let mut g = Gfx::new(gpu.renderer());
        g.resize(size.0.max(1), size.1.max(1));
        let texts = Arc::new(Texts::new(&store.settings.general.lang));
        let script = launch.script.as_deref().and_then(script::Script::open);
        let mut app = App {
            g,
            gpu,
            audio: Audio::new(),
            net: Net::new(crate::store::cache_folder()),
            texts,
            ui: Ui::default(),
            events,
            ask,
            epoch: Instant::now(),
            now: 0.0,
            refresh: 60.0,
            focused: true,
            shift: false,
            locked: false,
            last_wheel: f64::NEG_INFINITY,
            quit: false,
            page: Page::Warning,
            page_since: 0.0,
            panels: vec![],
            dialog: None,
            toasts: vec![],
            volume_until: 0.0,
            images: HashMap::new(),
            backdrops: HashMap::new(),
            data: HashMap::new(),
            failed: HashSet::new(),
            clips: vec![],
            pictures: HashMap::new(),
            loading_pictures: decode_pictures(),
            vsync: store.settings.display.vsync,
            costs: Costs::default(),
            music: None,
            playing_music: None,
            sounds: None,
            tracks: vec![],
            home: home::Home::default(),
            select: select::Select::default(),
            options: options::Options::default(),
            sync: sync::Sync::default(),
            info: info::Info::default(),
            play: None,
            script,
            launch,
            store,
        };
        app.play_resized();
        app.apply_volume();
        app.load_sounds();
        app.home_requests();
        app
    }

    pub fn run(&mut self) {
        let mut frame_started = Instant::now();
        while !self.quit {
            let is_playing = self.page == Page::Play && self.play.as_ref().is_some_and(|p| p.is_running());
            let vsync = self.store.settings.display.vsync;
            let period = if vsync {
                (1.0 / self.refresh - 0.0015).max(0.0) * 0.95
            } else {
                1.0 / if is_playing { MAX_FPS } else { self.refresh }
            };
            self.wait(frame_started + Duration::from_secs_f64(period));
            if self.quit {
                break;
            }
            if self.vsync != vsync {
                self.vsync = vsync;
                self.gpu.set_vsync(vsync);
            }
            let begun = Instant::now();
            if !self.gpu.begin() {
                self.wait(Instant::now() + IDLE_WAIT);
                self.tick(Instant::now());
                continue;
            }
            frame_started = Instant::now();
            self.costs.wait += frame_started - begun;
            self.wait(frame_started);
            if !self.gpu.begin() {
                continue;
            }
            let drawn = Instant::now();
            self.frame(drawn);
            let shot = self.script.as_mut().and_then(|s| s.take_shot());
            let presented = Instant::now();
            self.gpu.present(&mut self.g.cv, shot.as_deref());
            self.costs.draw += presented - drawn;
            self.costs.present += presented.elapsed();
            self.costs.frames += 1;
        }
        self.end_play();
        self.store.save();
        (self.ask)(Request::Quit);
    }

    /// Handles input as it arrives until a moment, so that sounds do not wait for a frame.
    fn wait(&mut self, until: Instant) {
        loop {
            let now = Instant::now();
            let event = if now < until {
                match self.events.recv_timeout(until - now) {
                    Ok(event) => event,
                    Err(RecvTimeoutError::Timeout) => return,
                    Err(RecvTimeoutError::Disconnected) => {
                        self.quit = true;
                        return;
                    }
                }
            } else {
                match self.events.try_recv() {
                    Ok(event) => event,
                    Err(_) => return,
                }
            };
            self.handle(event);
            self.play_sounds();
        }
    }

    fn ms(&self, at: Instant) -> f64 {
        at.checked_duration_since(self.epoch)
            .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
    }

    fn dim(&self) -> Dim {
        Dim {
            w: self.g.w,
            h: self.g.h,
        }
    }

    fn text(&self, key: &str) -> String {
        self.texts.get(key).to_string()
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.page_since = self.now;
    }

    /* ---- Input -------------------------------------------------------------- */

    fn handle(&mut self, event: Event) {
        let Event { at, what } = event;
        let t = self.ms(at);
        match &what {
            What::Close => {
                self.quit = true;
                return;
            }
            What::Resize(w, h) => {
                if *w > 0 && *h > 0 && (*w as f32, *h as f32) != (self.g.w, self.g.h) {
                    self.gpu.resize(*w, *h);
                    self.g.resize(*w, *h);
                    self.play_resized();
                }
                return;
            }
            What::Refresh(hz) => {
                self.refresh = hz.clamp(24.0, 1000.0);
                return;
            }
            What::Focus(focused) => {
                self.focused = *focused;
                if !focused {
                    self.shift = false;
                    self.ui.release();
                    self.play_blurred(at);
                }
                return;
            }
            What::Key {
                code,
                down,
                alt,
                repeat,
                ..
            } => {
                if code.starts_with("Shift") {
                    self.shift = *down;
                }
                if *down && (code == "F11" || (*alt && code == "Enter")) {
                    if !repeat {
                        let fullscreen = !self.store.settings.display.fullscreen;
                        self.set_fullscreen(fullscreen);
                    }
                    return;
                }
            }
            What::Wheel(delta) if self.shift => {
                if t - self.last_wheel >= WHEEL_INTERVAL_MS {
                    self.last_wheel = t;
                    let reverse = self.store.settings.input.wheel_reverse;
                    self.step_volume((*delta > 0.0) != reverse);
                }
                return;
            }
            _ => {}
        }
        if self.page == Page::Play {
            if self.play_event(at, &what) {
                return;
            }
        } else if let What::Key {
            code,
            label,
            down: true,
            repeat,
            ..
        } = &what
        {
            self.key(code, label, *repeat);
        }
        if let What::Key { down, .. } = &what {
            self.sync.key(*down);
        }
        self.ui.handle(&what);
    }

    fn key(&mut self, code: &str, label: &str, repeat: bool) {
        if self.dialog.is_some() {
            match code {
                "Escape" => self.dialog = None,
                "Enter" | "NumpadEnter" if !repeat => self.answer(true),
                _ => {}
            }
            return;
        }
        if self.ui.close_list() && code == "Escape" {
            return;
        }
        if self.page == Page::Warning {
            self.leave_warning();
            return;
        }
        let panel = self.top_panel();
        if code == "Escape" {
            if repeat {
                return;
            }
            match panel {
                Some(Panel::Select) if self.select.is_leaving() => {}
                Some(Panel::Select) if self.select.close_rank() => {}
                Some(Panel::Tutorial) => {}
                Some(panel) => self.close(panel),
                None if self.page == Page::Home => self.open_dialog("confirm_exit", Answer::Quit),
                None => {}
            }
            return;
        }
        match panel {
            Some(Panel::Select) => self.select_key(code, label, repeat),
            Some(Panel::VisualSync) => self.visual_sync_key(code),
            _ => {}
        }
    }

    fn lock(&mut self) {
        self.locked = true;
        (self.ask)(Request::Lock {
            raw: self.store.settings.input.raw_input,
        });
    }

    fn unlock(&mut self) {
        if std::mem::take(&mut self.locked) {
            (self.ask)(Request::Unlock);
        }
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        self.store.settings.display.fullscreen = fullscreen;
        self.store.save();
        (self.ask)(Request::Fullscreen(fullscreen));
    }

    /* ---- Panels ------------------------------------------------------------- */

    fn top_panel(&self) -> Option<Panel> {
        self.panels.iter().rev().find(|p| p.closed.is_none()).map(|p| p.panel)
    }

    fn open(&mut self, panel: Panel) {
        self.panels.retain(|p| p.panel != panel);
        self.panels.push(Open {
            panel,
            since: self.now,
            closed: None,
        });
        self.ui.release();
        match panel {
            Panel::Select => self.select_opened(),
            Panel::Ranking => self.ranking_opened(),
            Panel::Offset | Panel::VisualSync => self.sync_opened(),
            _ => {}
        }
    }

    fn close(&mut self, panel: Panel) {
        let now = self.now;
        if let Some(open) = self.panels.iter_mut().find(|p| p.panel == panel && p.closed.is_none()) {
            open.closed = Some(now);
        }
        self.ui.release();
        self.store.save();
        if matches!(panel, Panel::Offset | Panel::VisualSync) {
            self.end_sync();
        }
    }

    fn open_dialog(&mut self, key: &str, answer: Answer) {
        self.dialog = Some(Dialog {
            text: self.text(key),
            answer,
        });
        self.ui.release();
    }

    fn answer(&mut self, yes: bool) {
        let Some(dialog) = self.dialog.take() else { return };
        self.ui.release();
        if !yes {
            return;
        }
        match dialog.answer {
            Answer::Quit => self.quit = true,
            Answer::SkipTutorial => {
                self.store.settings.choices.tutorial_done = true;
                self.close(Panel::Tutorial);
            }
            Answer::LeaveTutorial => {
                self.store.settings.choices.tutorial_done = true;
                self.leave_play();
            }
            Answer::None => {}
        }
    }

    fn toast(&mut self, text: String) {
        if self.toasts.iter().any(|(other, _)| *other == text) {
            return;
        }
        self.toasts.push((text, self.now));
    }

    /* ---- Resources ---------------------------------------------------------- */

    fn album_url(&self, file: &str) -> String {
        format!("{CDN}/albums/{}/{file}.webp", self.store.settings.display.album_res)
    }

    fn image(&mut self, url: &str) -> Option<Picture> {
        match self.images.get(url) {
            Some(Art::Ready(picture)) => Some(*picture),
            Some(_) => None,
            None => {
                self.images.insert(url.to_string(), Art::Waiting);
                self.net.request(url, Kind::Image);
                None
            }
        }
    }

    /// Blurred versions of an album, for the select screen and for the play screen.
    fn backdrop(&mut self, url: &str) -> Option<(Picture, Picture)> {
        let kind = Kind::Backdrop(self.g.w as u32, self.g.h as u32);
        let key = net::key(url, &kind);
        match self.backdrops.get(&key) {
            Some(pictures) => *pictures,
            None => {
                self.backdrops.insert(key, None);
                self.net.request(url, kind);
                None
            }
        }
    }

    fn json(&mut self, url: &str) -> Option<Arc<serde_json::Value>> {
        if let Some(value) = self.data.get(url) {
            return Some(value.clone());
        }
        if !self.failed.contains(url) {
            self.net.request(url, Kind::Json);
        }
        None
    }

    fn clip(&mut self, url: &str, rate: f64) -> Option<Arc<Clip>> {
        let key = net::key(url, &Kind::Sound(rate));
        if let Some(at) = self.clips.iter().position(|(name, _)| *name == key) {
            let entry = self.clips.remove(at);
            let clip = entry.1.clone();
            self.clips.push(entry);
            return Some(clip);
        }
        if !self.failed.contains(&key) {
            self.net.request(url, Kind::Sound(rate));
        }
        None
    }

    fn receive(&mut self) {
        while let Ok((name, picture)) = self.loading_pictures.try_recv() {
            if let Some(picture) = self.g.upload(&picture) {
                self.pictures.insert(name, picture);
            }
        }
        while let Some(reply) = self.net.poll() {
            match reply.result {
                Ok(Payload::Json(value)) => {
                    self.data.insert(reply.key, Arc::new(value));
                }
                Ok(Payload::Image(picture)) => {
                    let art = self.g.upload(&picture).map_or(Art::Missing, Art::Ready);
                    self.images.insert(reply.key, art);
                }
                Ok(Payload::Sound(clip)) => {
                    self.clips.push((reply.key, clip));
                    if self.clips.len() > MAX_CLIPS {
                        self.clips.remove(0);
                    }
                }
                Ok(Payload::Backdrop(blurred)) => {
                    let pictures = self.g.upload(&blurred.idle).zip(self.g.upload(&blurred.leave));
                    self.backdrops.insert(reply.key, pictures);
                }
                Err(error) => {
                    eprintln!("{}: {error}", reply.key);
                    if self.images.contains_key(&reply.key) {
                        self.images.insert(reply.key.clone(), Art::Missing);
                    }
                    self.failed.insert(reply.key);
                }
            }
        }
    }

    fn icon(&mut self, (name, data): (&'static str, &'static [u8]), size: f32) -> Option<Picture> {
        self.g.icon(name, data, size)
    }

    fn draw_icon(&mut self, icon: (&'static str, &'static [u8]), x: f32, y: f32, size: f32) {
        if let Some(picture) = self.icon(icon, size) {
            self.g.image(picture, x, y, picture.w, picture.h);
        }
    }

    /// Fills the screen with an embedded picture.
    fn cover(&mut self, name: &str) {
        let (w, h) = (self.g.w, self.g.h);
        if let Some(picture) = self.pictures.get(name).copied() {
            self.g.image_cover(picture, 0.0, 0.0, w, h, 0.0);
        }
    }

    /* ---- Sound -------------------------------------------------------------- */

    fn apply_volume(&mut self) {
        let volume = &self.store.settings.sound.volume;
        self.audio.set_volume(volume.master, volume.music);
    }

    fn load_sounds(&mut self) {
        let name = self.store.settings.sound.hit_sound.clone();
        if self.sounds.as_ref().is_some_and(|(loaded, _)| *loaded == name) {
            return;
        }
        let (hit, hold_tick) = hit_sound_files(&name);
        let decode = |data: &[u8]| Clip::decode(data.to_vec(), "wav", 1.0).map(Arc::new);
        match (decode(hit), decode(hold_tick)) {
            (Ok(hit), Ok(hold_tick)) => self.sounds = Some((name, Sounds { hit, hold_tick })),
            (hit, hold_tick) => {
                eprintln!("Failed to read a hit sound: {:?} {:?}", hit.err(), hold_tick.err());
            }
        }
    }

    fn play_sounds(&mut self) {
        let Some(playing) = &mut self.play else { return };
        let Some(play) = &mut playing.play else { return };
        let gain = self.store.settings.sound.volume.hit_sound;
        for sound in play.sounds.drain(..) {
            if let Some((_, sounds)) = &self.sounds {
                let clip = match sound {
                    crate::core::play::Sound::Hit => &sounds.hit,
                    crate::core::play::Sound::HoldTick => &sounds.hold_tick,
                };
                self.audio.effect(clip, gain);
            }
        }
    }

    fn step_volume(&mut self, up: bool) {
        let master = &mut self.store.settings.sound.volume.master;
        let step = if up { VOLUME_STEP } else { -VOLUME_STEP };
        *master = ((*master + step) * 100.0).round().clamp(0.0, 100.0) / 100.0;
        self.volume_until = self.now + VOLUME_OVERLAY_MS;
        self.apply_volume();
    }

    fn theme_url(&self) -> String {
        format!("{CDN}/tracks/{}/urlate.ogg", self.store.settings.sound.res)
    }

    fn update_music(&mut self) {
        if self.page == Page::Play || self.music == self.playing_music {
            return;
        }
        let Some(url) = self.music.clone() else {
            self.audio.stop(MUSIC_FADE_MS);
            self.playing_music = None;
            return;
        };
        match self.clip(&url, 1.0) {
            Some(clip) => {
                self.audio.play(
                    clip,
                    0.0,
                    true,
                    if self.playing_music.is_some() {
                        MUSIC_FADE_MS
                    } else {
                        0.0
                    },
                );
                self.playing_music = Some(url);
            }
            None if self.playing_music.take().is_some() => self.audio.stop(MUSIC_FADE_MS),
            None => {}
        }
    }

    /* ---- Frame -------------------------------------------------------------- */

    fn run_script(&mut self) {
        while let Some(event) = self.script.as_mut().and_then(|s| s.next(self.now)) {
            match event {
                script::Step::Event(what) => self.handle(Event {
                    at: Instant::now(),
                    what,
                }),
                script::Step::Play { file, difficulty, auto } => self.start_play(&file, difficulty, auto),
                script::Step::Open(name) => {
                    self.go(Page::Home);
                    match name.as_str() {
                        "select" => self.open(Panel::Select),
                        "options" => self.open(Panel::Options),
                        "offset" => self.open(Panel::Offset),
                        "sync" => self.open(Panel::VisualSync),
                        "ranking" => self.open(Panel::Ranking),
                        "about" => self.open(Panel::About),
                        "info" => self.open(Panel::Info),
                        "tutorial" => self.open(Panel::Tutorial),
                        _ => {}
                    }
                }
                script::Step::Report => self.report(),
            }
        }
    }

    fn report(&mut self) {
        println!(
            "graphics: {}\naudio device: {}\nscreen: {}x{} at {:.0} Hz\npage: {:?}",
            self.gpu.adapter,
            self.audio.has_device(),
            self.g.w,
            self.g.h,
            self.refresh,
            self.page,
        );
        let costs = std::mem::take(&mut self.costs);
        let average = |cost: Duration| cost.as_secs_f64() * 1000.0 / costs.frames.max(1) as f64;
        println!(
            "average of {} frames: wait {:.1} ms, draw {:.1} ms, present {:.1} ms",
            costs.frames,
            average(costs.wait),
            average(costs.draw),
            average(costs.present),
        );
        self.report_play();
    }

    /// Keeps the game going while there is no window to draw on.
    fn tick(&mut self, at: Instant) {
        self.now = self.ms(at);
        self.audio.update();
        self.receive();
        self.run_script();
        self.update_music();
        if self.page == Page::Play {
            self.update_play(at);
            self.play_sounds();
        }
    }

    fn frame(&mut self, at: Instant) {
        let before = self.now;
        self.tick(at);
        let d = self.dim();
        self.g.opacity = 1.0;
        self.g.alpha(1.0);
        self.g.cv.clear_rect(0, 0, d.w as u32, d.h as u32, crate::gfx::BLACK);
        self.ui.begin((self.now - before) as f32, self.dialog.is_none());

        match self.page {
            Page::Warning => self.draw_warning(),
            Page::Loading => self.draw_loading(),
            Page::Home => self.draw_menus(),
            Page::Play => self.draw_play(at),
        }
        self.draw_list();
        self.draw_dialog();
        self.draw_volume();
        self.draw_toasts();
        if let Some(hand) = self.ui.finish() {
            (self.ask)(Request::Hand(hand));
        }
        self.play_sounds();
    }

    fn draw_menus(&mut self) {
        let now = self.now;
        self.panels.retain(|p| p.closed.is_none() || p.opacity(now) > 0.0);
        let covered = self.panels.iter().rposition(|p| p.opacity(now) >= 1.0);
        let top = self
            .panels
            .len()
            .checked_sub(1)
            .filter(|&i| self.panels[i].closed.is_none());
        let enabled = self.ui.enabled;
        if covered.is_none() {
            self.ui.enabled = enabled && top.is_none();
            self.draw_home();
        }
        for i in covered.unwrap_or(0)..self.panels.len() {
            let (panel, opacity) = (self.panels[i].panel, self.panels[i].opacity(now));
            self.ui.enabled = enabled && top == Some(i);
            self.g.opacity = opacity as f32;
            self.g.alpha(1.0);
            match panel {
                Panel::Select => self.draw_select(),
                Panel::Options => self.draw_options(),
                Panel::Offset => self.draw_offset(),
                Panel::VisualSync => self.draw_visual_sync(),
                Panel::Ranking => self.draw_ranking(),
                Panel::About => self.draw_about(),
                Panel::Info => self.draw_info(),
                Panel::Tutorial => self.draw_tutorial(),
            }
            self.g.opacity = 1.0;
            self.g.alpha(1.0);
            if self.page != Page::Home {
                break;
            }
        }
        self.ui.enabled = enabled;
    }

    /* ---- Overlays ----------------------------------------------------------- */

    /// The close button of a panel with its key. Returns whether it was clicked.
    fn close_button(&mut self, dark: bool) -> bool {
        let d = self.dim();
        let size = d.vh(3.0);
        let button = Rect::new(d.w - d.vw(5.0) - size, d.vh(6.0), size, size);
        let icon = if dark {
            svg!("xmark-circle-ffffff")
        } else {
            svg!("xmark-circle-000000")
        };
        self.draw_icon(icon, button.x, button.y, size);
        let key = Rect::new(button.x - d.vw(0.8) - d.vh(5.6), button.y, d.vh(5.6), size);
        let (line, color) = if dark {
            (white(0.6), white(0.8))
        } else {
            (hex("#ccc"), hex("#9b9b9b"))
        };
        self.key_cap(key, "ESC", line, color);
        self.ui.click(button.grow(d.vh(1.0)))
    }

    fn key_cap(&mut self, r: Rect, label: &str, line: femtovg::Color, color: femtovg::Color) {
        let vh = self.dim().vh(1.0);
        self.g
            .round_rect_line(r.x, r.y, r.w, r.h, vh, vh * 0.18, &Paint::color(line));
        let (cx, cy) = r.center();
        self.g
            .text(label, cx, cy, mont(600, vh * 1.4), Align::Center, Base::Middle, color);
    }

    fn draw_dialog(&mut self) {
        let Some(dialog) = &self.dialog else { return };
        let (text, asks) = (dialog.text.clone(), dialog.answer != Answer::None);
        let d = self.dim();
        self.ui.enabled = true;
        self.g.rect(0.0, 0.0, d.w, d.h, &Paint::color(black(0.55)));
        let font = mont(600, d.vh(2.4));
        let width = d.vh(70.0).min(d.vw(80.0));
        let lines = self.g.wrap(&text, font, width - d.vh(8.0));
        let height = lines.len() as f32 * d.vh(3.8) + d.vh(16.0);
        let r = Rect::new((d.w - width) / 2.0, (d.h - height) / 2.0, width, height);
        self.g.round_rect(r.x, r.y, r.w, r.h, d.vh(1.2), &Paint::color(WHITE));
        for (i, line) in lines.iter().enumerate() {
            let y = r.y + d.vh(6.0) + i as f32 * d.vh(3.8);
            self.g
                .text(line, d.w / 2.0, y, font, Align::Center, Base::Middle, hex("#333"));
        }
        let button = Rect::new(0.0, r.bottom() - d.vh(8.0), d.vh(16.0), d.vh(5.0));
        let gap = d.vh(1.0);
        if asks {
            let (yes, no) = (self.text("yes"), self.text("no"));
            if self.button(button.at(d.w / 2.0 - button.w - gap, button.y), &yes, ui::DARK) {
                self.answer(true);
            } else if self.button(button.at(d.w / 2.0 + gap, button.y), &no, ui::GRAY) {
                self.answer(false);
            }
        } else {
            let ok = self.text("ok");
            if self.button(button.at((d.w - button.w) / 2.0, button.y), &ok, ui::DARK) {
                self.answer(true);
            }
        }
    }

    fn draw_volume(&mut self) {
        let shown = self
            .ui
            .ease("volume", if self.now < self.volume_until { 1.0 } else { 0.0 }, 250.0);
        if shown <= 0.0 {
            return;
        }
        let d = self.dim();
        let eased = 1.0 - (1.0 - shown).powi(4);
        let label = self.text("volume");
        let font = mont(500, d.vh(2.0));
        let text_width = self.g.measure(&label, font);
        let slider = d.vh(25.0);
        let width = text_width + slider + d.vh(20.0);
        let height = d.vh(7.2);
        let r = Rect::new((d.w - width) / 2.0, d.h - (height + d.vh(3.0)) * eased, width, height);
        self.shadow(r, d.vh(1.0), 0.25);
        self.g.round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(WHITE));
        let (_, cy) = r.center();
        self.g.text(
            &label,
            r.x + d.vh(3.5),
            cy,
            font,
            Align::Left,
            Base::Middle,
            hex("#606060"),
        );
        let track = Rect::new(r.x + d.vh(5.5) + text_width, r.y, slider, height);
        self.ui.enabled = !self.locked;
        let percent = (self.store.settings.sound.volume.master * 100.0).round();
        if self.ui.enabled && self.ui.hover(r) {
            self.volume_until = self.now + VOLUME_OVERLAY_MS;
        }
        if let Some(value) = self.slider("overlay-volume", track, percent as f32, 0.0, 100.0, 1.0) {
            self.store.settings.sound.volume.master = value as f64 / 100.0;
            self.volume_until = self.now + VOLUME_OVERLAY_MS;
            self.apply_volume();
        }
        let value = format!("{percent}%");
        self.g.text(
            &value,
            r.right() - d.vh(3.5),
            cy,
            mont(700, d.vh(2.0)),
            Align::Right,
            Base::Middle,
            hex("#404040"),
        );
    }

    fn draw_toasts(&mut self) {
        let now = self.now;
        self.toasts.retain(|(_, since)| now - since < TOAST_MS);
        let d = self.dim();
        let font = mont(600, d.vh(1.9));
        let mut y = d.h - d.vh(4.0);
        for (text, since) in self.toasts.clone().iter().rev() {
            let shown = ((now - since) / 250.0)
                .min((TOAST_MS - (now - since)) / 250.0)
                .clamp(0.0, 1.0) as f32;
            let width = self.g.measure(text, font) + d.vh(6.0);
            let height = d.vh(6.0);
            y -= height;
            let r = Rect::new(d.w - width - d.vh(3.0), y, width, height);
            self.g.opacity = shown;
            self.g.alpha(1.0);
            self.shadow(r, d.vh(1.0), 0.25);
            self.g
                .round_rect(r.x, r.y, r.w, r.h, d.vh(1.0), &Paint::color(hex("#373737")));
            let (cx, cy) = r.center();
            self.g.text(text, cx, cy, font, Align::Center, Base::Middle, WHITE);
            self.g.opacity = 1.0;
            self.g.alpha(1.0);
            y -= d.vh(1.0);
        }
    }

    fn shadow(&mut self, r: Rect, radius: f32, alpha: f32) {
        let blur = self.dim().vh(2.5);
        let paint = Paint::box_gradient(
            r.x,
            r.y,
            r.w,
            r.h,
            radius,
            blur,
            crate::gfx::fade(hex("#323232"), alpha),
            black(0.0),
        );
        let mut path = femtovg::Path::new();
        path.rect(r.x - blur, r.y - blur, r.w + blur * 2.0, r.h + blur * 2.0);
        self.g.fill(&path, &paint);
    }
}
