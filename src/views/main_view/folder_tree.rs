use std::rc::Rc;

use dioxus::prelude::*;
use tabi_ui::components::Icon;
use tabi_ui::icons::{MdChevronRight, MdDescription, MdFolder, MdFolderOpen};

use super::File;

#[component]
pub(super) fn FolderTree(files: Rc<[File]>, mut active: Signal<usize>) -> Element {
    // Mock files are grouped by their parent folder.
    let mut index = 0;
    rsx! {
        aside { class: "file-tree", aria_label: "Files",
            header { "Files" }
            nav {
                for group in files.chunk_by(|a, b| a.folder == b.folder) {
                    {
                        let folder = group[0].folder;
                        let start = index;
                        index += group.len();
                        let rows = rsx! {
                            for (id, file) in (start..).zip(group) {
                                button {
                                    class: "file-row",
                                    aria_current: if id == active() { "true" },
                                    onclick: move |_| active.set(id),
                                    Icon { icon: MdDescription }
                                    span { "{file.name}" }
                                }
                            }
                        };
                        if folder.is_empty() {
                            rows
                        } else {
                            rsx! {
                                details { open: true,
                                    summary {
                                        Icon { class: "arrow", icon: MdChevronRight }
                                        Icon { class: "closed-folder", icon: MdFolder }
                                        Icon { class: "open-folder", icon: MdFolderOpen }
                                        "{folder}"
                                    }
                                    {rows}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
