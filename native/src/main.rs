//! main.rs
//! The window: turns its messages into events for the game thread.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;
use urlate::app::{App, Event, Launch, Request, What};
use urlate::gfx::{gpu::Gpu, rasterize};
use urlate::store::{Store, cache_folder, data_folder};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, DeviceEvents, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, PhysicalKey};
use winit::window::{Cursor, CursorGrabMode, CursorIcon, CustomCursor, Fullscreen, Icon, Window, WindowId};

const TITLE: &str = "URLATE";
const CURSOR_SIZE: f32 = 32.0;
const ARROW: &[u8] = include_bytes!("../../public/images/cursors/default.svg");
const HAND: &[u8] = include_bytes!("../../public/images/cursors/select.svg");
const PIXELS_PER_LINE: f32 = 100.0;
const RAW_SILENCE_MS: u128 = 200;

#[cfg(windows)]
mod system {
    use windows_sys::Win32::Media::timeBeginPeriod;
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    pub fn prepare() {
        unsafe {
            timeBeginPeriod(1);
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    pub fn show_error(text: &str) {
        let (text, title) = (wide(text), wide(super::TITLE));
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            )
        };
    }
}

#[cfg(not(windows))]
mod system {
    pub fn prepare() {}

    pub fn show_error(text: &str) {
        eprintln!("{text}");
    }
}

/// Shows warnings of the libraries on the console.
struct Console;

impl log::Log for Console {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{} {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

/// How the pointer is held while playing.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Free,
    /// Movement comes from the device.
    Raw,
    /// Movement comes from the system pointer, which is kept near the middle of the window.
    Centered,
}

struct Main {
    arguments: Arguments,
    store: Option<Store>,
    window: Option<Arc<Window>>,
    /// The usual pointer and the one over what can be clicked.
    cursors: [Cursor; 2],
    events: Sender<Event>,
    receiver: Option<Receiver<Event>>,
    proxy: EventLoopProxy<Request>,
    hold: Hold,
    pointer: Option<PhysicalPosition<f64>>,
    raw_seen: Option<Instant>,
    modifiers: ModifiersState,
    failure: Option<String>,
}

#[derive(Default)]
struct Arguments {
    script: Option<std::path::PathBuf>,
    replay_log: Option<std::path::PathBuf>,
    window: Option<(u32, u32)>,
}

impl Arguments {
    fn parse() -> Arguments {
        let mut parsed = Arguments::default();
        let mut arguments = std::env::args().skip(1);
        while let Some(name) = arguments.next() {
            match name.as_str() {
                "--script" => parsed.script = arguments.next().map(Into::into),
                "--replay-log" => parsed.replay_log = arguments.next().map(Into::into),
                "--window" => {
                    parsed.window = arguments
                        .next()
                        .and_then(|size| size.split_once('x').map(|(w, h)| (w.parse(), h.parse())))
                        .and_then(|(w, h)| w.ok().zip(h.ok()));
                }
                other => eprintln!("Unknown option: {other}"),
            }
        }
        parsed
    }
}

fn icon() -> Option<Icon> {
    let image = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .to_rgba8();
    let (w, h) = image.dimensions();
    Icon::from_rgba(image.into_raw(), w, h).ok()
}

/// A pointer of the game in the size of the screen, or the one of the system.
fn cursor(event_loop: &ActiveEventLoop, svg: &[u8], (x, y): (f32, f32), scale: f32, system: CursorIcon) -> Cursor {
    let source = rasterize(svg, CURSOR_SIZE * scale).and_then(|image| {
        let (w, h) = image.dimensions();
        let (x, y) = ((x * scale) as u16, (y * scale) as u16);
        CustomCursor::from_rgba(image.into_raw(), w as u16, h as u16, x, y).ok()
    });
    source.map_or(system.into(), |source| event_loop.create_custom_cursor(source).into())
}

/// The text a key types, named as `KeyboardEvent.key` is in a browser.
fn label(key: &Key) -> String {
    match key {
        Key::Character(text) => text.to_string(),
        Key::Named(winit::keyboard::NamedKey::Space) => " ".to_string(),
        Key::Named(name) => format!("{name:?}"),
        _ => String::new(),
    }
}

impl Main {
    fn send(&self, what: What) {
        self.send_at(Instant::now(), what);
    }

