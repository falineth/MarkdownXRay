mod buffer;
mod folder_tree;
mod markdown;
pub(super) mod spelling;
#[cfg(feature = "desktop")]
pub(super) mod startup;
mod text_editor;

use dioxus::prelude::*;

use self::buffer::Buffer;
use self::folder_tree::FolderTree;
use self::text_editor::EditorTabs;
use crate::services::library_data::{Library, LibraryData};

const HEADER: &str = "flex h-[46px] items-center gap-2 border-b border-(--rule) px-4.5 text-[13px]";
const ACTION_BUTTON: &str =
    "cursor-pointer rounded-[5px] border border-(--rule) px-2 py-[5px] text-(--accent)";

// Owned by the shared layout so visiting Settings keeps the session intact.
#[derive(Clone, Copy)]
pub struct Workspace {
    pub show_folder_picker: Signal<bool>,
    checker: Signal<spelling::Checker>,
    library: Signal<Option<Library>>,
    active: Signal<Option<String>>,
    tabs: Signal<Vec<Tab>>,
    next_id: Signal<usize>,
    closing: Signal<Option<usize>>,
    error: Signal<Option<String>>,
}

pub(super) fn use_workspace() -> Workspace {
    let workspace = use_context_provider(Workspace::new);
    use_spelling_settings(workspace);
    #[cfg(feature = "desktop")]
    startup::use_startup(workspace);
    #[cfg(feature = "web")]
    use_effect(move || workspace.report(workspace.open(Library::open())));
    workspace
}

fn use_spelling_settings(mut workspace: Workspace) {
    use futures_util::StreamExt;

    use crate::services::app_data::{SettingsStore, SpellingSettings};

    let mut settings = use_context_provider(|| Signal::new(None::<SpellingSettings>));
    let mut toast = tabi_ui::use_toast();
    // Keep the connection and ordered writes alive when the dialog closes.
    use_coroutine(
        move |mut changes: UnboundedReceiver<SpellingSettings>| async move {
            let (mut store, mut current) = match SettingsStore::open().await {
                Ok((store, saved)) => (Some(store), saved),
                Err(error) => {
                    toast.error(format!("Unable to load spelling settings: {error}"));
                    (None, SpellingSettings::default())
                }
            };
            settings.set(Some(current.clone()));
            #[cfg(feature = "desktop")]
            let mut loaded = None;
            loop {
                #[cfg(feature = "desktop")]
                if loaded.as_ref() != Some(&current.language) {
                    let language = current.language.clone();
                    let dict = tokio::task::spawn_blocking(move || {
                        spelling::load_dictionary(language.as_deref())
                    })
                    .await;
                    let dictionary = dict.unwrap_or_default();
                    if dictionary.is_none() && current.language.is_some() {
                        toast.error("Unable to load the selected spelling dictionary".to_string());
                    }
                    workspace.checker.write().dictionary = dictionary;
                    loaded = Some(current.language.clone());
                }
                workspace.checker.write().configure(&current);
                for tab in workspace.tabs.write().iter_mut() {
                    tab.buffer.clear_spelling();
                }

                let Some(next) = changes.next().await else {
                    break;
                };
                current = next;
                while let Ok(latest) = changes.try_recv() {
                    current = latest;
                }
                if let Some(store) = &mut store {
                    if let Err(error) = store.save(&current).await {
                        toast.error(format!("Unable to save spelling settings: {error}"));
                    }
                }
            }
        },
    );
}

#[component]
pub(super) fn WorkspaceTitle() -> Element {
    let workspace = use_context::<Workspace>();
    let active = workspace.active.read();
    let title = match active.as_deref() {
        Some(path) => format!("{} - Markdown X-Ray", path.rsplit('/').next().unwrap()),
        None => "Markdown X-Ray".to_owned(),
    };
    rsx! {
        document::Title { "{title}" }
    }
}

impl Workspace {
    fn new() -> Self {
        Self {
            show_folder_picker: Signal::new(false),
            checker: Signal::new(spelling::Checker::default()),
            library: Signal::new(None),
            active: Signal::new(None),
            tabs: Signal::new(Vec::new()),
            next_id: Signal::new(0),
            closing: Signal::new(None),
            error: Signal::new(None),
        }
    }

