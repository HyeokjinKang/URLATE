//! audio.rs
//! Mixer, song clock and decoding. Everything inside the engine is 48 kHz stereo.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SAMPLE_RATE: u32 = 48000;
const TAP_SIZE: usize = 4096;
const RETRY: Duration = Duration::from_secs(2);
const CHECK: Duration = Duration::from_millis(50);
const SILENT_BUFFER: usize = 480; // 10 ms

pub type Frame = [f32; 2];

/// A decoded sound, already resampled for its playback rate.
pub struct Clip {
    frames: Vec<Frame>,
    pub rate: f64,
}

impl Clip {
    pub fn duration_ms(&self) -> f64 {
        self.ms(self.frames.len() as f64)
    }

    fn ms(&self, frame: f64) -> f64 {
        frame * 1000.0 / SAMPLE_RATE as f64 * self.rate
    }

    fn frame(&self, ms: f64) -> f64 {
        ms / self.rate * SAMPLE_RATE as f64 / 1000.0
    }

    /// Decodes a sound file. A rate other than 1 also shifts the pitch.
    pub fn decode(data: Vec<u8>, extension: &str, rate: f64) -> Result<Clip, String> {
        let (frames, source_rate) = decode(data, extension)?;
        Ok(Clip {
            frames: resample(frames, source_rate as f64 * rate / SAMPLE_RATE as f64),
            rate,
        })
    }
}

/* ---- Decoding ----------------------------------------------------------- */

fn decode(data: Vec<u8>, extension: &str) -> Result<(Vec<Frame>, u32), String> {
    use symphonia::core::errors::Error;
    use symphonia::core::formats::{TrackType, probe::Hint};
    use symphonia::core::io::MediaSourceStream;

    let mut hint = Hint::new();
    hint.with_extension(extension);
    let source = MediaSourceStream::new(Box::new(std::io::Cursor::new(data)), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&hint, source, Default::default(), Default::default())
        .map_err(|e| e.to_string())?;
    let track = format.default_track(TrackType::Audio).ok_or("No audio track")?;
    let id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("Unknown audio format")?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &Default::default())
        .map_err(|e| e.to_string())?;

    let mut frames = Vec::new();
    let mut samples: Vec<f32> = Vec::new();
    let mut rate = params.sample_rate.unwrap_or(SAMPLE_RATE);
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => {
                let channels = buffer.spec().channels().count().max(1);
                rate = buffer.spec().rate();
                samples.resize(buffer.samples_interleaved(), 0.0);
                buffer.copy_to_slice_interleaved(&mut samples);
                frames.extend(
                    samples
                        .chunks_exact(channels)
                        .map(|s| [s[0], s[if channels > 1 { 1 } else { 0 }]]),
                );
            }
            Err(Error::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    if frames.is_empty() {
        Err("The sound is empty".to_string())
    } else {
        Ok((frames, rate))
    }
}

/// Windowed sinc resampling. `step` is the number of source frames for each output frame.
fn resample(source: Vec<Frame>, step: f64) -> Vec<Frame> {
    if (step - 1.0).abs() < 1e-9 {
        return source;
    }
    const PHASES: usize = 1024;
    let cutoff = (1.0 / step).min(1.0) * 0.97;
    let half = (16.0 / cutoff).ceil() as i64;
    let taps = half as usize * 2;
    let mut table = vec![0f32; (PHASES + 1) * taps];
    for phase in 0..=PHASES {
        let row = &mut table[phase * taps..(phase + 1) * taps];
        let mut sum = 0.0;
        for (i, tap) in row.iter_mut().enumerate() {
            let x = i as f64 - (half - 1) as f64 - phase as f64 / PHASES as f64;
            let sinc = if x == 0.0 {
                1.0
            } else {
                (std::f64::consts::PI * x * cutoff).sin() / (std::f64::consts::PI * x * cutoff)
            };
            let window = 0.5
                + 0.5
                    * (std::f64::consts::PI * x / half as f64)
                        .clamp(-std::f64::consts::PI, std::f64::consts::PI)
                        .cos();
            *tap = (sinc * window) as f32;
            sum += *tap;
        }
        row.iter_mut().for_each(|tap| *tap /= sum);
    }

    let mut output = vec![[0f32; 2]; (source.len() as f64 / step) as usize];
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    let chunk = output.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (part, out) in output.chunks_mut(chunk).enumerate() {
            let (source, table) = (&source, &table);
            scope.spawn(move || {
                for (i, frame) in out.iter_mut().enumerate() {
                    let at = (part * chunk + i) as f64 * step;
                    let base = at.floor();
                    let phase = ((at - base) * PHASES as f64).round() as usize;
                    let first = base as i64 - (half - 1);
                    let row = &table[phase * taps..(phase + 1) * taps];
                    let from = (-first).clamp(0, taps as i64) as usize;
                    let to = (source.len() as i64 - first).clamp(from as i64, taps as i64) as usize;
                    let (mut left, mut right) = (0.0, 0.0);
                    for (tap, s) in row[from..to]
                        .iter()
                        .zip(&source[(first + from as i64) as usize..(first + to as i64) as usize])
                    {
                        left += tap * s[0];
                        right += tap * s[1];
                    }
                    *frame = [left, right];
                }
            });
        }
    });
    output
}

