use dioxus::prelude::*;
use tabi_ui::components::{HeadingBlock, Icon, MarkdownSpan};
use tabi_ui::icons::{MdCheckBox, MdCheckBoxOutlineBlank, MdCode};
use tabi_ui::markdown::blocks::TableAlignment;
use tabi_ui::markdown::{parse_markdown, MarkdownBlock, ParsedBlock};

// Syntax-only lines count toward the source span, never the preview height.
pub enum Preview {
    Heading { level: u8, size: u8, text: String },
    Text(String),
    Rule,
    Marker,
    Code(Option<String>, Vec<String>),
    Table(Vec<TableAlignment>, Vec<Vec<String>>),
    Nested(&'static str, Box<Preview>),
    Checkbox(bool, String),
    Item(String, String),
}

pub fn parse(markdown: &str) -> Vec<(usize, Preview)> {
    let mut used = [false; 7]; // Indexed by Markdown level, 1 through 6.
    let mut rows = parse_nested(markdown, 0, &mut used);
    let count = used.iter().filter(|&&present| present).count();
    if count > 0 && count < 6 {
        // Pack distinct levels into consecutive sizes ending at H5.
        let mut sizes = [0; 7];
        let mut size = 5;
        for level in (1..=6).rev() {
            if used[level] {
                sizes[level] = size;
                size -= 1;
            }
        }
        for (_, preview) in &mut rows {
            preview.apply_heading_sizes(&sizes);
        }
    }
    rows
}

fn parse_nested(markdown: &str, depth: usize, used: &mut [bool; 7]) -> Vec<(usize, Preview)> {
    if depth >= 32 {
        return markdown
            .split('\n')
            .map(|s| (1, Preview::Text(s.into())))
            .collect();
    }
    let mut list_number = 0;
    let mut rows = Vec::new();
    for ParsedBlock { lines, block } in parse_markdown(markdown) {
        if matches!(block, MarkdownBlock::OrderedListItem(..)) {
            list_number += 1;
        } else {
            list_number = 0;
        }
        let mut push_item = |item, content: String| {
            rows.push((1, item));
            if lines.len() > 1 {
                for (count, child) in parse_nested(&content, depth + 1, used) {
                    rows.push((count, Preview::Nested("pl-4.5", Box::new(child))));
                }
            }
        };
        let preview = match block {
            MarkdownBlock::BlankLine() => Preview::Marker,
            MarkdownBlock::HorizontalRule() => Preview::Rule,
            MarkdownBlock::Paragraph(text) => Preview::Text(text),
            MarkdownBlock::Heading(level, text) => {
                used[level as usize] = true;
                Preview::Heading {
                    level,
                    size: level,
                    text,
                }
            }
            MarkdownBlock::CodeBlock(language, code) => Preview::Code(language, code),
            MarkdownBlock::CheckBox(checked, text, content) => {
                push_item(Preview::Checkbox(checked, text), content);
                continue;
            }
            MarkdownBlock::Table(alignment, table) => Preview::Table(alignment, table),
            MarkdownBlock::BlockQuote(content) => {
                for (count, child) in parse_nested(&content, depth + 1, used) {
                    rows.push((
                        count,
                        Preview::Nested("border-l-4 border-(--rule) pl-4", Box::new(child)),
                    ));
                }
                continue;
            }
            MarkdownBlock::OrderedListItem(text, content)
            | MarkdownBlock::UnorderedListItem(text, content) => {
                let marker = if list_number == 0 {
                    "•".into()
                } else {
                    format!("{list_number}.")
                };
                push_item(Preview::Item(marker, text), content);
                continue;
            }
        };
        rows.push((lines.len(), preview));
    }
    rows
}

impl Preview {
    fn apply_heading_sizes(&mut self, sizes: &[u8; 7]) {
        match self {
            Self::Heading { level, size, .. } => *size = sizes[*level as usize],
            Self::Nested(_, child) => child.apply_heading_sizes(sizes),
            _ => {}
        }
    }

    pub fn height(&self) -> usize {
        match self {
            Self::Heading { size: 1, .. } => 48,
            Self::Heading { size: 2, .. } => 40,
            Self::Heading { .. } => 34,
            Self::Nested(_, child) => child.height(),
            Self::Code(_, lines) => 16 + 26 * (1 + lines.len().max(1)),
            Self::Table(_, rows) => 26 * rows.len() + 1,
            _ => 26,
        }
    }

    pub fn render(&self, row_height: usize) -> Element {
        match self {
            Self::Heading { level, size, text } => rsx! {
                div { "data-heading-size": "{size}",
                    HeadingBlock { level: *level, text: text.clone() }
                }
            },
            Self::Text(text) => rsx! {
                MarkdownSpan { text: text.clone() }
            },
            Self::Rule => rsx! {
                hr { class: "mt-[13px] border-(--rule)" }
            },
            Self::Marker => rsx! {},
            Self::Code(language, lines) => rsx! {
                div { class: "mt-1 markdown-code rounded-sm p-2 bg-view-foregroundnormal/10",
                    div { class: "markdown-code-header flex items-center gap-2 text-sm text-view-foregroundinactive",
                        Icon { icon: MdCode }
                        if let Some(language) = language {
                            span { "{language}" }
                        }
                    }
                    pre { class: "overflow-x-auto",
                        code { "{lines.join(\"\n\")}" }
                    }
                }
            },
            Self::Checkbox(checked, text) => rsx! {
                span { class: "inline-block min-w-4.5 text-(--accent)",
                    if *checked {
                        Icon { class: "inline-block", icon: MdCheckBox }
                    } else {
                        Icon {
                            class: "inline-block",
                            icon: MdCheckBoxOutlineBlank,
                        }
                    }
                }
                MarkdownSpan { text: text.clone() }
            },
            Self::Item(marker, text) => rsx! {
                span { class: "inline-block min-w-4.5 text-(--accent)", "{marker} " }
                MarkdownSpan { text: text.clone() }
            },
            Self::Nested(class, child) => rsx! {
                div {
                    class: "{class}",
                    display: "flow-root",
                    height: "{row_height}px",
                    {child.render(row_height)}
                }
            },
            Self::Table(columns, rows) => rsx! {
                table { class: "mt-1",
                    thead {
                        tr {
                            for (cell , align) in rows[0].iter().zip(columns) {
                                th { text_align: "{align}",
                                    MarkdownSpan { text: cell.trim().to_owned() }
                                }
                            }
                        }
                    }
                    tbody {
                        for row in &rows[1..] {
                            tr {
                                for (cell , align) in row.iter().zip(columns) {
                                    td { text_align: "{align}",
                                        MarkdownSpan { text: cell.trim().to_owned() }
                                    }
                                }
                            }
                        }
                    }
                }
            },
        }
    }
}
