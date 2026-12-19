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

    // Check the index first, then update it only after the disk operation succeeds.
    fn change_entry(
        &mut self,
        path: &str,
        folder: bool,
        destination: Option<&str>,
        apply: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        validate(path, folder)?;
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        let dir = parent
            .split_terminator('/')
            .try_fold(self, |dir, part| dir.folders.get_mut(part))
            .ok_or("Parent folder no longer exists")?;
        let new_name = if let Some(dest) = destination {
            validate(dest, folder)?;
            let (new_parent, new_name) = dest.rsplit_once('/').unwrap_or(("", dest));
            if new_parent != parent {
                return Err("Rename cannot move items between folders".into());
            }
            if name == new_name {
                return Ok(());
            }
            if dir.files.contains_key(new_name) || dir.folders.contains_key(new_name) {
                return Err(format!("{dest} already exists"));
            }
            Some(new_name)
        } else {
            None
        };

        fn update<V>(
            map: &mut BTreeMap<String, V>,
            name: &str,
            new_name: Option<&str>,
            apply: impl FnOnce() -> Result<(), String>,
        ) -> Result<(), String> {
            let entry = match map.entry(name.into()) {
                std::collections::btree_map::Entry::Occupied(entry) => entry,
                _ => return Err(format!("{name} no longer exists")),
            };
            apply()?;
            let value = entry.remove();
            if let Some(new_name) = new_name {
                map.insert(new_name.into(), value);
            }
            Ok(())
        }
        if folder {
            update(&mut dir.folders, name, new_name, apply)
        } else {
            update(&mut dir.files, name, new_name, apply)
        }
    }
}

pub trait LibraryData {
    type Content;
    fn tree(&self) -> &Directory<Self::Content>;
    fn refresh(&mut self) -> Result<(), String>;
    fn read(&self, path: &str) -> Result<String, String>;
    fn save(&mut self, path: &str, original: &str, text: &str) -> Result<(), String>;
    fn create(&mut self, path: &str, folder: bool) -> Result<(), String>;
    fn rename(&mut self, path: &str, destination: &str, folder: bool) -> Result<(), String>;
    fn delete(&mut self, path: &str, folder: bool) -> Result<(), String>;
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