    pub fn report(mut self, result: Result<(), String>) {
        self.error.set(result.err());
    }

    fn new_tab(mut self, path: String, original: String) -> Tab {
        *self.next_id.write() += 1;
        Tab {
            id: *self.next_id.peek(),
            path,
            buffer: Buffer::new(normalize(&original)),
            original,
            dirty: false,
        }
    }

    fn save(mut self, id: usize) -> Result<(), String> {
        let mut tabs = self.tabs.write();
        let tab = tabs.iter_mut().find(|t| t.id == id).ok_or("Tab closed")?;
        if !tab.dirty {
            return Ok(());
        }
        let text = if tab.original.contains("\r\n") {
            tab.buffer.text.replace('\n', "\r\n")
        } else {
            tab.buffer.text.clone()
        };
        self.library
            .write()
            .as_mut()
            .ok_or("No library")?
            .save(&tab.path, &tab.original, &text)?;
        tab.original = text;
        tab.dirty = false;
        Ok(())
    }

    fn request_close(mut self, id: usize) {
        if self.tabs.peek().iter().any(|t| t.id == id && t.dirty) {
            self.closing.set(Some(id));
        } else {
            self.close(id);
        }
    }

    fn save_and_close(self, id: usize) -> Result<(), String> {
        self.save(id)?;
        self.close(id);
        Ok(())
    }

    fn close(mut self, id: usize) {
        let mut tabs = self.tabs.write();
        let Some(index) = tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let removed = tabs.remove(index);
        if self.active.peek().as_ref() == Some(&removed.path) {
            let next = tabs.get(index).or_else(|| tabs.last());
            self.active.set(next.map(|t| t.path.clone()));
        }
    }

    fn select(mut self, path: String) -> Result<(), String> {
        if !self.tabs.peek().iter().any(|t| t.path == path) {
            let text = self
                .library
                .peek()
                .as_ref()
                .ok_or("No library")?
                .read(&path)?;
            let tab = self.new_tab(path.clone(), text);
            self.tabs.write().push(tab);
        }
        self.active.set(Some(path));
        Ok(())
    }

    fn create(mut self, path: &str, folder: bool) -> Result<(), String> {
        self.library
            .write()
            .as_mut()
            .ok_or("No library")?
            .create(path, folder)?;
        if !folder {
            self.select(path.into())?;
        }
        Ok(())
    }

    fn rename(mut self, path: &str, destination: &str, folder: bool) -> Result<(), String> {
        if path == destination {
            return Ok(());
        }
        let mut tabs = self.tabs.write();
        if tabs.iter().any(|tab| tab.under(destination, folder)) {
            return Err("Close the tab at the destination first.".into());
        }
        self.library
            .write()
            .as_mut()
            .ok_or("No library")?
            .rename(path, destination, folder)?;
        for tab in tabs.iter_mut().filter(|tab| tab.under(path, folder)) {
            let active = self.active.peek().as_ref() == Some(&tab.path);
            tab.path.replace_range(..path.len(), destination);
            if active {
                self.active.set(Some(tab.path.clone()));
            }
        }
        Ok(())
    }

    fn delete(mut self, path: &str, folder: bool) -> Result<(), String> {
        let mut affected = Vec::new();
        for tab in self
            .tabs
            .peek()
            .iter()
            .filter(|tab| tab.under(path, folder))
        {
            if tab.dirty {
                return Err(format!(
                    "Save or discard changes to “{}” before deleting.",
                    tab.path
                ));
            }
            affected.push(tab.id);
        }
        self.library
            .write()
            .as_mut()
            .ok_or("No library")?
            .delete(path, folder)?;
        for id in affected {
            self.close(id);
        }
        Ok(())
    }