    fn send_at(&self, at: Instant, what: What) {
        let _ = self.events.send(Event { at, what });
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let store = self.store.take().ok_or("The game has already started")?;
        let fullscreen = store.settings.display.fullscreen && self.arguments.window.is_none();
        let mut attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_window_icon(icon())
            .with_inner_size(LogicalSize::new(1280.0, 720.0))
            .with_min_inner_size(LogicalSize::new(640.0, 360.0))
            .with_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
        if let Some((w, h)) = self.arguments.window {
            attributes = attributes.with_inner_size(PhysicalSize::new(w, h));
        }
        let window = Arc::new(event_loop.create_window(attributes).map_err(|e| e.to_string())?);
        let gpu = Gpu::new(window.clone(), store.settings.display.vsync)?;
        let size = window.inner_size();
        let scale = window.scale_factor() as f32;
        self.cursors = [
            cursor(event_loop, ARROW, (5.0, 4.0), scale, CursorIcon::Default),
            cursor(event_loop, HAND, (12.0, 3.0), scale, CursorIcon::Pointer),
        ];
        window.set_cursor(self.cursors[0].clone());
        self.window = Some(window);
        self.send_refresh();
        event_loop.listen_device_events(DeviceEvents::WhenFocused);

        let events = self.receiver.take().ok_or("The game has already started")?;
        let proxy = self.proxy.clone();
        let launch = Launch {
            script: self.arguments.script.take(),
            replay_log: self.arguments.replay_log.take(),
        };
        std::thread::Builder::new()
            .name("game".to_string())
            .spawn(move || {
                let ask = Box::new(move |request| {
                    let _ = proxy.send_event(request);
                });
                App::new(gpu, size.into(), store, events, ask, launch).run();
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn send_refresh(&self) {
        let monitor = self.window.as_ref().and_then(|w| w.current_monitor());
        if let Some(rate) = monitor.and_then(|m| m.refresh_rate_millihertz()) {
            self.send(What::Refresh(rate as f64 / 1000.0));
        }
    }

    /* ---- Pointer ------------------------------------------------------------ */

    fn center(&self) -> PhysicalPosition<f64> {
        let size = self.window.as_ref().map(|w| w.inner_size()).unwrap_or_default();
        PhysicalPosition::new((size.width / 2) as f64, (size.height / 2) as f64)
    }

    fn lock(&mut self, raw: bool) {
        let Some(window) = self.window.clone() else { return };
        self.hold = if raw { Hold::Raw } else { Hold::Centered };
        self.raw_seen = None;
        window.set_cursor_visible(false);
        let _ = window.set_cursor_position(self.center());
        self.pointer = Some(self.center());
        let mode = if raw {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::Confined
        };
        if window.set_cursor_grab(mode).is_err() {
            let _ = window.set_cursor_grab(CursorGrabMode::Confined);
        }
    }

    fn unlock(&mut self) {
        let Some(window) = &self.window else { return };
        self.hold = Hold::Free;
        let _ = window.set_cursor_grab(CursorGrabMode::None);
        window.set_cursor_visible(true);
    }

    fn pointer_moved(&mut self, position: PhysicalPosition<f64>) {
        let now = Instant::now();
        let last = self.pointer.replace(position).unwrap_or(position);
        match self.hold {
            Hold::Free => self.send_at(now, What::Pointer(position.x as f32, position.y as f32)),
            // Tablets and remote desktops report positions, which never arrive as raw movement.
            Hold::Raw
                if self
                    .raw_seen
                    .is_some_and(|at| at.elapsed().as_millis() < RAW_SILENCE_MS) => {}
            Hold::Raw | Hold::Centered => {
                let (dx, dy) = (position.x - last.x, position.y - last.y);
                if dx != 0.0 || dy != 0.0 {
                    self.send_at(now, What::Motion(dx, dy));
                }
                let center = self.center();
                if (position.x - center.x).abs() > center.x / 2.0 || (position.y - center.y).abs() > center.y / 2.0 {
                    let moved = self.window.as_ref().map(|w| w.set_cursor_position(center));
                    if matches!(moved, Some(Ok(()))) {
                        self.pointer = Some(center);
                    }
                }
            }
        }
    }
}

impl ApplicationHandler<Request> for Main {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(error) = self.start(event_loop)
        {
            self.failure = Some(error);
            event_loop.exit();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, request: Request) {
        match request {
            Request::Lock { raw } => self.lock(raw),
            Request::Unlock => self.unlock(),
            Request::Hand(hand) => {
                if let Some(window) = &self.window {
                    window.set_cursor(self.cursors[hand as usize].clone());
                }
            }
            Request::Fullscreen(fullscreen) => {
                if let Some(window) = &self.window {
                    window.set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
                }
            }
            Request::Quit => event_loop.exit(),
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if self.hold == Hold::Raw
            && let DeviceEvent::MouseMotion { delta: (dx, dy) } = event
        {
            let now = Instant::now();
            self.raw_seen = Some(now);
            self.send_at(now, What::Motion(dx, dy));
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.send(What::Close),
            WindowEvent::Resized(size) => {
                self.send(What::Resize(size.width, size.height));
                self.send_refresh();
            }
            WindowEvent::Moved(_) => self.send_refresh(),
            WindowEvent::Focused(focused) => self.send(What::Focus(focused)),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                let code = match event.physical_key {
                    PhysicalKey::Code(code) => format!("{code:?}"),
                    PhysicalKey::Unidentified(code) => format!("{code:?}"),
                };
                self.send(What::Key {
                    code,
                    label: label(&event.logical_key),
                    down: event.state == ElementState::Pressed,
                    repeat: event.repeat,
                    alt: self.modifiers.alt_key(),
                });
            }
            WindowEvent::MouseInput { button, state, .. } => {
                let number = match button {
                    MouseButton::Left => 0,
                    MouseButton::Middle => 1,
                    MouseButton::Right => 2,
                    MouseButton::Back => 3,
                    MouseButton::Forward => 4,
                    MouseButton::Other(number) => number.min(u8::MAX as u16) as u8,
                };
                self.send(What::Button {
                    number,
                    down: state == ElementState::Pressed,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        if y != 0.0 {
                            y
                        } else {
                            x
                        }
                    }
                    MouseScrollDelta::PixelDelta(at) => {
                        (if at.y != 0.0 { at.y } else { at.x }) as f32 / PIXELS_PER_LINE
                    }
                };
                self.send(What::Wheel(amount));
            }
            WindowEvent::CursorMoved { position, .. } => self.pointer_moved(position),
            _ => {}
        }
    }
}

/// Writes down a crash, tells the player and ends the game.
fn report_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let file = data_folder().join("crash.log");
        let text = format!(
            "URLATE {}\n{info}\n{}",
            env!("CARGO_PKG_VERSION"),
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::create_dir_all(data_folder());
        let _ = std::fs::write(&file, text);
        system::show_error(&format!(
            "URLATE has stopped because of an error.\n\n{info}\n\n{}",
            file.display()
        ));
        std::process::exit(101);
    }));
}

fn main() {
    system::prepare();
    report_panics();
    if log::set_logger(&Console).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let _ = std::fs::create_dir_all(cache_folder());
    let result = EventLoop::with_user_event()
        .build()
        .map_err(|e| e.to_string())
        .and_then(|event_loop| {
            let (events, receiver) = channel();
            let mut main = Main {
                arguments: Arguments::parse(),
                store: Some(Store::open(data_folder())),
                window: None,
                cursors: [CursorIcon::Default.into(), CursorIcon::Pointer.into()],
                events,
                receiver: Some(receiver),
                proxy: event_loop.create_proxy(),
                hold: Hold::Free,
                pointer: None,
                raw_seen: None,
                modifiers: ModifiersState::default(),
                failure: None,
            };
            event_loop.run_app(&mut main).map_err(|e| e.to_string())?;
            main.failure.map_or(Ok(()), Err)
        });
    if let Err(error) = result {
        system::show_error(&format!("URLATE could not start.\n\n{error}"));
        std::process::exit(1);
    }
}
