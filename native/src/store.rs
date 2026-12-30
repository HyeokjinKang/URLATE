//! store.rs
//! Settings, select screen choices and records kept on this computer.

use crate::net::write_file;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const HIT_SOUNDS: [&str; 6] = ["default", "tick", "metal", "hihat", "clap", "blip"];

macro_rules! settings {
    ($name:ident { $($field:ident: $type:ty = $default:expr),* $(,)? }) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $name {
            $(pub $field: $type),*
        }

        impl Default for $name {
            fn default() -> Self {
                $name { $($field: $default),* }
            }
        }
    };
}

settings!(General {
    lang: String = crate::i18n::system_language(),
    detail_lang: String = "original".into()
});
settings!(Display {
    album_res: u32 = 75,
    offset: f64 = 0.0,
    vsync: bool = true,
    fullscreen: bool = true
});
settings!(Volume {
    master: f64 = 0.4,
    music: f64 = 1.0,
    hit_sound: f64 = 1.0,
    effect: f64 = 1.0
});
settings!(Sound {
    volume: Volume = Volume::default(),
    offset: f64 = 0.0,
    res: String = "128kbps".into(),
    hit_sound: String = "default".into(),
});
settings!(Input {
    sens: f64 = 1.0,
    keys: u32 = 0, // 0: every key, 1: letters, 2: Z and X
    wheel_reverse: bool = false,
    mouse: bool = true,
    raw_input: bool = true,
});
settings!(Game {
    size: f64 = 1.0,
    judge_skin: bool = true,
    hidden_judges: [bool; 5] = [false; 5], // Perfect, Great, Good, Bad, Miss
    counter: bool = true,
    combo_alert: bool = true,
    combo_count: u32 = 50,
});
settings!(Choices {
    sort: usize = 0, // 0: name, 1: producer, 2: difficulty, 3: BPM
    difficulty: usize = 0,
    song: String = String::new(),
    rate: f64 = 1.0,
    disable_text: bool = false,
    auto_play: bool = false,
    tutorial_done: bool = false,
});
settings!(Settings {
    general: General = General::default(),
    display: Display = Display::default(),
    sound: Sound = Sound::default(),
    input: Input = Input::default(),
    game: Game = Game::default(),
    choices: Choices = Choices::default(),
});

impl Settings {
    /// Brings values of an edited file back into their ranges.
    fn checked(mut self) -> Settings {
        let clamp = |value: &mut f64, low: f64, high: f64| {
            *value = if value.is_finite() {
                value.clamp(low, high)
            } else {
                low.max(1.0).min(high)
            };
        };
        let volume = &mut self.sound.volume;
        for value in [
            &mut volume.master,
            &mut volume.music,
            &mut volume.hit_sound,
            &mut volume.effect,
        ] {
            clamp(value, 0.0, 1.0);
        }
        clamp(&mut self.input.sens, 0.25, 3.0);
        clamp(&mut self.game.size, 0.5, 2.0);
        clamp(&mut self.choices.rate, 0.5, 2.0);
        clamp(&mut self.sound.offset, -1000.0, 1000.0);
        clamp(&mut self.display.offset, -1000.0, 1000.0);
        self.choices.sort = self.choices.sort.min(3);
        self.choices.difficulty = self.choices.difficulty.min(2);
        self.game.combo_count = self.game.combo_count.max(1);
        if ![50, 75, 100].contains(&self.display.album_res) {
            self.display.album_res = 75;
        }
        if !["96kbps", "128kbps", "192kbps"].contains(&self.sound.res.as_str()) {
            self.sound.res = "128kbps".into();
        }
        if !HIT_SOUNDS.contains(&self.sound.hit_sound.as_str()) {
            self.sound.hit_sound = "default".into();
        }
        if !crate::i18n::LANGUAGES
            .iter()
            .any(|(code, _)| *code == self.general.lang)
        {
            self.general.lang = "en".into();
        }
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Record {
    pub record: i64,
    pub rank: String,
    /// 1: clear, 2: full combo, 4: all perfect, added together
    pub medal: u8,
    pub max_combo: u32,
    pub accuracy: String,
}

#[derive(Default)]
pub struct Store {
    folder: PathBuf,
    pub settings: Settings,
    saved: Settings,
    records: BTreeMap<String, [Record; 3]>,
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let text = std::fs::read(path).ok()?;
    match serde_json::from_slice(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            eprintln!("Failed to read {}: {error}", path.display());
            let _ = std::fs::rename(path, path.with_extension("broken.json"));
            None
        }
    }
}

impl Store {
    pub fn open(folder: PathBuf) -> Store {
        let settings = read::<Settings>(&folder.join("settings.json"))
            .unwrap_or_default()
            .checked();
        let records = read(&folder.join("records.json")).unwrap_or_default();
        Store {
            saved: settings.clone(),
            settings,
            records,
            folder,
        }
    }

    pub fn save(&mut self) {
        if self.settings == self.saved {
            return;
        }
        let text = serde_json::to_vec_pretty(&self.settings).unwrap_or_default();
        match write_file(&self.folder.join("settings.json"), &text) {
            Ok(()) => self.saved = self.settings.clone(),
            Err(error) => eprintln!("Failed to save the settings: {error}"),
        }
    }

    pub fn record(&self, file: &str, difficulty: usize) -> Record {
        self.records
            .get(file)
            .map(|r| r[difficulty].clone())
            .unwrap_or_default()
    }

    /// Keeps a result when it is the best one, and any medal it adds.
    pub fn add_record(&mut self, file: &str, difficulty: usize, result: Record) -> std::io::Result<()> {
        let best = &mut self.records.entry(file.to_string()).or_default()[difficulty];
        let medal = best.medal | result.medal;
        if result.record > best.record || best.rank.is_empty() {
            *best = result;
        }
        best.medal = medal;
        let text = serde_json::to_vec_pretty(&self.records)?;
        write_file(&self.folder.join("records.json"), &text)
    }
}

/* ---- Folders ------------------------------------------------------------ */

fn folder(windows: &str, unix: &str, home: &str) -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os(windows)
    } else {
        std::env::var_os(unix)
    };
    let fallback = || std::env::var_os("HOME").map_or_else(std::env::temp_dir, |path| PathBuf::from(path).join(home));
    base.map_or_else(fallback, PathBuf::from).join("URLATE")
}

pub fn data_folder() -> PathBuf {
    folder("APPDATA", "XDG_CONFIG_HOME", ".config")
}

pub fn cache_folder() -> PathBuf {
    folder("LOCALAPPDATA", "XDG_CACHE_HOME", ".cache").join("cache")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_values_are_repaired() {
        let text = r#"{"input":{"sens":99},"sound":{"res":"1kbps"},"choices":{"difficulty":7}}"#;
        let settings = serde_json::from_str::<Settings>(text).unwrap().checked();
        assert_eq!(settings.input.sens, 3.0);
        assert_eq!(settings.sound.res, "128kbps");
        assert_eq!(settings.choices.difficulty, 2);
        assert!(settings.input.raw_input);
    }

    #[test]
    fn the_best_record_stays() {
        let folder = std::env::temp_dir().join(format!("urlate-store-{}", std::process::id()));
        let mut store = Store::open(folder.clone());
        let record = |record, medal| Record {
            record,
            rank: "A".into(),
            medal,
            ..Default::default()
        };
        store.add_record("song", 1, record(500, 1)).unwrap();
        store.add_record("song", 1, record(400, 2)).unwrap();
        let store = Store::open(folder.clone());
        assert_eq!(store.record("song", 1), record(500, 3));
        assert_eq!(store.record("song", 0), Record::default());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
