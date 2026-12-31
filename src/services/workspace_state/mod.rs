pub mod buffer;

use dioxus::prelude::*;

use crate::services::library_data::{Library, LibraryData};
use crate::services::spellchecker::Checker;
use crate::services::workspace_state::buffer::Buffer;

pub fn use_workspace() -> Workspace {
    let workspace = use_context_provider(Workspace::new);

    use_spelling_settings(workspace);

    #[cfg(feature = "desktop")]
    {
        use crate::views::main_view::recent_folders;

        recent_folders::use_startup(workspace);
    }

    #[cfg(feature = "web")]
    use_effect(move || workspace.report(workspace.open(Library::open())));

    return workspace;
}

#[derive(Clone, Copy)]
pub struct Workspace {
    pub show_folder_picker: Signal<bool>,
    pub checker: Signal<Checker>,
    pub library: Signal<Option<Library>>,
    pub active: Signal<Option<String>>,
    pub tabs: Signal<Vec<Tab>>,
    next_id: Signal<usize>,
    pub closing: Signal<Option<usize>>,
    pub error: Signal<Option<String>>,
}

pub struct Tab {
    pub id: usize,
    pub path: String,
    pub buffer: Buffer,
    original: String,
    pub dirty: bool,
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

    pub fn edit(&mut self, text: String) {
        self.dirty = if self.original.contains('\r') {
            text != normalize(&self.original)
        } else {
            text != self.original
        };

        self.buffer = Buffer::new(text);
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            show_folder_picker: Signal::new(false),
            checker: Signal::new(Checker::default()),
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

    pub fn save(mut self, id: usize) -> Result<(), String> {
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

        return Ok(());
    }

    pub fn request_close(mut self, id: usize) {
        if self.tabs.peek().iter().any(|t| t.id == id && t.dirty) {
            self.closing.set(Some(id));
        } else {
            self.close(id);
        }
    }

    pub fn save_and_close(self, id: usize) -> Result<(), String> {
        self.save(id)?;
        self.close(id);

        return Ok(());
    }

    pub fn close(mut self, id: usize) {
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

    pub fn select(mut self, path: String) -> Result<(), String> {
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

        return Ok(());
    }

    pub fn create(mut self, path: &str, folder: bool) -> Result<(), String> {
        self.library
            .write()
            .as_mut()
            .ok_or("No library")?
            .create(path, folder)?;

        if !folder {
            self.select(path.into())?;
        }

        return Ok(());
    }

    pub fn rename(mut self, path: &str, destination: &str, folder: bool) -> Result<(), String> {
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

        return Ok(());
    }

    pub fn delete(mut self, path: &str, folder: bool) -> Result<(), String> {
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

        return Ok(());
    }

    pub fn refresh(mut self) -> Result<(), String> {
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

        return Ok(());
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

        return Ok(());
    }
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
                {
                    use crate::services::spellchecker;

                    if loaded.as_ref() != Some(&current.language) {
                        let language = current.language.clone();

                        let dict = tokio::task::spawn_blocking(move || {
                            spellchecker::load_dictionary(language.as_deref())
                        })
                        .await;

                        let dictionary = dict.unwrap_or_default();

                        if dictionary.is_none() && current.language.is_some() {
                            toast.error(
                                "Unable to load the selected spelling dictionary".to_string(),
                            );
                        }

                        workspace.checker.write().dictionary = dictionary;
                        loaded = Some(current.language.clone());
                    }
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

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
