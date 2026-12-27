use dioxus::prelude::*;
use tabi_ui::components::{HeadingBlock, Icon, MarkdownSpan};
use tabi_ui::icons::{MdCheckBox, MdCheckBoxOutlineBlank, MdCode};
use tabi_ui::markdown::blocks::TableAlignment;
use tabi_ui::markdown::{parse_markdown, MarkdownBlock, ParsedBlock};

// Syntax-only lines count toward the source span, never the preview height.
pub(super) enum Preview {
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

pub(super) fn parse(markdown: &str) -> Vec<(usize, Preview)> {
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

#[test]
fn maps_prompt_ui_blocks_to_source_rows() {
    let text = "Title\n===\n1) foo\n  - child\n2. bar\n\n> # Inner\n> text\n|a|b|\n|:-|--|\n|1|2|\n```\n# literal";
    let rows = parse(text);
    assert_eq!(
        rows.iter().map(|(len, _)| len).sum::<usize>(),
        text.split('\n').count()
    );
    assert!(matches!(
        rows[0],
        (
            2,
            Preview::Heading {
                level: 1,
                size: 5,
                ..
            }
        )
    ));
    assert!(matches!(&rows[1], (1, Preview::Item(n, _)) if n == "1."));
    assert!(matches!(&rows[2], (1, Preview::Nested(_, child))
        if matches!(child.as_ref(), Preview::Item(n, _) if n == "•")));
    assert!(matches!(&rows[3], (1, Preview::Item(n, _)) if n == "2."));
    assert!(
        matches!(&rows[4], (1, Preview::Nested(_, child)) if matches!(child.as_ref(), Preview::Marker))
    );
    assert_eq!(rows[5].1.height(), 34);
    assert_eq!(rows[6].1.height(), 26);
    assert!(matches!(rows[7], (3, Preview::Table(..))));
    assert!(matches!(rows[8], (2, Preview::Code(None, _))));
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
fn nests_checkbox_children_and_preserves_source_spans() {
    let rows = parse("- [ ] task\n  - [x] child\n    1. step\n  Title\n  ===\n- [ ] next");
    let [(1, Preview::Checkbox(false, _)), (1, Preview::Nested(_, child)), (1, Preview::Nested(_, step)), (2, Preview::Nested(_, title)), (1, Preview::Checkbox(false, _))] =
        rows.as_slice()
    else {
        panic!("expected a nested task and heading followed by a sibling task");
    };
    assert!(matches!(child.as_ref(), Preview::Checkbox(true, text) if text == "child"));
    assert!(matches!(step.as_ref(), Preview::Nested(_, item)
        if matches!(item.as_ref(), Preview::Item(n, text) if n == "1." && text == "step")));
    assert!(matches!(title.as_ref(), Preview::Heading { size: 5, .. }));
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

#[test]
fn scales_distinct_heading_levels_across_the_document() {
    fn sizes(markdown: &str) -> Vec<(u8, u8)> {
        parse(markdown)
            .into_iter()
            .filter_map(|(_, preview)| match preview {
                Preview::Heading { level, size, .. } => Some((level, size)),
                _ => None,
            })
            .collect()
    }

    assert_eq!(sizes("# Title\n```\n## literal\n```"), [(1, 5)]);
    assert_eq!(
        sizes("###### Deep\n# Title\n# Again"),
        [(6, 5), (1, 4), (1, 4)]
    );
    assert_eq!(sizes("# Title\n> ### Nested\n###### End"), [(1, 3), (6, 5)]);

    let five = "# A\n## B\n### C\n#### D\n##### E";
    assert_eq!(sizes(five), [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5)]);
    assert_eq!(
        sizes(&format!("{five}\n###### F")),
        [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)]
    );
}
