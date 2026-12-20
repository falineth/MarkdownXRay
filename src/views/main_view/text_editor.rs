use std::ops::Range;

use dioxus::prelude::*;
use tabi_ui::components::{
    ButtonDetails, ButtonVariant, ContextMenu, ContextMenuArea, Icon, MenuContext, MenuItem,
    MessageDialog,
};
use tabi_ui::icons::{MdChevronRight, MdClose, MdDescription, MdEdit};

use super::buffer::Buffer;
use super::{spelling, Workspace, ACTION_BUTTON, HEADER};

#[derive(Clone, Copy, Default, PartialEq)]
struct Selection {
    start: usize,
    end: usize,
    backward: bool,
    focused: bool,
    hover: Option<usize>,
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

#[derive(Clone, PartialEq)]
struct Correction {
    start: usize,
    word: String,
    suggestions: Vec<String>,
}

#[component]
fn CorrectionMenu(id: usize, mut target: Signal<Option<Correction>>) -> Element {
    let open = use_context::<MenuContext>().open;
    use_effect(move || {
        if !open() && target.peek().is_some() {
            target.set(None);
        }
    });

    let current = target.read();
    rsx! {
        ContextMenu {
            if let Some(correction) = current.as_ref() {
                if correction.suggestions.is_empty() {
                    MenuItem {
                        icon: MdEdit,
                        disabled: true,
                        label: "No suggestions",
                    }
                }
                for suggestion in &correction.suggestions {
                    {
                        let start = correction.start;
                        let word = correction.word.clone();
                        let replacement = suggestion.clone();
                        rsx! {
                            MenuItem {
                                icon: MdEdit,
                                label: suggestion.clone(),
                                onclick: move |_| {
                                    let edit = document::eval(
                                        r#"
                                                                                                                                                                                                                                            const [id, start, word, replacement] = await dioxus.recv();
                                                                                                                                                                                                                                            const input = document.getElementById(`editor-input-${id}`);
                                                                                                                                                                                                                                            input?.dispatchEvent(new CustomEvent("correct", {
                                                                                                                                                                                                                                                detail: {start, word, replacement}
                                                                                                                                                                                                                                            }
                                                                                                                                                                                                                                        "#,
                                    );
                                    let _ = edit.send((id, start, &word, &replacement));
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

fn source(
    doc: &Buffer,
    i: usize,
    selection: Selection,
    mut pending: Signal<Option<Correction>>,
) -> Element {
    let text = doc.line(i);
    let start = doc.start(i);
    // A caret or selection can split the displayed word, but every fragment
    // must still correct the entire original word.
    let errors = doc.errors(i);
    let annotated = |part: Range<usize>| {
        if part.is_empty() || errors.is_empty() {
            let fragment = &text[part];
            return rsx! { "{fragment}" };
        }
        let mut cursor = part.start;
        rsx! {
            for error in errors.iter().filter(|e| e.bytes.end > part.start && e.bytes.start < part.end) {
                {
                    let from = error.bytes.start.max(part.start);
                    let before = &text[cursor..from];
                    cursor = error.bytes.end.min(part.end);
                    let fragment = &text[from..cursor];
                    let word = text[error.bytes.clone()].to_owned();
                    let offset = start + error.utf16;
                    rsx! {
                        "{before}"
                        span {
                            class: "underline decoration-wavy decoration-view-foregroundnegative",
                            oncontextmenu: move |_| {
                                pending
                                    .set(
                                        Some(Correction {
                                            start: offset,
                                            word: word.clone(),
                                            suggestions: spelling::suggestions(&word),
                                        }),
                                    );
                            },
                            "{fragment}"
                        }
                    }
                }
            }
            "{&text[cursor..part.end]}"
        }
    };
    if !selection.includes(doc, i) {
        return annotated(0..text.len());
    }
    let a = byte_at(text, selection.start.saturating_sub(start));
    let b = byte_at(text, selection.end.saturating_sub(start));
    let more = doc.row_at(selection.end) > i;
    let caret = selection.focused && doc.row_at(selection.head()) == i;
    rsx! {
        {annotated(0..a)}
        if caret && selection.backward {
            span { class: "editor-caret" }
        }
        span {
            class: "bg-view-foregroundlink/25 data-[more=true]:pr-[1ch]",
            "data-more": "{more}",
            {annotated(a..b)}
        }
        if caret && !selection.backward {
            span { class: "editor-caret" }
        }
        {annotated(b..text.len())}
        // Ensure consistent editor caret placement on empty lines
        " "
    }
}

#[component]
pub(super) fn EditorTabs() -> Element {
    let workspace = use_context::<Workspace>();
    let tabs = workspace.tabs.read();
    let active = workspace.active.read();
    let closing = (workspace.closing)();

    use_effect(move || {
        let _ = (workspace.active)();
        document::eval("document.querySelector('.editor-tab[aria-current]')?.scrollIntoView({block:'nearest',inline:'nearest'})");
    });

    rsx! {
        div { class: "grid min-h-0 min-w-0 grid-rows-[auto_minmax(0,1fr)]",
            nav {
                class: "flex overflow-x-auto border-b border-(--rule) bg-window-backgroundnormal text-[13px]",
                aria_label: "Open documents",
                for tab in tabs.iter() {
                    {
                        let id = tab.id;
                        let path = tab.path.clone();
                        let name = tab.path.rsplit('/').next().unwrap();
                        let current = active.as_ref() == Some(&tab.path);
                        rsx! {
                            div {
                                key: "{id}",
                                class: "editor-tab flex max-w-[min(240px,90%)] flex-none items-center border-r border-(--rule) pr-1.5",
                                class: if current { "bg-view-backgroundnormal text-(--ink) shadow-[inset_0_2px_var(--accent)]" } else { "text-(--muted)" },
                                aria_current: if current { "page" },
                                onauxclick: move |_| workspace.request_close(id),
                                button {
                                    class: "flex h-10 min-w-0 cursor-pointer items-center gap-[7px] pr-2.5 pl-3.5 hover:text-(--ink)",
                                    title: "{tab.path}",
                                    onclick: move |_| workspace.report(workspace.select(path.clone())),
                                    if tab.dirty {
                                        span {
                                            class: "text-[10px] text-(--accent)",
                                            aria_label: "Unsaved changes",
                                            "●"
                                        }
                                    }
                                    span { class: "truncate", "{name}" }
                                }
                                button {
                                    class: "flex cursor-pointer items-center rounded-sm p-1 hover:bg-(--rule)",
                                    aria_label: "Close {tab.path}",
                                    title: "Close {tab.path}",
                                    onclick: move |_| workspace.request_close(id),
                                    Icon { icon: MdClose }
                                }
                            }
                        }
                    }
                }
            }
            for tab in tabs.iter() {
                TextEditor {
                    key: "{tab.id}",
                    id: tab.id,
                    path: tab.path.clone(),
                    active: active.as_ref() == Some(&tab.path),
                }
            }
            if let Some(tab) = tabs.iter().find(|t| Some(t.id) == closing) {
                SaveChanges { id: tab.id, path: tab.path.clone() }
            }
        }
    }
}

#[component]
fn SaveChanges(id: usize, path: String) -> Element {
    let mut workspace = use_context::<Workspace>();
    let buttons = vec![
        ButtonDetails {
            text: "Cancel".into(),
            variant: ButtonVariant::Outline,
            handler: None,
        },
        ButtonDetails {
            text: "Discard".into(),
            variant: ButtonVariant::Destructive,
            handler: Some(Callback::new(move |_| workspace.close(id))),
        },
        ButtonDetails {
            text: "Save".into(),
            variant: ButtonVariant::Default,
            handler: Some(Callback::new(move |_| {
                workspace.report(workspace.save_and_close(id));
            })),
        },
    ];
    rsx! {
        MessageDialog {
            open: Some(true),
            title: "Save changes?",
            message: "Save changes to “{path}” before closing?",
            buttons,
            on_open_change: move |open: bool| {
                if !open {
                    workspace.closing.set(None);
                }
            },
        }
    }
}

#[component]
fn TextEditor(id: usize, path: String, active: bool) -> Element {
    let workspace = use_context::<Workspace>();

    let mut parts = path.split('/');
    let name = parts.next_back().unwrap();
    let mut scroll = use_signal(|| 0usize);
    let mut height = use_signal(|| 0usize);
    let selection = use_signal(Selection::default);
    let mut pending = use_signal(|| None::<Correction>);
    let mut target = use_signal(|| None::<Correction>);
    // Keep native undo and selection alive without redrawing hidden editors on input.
    let tabs = if active {
        workspace.tabs.read()
    } else {
        workspace.tabs.peek()
    };
    let Some(tab) = tabs.iter().find(|t| t.id == id) else {
        return rsx! {};
    };
    let doc = &tab.buffer;
    let sel = selection();
    let head = doc.row_at(sel.head());
    let selected = if sel.focused || sel.start != sel.end {
        doc.row_at(sel.start)..doc.row_at(sel.end) + 1
    } else {
        0..0
    };
    // Keep the source block expanded while the menu owns focus and the pointer.
    let menu_row = target.read().as_ref().map(|c| doc.row_at(c.start));
    let layout = doc.layout(selected, menu_row.or(sel.hover));
    let head_row = layout.row(head);
    let digits = (doc.len().ilog10() + 1).max(3);

    rsx! {
        section {
            class: "editor grid min-w-0 grid-rows-[auto_minmax(0,1fr)_auto] [&[hidden]]:hidden",
            hidden: !active,
            style: "--gutter: calc({digits}ch + 32px)",
            header { class: "{HEADER} text-(--muted) compact:[&_svg:nth-of-type(2)]:hidden",
                Icon { class: "text-(--accent)", icon: MdDescription }
                for folder in parts {
                    span { class: "truncate compact:hidden", "{folder}" }
                    Icon { icon: MdChevronRight }
                }
                strong { class: "truncate font-semibold text-(--ink)", "{name}" }
                button {
                    class: "save {ACTION_BUTTON} ml-auto disabled:cursor-default disabled:text-(--muted)",
                    disabled: !tab.dirty,
                    onclick: move |_| workspace.report(workspace.save(id)),
                    "Save"
                }
            }
            ContextMenuArea { class: "editor-body relative overflow-hidden",
                div {
                    class: "absolute inset-0 overflow-auto [overflow-anchor:none]",
                    aria_hidden: "true",
                    oncontextmenu: move |event| {
                        // Only let a right-click on a spelling error open the menu.
                        if let Some(correction) = pending.write().take() {
                            target.set(Some(correction));
                        } else {
                            event.stop_propagation();
                        }
                    },
                    onscroll: move |e| scroll.set(e.scroll_top() as usize),
                    onresize: move |e| {
                        if let Ok(size) = e.get_border_box_size() {
                            height.set(size.height.ceil() as usize);
                        }
                    },
                    div {
                        class: "editor-lines relative grid min-h-full w-max min-w-full cursor-text touch-none",
                        height: "{layout.height()}px",
                        "data-top": "{head_row.top}",
                        "data-head": "{sel.head()}",
                        "data-height": "{head_row.height}",
                        for row in layout.visible(scroll(), height()) {
                            div {
                                class: "editor-row relative col-start-1 row-start-1 grid grid-cols-[var(--gutter)_1fr] items-center self-start bg-view-backgroundnormal pr-5 whitespace-pre",
                                key: "{row.index}",
                                top: "{row.top}px",
                                height: "{row.height}px",
                                "data-start": "{doc.start(row.index)}",
                                "data-group": row.group.map(|start| start.to_string()),
                                "data-count": "{row.count}",
                                "data-expanded": "{row.preview.is_none() || menu_row == Some(row.index)}",
                                "data-active": "{sel.includes(doc, row.index)}",
                                span { class: "line-number sticky left-0 z-1 flex items-center justify-end self-stretch bg-inherit pr-5 text-[12px] text-(--muted) select-none",
                                    {row.line_numbers()}
                                }
                                div { class: "source invisible col-start-2 row-start-1 min-h-[26px] w-max select-text",
                                    {source(doc, row.index, sel, pending)}
                                }
                                if let Some(preview) = row.preview {
                                    div {
                                        class: "preview col-start-2 row-start-1",
                                        min_height: if row.count > 1 { "{row.height}px" } else { "26px" },
                                        {preview.render()}
                                    }
                                }
                            }
                        }
                    }
                }
                EditorInput { id, name: name.to_owned(), selection }
                CorrectionMenu { id, target }
            }
            footer { class: "flex items-center gap-4 border-t border-(--rule) px-4 py-1.5 text-[12px] text-(--muted)",
                span {
                    "{doc.len()} line"
                    if doc.len() != 1 {
                        "s"
                    }
                }
                span {
                    "{doc.words} word"
                    if doc.words != 1 {
                        "s"
                    }
                }
                span { class: "ml-auto compact:hidden", "Markdown" }
                span { class: "compact:hidden", "UTF-8" }
            }
        }
    }
}

// Native editing, composition, undo and clipboard operate on a single plain
// string. The bridge maps pointer coordinates and selection to UTF-16 offsets.
#[component]
fn EditorInput(id: usize, name: String, mut selection: Signal<Selection>) -> Element {
    let mut tabs = use_context::<Workspace>().tabs;
    let initial = tabs
        .peek()
        .iter()
        .find(|t| t.id == id)
        .unwrap()
        .buffer
        .text
        .clone();
    rsx! {
        textarea {
            class: "pointer-events-none absolute top-0 left-0 h-[26px] w-0.5 resize-none overflow-hidden border-0 p-0 whitespace-pre opacity-0",
            aria_label: "{name}",
            id: "editor-input-{id}",
            initial_value: initial,
            wrap: "off",
            spellcheck: false,
            onmounted: move |_| async move {
                let mut events = document::eval(
                    &format!("const editorId = {id};\n{}", include_str!("editor.js")),
                );
                while let Ok(((start, end, backward, focused, hover), text)) = events
                    .recv::<((usize, usize, bool, bool, Option<usize>), Option<String>)>()
                    .await
                {
                    if let Some(text) = text {
                        if let Some(tab) = tabs.write().iter_mut().find(|t| t.id == id) {
                            tab.edit(text);
                        }
                    }
                    selection
                        .set(Selection {
                            start,
                            end,
                            backward,
                            focused,
                            hover,
                        });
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
        hover: None,
    };
    assert_eq!(sel.head(), 1);
    assert!(sel.includes(&doc, 0) && sel.includes(&doc, 1));
    assert!(!sel.includes(&doc, 2));
    sel.start = 4;
    assert!(!sel.includes(&doc, 0) && sel.includes(&doc, 1));
}

#[cfg(all(test, feature = "web"))]
#[test]
fn caret_inside_misspelling_preserves_source() {
    use dioxus::core::Mutation;

    const LINE: &str = "🌊 teh, recieve!";
    fn app() -> Element {
        let doc = Buffer::new(LINE.into());
        let selection = Selection {
            start: 4,
            end: 4,
            focused: true,
            ..Default::default()
        };
        source(&doc, 0, selection, use_signal(|| None))
    }

    let edits = VirtualDom::new(app).rebuild_to_vec().edits;
    let mut rendered = String::new();
    let mut fragments = 0;
    for edit in edits {
        match edit {
            Mutation::CreateTextNode { value, .. } => rendered.push_str(&value),
            Mutation::NewEventListener { name, .. } if name == "contextmenu" => fragments += 1,
            _ => {}
        }
    }
    assert_eq!(rendered, LINE);
    assert_eq!(fragments, 3);
}
