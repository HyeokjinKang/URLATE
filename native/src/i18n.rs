//! i18n.rs
//! Texts of the web game, with the few that only this version needs.

use serde_json::Value;

const KO: &str = include_str!("../../locales/ko.json");
const EN: &str = include_str!("../../locales/en.json");
const KO_NATIVE: &str = include_str!("../assets/ko.json");
const EN_NATIVE: &str = include_str!("../assets/en.json");

pub const LANGUAGES: [(&str, &str); 2] = [("ko", "한국어"), ("en", "English")];

pub struct Texts {
    web: Value,
    native: Value,
}

impl Texts {
    pub fn new(language: &str) -> Texts {
        let (web, native) = if language == "ko" {
            (KO, KO_NATIVE)
        } else {
            (EN, EN_NATIVE)
        };
        Texts {
            web: serde_json::from_str(web).expect("locale file"),
            native: serde_json::from_str(native).expect("locale file"),
        }
    }

    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.native[key].as_str().or(self.web[key].as_str()).unwrap_or(key)
    }
}

/// The language of the system, when the game has it.
pub fn system_language() -> String {
    let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if locale.starts_with("ko") { "ko" } else { "en" }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_the_same_native_texts() {
        let keys = |text: &str| -> Vec<String> {
            serde_json::from_str::<Value>(text)
                .unwrap()
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect()
        };
        assert_eq!(keys(KO_NATIVE), keys(EN_NATIVE));
    }
}
