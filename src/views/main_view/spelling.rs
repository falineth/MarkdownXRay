use std::collections::HashSet;
use std::ops::Range;

use dioxus::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

use crate::services::app_data::SpellingSettings;

#[derive(Clone, Copy)]
pub(crate) struct SpellingPreferences {
    pub settings: Signal<Option<SpellingSettings>>,
    changes: Coroutine<SpellingSettings>,
}

pub(crate) fn use_spelling_preferences() -> SpellingPreferences {
    SpellingPreferences {
        settings: use_context(),
        changes: use_coroutine_handle(),
    }
}

impl SpellingPreferences {
    pub fn update(mut self, edit: impl FnOnce(&mut SpellingSettings)) {
        if let Some(value) = self.settings.write().as_mut() {
            edit(value);
            self.changes.send(value.clone());
        }
    }
}

#[derive(Default)]
pub(super) struct Checker {
    skip_uppercase: bool,
    ignored: HashSet<String>,
    #[cfg(feature = "desktop")]
    pub(super) dictionary: Option<spellbook::Dictionary>,
}

impl Checker {
    pub fn configure(&mut self, settings: &SpellingSettings) {
        self.skip_uppercase = settings.skip_uppercase;
        self.ignored = settings
            .ignored_words
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
    }

    fn incorrect(&self, word: &str) -> bool {
        if self.skip_uppercase
            && word.chars().any(char::is_uppercase)
            && !word.chars().any(char::is_lowercase)
        {
            return false;
        }
        if !self.ignored.is_empty() && self.ignored.contains(&word.to_lowercase()) {
            return false;
        }
        #[cfg(feature = "desktop")]
        return self
            .dictionary
            .as_ref()
            .is_some_and(|dict| !dict.check(word));
        #[cfg(feature = "web")]
        backend::incorrect(word)
    }

    pub fn suggestions(&self, word: &str) -> Vec<String> {
        #[cfg(feature = "desktop")]
        {
            let mut results = Vec::new();
            if let Some(dict) = &self.dictionary {
                dict.suggest(word, &mut results);
                results.truncate(6);
            }
            results
        }
        #[cfg(feature = "web")]
        backend::suggestions(word)
    }
}

#[cfg(feature = "desktop")]
mod backend {
    use std::fs;
    use std::path::Path;

    use spellbook::Dictionary;

    const DIRECTORY: &str = "/usr/share/hunspell";

    fn language_name(locale: &str) -> String {
        use locale_codes::{country, language, region};
        let mut parts = locale.split(['-', '_']);
        let code = parts.next().unwrap();
        let mut name = match code.len() {
            2 | 3 => {
                language::lookup(&code.to_ascii_lowercase()).map(|info| info.reference_name.clone())
            }
            _ => None,
        }
        .unwrap_or_else(|| code.to_owned());
        for part in parts {
            let region = match part.len() {
                2 => country::lookup(&part.to_ascii_uppercase())
                    .and_then(|c| region::lookup(c.country_code)),
                _ => None,
            };
            let label = region.map_or(part, |r| r.name.as_str());
            name.push_str(&format!(" ({label})"));
        }
        name
    }

    pub fn languages() -> Vec<(String, String)> {
        let mut options = Vec::new();
        let directory = Path::new(DIRECTORY);
        if let Ok(entries) = fs::read_dir(directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|ext| ext != "dic")
                    || !path.with_extension("aff").is_file()
                {
                    continue;
                }
                if let Some(code) = path.file_stem().and_then(|s| s.to_str()) {
                    if valid_code(code) {
                        options.push((code.to_owned(), language_name(code)));
                    }
                }
            }
        }
        options.sort_by(|a, b| a.1.cmp(&b.1));
        let system = sys_locale::get_locale()
            .map(|code| language_name(&code))
            .unwrap_or_else(|| "Unknown".into());
        options.insert(0, (String::new(), format!("System Default - {system}")));
        options
    }

    #[test]
    fn readable_names() {
        assert_eq!(language_name("en-AU"), "English (Australia)");
        assert_eq!(language_name("fr"), "French");
    }

    fn valid_code(code: &str) -> bool {
        !code.is_empty()
            && code
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    }

    fn candidates(locale: &str) -> Vec<String> {
        if !valid_code(locale) {
            return Vec::new();
        }
        let mut name = locale.replace('-', "_");
        let mut names = vec![name.clone()];
        while let Some(i) = name.rfind('_') {
            name.truncate(i);
            names.push(name.clone());
        }
        if name == "en" {
            for fallback in ["en_GB", "en_US"] {
                if names[0] != fallback {
                    names.push(fallback.into());
                }
            }
        }
        names
    }

    pub fn load_dictionary(language: Option<&str>) -> Option<Dictionary> {
        let read = |name: &str| {
            let base = format!("{DIRECTORY}/{name}");
            let aff = fs::read_to_string(format!("{base}.aff")).ok()?;
            let dic = fs::read_to_string(format!("{base}.dic")).ok()?;
            Dictionary::new(&aff, &dic).ok()
        };
        if let Some(code) = language {
            if !valid_code(code) {
                return None;
            }
            return read(code);
        }
        let locale = sys_locale::get_locale()?;
        candidates(&locale).iter().find_map(|name| read(name))
    }

    #[test]
    fn locale_fallbacks() {
        assert_eq!(candidates("en-AU"), ["en_AU", "en", "en_GB", "en_US"]);
        assert_eq!(candidates("fr-CA"), ["fr_CA", "fr"]);
        assert!(candidates("../en").is_empty());
    }

    #[test]
    fn installed_dictionary() {
        if !std::path::Path::new("/usr/share/hunspell/en_AU.dic").exists() {
            return;
        }
        let dict = load_dictionary(Some("en_AU")).unwrap();
        assert!(dict.check("receive"));
        assert!(!dict.check("recieve"));
        let mut results = Vec::new();
        dict.suggest("recieve", &mut results);
        assert!(results.iter().any(|s| s == "receive"));
    }
}

