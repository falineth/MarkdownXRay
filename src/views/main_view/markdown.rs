use dioxus::prelude::*;
use tabi_ui::components::{HeadingBlock, Icon, MarkdownSpan};
use tabi_ui::icons::{MdCheckBox, MdCheckBoxOutlineBlank};
use tabi_ui::markdown::blocks::TableAlignment;
use tabi_ui::markdown::{parse_markdown, MarkdownBlock, ParsedBlock};

// One preview per source row, including syntax-only rows inside a block.
pub(super) enum Preview {
    Heading(u8, String),
    Text(String),
    Rule,
    Marker,
    Code(String),
    Table {
        cells: Vec<String>,
        header: bool,
        columns: std::rc::Rc<[(usize, TableAlignment)]>,
    },
    Checkbox(bool, String),
    Item(String, String),
    Nested(&'static str, Box<Preview>),
}

pub(super) fn parse(markdown: &str) -> Vec<Preview> {
    parse_nested(markdown, 0)
}

fn parse_nested(markdown: &str, depth: usize) -> Vec<Preview> {
    if depth >= 32 {
        return markdown
            .split('\n')
            .map(|s| Preview::Text(s.into()))
            .collect();
    }
    let mut rows = Vec::new();
    let mut list_number = 0;
    for ParsedBlock { lines, block } in parse_markdown(markdown) {
        let extra = lines.len() - 1;
        if matches!(block, MarkdownBlock::OrderedListItem(..)) {
            list_number += 1;
        } else {
            list_number = 0;
        }
        match block {
            MarkdownBlock::BlankLine() => rows.push(Preview::Marker),
            MarkdownBlock::HorizontalRule() => rows.push(Preview::Rule),
            MarkdownBlock::Paragraph(text) => rows.push(Preview::Text(text)),
            MarkdownBlock::Heading(level, text) => {
                rows.push(Preview::Heading(level, text));
                if extra > 0 {
                    rows.push(Preview::Marker);
                }
            }
            MarkdownBlock::CodeBlock(code) => {
                rows.push(Preview::Marker);
                let closed = extra > code.len();
                rows.extend(code.into_iter().map(Preview::Code));
                if closed {
                    rows.push(Preview::Marker);
                }
            }
            MarkdownBlock::CheckBox(checked, text) => rows.push(Preview::Checkbox(checked, text)),
            MarkdownBlock::Table(alignment, table) => {
                let columns: std::rc::Rc<[_]> = alignment
                    .into_iter()
                    .enumerate()
                    .map(|(i, align)| {
                        let width = table
                            .iter()
                            .map(|r| r[i].chars().count() + 2)
                            .max()
                            .unwrap()
                            .max(8);
                        (width, align)
                    })
                    .collect();
                for (i, cells) in table.into_iter().enumerate() {
                    rows.push(Preview::Table {
                        cells,
                        header: i == 0,
                        columns: columns.clone(),
                    });
                    if i == 0 {
                        rows.push(Preview::Marker);
                    }
                }
            }
            MarkdownBlock::BlockQuote(content) => {
                rows.extend(
                    parse_nested(&content, depth + 1).into_iter().map(|row| {
                        Preview::Nested("border-l-4 border-(--rule) pl-4", Box::new(row))
                    }),
                );
            }
            MarkdownBlock::OrderedListItem(text, content)
            | MarkdownBlock::UnorderedListItem(text, content) => {
                let marker = if list_number == 0 {
                    "•".into()
                } else {
                    format!("{list_number}.")
                };
                rows.push(Preview::Item(marker, text));
                if extra > 0 {
                    rows.extend(
                        parse_nested(&content, depth + 1)
                            .into_iter()
                            .map(|row| Preview::Nested("pl-4.5", Box::new(row))),
                    );
                }
            }
        }
    }
    debug_assert_eq!(rows.len(), markdown.split('\n').count());
    rows
}

impl Preview {
    pub fn height(&self) -> usize {
        match self {
            Self::Heading(1, _) => 48,
            Self::Heading(2, _) => 40,
            Self::Heading(..) => 34,
            Self::Nested(_, row) => row.height(),
            Self::Table { .. } => 32,
            _ => 26,
        }
    }