    fn refresh(mut self) -> Result<(), String> {
        self.library
            .write()
            .as_mut()
            .ok_or("No library")?
            .refresh()?;
        let library = self.library.peek();
        let library = library.as_ref().ok_or("No library")?;
        let mut missing = Vec::new();
        let mut tabs = self.tabs;
        for tab in tabs.write().iter_mut().filter(|tab| !tab.dirty) {
            if library.tree().document(&tab.path).is_none() {
                missing.push(tab.id);
            } else {
                let text = library.read(&tab.path)?;
                if text != tab.original {
                    // Remount only changed textareas to reload their initial value.
                    *tab = self.new_tab(tab.path.clone(), text);
                }
            }
        }
        for id in missing {
            self.close(id);
        }
        Ok(())
    }

    pub fn open(mut self, library: Result<Library, String>) -> Result<(), String> {
        let library = library?;
        if self.tabs.peek().iter().any(|t| t.dirty) {
            return Err("Save or close unsaved tabs before opening another folder.".into());
        }
        self.library.set(Some(library));
        self.tabs.write().clear();
        self.active.set(None);
        self.closing.set(None);
        Ok(())
    }
}

struct Tab {
    id: usize,
    path: String,
    buffer: Buffer,
    original: String,
    dirty: bool,
}

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

impl Tab {
    fn under(&self, path: &str, folder: bool) -> bool {
        if folder {
            self.path
                .strip_prefix(path)
                .is_some_and(|rest| rest.starts_with('/'))
        } else {
            self.path == path
        }
    }

    fn edit(&mut self, text: String) {
        self.dirty = if self.original.contains('\r') {
            text != normalize(&self.original)
        } else {
            text != self.original
        };
        self.buffer = Buffer::new(text);
    }
}

