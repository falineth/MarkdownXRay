mod buffer;
mod folder_tree;
mod markdown;
mod select_folder;
mod text_editor;

use dioxus::prelude::*;

use self::buffer::Buffer;
use self::folder_tree::FolderTree;
use self::text_editor::TextEditor;
use crate::services::library_data::{Library, LibraryData};

// Owned by the shared layout so visiting Settings keeps the session intact.
#[derive(Clone, Copy)]
struct Workspace {
    library: Signal<Option<Library>>,
    active: Signal<Option<String>>,
    revision: Signal<usize>,
    buffer: Signal<Buffer>,
    original: Signal<String>,
    dirty: Signal<bool>,
    error: Signal<Option<String>>,
}

pub(super) fn use_workspace() {
    let workspace = use_context_provider(Workspace::new);
    use_effect(move || {
        #[cfg(feature = "web")]
        let library = Library::open();
        #[cfg(feature = "desktop")]
        let library = Library::open("/home/ben/Documents/Notes/".into());
        workspace.report(workspace.open(library));
    });
}

impl Workspace {
    fn new() -> Self {
        Self {
            library: Signal::new(None),
            active: Signal::new(None),
            revision: Signal::new(0),
            buffer: Signal::new(Buffer::new(String::new())),
            original: Signal::new(String::new()),
            dirty: Signal::new(false),
            error: Signal::new(None),
        }
    }

    fn report(mut self, result: Result<(), String>) {
        self.error.set(result.err());
    }

    fn save(mut self) -> Result<(), String> {
        if !*self.dirty.peek() {
            return Ok(());
        }
        let path = (self.active)().ok_or("No document selected")?;
        let text = if self.original.peek().contains("\r\n") {
            self.buffer.peek().text.replace('\n', "\r\n")
        } else {
            self.buffer.peek().text.clone()
        };
        self.library.write().as_mut().ok_or("No library")?.save(
            &path,
            &self.original.peek(),
            &text,
        )?;
        self.original.set(text);
        self.dirty.set(false);
        Ok(())
    }

    fn show(mut self, path: Option<String>, text: String) {
        self.active.set(path);
        self.buffer
            .set(Buffer::new(text.replace("\r\n", "\n").replace('\r', "\n")));
        self.original.set(text);
        self.dirty.set(false);
        *self.revision.write() += 1;
    }

    fn select(self, path: String) -> Result<(), String> {
        self.save()?;
        let text = self
            .library
            .peek()
            .as_ref()
            .ok_or("No library")?
            .read(&path)?;
        self.show(Some(path), text);
        Ok(())
    }

    fn create(mut self, path: &str, folder: bool) -> Result<(), String> {
        if !folder {
            self.save()?;
        }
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

    fn refresh(mut self) -> Result<(), String> {
        self.library
            .write()
            .as_mut()
            .ok_or("No library")?
            .refresh()?;
        if !*self.dirty.peek() {
            if let Some(path) = (self.active)() {
                let exists = self
                    .library
                    .peek()
                    .as_ref()
                    .is_some_and(|library| library.tree().document(&path).is_some());
                if exists {
                    self.select(path)?;
                } else {
                    self.show(None, String::new());
                }
            }
        }
        Ok(())
    }

    fn open(mut self, library: Result<Library, String>) -> Result<(), String> {
        let library = library?;
        self.save()?;
        self.library.set(Some(library));
        self.show(None, String::new());
        Ok(())
    }
}

#[component]
pub fn MainView() -> Element {
    let workspace = use_context::<Workspace>();
    let revision = workspace.revision;
    rsx! {
        main { class: "workspace",
            FolderTree {}
            if let Some(path) = (workspace.active)() {
                // Remount the uncontrolled textarea even on a same-path reload.
                for id in [revision()] {
                    TextEditor { key: "{id}", path: path.clone() }
                }
            } else {
                p { class: "empty-workspace",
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

#[cfg(feature = "desktop")]
#[test]
fn switching_files_restores_the_edited_buffer() {
    let dir = tempfile::tempdir().unwrap();
    let mut dom = VirtualDom::new(MainView);
    let mut workspace = dom.in_scope(ScopeId::ROOT, || {
        let workspace = Workspace::new();
        provide_context(workspace);
        workspace.open(Library::open(dir.path().into())).unwrap();
        workspace.create("Drafts/Sea/Notes.md", false).unwrap();
        workspace.create("Notes.md", false).unwrap();
        workspace
    });
    dom.rebuild_to_vec();
    dom.in_runtime(|| {
        workspace.buffer.set(Buffer::new("Edited draft".into()));
        workspace.dirty.set(true);
        workspace.select("Drafts/Sea/Notes.md".into()).unwrap();
    });
    let input_value = |dom: &mut VirtualDom| {
        dom.render_immediate_to_vec()
            .edits
            .into_iter()
            .find_map(|edit| match edit {
                dioxus::dioxus_core::Mutation::SetAttribute {
                    name: "initial_value",
                    value: dioxus::dioxus_core::AttributeValue::Text(text),
                    ..
                } => Some(text),
                _ => None,
            })
    };
    assert_eq!(input_value(&mut dom).unwrap(), "");
    dom.in_runtime(|| workspace.select("Notes.md".into()).unwrap());
    assert_eq!(input_value(&mut dom).unwrap(), "Edited draft");

    std::fs::write(dir.path().join("Notes.md"), "External change").unwrap();
    dom.in_runtime(|| {
        workspace.buffer.set(Buffer::new("In progress".into()));
        workspace.dirty.set(true);
        assert!(workspace.select("Drafts/Sea/Notes.md".into()).is_err());
        assert_eq!((workspace.active)().unwrap(), "Notes.md");
        assert_eq!(workspace.buffer.read().text, "In progress");
        assert!((workspace.dirty)());
        workspace.show(None, String::new());
        workspace.select("Notes.md".into()).unwrap();
        std::fs::remove_file(dir.path().join("Notes.md")).unwrap();
        workspace.refresh().unwrap();
        assert!((workspace.active)().is_none());
    });
}
