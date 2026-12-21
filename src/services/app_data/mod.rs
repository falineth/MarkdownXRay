#[cfg(feature = "desktop")]
mod desktop;
#[cfg(feature = "desktop")]
pub use desktop::*;
#[cfg(feature = "web")]
mod web;
#[cfg(feature = "web")]
pub use web::*;

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "web", derive(serde::Serialize, serde::Deserialize))]
pub struct SpellingSettings {
    pub language: Option<String>,
    pub skip_uppercase: bool,
    pub ignored_words: String,
}

impl SpellingSettings {
    pub fn ignore_word(&mut self, word: &str) {
        let key = word.to_lowercase();
        if self
            .ignored_words
            .split_whitespace()
            .any(|entry| entry.to_lowercase() == key)
        {
            return;
        }
        if !self.ignored_words.is_empty() && !self.ignored_words.ends_with('\n') {
            self.ignored_words.push('\n');
        }
        self.ignored_words.push_str(word);
    }
}

#[test]
fn appends_ignored_words_once_preserving_spelling_and_line_breaks() {
    let mut settings = SpellingSettings::default();
    settings.ignore_word("Dioxus");
    settings.ignore_word("O'Brien");
    settings.ignored_words.push('\n');
    settings.ignore_word("Éclair");
    settings.ignore_word("éCLAIR");
    assert_eq!(settings.ignored_words, "Dioxus\nO'Brien\nÉclair");
}