#[component]
pub fn MainView() -> Element {
    let workspace = use_context::<Workspace>();
    #[cfg(feature = "desktop")]
    if workspace.library.read().is_none() {
        return rsx! { startup::RecentFolders {} };
    }
    rsx! {
        main { class: "workspace grid min-w-0 flex-1 grid-rows-[100%] bg-view-backgroundnormal text-(--ink) compact:[--tree-default:34%]",
            FolderTree {}
            if workspace.active.read().is_some() {
                EditorTabs {}
            } else {
                p { class: "m-auto p-6 text-(--muted)",
                    if workspace.library.read().is_some() {
                        "Select a Markdown document or create one in Files."
                    } else {
                        "Open a folder to start editing."
                    }
                }
            }
        }
    }
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn renaming_keeps_drafts_and_deleting_closes_only_affected_tabs() {
        let dir = tempfile::tempdir().unwrap();
        VirtualDom::new(MainView).in_scope(ScopeId::ROOT, || {
            let mut workspace = Workspace::new();
            workspace.open(Library::open(dir.path().into())).unwrap();
            workspace.create("Notes2/Other.md", false).unwrap();
            workspace.create("Notes/A.md", false).unwrap();
            workspace.create("Notes/Sub/B.md", false).unwrap();
            let id = workspace.tabs.read()[2].id;
            workspace.tabs.write()[2].edit("Draft".into());
            assert!(workspace.delete("Notes", true).is_err());
            assert!(workspace.delete("Notes/Sub/B.md", false).is_err());
            assert!(dir.path().join("Notes/A.md").exists());
            assert_eq!(workspace.tabs.read().len(), 3);
            workspace.rename("Notes", "Work", true).unwrap();
            workspace
                .rename("Work/Sub/B.md", "Work/Sub/C.md", false)
                .unwrap();
            assert_eq!((workspace.active)().unwrap(), "Work/Sub/C.md");
            assert_eq!(workspace.tabs.read()[1].path, "Work/A.md");
            workspace.save(id).unwrap();
            assert_eq!(
                fs::read_to_string(dir.path().join("Work/Sub/C.md")).unwrap(),
                "Draft"
            );
            workspace.delete("Work", true).unwrap();
            assert!(!dir.path().join("Work").exists());
            assert_eq!(workspace.tabs.read().len(), 1);
            assert_eq!((workspace.active)().unwrap(), "Notes2/Other.md");
            workspace.delete("Notes2/Other.md", false).unwrap();
            assert!((workspace.active)().is_none());
        });
    }

    #[test]
    fn switching_and_creating_preserve_independent_drafts() {
        let dir = tempfile::tempdir().unwrap();
        let mut dom = VirtualDom::new(MainView);
        let mut workspace = dom.in_scope(ScopeId::ROOT, || {
            let mut workspace = Workspace::new();
            provide_context(workspace);
            workspace.open(Library::open(dir.path().into())).unwrap();
            workspace.create("Notes.md", false).unwrap();
            workspace.tabs.write()[0].edit("First".into());
            workspace.create("Drafts", true).unwrap();
            workspace.create("Drafts/Notes.md", false).unwrap();
            workspace
        });
        dom.rebuild_to_vec();
        dom.in_runtime(|| {
            workspace.tabs.write()[1].edit("Second".into());
            workspace.select("Notes.md".into()).unwrap();
            workspace.refresh().unwrap();
            assert!(workspace.open(Library::open(dir.path().into())).is_err());
            let tabs = workspace.tabs.read();
            assert_eq!(tabs.len(), 2);
            assert_eq!(tabs[0].buffer.text, "First");
            assert_eq!(tabs[1].buffer.text, "Second");
            assert!(tabs.iter().all(|t| t.dirty));
            for tab in tabs.iter() {
                assert_eq!(fs::read_to_string(dir.path().join(&tab.path)).unwrap(), "");
            }
            workspace.request_close(tabs[1].id);
            assert_eq!((workspace.closing)(), Some(tabs[1].id));
        });
        dom.render_immediate_to_vec();
        dom.in_runtime(|| {
            workspace.closing.set(None);
            assert_eq!(workspace.tabs.read().len(), 2);
            let id = workspace.tabs.read()[1].id;
            workspace.request_close(id);
            workspace.save_and_close(id).unwrap();
            assert_eq!(
                fs::read_to_string(dir.path().join("Drafts/Notes.md")).unwrap(),
                "Second"
            );
            assert_eq!((workspace.active)().unwrap(), "Notes.md");
            let id = workspace.tabs.read()[0].id;
            workspace.request_close(id);
            workspace.close(id);
            assert_eq!(fs::read_to_string(dir.path().join("Notes.md")).unwrap(), "");
            assert!((workspace.active)().is_none());
        });
        dom.render_immediate_to_vec();
    }

    #[test]
    fn refresh_and_save_conflicts_preserve_unsaved_text() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Notes.md");
        fs::write(&file, "Original\r\n").unwrap();
        VirtualDom::new(MainView).in_scope(ScopeId::ROOT, || {
            let mut workspace = Workspace::new();
            workspace.open(Library::open(dir.path().into())).unwrap();
            workspace.select("Notes.md".into()).unwrap();
            workspace.tabs.write()[0].edit("Draft".into());
            workspace.tabs.write()[0].edit("Original\n".into());
            assert!(!workspace.tabs.read()[0].dirty);
            fs::write(&file, "Updated").unwrap();
            workspace.refresh().unwrap();
            assert_eq!(workspace.tabs.read()[0].buffer.text, "Updated");
            let id = workspace.tabs.read()[0].id;
            workspace.tabs.write()[0].edit("Draft".into());
            fs::write(&file, "Conflict").unwrap();
            workspace.refresh().unwrap();
            workspace.request_close(id);
            assert!(workspace.save_and_close(id).is_err());
            assert_eq!(workspace.tabs.read()[0].buffer.text, "Draft");
            assert!(workspace.tabs.read()[0].dirty);
            assert_eq!(fs::read_to_string(&file).unwrap(), "Conflict");
            workspace.close(id);
            workspace.select("Notes.md".into()).unwrap();
            let clean_id = workspace.tabs.read()[0].id;
            workspace.request_close(clean_id);
            assert!(workspace.tabs.read().is_empty());
            workspace.select("Notes.md".into()).unwrap();
            fs::remove_file(file).unwrap();
            workspace.refresh().unwrap();
            assert!((workspace.active)().is_none());
        });
    }
}