/* ---- Mixer -------------------------------------------------------------- */

struct Music {
    clip: Arc<Clip>,
    id: u32,
    at: i64,
    looped: bool,
    level: f32,
    target: f32,
    step: f32,
}

struct Effect {
    clip: Arc<Clip>,
    at: usize,
    gain: f32,
}

enum Command {
    Play {
        clip: Arc<Clip>,
        id: u32,
        at: i64,
        looped: bool,
        fade_ms: f32,
    },
    /// Ends every song, fading out over the time in ms.
    Stop(f32),
    Effect {
        clip: Arc<Clip>,
        gain: f32,
    },
}

/// Where the current song was at the moment a buffer reached the speakers.
#[derive(Clone, Copy)]
struct Beacon {
    id: u32,
    frame: i64,
    at: Instant,
    count: u64,
}

struct Shared {
    master: AtomicU32,
    music: AtomicU32,
    beacon: Mutex<Option<Beacon>>,
    tap: Mutex<Tap>,
    broken: AtomicBool,
    has_device: AtomicBool,
    closed: AtomicBool,
}

struct Tap {
    samples: Box<[f32; TAP_SIZE]>,
    at: usize,
}

struct Mixer {
    commands: Receiver<Command>,
    discarded: Sender<Arc<Clip>>,
    shared: Arc<Shared>,
    songs: Vec<Music>,
    effects: Vec<Effect>,
    master: f32,
    music: f32,
    count: u64,
}

fn load(value: &AtomicU32) -> f32 {
    f32::from_bits(value.load(Ordering::Relaxed))
}

impl Mixer {
    fn render(&mut self, out: &mut [Frame], playback: Instant) {
        while let Ok(command) = self.commands.try_recv() {
            match command {
                Command::Play {
                    clip,
                    id,
                    at,
                    looped,
                    fade_ms,
                } => {
                    let step = if fade_ms > 0.0 {
                        1000.0 / (fade_ms * SAMPLE_RATE as f32)
                    } else {
                        1.0
                    };
                    let level = if fade_ms > 0.0 { 0.0 } else { 1.0 };
                    self.songs.push(Music {
                        clip,
                        id,
                        at,
                        looped,
                        level,
                        target: 1.0,
                        step,
                    });
                }
                Command::Stop(fade_ms) => {
                    let step = 1000.0 / (fade_ms.max(2.0) * SAMPLE_RATE as f32);
                    for song in &mut self.songs {
                        song.target = 0.0;
                        song.step = step;
                    }
                }
                Command::Effect { clip, gain } => self.effects.push(Effect { clip, at: 0, gain }),
            }
        }

        out.fill([0.0; 2]);
        let ramp = 1.0 / out.len().max(1) as f32;
        let music_target = load(&self.shared.music);
        let music_step = (music_target - self.music) * ramp;
        for song in &mut self.songs {
            if song.target == 1.0
                && let Ok(mut beacon) = self.shared.beacon.try_lock()
            {
                self.count += 1;
                *beacon = Some(Beacon {
                    id: song.id,
                    frame: song.at,
                    at: playback,
                    count: self.count,
                });
            }
            let mut volume = self.music;
            let length = song.clip.frames.len() as i64;
            for frame in out.iter_mut() {
                if song.level < song.target {
                    song.level = (song.level + song.step).min(song.target);
                } else if song.level > song.target {
                    song.level = (song.level - song.step).max(song.target);
                }
                volume += music_step;
                if song.looped && song.at >= length {
                    song.at = 0;
                }
                if (0..length).contains(&song.at) {
                    let sample = song.clip.frames[song.at as usize];
                    frame[0] += sample[0] * song.level * volume;
                    frame[1] += sample[1] * song.level * volume;
                }
                song.at += 1;
            }
        }
        self.music = music_target;

        for effect in &mut self.effects {
            let rest = &effect.clip.frames[effect.at..];
            for (frame, sample) in out.iter_mut().zip(rest) {
                frame[0] += sample[0] * effect.gain;
                frame[1] += sample[1] * effect.gain;
            }
            effect.at += rest.len().min(out.len());
        }

        if let Ok(mut tap) = self.shared.tap.try_lock() {
            for frame in out.iter() {
                let at = tap.at;
                tap.samples[at] = (frame[0] + frame[1]) / 2.0;
                tap.at = (at + 1) % TAP_SIZE;
            }
        }

        let master_target = load(&self.shared.master);
        let master_step = (master_target - self.master) * ramp;
        for frame in out.iter_mut() {
            self.master += master_step;
            *frame = frame.map(|s| (s * self.master).clamp(-1.0, 1.0));
        }
        self.master = master_target;

        let discarded = &self.discarded;
        self.songs.retain(|song| {
            let keep = song.level > 0.0 || song.target > 0.0;
            if !keep {
                let _ = discarded.send(song.clip.clone());
            }
            keep
        });
        self.effects.retain(|effect| effect.at < effect.clip.frames.len());
    }
}

