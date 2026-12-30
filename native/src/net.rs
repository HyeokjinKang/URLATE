//! net.rs
//! Background downloads with a disk cache.

use crate::audio::Clip;
use image::RgbaImage;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const API: &str = "https://api.urlate.coupy.dev";
pub const CDN: &str = "https://cdn.urlate.coupy.dev";
pub const SITE: &str = "https://urlate.coupy.dev";

const WORKERS: usize = 6;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const LIVE_TIMEOUT: Duration = Duration::from_secs(12);
const ASSET_TIMEOUT: Duration = Duration::from_secs(90);
const ASSET_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_IMAGE_SIDE: u32 = 4096;

#[derive(Clone, Debug)]
pub enum Kind {
    /// Data that changes: the network comes first and the cache is for playing offline.
    Json,
    Image,
    /// A sound decoded for a playback rate.
    Sound(f64),
    /// A picture blurred to fill a screen of this size.
    Backdrop(u32, u32),
}

pub enum Payload {
    Json(Value),
    Image(RgbaImage),
    Sound(Arc<Clip>),
    Backdrop(crate::backdrop::Blurred),
}

pub struct Reply {
    pub key: String,
    pub result: Result<Payload, String>,
}

struct Job {
    key: String,
    url: String,
    kind: Kind,
}

pub struct Net {
    jobs: Sender<Job>,
    replies: Receiver<Reply>,
    pending: HashSet<String>,
}

/// Name of a request, which is also the name of its reply.
pub fn key(url: &str, kind: &Kind) -> String {
    match kind {
        Kind::Json | Kind::Image => url.to_string(),
        Kind::Sound(rate) => format!("{url}#{rate:.1}"),
        Kind::Backdrop(w, h) => format!("{url}#{w}x{h}"),
    }
}

fn agent(timeout: Duration) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(timeout))
        .user_agent(concat!("URLATE-Native/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn download(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let mut request = agent.get(url);
    if url.starts_with(API) || url.starts_with(CDN) {
        request = request.header("Referer", "https://urlate.coupy.dev/");
    }
    let mut response = request.call().map_err(|e| e.to_string())?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

fn cache_file(folder: &Path, url: &str) -> PathBuf {
    let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
    });
    let name: String = url
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' })
        .take(40)
        .collect();
    folder.join(format!("{hash:016x}-{name}"))
}

pub fn write_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension(format!("{:?}.tmp", std::thread::current().id()).replace(['(', ')'], ""));
    std::fs::write(&temporary, data)?;
    std::fs::rename(&temporary, path)
}

fn is_fresh(path: &Path) -> bool {
    let age = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    age.is_some_and(|age| age < ASSET_MAX_AGE)
}

struct Worker {
    live: ureq::Agent,
    asset: ureq::Agent,
    cache: PathBuf,
}

impl Worker {
    fn run(&self, job: &Job) -> Result<Payload, String> {
        let file = cache_file(&self.cache, &job.url);
        let is_live = matches!(job.kind, Kind::Json);
        if !is_live
            && is_fresh(&file)
            && let Ok(data) = std::fs::read(&file)
            && let Ok(payload) = decode(job, data)
        {
            return Ok(payload);
        }
        let result = download(if is_live { &self.live } else { &self.asset }, &job.url)
            .and_then(|data| decode(job, data.clone()).map(|payload| (data, payload)));
        match result {
            Ok((data, payload)) => {
                let _ = write_file(&file, &data);
                Ok(payload)
            }
            Err(error) => std::fs::read(&file)
                .ok()
                .and_then(|data| decode(job, data).ok())
                .ok_or(error),
        }
    }
}

fn decode_image(data: &[u8]) -> Result<RgbaImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE);
    limits.max_image_height = Some(MAX_IMAGE_SIDE);
    reader.limits(limits);
    Ok(reader.decode().map_err(|e| e.to_string())?.to_rgba8())
}

fn decode(job: &Job, data: Vec<u8>) -> Result<Payload, String> {
    match job.kind {
        Kind::Json => {
            let value: Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            match value["result"].as_str() {
                Some("failed" | "error") => Err(value["error"].as_str().unwrap_or("failed").to_string()),
                _ => Ok(Payload::Json(value)),
            }
        }
        Kind::Image => decode_image(&data).map(Payload::Image),
        Kind::Sound(rate) => {
            let extension = job.url.rsplit('.').next().unwrap_or_default().to_string();
            Clip::decode(data, &extension, rate).map(|clip| Payload::Sound(Arc::new(clip)))
        }
        Kind::Backdrop(w, h) => Ok(Payload::Backdrop(crate::backdrop::blur_album(
            &decode_image(&data)?,
            w as f32 / h as f32,
        ))),
    }
}

impl Net {
    pub fn new(cache: PathBuf) -> Net {
        let (queue, jobs) = channel::<Job>();
        let (sender, replies) = channel();
        let jobs = Arc::new(Mutex::new(jobs));
        for _ in 0..WORKERS {
            let (jobs, sender, cache) = (jobs.clone(), sender.clone(), cache.clone());
            std::thread::spawn(move || {
                let worker = Worker {
                    live: agent(LIVE_TIMEOUT),
                    asset: agent(ASSET_TIMEOUT),
                    cache,
                };
                loop {
                    let job = match jobs.lock().map(|jobs| jobs.recv()) {
                        Ok(Ok(job)) => job,
                        _ => return,
                    };
                    let result = worker.run(&job);
                    if sender.send(Reply { key: job.key, result }).is_err() {
                        return;
                    }
                }
            });
        }
        Net {
            jobs: queue,
            replies,
            pending: HashSet::new(),
        }
    }

    /// Asks for a file unless the same request is already on its way.
    pub fn request(&mut self, url: &str, kind: Kind) {
        let key = key(url, &kind);
        if self.pending.insert(key.clone()) {
            let _ = self.jobs.send(Job {
                key,
                url: url.to_string(),
                kind,
            });
        }
    }

    pub fn poll(&mut self) -> Option<Reply> {
        let reply = self.replies.try_recv().ok()?;
        self.pending.remove(&reply.key);
        Some(reply)
    }

    pub fn is_busy(&self) -> bool {
        !self.pending.is_empty()
    }
}

/// Opens a web page in the default browser.
pub fn open_page(url: &str) {
    if !url.starts_with("https://") || url.contains(['"', ' ', '\n']) {
        return;
    }
    #[cfg(windows)]
    let result = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(not(windows))]
    let result = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(error) = result {
        eprintln!("Failed to open {url}: {error}");
    }
}