#[cfg(not(feature = "desktop"))]
mod backend {
    fn corrections(word: &str) -> &'static [&'static str] {
        match word.to_ascii_lowercase().as_str() {
            "teh" => &["the", "ten", "tea"],
            "recieve" => &["receive"],
            "seperate" => &["separate"],
            "mispell" => &["misspell"],
            "definately" => &["definitely", "defiantly"],
            _ => &[],
        }
    }

    pub(super) fn incorrect(word: &str) -> bool {
        !corrections(word).is_empty()
    }

    pub fn suggestions(word: &str) -> Vec<String> {
        corrections(word)
            .iter()
            .map(|&s| {
                let mut text = s.to_owned();
                if word.chars().all(|c| c.is_ascii_uppercase()) {
                    text.make_ascii_uppercase();
                } else if word.starts_with(char::is_uppercase) {
                    text[..1].make_ascii_uppercase();
                }
                text
            })
            .collect()
    }

    #[test]
    fn sample_suggestions() {
        for (word, expected) in [
            ("Teh", "The"),
            ("RECIEVE", "RECEIVE"),
            ("seperate", "separate"),
            ("mispell", "misspell"),
            ("definately", "definitely"),
        ] {
            assert_eq!(suggestions(word)[0], expected);
        }
        assert!(!incorrect("receive"));
    }
}

#[cfg(feature = "desktop")]
pub(crate) use backend::{languages, load_dictionary};

#[cfg(feature = "web")]
pub(crate) fn languages() -> Vec<(String, String)> {
    vec![(String::new(), "System Default - English".into())]
}

// Keep source byte ranges intact. Skip inline code, link destinations and URLs.
pub(super) struct Misspelling {
    pub bytes: Range<usize>,
    pub utf16: usize,
}

pub(super) fn errors(line: &str, checker: &Checker) -> Vec<Misspelling> {
    let mut errors = Vec::new();
    let mut skip_until = 0;
    let (mut last, mut utf16) = (0, 0);
    for (i, word) in line.split_word_bound_indices() {
        if i < skip_until {
            continue;
        }
        let rest = &line[i..];
        if rest.starts_with('`') {
            let ticks = rest.bytes().take_while(|&c| c == b'`').count();
            if let Some(end) = rest[ticks..].find(&rest[..ticks]) {
                skip_until = i + ticks * 2 + end;
            }
        } else if rest.starts_with("](") {
            if let Some(end) = rest.find(')') {
                skip_until = i + end + 1;
            }
        } else if rest.starts_with("https://") || rest.starts_with("http://") {
            skip_until = i + rest.find(char::is_whitespace).unwrap_or(rest.len());
        } else if word.starts_with(char::is_alphabetic) && checker.incorrect(word) {
            utf16 += line[last..i].encode_utf16().count();
            last = i;
            errors.push(Misspelling {
                bytes: i..i + word.len(),
                utf16,
            });
        }
    }
    errors
}

#[cfg(all(test, feature = "web"))]
#[test]
fn preserves_offsets_and_skips_markdown_syntax() {
    let line = "🌊 teh, `teh` [recieve](teh) https://teh.example mispell!";
    let checker = Checker::default();
    let found = errors(line, &checker);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].utf16, 3);
    for (error, expected) in found.iter().zip(["teh", "recieve", "mispell"]) {
        assert_eq!(&line[error.bytes.clone()], expected);
        assert_eq!(
            error.utf16,
            line[..error.bytes.start].encode_utf16().count()
        );
    }
    let doc = super::Buffer::new("```rs\nteh\n```\nteh".into());
    assert!(doc.errors(1, &checker).is_empty());
    assert_eq!(doc.errors(3, &checker).len(), 1);
}

#[test]
fn rechecks_cached_lines_after_settings_change() {
    let mut checker = Checker::default();
    #[cfg(feature = "desktop")]
    {
        checker.dictionary =
            Some(spellbook::Dictionary::new("SET UTF-8\n", "1\nreceive\n").unwrap());
    }
    let mut doc = super::Buffer::new("TEH recieve mispell".into());
    assert_eq!(doc.errors(0, &checker).len(), 3);
    let mut settings = SpellingSettings {
        skip_uppercase: true,
        ignored_words: "other".into(),
        ..Default::default()
    };
    settings.ignore_word("Recieve");
    checker.configure(&settings);
    doc.clear_spelling();
    let errors = doc.errors(0, &checker);
    assert_eq!(errors.len(), 1);
    assert_eq!(&doc.text[errors[0].bytes.clone()], "mispell");
    checker.configure(&SpellingSettings::default());
    doc.clear_spelling();
    assert_eq!(doc.errors(0, &checker).len(), 3);
}
