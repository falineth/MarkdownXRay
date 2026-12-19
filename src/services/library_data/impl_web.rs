use super::{validate, Directory, LibraryData, CHANGED};

const KEY: &str = "markdown-x-ray.library.v1";

pub struct Library {
    storage: web_sys::Storage,
    tree: Directory<String>,
}

impl Directory<String> {
    fn insert(&mut self, path: &str, folder: bool) -> Result<(), String> {
        validate(path, folder)?;
        // Each folder adds two JSON objects. Stay within serde_json's
        // recursion limit so a saved library can always be reopened.
        if path.split('/').count() > 62 {
            return Err("This path is too deep for browser storage".into());
        }
        let mut dir = self;
        let mut parts = path.split('/');
        let name = parts.next_back().unwrap();
        for part in parts {
            if dir.files.contains_key(part) {
                return Err(format!("{part} is a document"));
            }
            dir = dir.folders.entry(part.into()).or_default();
        }
        if dir.files.contains_key(name) || dir.folders.contains_key(name) {
            return Err(format!("{path} already exists"));
        }
        if folder {
            dir.folders.insert(name.into(), Self::default());
        } else {
            dir.files.insert(name.into(), String::new());
        }
        Ok(())
    }
}

impl Library {
    pub fn open() -> Result<Self, String> {
        let storage = web_sys::window()
            .ok_or("Browser window unavailable")?
            .local_storage()
            .map_err(|e| format!("{e:?}"))?
            .ok_or("Local storage unavailable")?;
        let mut library = Self {
            storage,
            tree: Directory::default(),
        };
        library.refresh()?;
        Ok(library)
    }

    pub fn label(&self) -> String {
        "This browser".into()
    }

    fn load(&self) -> Result<Directory<String>, String> {
        match self.storage.get_item(KEY).map_err(|e| format!("{e:?}"))? {
            Some(json) => serde_json::from_str(&json).map_err(|e| e.to_string()),
            None => Ok(Directory::default()),
        }
    }

    fn commit(&mut self, tree: Directory<String>) -> Result<(), String> {
        let json = serde_json::to_string(&tree).map_err(|e| e.to_string())?;
        self.storage
            .set_item(KEY, &json)
            .map_err(|e| format!("Unable to save to browser storage: {e:?}"))?;
        self.tree = tree;
        Ok(())
    }
}

impl LibraryData for Library {
    type Content = String;

    fn tree(&self) -> &Directory<String> {
        &self.tree
    }

    fn refresh(&mut self) -> Result<(), String> {
        self.tree = self.load()?;
        Ok(())
    }

    fn read(&self, path: &str) -> Result<String, String> {
        self.tree
            .document(path)
            .cloned()
            .ok_or_else(|| format!("Missing document: {path}"))
    }

    fn save(&mut self, path: &str, original: &str, text: &str) -> Result<(), String> {
        let mut tree = self.load()?;
        let mut parts = path.split('/');
        let name = parts.next_back().unwrap();
        let doc = parts
            .try_fold(&mut tree, |dir, part| dir.folders.get_mut(part))
            .and_then(|dir| dir.files.get_mut(name))
            .ok_or(CHANGED)?;
        if doc != original {
            return Err(CHANGED.into());
        }
        *doc = text.into();
        self.commit(tree)
    }

    fn create(&mut self, path: &str, folder: bool) -> Result<(), String> {
        let mut tree = self.load()?;
        tree.insert(path, folder)?;
        self.commit(tree)
    }

    fn rename(&mut self, path: &str, destination: &str, folder: bool) -> Result<(), String> {
        let mut tree = self.load()?;
        tree.change_entry(path, folder, Some(destination), || Ok(()))?;
        self.commit(tree)
    }

    fn delete(&mut self, path: &str, folder: bool) -> Result<(), String> {
        let mut tree = self.load()?;
        tree.change_entry(path, folder, None, || Ok(()))?;
        self.commit(tree)
    }
}

#[test]
fn virtual_folders_round_trip() {
    let mut tree = Directory::default();
    tree.insert("Drafts/Sea/Empty", true).unwrap();
    tree.insert("Drafts/Sea/Tide.md", false).unwrap();
    tree.insert("Tide.md", false).unwrap();
    tree.files.insert("Tide.md".into(), "🌊".into());
    assert!(tree.insert("Tide.md", true).is_err());
    assert!(tree.insert("Tide.md/test.md", false).is_err());
    let json = serde_json::to_string(&tree).unwrap();
    let restored: Directory<String> = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.document("Tide.md").unwrap(), "🌊");
    assert_eq!(restored.document("Drafts/Sea/Tide.md").unwrap(), "");
    assert!(restored.folders["Drafts"].folders["Sea"]
        .folders
        .contains_key("Empty"));
}

#[test]
fn editing_virtual_entries_preserves_contents_and_rejects_collisions() {
    let mut tree = Directory::default();
    tree.insert("Drafts/Tide.md", false).unwrap();
    tree.insert("Drafts/Empty", true).unwrap();
    tree.folders
        .get_mut("Drafts")
        .unwrap()
        .files
        .insert("Tide.md".into(), "🌊".into());
    assert!(tree
        .change_entry("Drafts/Empty", true, Some("Drafts/Tide.md"), || Ok(()))
        .is_err());
    tree.change_entry("Drafts", true, Some("Sea"), || Ok(()))
        .unwrap();
    tree.change_entry("Sea/Tide.md", false, Some("Sea/Wave.md"), || Ok(()))
        .unwrap();
    assert_eq!(tree.document("Sea/Wave.md").unwrap(), "🌊");
    assert!(tree.folders["Sea"].folders.contains_key("Empty"));
    tree.change_entry("Sea/Wave.md", false, None, || Ok(()))
        .unwrap();
    assert!(tree.document("Sea/Wave.md").is_none());
    tree.change_entry("Sea", true, None, || Ok(())).unwrap();
    assert!(tree.folders.is_empty());
}
