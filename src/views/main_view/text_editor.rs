use dioxus::prelude::*;
use tabi_ui::components::Icon;
use tabi_ui::icons::{MdChevronRight, MdDescription};

use super::buffer::Buffer;
use super::markdown::annotated;
use super::Workspace;

#[derive(Clone, Copy, Default, PartialEq)]
struct Selection {
    start: usize,
    end: usize,
    backward: bool,
    focused: bool,
}

impl Selection {
    fn head(self) -> usize {
        if self.backward {
            self.start
        } else {
            self.end
        }
    }

    fn includes(self, doc: &Buffer, i: usize) -> bool {
        (self.focused || self.start != self.end)
            && (doc.row_at(self.start)..=doc.row_at(self.end)).contains(&i)
    }
}

fn byte_at(text: &str, mut units: usize) -> usize {
    for (i, c) in text.char_indices() {
        if units < c.len_utf16() {
            return i;
        }
        units -= c.len_utf16();
    }
    text.len()
}

fn source(doc: &Buffer, i: usize, selection: Selection) -> Element {
    let text = doc.line(i);
    if !selection.includes(doc, i) {
        return annotated(text);
    }
    let start = doc.start(i);
    let a = byte_at(text, selection.start.saturating_sub(start));
    let b = byte_at(text, selection.end.saturating_sub(start));
    let more = doc.row_at(selection.end) > i;
    let caret = selection.focused && doc.row_at(selection.head()) == i;
    rsx! {
        {annotated(&text[..a])}
        if caret && selection.backward { span { class: "editor-caret" } }
        span { class: "editor-selection", "data-more": "{more}", "{&text[a..b]}" }
        if caret && !selection.backward { span { class: "editor-caret" } }
        {annotated(&text[b..])}
    }
}

#[component]
pub(super) fn TextEditor(path: String) -> Element {
    let workspace = use_context::<Workspace>();
    let buffer = workspace.buffer;
    let mut parts = path.split('/');
    let name = parts.next_back().unwrap();
    let mut scroll = use_signal(|| 0usize);
    let mut height = use_signal(|| 0usize);
    let selection = use_signal(Selection::default);
    let doc = buffer.read();
    let sel = selection();
    let head = doc.row_at(sel.head());
    let target = doc.top(head);
    let digits = (doc.len().ilog10() + 1).max(3);

    rsx! {
        section { class: "editor", style: "--gutter: calc({digits}ch + 32px)",
            header {
                Icon { icon: MdDescription }
                for folder in parts {
                    span { "{folder}" }
                    Icon { icon: MdChevronRight }
                }
                strong { "{name}" }
                button {
                    class: "save",
                    disabled: !(workspace.dirty)(),
                    onclick: move |_| workspace.report(workspace.save()),
                    "Save"
                }
            }
            div { class: "editor-body",
                div {
                    class: "editor-scroll",
                    aria_hidden: "true",
                    onscroll: move |e| scroll.set(e.scroll_top() as usize),
                    onresize: move |e| {
                        if let Ok(size) = e.get_border_box_size() {
                            height.set(size.height.ceil() as usize);
                        }
                    },
                    div { class: "editor-lines", height: "{doc.height}px",
                        "data-top": "{target}",
                        "data-head": "{sel.head()}",
                        "data-height": "{doc.preview(head).height()}",
                        for i in doc.visible(scroll(), height()) {
                            div {
                                class: "editor-row", key: "{i}",
                                top: "{doc.top(i)}px", height: "{doc.preview(i).height()}px",
                                "data-start": "{doc.start(i)}",
                                "data-active": "{sel.includes(&doc, i)}",
                                span { class: "line-number", "{i + 1}" }
                                div { class: "source", {source(&doc, i, sel)} }
                                div { class: "preview", {doc.preview(i).render()} }
                            }
                        }
                    }
                }
                EditorInput { name: name.to_owned(), selection }
            }
            footer {
                span { "{doc.len()} line" if doc.len() != 1 { "s" } }
                span { "{doc.words} word" if doc.words != 1 { "s" } }
                span { "Markdown" }
                span { "UTF-8" }
            }
        }
    }
}

// Native editing, composition, undo and clipboard operate on a single plain
// string. The bridge maps pointer coordinates and selection to UTF-16 offsets.
#[component]
fn EditorInput(name: String, mut selection: Signal<Selection>) -> Element {
    let Workspace {
        mut buffer,
        mut dirty,
        ..
    } = use_context();
    rsx! {
        textarea {
            class: "editor-input",
            aria_label: "{name}",
            initial_value: buffer.peek().text.clone(),
            wrap: "off",
            spellcheck: false,
            oninput: move |e| {
                buffer.set(Buffer::new(e.value()));
                if !dirty() {
                    dirty.set(true);
                }
            },
            onmounted: move |_| async move {
                let mut events = document::eval(include_str!("editor.js"));
                while let Ok((start, end, backward, focused)) = events.recv::<(usize, usize, bool, bool)>().await {
                    selection.set(Selection { start, end, backward, focused });
                }
            },
        }
    }
}

#[test]
fn selection_reveals_every_touched_row() {
    let doc = Buffer::new("海🌊\n# Title\nend".into());
    assert_eq!(byte_at(doc.line(0), 3), "海🌊".len());
    let mut sel = Selection {
        start: 1,
        end: 4,
        backward: true,
        focused: true,
    };
    assert_eq!(sel.head(), 1);
    assert!(sel.includes(&doc, 0) && sel.includes(&doc, 1));
    assert!(!sel.includes(&doc, 2));
    sel.start = 4;
    assert!(!sel.includes(&doc, 0) && sel.includes(&doc, 1));
}
