mod blocks;
mod span;

use blocks::{read_next_block, MarkdownBlock};
use dioxus::prelude::*;
use span::{process_markdown_span, SpanPart};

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
        widths: std::rc::Rc<[usize]>,
    },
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
    let mut lines: Vec<_> = markdown.split('\n').rev().map(String::from).collect();
    let mut rows = Vec::with_capacity(lines.len());
    let mut list_number = 0;
    while let Some(line) = lines.pop() {
        let before = lines.len();
        let block = read_next_block(line, &mut lines).expect_err("each line emits a block");
        let extra = before - lines.len();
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
            MarkdownBlock::Table(table) => {
                let widths: std::rc::Rc<[_]> = (0..table[0].len())
                    .map(|i| {
                        table
                            .iter()
                            .map(|r| r[i].chars().count() + 2)
                            .max()
                            .unwrap()
                            .max(8)
                    })
                    .collect();
                for (i, cells) in table.into_iter().enumerate() {
                    rows.push(Preview::Table {
                        cells,
                        header: i == 0,
                        widths: widths.clone(),
                    });
                    if i == 0 {
                        rows.push(Preview::Marker);
                    }
                }
            }
            MarkdownBlock::BlockQuote(content) => {
                rows.extend(
                    parse_nested(&content, depth + 1)
                        .into_iter()
                        .map(|row| Preview::Nested("md-quote", Box::new(row))),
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
                            .map(|row| Preview::Nested("md-indent", Box::new(row))),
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
                span { class: "md-heading level-{n}", {inline(text)} }
            },
            Self::Text(text) => inline(text),
            Self::Rule => rsx! { hr {} },
            Self::Marker => rsx! {},
            Self::Code(text) => rsx! { code { "{text}" } },
            Self::Item(marker, text) => rsx! {
                span { class: "md-marker", "{marker} " }
                {inline(text)}
            },
            Self::Nested(class, row) => rsx! { span { class: "{class}", {row.render()} } },
            Self::Table {
                cells,
                header,
                widths,
            } => rsx! {
                span { class: if *header { "md-header" },
                    for (cell, width) in cells.iter().zip(widths.iter()) {
                        span { class: "md-cell", width: "{width}ch", {inline(cell.trim())} }
                    }
                }
            },
        }
    }
}

fn inline(text: &str) -> Element {
    render_parts(&process_markdown_span(text))
}

fn render_parts(parts: &[SpanPart]) -> Element {
    rsx! {
        for part in parts {
            match part {
                SpanPart::Text(text) => rsx! { "{text}" },
                SpanPart::Italic(parts) => rsx! { em { {render_parts(parts)} } },
                SpanPart::Bold(parts) => rsx! { strong { {render_parts(parts)} } },
                SpanPart::BoldItalic(parts) => rsx! { strong { em { {render_parts(parts)} } } },
                SpanPart::Code(text) => rsx! { code { "{text}" } },
            }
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
                if matches!(word.to_ascii_lowercase().as_str(), "teh" | "recieve" | "seperate" | "mispell" | "definately") {
                    rsx! { span { class: "misspelling", "{word}" } "{suffix}" }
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
