mod buffer;
mod folder_tree;
mod markdown;
mod text_editor;

use std::rc::Rc;

use dioxus::prelude::*;

use self::buffer::Buffer;
use self::folder_tree::FolderTree;
use self::text_editor::TextEditor;

#[derive(Clone, Copy, PartialEq)]
struct File {
    folder: &'static str,
    name: &'static str,
    buffer: Signal<Buffer>,
}

// Owned by the shared layout so visiting Settings keeps the session intact.
#[derive(Clone)]
pub(super) struct Workspace {
    files: Rc<[File]>,
    active: Signal<usize>,
}

impl Workspace {
    pub(super) fn mock() -> Self {
        let log = (1..=500)
            .map(|n| format!("- Observation {n:03}"))
            .collect::<Vec<_>>()
            .join("\n");
        let files = [
            ("Drafts", "The lighthouse.md", include_str!("lighthouse.md")),
            (
                "Drafts",
                "Low tide.md",
                "# Low tide\n\nThe first boats left before dawn.\n",
            ),
            ("Drafts", "After dark.md", "# After dark\n"),
            ("Research", "Field log.md", &log),
            (
                "Research",
                "References.md",
                "# References\n\n- Harbour charts\n- Keeper’s journals\n",
            ),
            (
                "Notes",
                "Ideas.md",
                "# Ideas\n\n- Tell the story through the logbook.\n",
            ),
            (
                "Notes",
                "Places.md",
                "# Places\n\n- Cape Otway\n- Apollo Bay\n",
            ),
            (
                "",
                "README.md",
                "# Coastal stories\n\nDrafts, notes and research from the Victorian coast.\n",
            ),
        ];
        Self {
            files: files
                .map(|(folder, name, text)| File {
                    folder,
                    name,
                    buffer: Signal::new(Buffer::new(text.to_owned())),
                })
                .into(),
            active: Signal::new(0),
        }
    }
}

#[component]
pub fn MainView() -> Element {
    let Workspace { files, active } = use_context();
    let index = active();
    rsx! {
        main { class: "workspace",
            FolderTree { files: files.clone(), active }
            // A keyed fragment remounts the uncontrolled input on file changes.
            for id in [index] {
                TextEditor { key: "{id}", file: files[id] }
            }
        }
    }
}

#[test]
fn switching_files_restores_the_edited_buffer() {
    let mut dom = VirtualDom::new(MainView);
    let Workspace { files, mut active } = dom.in_scope(ScopeId::ROOT, || {
        let workspace = Workspace::mock();
        provide_context(workspace.clone());
        workspace
    });
    dom.rebuild_to_vec();
    let mut first = files[0].buffer;
    dom.in_runtime(|| {
        first.set(Buffer::new("Edited draft".into()));
        active.set(1);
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
    assert_eq!(input_value(&mut dom).unwrap(), files[1].buffer.read().text);
    dom.in_runtime(|| active.set(0));
    assert_eq!(input_value(&mut dom).unwrap(), "Edited draft");
}
