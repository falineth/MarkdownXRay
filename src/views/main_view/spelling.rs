use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

#[cfg(feature = "desktop")]
mod backend {
    use std::fs;
    use std::sync::LazyLock;

    use spellbook::Dictionary;

    static DICTIONARY: LazyLock<Option<Dictionary>> = LazyLock::new(|| load_dictionary(None));

    fn candidates(locale: &str) -> Vec<String> {
        let mut name = locale.replace('-', "_");
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Vec::new();
        }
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

    fn load_dictionary(language: Option<&str>) -> Option<Dictionary> {
        let locale = language
            .map(str::to_owned)
            .or_else(sys_locale::get_locale)?;
        candidates(&locale).into_iter().find_map(|name| {
            let base = format!("/usr/share/hunspell/{name}");
            let aff = fs::read_to_string(format!("{base}.aff")).ok()?;
            let dic = fs::read_to_string(format!("{base}.dic")).ok()?;
            Dictionary::new(&aff, &dic).ok()
        })
    }

    pub(super) fn incorrect(word: &str) -> bool {
        DICTIONARY.as_ref().is_some_and(|dict| !dict.check(word))
    }

    pub fn suggestions(word: &str) -> Vec<String> {
        let mut results = Vec::new();
        if let Some(dict) = DICTIONARY.as_ref() {
            dict.suggest(word, &mut results);
            results.truncate(6);
        }
        results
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
        let dict = load_dictionary(Some("en-AU")).unwrap();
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

pub(super) use backend::suggestions;

// Keep source byte ranges intact. Skip inline code, link destinations and URLs.
pub(super) struct Misspelling {
    pub bytes: Range<usize>,
    pub utf16: usize,
}

pub(super) fn errors(line: &str) -> Vec<Misspelling> {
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
        } else if word.starts_with(char::is_alphabetic) && backend::incorrect(word) {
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
    let found = errors(line);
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
    assert!(doc.errors(1).is_empty());
    assert_eq!(doc.errors(3).len(), 1);
}