    pub fn render(&self) -> Element {
        match self {
            Self::Heading(n, text) => rsx! {
                HeadingBlock { level: *n, text: text.clone() }
            },
            Self::Text(text) => rsx! {
                MarkdownSpan { text: text.clone() }
            },
            Self::Rule => rsx! {
                hr { class: "mt-[13px] border-(--rule)" }
            },
            Self::Marker => rsx! {},
            Self::Code(text) => rsx! {
                code { "{text}" }
            },
            Self::Checkbox(checked, text) => rsx! {
                span { class: "inline-block min-w-4.5 text-(--accent)",
                    if *checked {
                        Icon { class: "inline-block", icon: MdCheckBox }
                    } else {
                        Icon { class: "inline-block", icon: MdCheckBoxOutlineBlank }
                    }
                }
                MarkdownSpan { text: text.clone() }
            },
            Self::Item(marker, text) => rsx! {
                span { class: "inline-block min-w-4.5 text-(--accent)", "{marker} " }
                MarkdownSpan { text: text.clone() }
            },
            Self::Nested(class, row) => rsx! {
                div { class: "{class}", {row.render()} }
            },
            Self::Table {
                cells,
                header,
                columns,
            } => rsx! {
                span { class: if *header { "font-bold" },
                    for (cell, (width, align)) in cells.iter().zip(columns.iter()) {
                        span {
                            class: "inline-block border border-(--rule) px-1.5 py-0.5 [font-family:ui-monospace,monospace]",
                            width: "{width}ch",
                            text_align: "{align}",
                            MarkdownSpan { text: cell.trim().to_owned() }
                        }
                    }
                }
            },
        }
    }
}

// An intentionally small set of sample diagnostics. All spans preserve
// the exact source text so DOM offsets still match the textarea.
pub(super) fn annotated(text: &str) -> Element {
    rsx! {
        for token in text.split_inclusive(|c: char| !c.is_alphabetic()) {
            {
                let word = token.trim_end_matches(|c: char| !c.is_alphabetic());
                let suffix = &token[word.len()..];
                if matches!(
                    word.to_ascii_lowercase().as_str(),
                    "teh" | "recieve" | "seperate" | "mispell" | "definately"
                ) {
                    rsx! {
                        span { class: "underline decoration-wavy decoration-view-foregroundnegative", "{word}" }
                        "{suffix}"
                    }
                } else {
                    rsx! { "{token}" }
                }
            }
        }
    }
}

#[test]
fn maps_prompt_ui_blocks_to_source_rows() {
    let text = "Title\n===\n1) foo\n  - child\n2. bar\n\n> # Inner\n> text\n|a|b|\n|:-|--|\n|1|2|\n```\n# literal";
    let rows = parse(text);
    assert_eq!(rows.len(), text.split('\n').count());
    assert!(matches!(rows[0], Preview::Heading(1, _)));
    assert!(matches!(&rows[4], Preview::Item(n, _) if n == "2."));
    assert_eq!(rows[6].height(), 48);
    assert!(matches!(rows[10], Preview::Table { header: false, .. }));
    assert!(matches!(rows[12], Preview::Code(_)));
}

#[test]
fn maps_checkboxes_to_individual_source_rows() {
    let rows = parse("- [ ] **pending**\n- [x] done\n- [X]\n- plain");
    assert!(matches!(&rows[0], Preview::Checkbox(false, text) if text == "**pending**"));
    assert!(matches!(&rows[1], Preview::Checkbox(true, text) if text == "done"));
    assert!(matches!(&rows[2], Preview::Checkbox(true, text) if text.is_empty()));
    assert!(matches!(rows[3], Preview::Item(..)));
}

#[test]
fn preserves_column_alignment_across_table_rows() {
    use TableAlignment::{Center, Left, Right};

    let rows = parse("|A|B|C|D|\n|:---|:---:|---:|---|\n|1|2|3|4|");
    assert!(matches!(rows[1], Preview::Marker));
    for i in [0, 2] {
        let Preview::Table { columns, .. } = &rows[i] else {
            panic!("expected table row at line {i}");
        };
        assert_eq!(&**columns, &[(8, Left), (8, Center), (8, Right), (8, Left)]);
    }
}
