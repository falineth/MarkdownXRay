use std::collections::BTreeMap;

#[cfg(feature = "desktop")]
mod impl_desktop;
#[cfg(feature = "desktop")]
pub use impl_desktop::Library;
#[cfg(feature = "web")]
mod impl_web;
#[cfg(feature = "web")]
pub use impl_web::Library;

// Desktop indexes names only. Web persists the same tree with text at the leaves.
#[derive(Default)]
#[cfg_attr(feature = "web", derive(serde::Serialize, serde::Deserialize))]
pub struct Directory<T> {
    pub folders: BTreeMap<String, Directory<T>>,
    pub files: BTreeMap<String, T>,
}

impl<T> Directory<T> {
    pub fn document(&self, path: &str) -> Option<&T> {
        let mut parts = path.split('/');
        let name = parts.next_back()?;
        parts
            .try_fold(self, |dir, part| dir.folders.get(part))?
            .files
            .get(name)
    }
}

pub trait LibraryData {
    type Content;
    fn tree(&self) -> &Directory<Self::Content>;
    fn refresh(&mut self) -> Result<(), String>;
    fn read(&self, path: &str) -> Result<String, String>;
    fn save(&mut self, path: &str, original: &str, text: &str) -> Result<(), String>;
    fn create(&mut self, path: &str, folder: bool) -> Result<(), String>;
}

fn markdown(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && (ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
    })
}

// Paths are relative to the library and use '/' on both platforms.
fn validate(path: &str, folder: bool) -> Result<(), String> {
    if path
        .split('/')
        .any(|part| matches!(part, "" | "." | "..") || part.contains(['\\', ':', '\0']))
    {
        return Err("Enter a relative path such as Notes/Ideas.md".into());
    }
    if !folder && !markdown(path.rsplit('/').next().unwrap()) {
        return Err("Use a .md or .markdown filename".into());
    }
    Ok(())
}

const CHANGED: &str = "This document changed outside the editor. Copy your edits before reloading.";

#[test]
fn paths_stay_relative() {
    for path in [
        "",
        "/file.md",
        "a//b.md",
        "../a.md",
        "a/../b.md",
        "C:/file.md",
        "a\\b.md",
        "x.txt",
    ] {
        assert!(validate(path, false).is_err());
    }
    assert!(validate("研究/Notes/Tide.MD", false).is_ok());
}
