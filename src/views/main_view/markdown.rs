use dioxus::prelude::*;
use tabi_ui::components::{HeadingBlock, Icon, MarkdownCodeBlock, MarkdownSpan};
use tabi_ui::icons::{MdCheckBox, MdCheckBoxOutlineBlank};
use tabi_ui::markdown::blocks::TableAlignment;
use tabi_ui::markdown::{parse_markdown, MarkdownBlock, ParsedBlock};

// Syntax-only lines count toward the source span, never the preview height.
pub(super) enum Preview {
    Heading(u8, String),
    Text(String),
    Rule,
    Marker,
    Code(Option<String>, Vec<String>),
    Table(Vec<TableAlignment>, Vec<Vec<String>>),
    Group(&'static str, Vec<Preview>),
    Checkbox(bool, String),
    Item(String, String),
}

pub(super) fn parse(markdown: &str) -> Vec<(usize, Preview)> {
    parse_nested(markdown, 0)
}

fn parse_nested(markdown: &str, depth: usize) -> Vec<(usize, Preview)> {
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
        let preview = match block {
            MarkdownBlock::BlankLine() => Preview::Marker,
            MarkdownBlock::HorizontalRule() => Preview::Rule,
            MarkdownBlock::Paragraph(text) => Preview::Text(text),
            MarkdownBlock::Heading(level, text) => Preview::Heading(level, text),
            MarkdownBlock::CodeBlock(language, code) => Preview::Code(language, code),
            MarkdownBlock::CheckBox(checked, text) => Preview::Checkbox(checked, text),
            MarkdownBlock::Table(alignment, table) => Preview::Table(alignment, table),
            MarkdownBlock::BlockQuote(content) => Preview::Group(
                "border-l-4 border-(--rule) pl-4",
                parse_nested(&content, depth + 1)
                    .into_iter()
                    .map(|(_, preview)| preview)
                    .collect(),
            ),
            MarkdownBlock::OrderedListItem(text, content)
            | MarkdownBlock::UnorderedListItem(text, content) => {
                let marker = if list_number == 0 {
                    "•".into()
                } else {
                    format!("{list_number}.")
                };
                rows.push((1, Preview::Item(marker, text)));
                if lines.len() > 1 {
                    // Indent each child independently, preserving multiline block spans.
                    for (count, child) in parse_nested(&content, depth + 1) {
                        rows.push((count, Preview::Group("pl-4.5", vec![child])));
                    }
                }
                continue;
            }
        };
        rows.push((lines.len(), preview));
    }
    rows
}

impl Preview {
    pub fn height(&self) -> usize {
        match self {
            Self::Heading(1, _) => 48,
            Self::Heading(2, _) => 40,
            Self::Heading(..) => 34,
            Self::Group(_, children) => children.iter().map(Self::height).sum(),
            Self::Code(_, lines) => 16 + 26 * (1 + lines.len().max(1)),
            Self::Table(_, rows) => 26 * rows.len() + 1,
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
            Self::Code(language, lines) => rsx! {
                MarkdownCodeBlock { language: language.clone(), code: lines.join("\n") }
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
            Self::Group(class, children) => rsx! {
                div { class: "{class}",
                    for child in children {
                        div { height: "{child.height()}px", {child.render()} }
                    }
                }
            },
            Self::Table(columns, rows) => rsx! {
                table {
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
    assert_eq!(
        rows.iter().map(|(len, _)| len).sum::<usize>(),
        text.split('\n').count()
    );
    assert!(matches!(rows[0], (2, Preview::Heading(1, _))));
    assert!(matches!(&rows[1], (1, Preview::Item(n, _)) if n == "1."));
    assert!(matches!(&rows[2], (1, Preview::Group(_, children))
        if matches!(&children[..], [Preview::Item(n, _)] if n == "•")));
    assert!(matches!(&rows[3], (1, Preview::Item(n, _)) if n == "2."));
    assert!(
        matches!(&rows[4], (1, Preview::Group(_, children)) if matches!(&children[..], [Preview::Marker]))
    );
    assert_eq!(rows[5].1.height(), 48 + 26);
    assert!(matches!(rows[6], (3, Preview::Table(..))));
    assert!(matches!(rows[7], (2, Preview::Code(None, _))));
}

#[test]
fn maps_checkboxes_to_individual_source_rows() {
    let rows = parse("- [ ] **pending**\n- [x] done\n- [X]\n- plain");
    assert!(matches!(&rows[0].1, Preview::Checkbox(false, text) if text == "**pending**"));
    assert!(matches!(&rows[1].1, Preview::Checkbox(true, text) if text == "done"));
    assert!(matches!(&rows[2].1, Preview::Checkbox(true, text) if text.is_empty()));
    assert!(matches!(rows[3].1, Preview::Item(..)));
}

#[test]
fn preserves_column_alignment_across_table_rows() {
    use TableAlignment::{Center, Left, Right};

    let rows = parse("|A|B|C|D|\n|:---|:---:|---:|---|\n|1|2|3|4|");
    let [(3, Preview::Table(columns, cells))] = rows.as_slice() else {
        panic!("expected one table");
    };
    assert_eq!(columns, &[Left, Center, Right, Left]);
    assert_eq!(cells.len(), 2);
}
