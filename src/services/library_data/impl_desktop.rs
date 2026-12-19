use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::{markdown, validate, Directory, LibraryData, CHANGED};

pub struct Library {
    root: PathBuf,
    tree: Directory<()>,
}

fn scan(root: &Path) -> io::Result<Directory<()>> {
    let mut tree = Directory::default();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if validate(&name, true).is_err() {
            continue;
        }
        if kind.is_dir() {
            tree.folders.insert(name, scan(&entry.path())?);
        } else if kind.is_file() && markdown(&name) {
            tree.files.insert(name, ());
        }
    }
    Ok(tree)
}

impl Library {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let tree = scan(&root).map_err(|e| e.to_string())?;
        Ok(Self { root, tree })
    }

    pub fn label(&self) -> String {
        self.root.display().to_string()
    }

    // Recheck components even on cache hits. An external edit may have
    // replaced a folder with a link since the last scan.
    fn resolve(&self, path: &str, folder: bool) -> Result<PathBuf, String> {
        validate(path, folder)?;
        let mut target = self.root.clone();
        for part in path.split('/') {
            target.push(part);
            match target.symlink_metadata() {
                Ok(meta) if meta.is_symlink() => return Err("Cannot follow symbolic links".into()),
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.to_string()),
                _ => {}
            }
        }
        Ok(target)
    }
}

impl LibraryData for Library {
    type Content = ();

    fn tree(&self) -> &Directory<()> {
        &self.tree
    }

    fn refresh(&mut self) -> Result<(), String> {
        self.tree = scan(&self.root).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn read(&self, path: &str) -> Result<String, String> {
        fs::read_to_string(self.resolve(path, false)?).map_err(|e| e.to_string())
    }

    fn save(&mut self, path: &str, original: &str, text: &str) -> Result<(), String> {
        let target = self.resolve(path, false)?;
        let permissions = target.metadata().map_err(|e| e.to_string())?.permissions();
        if permissions.readonly() {
            return Err("Document is read-only".into());
        }
        let mut tmp =
            tempfile::NamedTempFile::new_in(target.parent().unwrap()).map_err(|e| e.to_string())?;
        tmp.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        tmp.as_file()
            .set_permissions(permissions)
            .map_err(|e| e.to_string())?;
        if self.read(path)? != original {
            return Err(CHANGED.into());
        }
        tmp.persist(target).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn create(&mut self, path: &str, folder: bool) -> Result<(), String> {
        let target = self.resolve(path, folder)?;
        fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
        if folder {
            fs::create_dir(target)
        } else {
            fs::File::create_new(target).map(drop)
        }
        .map_err(|e| e.to_string())?;
        self.refresh()
    }

    fn rename(&mut self, path: &str, destination: &str, folder: bool) -> Result<(), String> {
        let source = self.resolve(path, folder)?;
        let target = self.resolve(destination, folder)?;
        self.tree.change_entry(path, folder, Some(destination), || {
            let kind = source
                .symlink_metadata()
                .map_err(|e| e.to_string())?
                .file_type();
            if (folder && !kind.is_dir()) || (!folder && !kind.is_file()) {
                return Err("Item type changed. Refresh the library.".into());
            }
            if target.try_exists().map_err(|e| e.to_string())? {
                return Err(format!("{destination} already exists"));
            }
            fs::rename(source, target).map_err(|e| e.to_string())
        })
    }

    fn delete(&mut self, path: &str, folder: bool) -> Result<(), String> {
        let target = self.resolve(path, folder)?;
        self.tree.change_entry(path, folder, None, || {
            if folder {
                fs::remove_dir_all(target)
            } else {
                fs::remove_file(target)
            }
            .map_err(|e| e.to_string())
        })
    }
}

#[test]
fn disk_is_authoritative() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open(dir.path().into()).unwrap();
    library.create("Drafts/Empty", true).unwrap();
    let path = "Drafts/Sea/Tide.md";
    library.create(path, false).unwrap();
    library.save(path, "", "🌊").unwrap();
    assert!(library.create(path, false).is_err());
    assert_eq!(library.read(path).unwrap(), "🌊");
    fs::write(dir.path().join(path), "external").unwrap();
    assert!(library.save(path, "🌊", "edited").is_err());
    assert_eq!(library.read(path).unwrap(), "external");
    fs::rename(dir.path().join(path), dir.path().join("Other.MD")).unwrap();
    assert!(library.tree().folders["Drafts"].folders["Sea"]
        .files
        .contains_key("Tide.md"));
    library.refresh().unwrap();
    assert!(library.tree().folders["Drafts"].folders["Sea"]
        .files
        .is_empty());
    assert!(library.tree().folders["Drafts"]
        .folders
        .contains_key("Empty"));
    assert!(library.tree().files.contains_key("Other.MD"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn rename_checks_disk_even_when_the_index_is_stale() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open(dir.path().into()).unwrap();
    library.create("A.md", false).unwrap();
    fs::write(dir.path().join("B.md"), "external").unwrap();
    assert!(library.rename("A.md", "B.md", false).is_err());
    assert_eq!(library.read("B.md").unwrap(), "external");
    assert!(library.tree().document("A.md").is_some());
    assert!(library.rename("A.md", "../B.md", false).is_err());
    assert!(library.rename("A.md", "A.txt", false).is_err());
    assert!(library.delete("", true).is_err());
    library.delete("A.md", false).unwrap();
    assert!(!dir.path().join("A.md").exists());
    assert!(library.tree().document("A.md").is_none());
}