/* ---- Engine ------------------------------------------------------------- */

struct Current {
    clip: Arc<Clip>,
    id: u32,
    looped: bool,
    /// Song position the playback started at, in ms.
    from: f64,
    /// Smoothed song position minus the time since `Audio::epoch`, both in ms of real time.
    offset: Option<f64>,
    seen: u64,
}

enum Output {
    Device(#[allow(dead_code)] cpal::Stream),
    Silent(Arc<AtomicBool>),
}

pub struct Audio {
    shared: Arc<Shared>,
    commands: Sender<Command>,
    discarded: Receiver<Arc<Clip>>,
    epoch: Instant,
    current: Option<Current>,
    paused: Option<(Arc<Clip>, f64, bool)>,
    next_id: u32,
}

fn open_device(mixer: &Arc<Mutex<Mixer>>, shared: &Arc<Shared>) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("No audio device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let channels = config.channels().max(1) as usize;
    let mut buffer: Vec<Frame> = Vec::new();
    let (mixer, shared) = (mixer.clone(), shared.clone());
    let stream = device
        .build_output_stream(
            cpal::StreamConfig {
                channels: channels as u16,
                sample_rate: SAMPLE_RATE,
                buffer_size: cpal::BufferSize::Default,
            },
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let stamp = info.timestamp();
                let delay = stamp
                    .playback
                    .checked_duration_since(stamp.callback)
                    .unwrap_or_default();
                buffer.resize(data.len() / channels, [0.0; 2]);
                match mixer.try_lock() {
                    Ok(mut mixer) => mixer.render(&mut buffer, Instant::now() + delay),
                    Err(_) => buffer.fill([0.0; 2]),
                }
                for (out, frame) in data.chunks_mut(channels).zip(&buffer) {
                    if channels == 1 {
                        out[0] = (frame[0] + frame[1]) / 2.0;
                    } else {
                        out.fill(0.0);
                        out[..2].copy_from_slice(frame);
                    }
                }
            },
            move |error| {
                use cpal::ErrorKind::*;
                if matches!(error.kind(), DeviceNotAvailable | StreamInvalidated) {
                    shared.broken.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// Keeps the song clock running while there is no audio device.
fn run_silent(mixer: Arc<Mutex<Mixer>>) -> Output {
    let running = Arc::new(AtomicBool::new(true));
    let alive = running.clone();
    std::thread::spawn(move || {
        let mut buffer = [[0.0; 2]; SILENT_BUFFER];
        let period = Duration::from_secs_f64(SILENT_BUFFER as f64 / SAMPLE_RATE as f64);
        let mut next = Instant::now();
        while alive.load(Ordering::Relaxed) {
            if let Ok(mut mixer) = mixer.lock() {
                mixer.render(&mut buffer, next + period);
            }
            next += period;
            match next.checked_duration_since(Instant::now()) {
                Some(rest) => std::thread::sleep(rest),
                None => next = Instant::now(),
            }
        }
    });
    Output::Silent(running)
}

impl Drop for Output {
    fn drop(&mut self) {
        if let Output::Silent(running) = self {
            running.store(false, Ordering::Relaxed);
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Relaxed);
    }
}

/// Opens the audio device, and opens it again when it is lost. This can take seconds, so it has its own thread.
fn keep_output(mixer: &Arc<Mutex<Mixer>>, shared: &Arc<Shared>) {
    let mut output = run_silent(mixer.clone());
    let mut tried: Option<Instant> = None;
    while !shared.closed.load(Ordering::Relaxed) {
        if shared.broken.swap(false, Ordering::Relaxed) {
            output = run_silent(mixer.clone());
            tried = None;
        }
        if matches!(output, Output::Silent(_)) && tried.is_none_or(|at| at.elapsed() > RETRY) {
            if let Ok(stream) = open_device(mixer, shared) {
                output = Output::Device(stream);
            }
            tried = Some(Instant::now());
        }
        let has_device = matches!(output, Output::Device(_));
        shared.has_device.store(has_device, Ordering::Relaxed);
        std::thread::sleep(CHECK);
    }
}

impl Audio {
    pub fn new() -> Audio {
        let (commands, receiver) = channel();
        let (discard, discarded) = channel();
        let shared = Arc::new(Shared {
            master: AtomicU32::new(0f32.to_bits()),
            music: AtomicU32::new(1f32.to_bits()),
            beacon: Mutex::new(None),
            tap: Mutex::new(Tap {
                samples: Box::new([0.0; TAP_SIZE]),
                at: 0,
            }),
            broken: AtomicBool::new(false),
            has_device: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        });
        let mixer = Arc::new(Mutex::new(Mixer {
            commands: receiver,
            discarded: discard,
            shared: shared.clone(),
            songs: Vec::with_capacity(8),
            effects: Vec::with_capacity(64),
            master: 0.0,
            music: 1.0,
            count: 0,
        }));
        let state = shared.clone();
        std::thread::spawn(move || keep_output(&mixer, &state));
        Audio {
            shared,
            commands,
            discarded,
            epoch: Instant::now(),
            current: None,
            paused: None,
            next_id: 1,
        }
    }

    pub fn has_device(&self) -> bool {
        self.shared.has_device.load(Ordering::Relaxed)
    }

    /// Frees finished songs. Call once a frame.
    pub fn update(&mut self) {
        while self.discarded.try_recv().is_ok() {}
    }

    pub fn set_volume(&self, master: f64, music: f64) {
        self.shared.master.store((master as f32).to_bits(), Ordering::Relaxed);
        self.shared.music.store((music as f32).to_bits(), Ordering::Relaxed);
    }

    pub fn effect(&self, clip: &Arc<Clip>, gain: f64) {
        let _ = self.commands.send(Command::Effect {
            clip: clip.clone(),
            gain: gain as f32,
        });
    }

    /* ---- Song --------------------------------------------------------------- */

    /// Plays a song in place of the current one.
    pub fn play(&mut self, clip: Arc<Clip>, from_ms: f64, looped: bool, fade_ms: f64) {
        self.stop(fade_ms);
        let id = self.next_id;
        self.next_id += 1;
        let at = clip.frame(from_ms).round() as i64;
        let _ = self.commands.send(Command::Play {
            clip: clip.clone(),
            id,
            at,
            looped,
            fade_ms: fade_ms as f32,
        });
        self.current = Some(Current {
            clip,
            id,
            looped,
            from: from_ms,
            offset: None,
            seen: 0,
        });
    }

    pub fn stop(&mut self, fade_ms: f64) {
        self.current = None;
        self.paused = None;
        let _ = self.commands.send(Command::Stop(fade_ms as f32));
    }

    pub fn pause(&mut self, now: Instant) {
        if self.current.is_none() {
            return;
        }
        let at = self.song_ms(now);
        let Some(current) = self.current.take() else { return };
        let _ = self.commands.send(Command::Stop(0.0));
        self.paused = Some((current.clip, at, current.looped));
    }

    pub fn resume(&mut self) {
        if let Some((clip, at, looped)) = self.paused.take() {
            self.play(clip, at, looped, 0.0);
        }
    }

    pub fn playing(&self) -> bool {
        self.current.is_some()
    }

    /// Position of the song that is heard at a moment, in ms of the original recording.
    pub fn song_ms(&mut self, now: Instant) -> f64 {
        let Some(current) = &mut self.current else {
            return self.paused.as_ref().map_or(0.0, |p| p.1);
        };
        let beacon = self
            .shared
            .beacon
            .lock()
            .ok()
            .and_then(|b| *b)
            .filter(|b| b.id == current.id);
        let since = |at: Instant| {
            at.checked_duration_since(self.epoch)
                .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
        };
        if let Some(beacon) = beacon
            && beacon.count != current.seen
        {
            current.seen = beacon.count;
            let measured = beacon.frame as f64 * 1000.0 / SAMPLE_RATE as f64 - since(beacon.at);
            current.offset = Some(match current.offset {
                Some(offset) if (measured - offset).abs() < 15.0 => offset + (measured - offset) * 0.05,
                _ => measured,
            });
        }
        let Some(offset) = current.offset else {
            return current.from;
        };
        let position = (since(now) + offset) * current.clip.rate;
        if current.looped {
            return position.max(0.0).rem_euclid(current.clip.duration_ms());
        }
        position.max(current.from)
    }

    pub fn song_duration(&self) -> f64 {
        let clip = self
            .current
            .as_ref()
            .map(|c| &c.clip)
            .or(self.paused.as_ref().map(|p| &p.0));
        clip.map_or(0.0, |c| c.duration_ms())
    }

    /// Levels of the frequency bins of what was just played, in dB.
    pub fn spectrum(&self, bins: usize) -> Vec<f32> {
        const SIZE: usize = 2048;
        let mut re = vec![0f32; SIZE];
        let mut im = vec![0f32; SIZE];
        if let Ok(tap) = self.shared.tap.lock() {
            for (i, value) in re.iter_mut().enumerate() {
                let phase = i as f32 / SIZE as f32 * std::f32::consts::TAU;
                let window = 0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos();
                *value = tap.samples[(tap.at + TAP_SIZE - SIZE + i) % TAP_SIZE] * window;
            }
        }
        fft(&mut re, &mut im);
        (0..bins.min(SIZE / 2))
            .map(|i| 20.0 * (re[i].hypot(im[i]) / SIZE as f32).max(1e-10).log10())
            .collect()
    }
}

/// In-place radix-2 transform of a power of two length.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let step = -std::f32::consts::TAU / size as f32;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (sin, cos) = (step * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + size / 2);
                let (tr, ti) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: f64, frequency: f64, seconds: f64) -> Vec<Frame> {
        (0..(rate * seconds) as usize)
            .map(|i| {
                let s = (i as f64 / rate * frequency * std::f64::consts::TAU).sin() as f32;
                [s, -s]
            })
            .collect()
    }

    #[test]
    fn resampling_keeps_the_waveform() {
        let output = resample(sine(44100.0, 1000.0, 0.5), 44100.0 / 48000.0);
        let expected = sine(48000.0, 1000.0, 0.5);
        for i in 1000..output.len() - 1000 {
            assert!(
                (output[i][0] - expected[i][0]).abs() < 0.002,
                "{i}: {} {}",
                output[i][0],
                expected[i][0]
            );
            assert!((output[i][1] - expected[i][1]).abs() < 0.002);
        }
    }

    #[test]
    fn spectrum_finds_the_peak() {
        let mut re: Vec<f32> = sine(48000.0, 48000.0 / 2048.0 * 100.0, 0.1)[..2048]
            .iter()
            .map(|f| f[0])
            .collect();
        let mut im = vec![0.0; 2048];
        fft(&mut re, &mut im);
        let peak = (0..1024).max_by(|a, b| re[*a].hypot(im[*a]).total_cmp(&re[*b].hypot(im[*b])));
        assert_eq!(peak, Some(100));
    }

    #[test]
    fn paused_song_resumes_where_it_stopped() {
        let mut audio = Audio::new();
        let clip = Arc::new(Clip {
            frames: vec![[0.0; 2]; 48000 * 5],
            rate: 1.0,
        });
        audio.play(clip, 0.0, false, 0.0);
        std::thread::sleep(Duration::from_millis(300));
        let playing = audio.song_ms(Instant::now());
        assert!((150.0..450.0).contains(&playing), "{playing}");
        audio.pause(Instant::now());
        let paused = audio.song_ms(Instant::now());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(audio.song_ms(Instant::now()), paused);
        audio.resume();
        assert_eq!(audio.song_ms(Instant::now()), paused);
        std::thread::sleep(Duration::from_millis(200));
        let resumed = audio.song_ms(Instant::now());
        assert!((paused + 50.0..paused + 350.0).contains(&resumed), "{paused} {resumed}");
    }
}
