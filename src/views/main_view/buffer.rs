use std::cell::OnceCell;
use std::fmt::Write;
use std::ops::Range;

use super::markdown::{parse, Preview};
use super::spelling::{self, Misspelling};

const PAD: usize = 18;

struct Row {
    byte: usize,
    utf16: usize,
    block: usize,
    errors: OnceCell<Vec<Misspelling>>,
}

struct Block {
    lines: Range<usize>,
    top: usize,
    source_top: usize,
    height: usize,
    preview: Preview,
}

pub(super) struct Buffer {
    pub text: String,
    pub words: usize,
    height: usize,
    source_height: usize,
    blocks: Vec<Block>,
    rows: Vec<Row>,
}

impl Buffer {
    pub fn new(text: String) -> Self {
        let mut rows = Vec::new();
        let (mut byte, mut utf16, mut top) = (0, 0, PAD);
        let mut source_top = PAD;
        let mut blocks = Vec::new();
        let mut lines = text.split('\n');
        for (count, preview) in parse(&text) {
            let start = rows.len();
            for line in lines.by_ref().take(count) {
                rows.push(Row {
                    byte,
                    utf16,
                    block: blocks.len(),
                    errors: OnceCell::new(),
                });
                byte += line.len() + 1;
                utf16 += line.encode_utf16().count() + 1;
            }
            let height = preview.height().max(count * LINE_HEIGHT);
            blocks.push(Block {
                lines: start..rows.len(),
                top,
                source_top,
                height,
                preview,
            });
            top += height;
            source_top += if count == 1 {
                height
            } else {
                count * LINE_HEIGHT
            };
        }
        debug_assert!(lines.next().is_none());
        let words = text
            .split_whitespace()
            .filter(|word| word.contains(char::is_alphanumeric))
            .count();
        Self {
            text,
            words,
            height: top + PAD,
            source_height: source_top + PAD,
            blocks,
            rows,
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn line(&self, index: usize) -> &str {
        let end = self
            .rows
            .get(index + 1)
            .map_or(self.text.len(), |next| next.byte - 1);
        &self.text[self.rows[index].byte..end]
    }

    pub fn clear_spelling(&mut self) {
        for row in &mut self.rows {
            row.errors.take();
        }
    }

    pub fn errors(&self, index: usize, checker: &spelling::Checker) -> &[Misspelling] {
        let row = &self.rows[index];
        if matches!(self.blocks[row.block].preview, Preview::Code(..)) {
            return &[];
        }
        row.errors
            .get_or_init(|| spelling::errors(self.line(index), checker))
    }

    pub fn start(&self, index: usize) -> usize {
        self.rows[index].utf16
    }

    // Textarea selections count UTF-16 units, Rust strings use byte offsets.
    pub fn row_at(&self, position: usize) -> usize {
        self.rows.partition_point(|row| row.utf16 <= position) - 1
    }

    pub fn layout(&self, selected: Range<usize>, hover: Option<usize>) -> Layout<'_> {
        let selected = if selected.is_empty() {
            0..0
        } else {
            self.rows[selected.start].block..self.rows[selected.end - 1].block + 1
        };
        let hover = hover
            .and_then(|i| self.rows.get(i))
            .map(|row| row.block)
            .filter(|i| !selected.contains(i));
        Layout {
            doc: self,
            selected,
            hover,
        }
    }
}

const LINE_HEIGHT: usize = 26;

pub(super) struct Layout<'a> {
    doc: &'a Buffer,
    selected: Range<usize>,
    hover: Option<usize>,
}

pub(super) struct DisplayRow<'a> {
    pub index: usize,
    pub top: usize,
    pub height: usize,
    pub group: Option<usize>,
    pub count: usize,
    pub preview: Option<&'a Preview>,
}

impl DisplayRow<'_> {
    pub fn line_numbers(&self) -> String {
        let mut numbers = (self.index + 1).to_string();
        for n in self.index + 2..=self.index + self.count {
            write!(numbers, "\n{n}").unwrap();
        }
        numbers
    }
}

impl<'a> Layout<'a> {
    // Prefix heights let us expand a whole selection without walking its lines.
    fn delta(&self, i: usize) -> isize {
        let (source, preview) = self
            .doc
            .blocks
            .get(i)
            .map_or((self.doc.source_height, self.doc.height), |b| {
                (b.source_top, b.top)
            });
        source as isize - preview as isize
    }

    fn top(&self, i: usize) -> usize {
        let base = self.doc.blocks.get(i).map_or(self.doc.height, |b| b.top);
        let mut shift = self.delta(i.clamp(self.selected.start, self.selected.end))
            - self.delta(self.selected.start);
        if let Some(h) = self.hover.filter(|&h| h < i) {
            shift += self.delta(h + 1) - self.delta(h);
        }
        base.checked_add_signed(shift).unwrap()
    }

    pub fn height(&self) -> usize {
        self.top(self.doc.blocks.len())
    }

    pub fn row(&self, index: usize) -> DisplayRow<'a> {
        let i = self.doc.rows[index].block;
        let block = &self.doc.blocks[i];
        let group = (block.lines.len() > 1).then_some(block.lines.start);
        let expanded = group.is_some() && (self.selected.contains(&i) || self.hover == Some(i));
        if expanded {
            DisplayRow {
                index,
                top: self.top(i) + (index - block.lines.start) * LINE_HEIGHT,
                height: LINE_HEIGHT,
                group,
                count: 1,
                preview: None,
            }
        } else {
            DisplayRow {
                index: block.lines.start,
                top: self.top(i),
                height: block.height,
                group,
                count: block.lines.len(),
                preview: Some(&block.preview),
            }
        }
    }

    pub fn visible(&self, top: usize, height: usize) -> impl Iterator<Item = DisplayRow<'a>> + '_ {
        let start = top.saturating_sub(2 * LINE_HEIGHT);
        let end = top + height + 2 * LINE_HEIGHT;
        let first = self
            .doc
            .rows
            .partition_point(|row| self.top(row.block) <= start)
            .saturating_sub(1);
        let mut index = self.doc.blocks[self.doc.rows[first].block].lines.start;
        let first_row = self.row(index);
        if first_row.preview.is_none() {
            index += start.saturating_sub(first_row.top) / LINE_HEIGHT;
        }
        std::iter::from_fn(move || {
            if index >= self.doc.len() {
                return None;
            }
            let row = self.row(index);
            if row.top >= end {
                return None;
            }
            index = if row.preview.is_some() {
                self.doc.blocks[self.doc.rows[index].block].lines.end
            } else {
                index + 1
            };
            Some(row)
        })
    }
}

#[test]
fn preserves_empty_lines_and_unicode() {
    let buffer = Buffer::new("# 海\n\n🌊 café\n".into());
    assert_eq!(buffer.len(), 4);
    assert_eq!(buffer.words, 2);
    assert_eq!(
        (0..4).map(|n| buffer.line(n)).collect::<Vec<_>>(),
        ["# 海", "", "🌊 café", ""]
    );
    assert_eq!(buffer.start(3), 13);
    assert_eq!(buffer.row_at(12), 2);
    assert_eq!(buffer.row_at(13), 3);
    assert_eq!(Buffer::new(String::new()).line(0), "");
}

#[test]
fn layout_expands_entire_blocks() {
    let doc = Buffer::new("# Title\n```md\n# literal\n```\n## End".into());
    let preview = doc.layout(0..0, None);
    assert!(matches!(preview.row(2).preview, Some(Preview::Code(Some(lang), _)) if lang == "md"));
    assert_eq!(preview.row(1).line_numbers(), "2\n3\n4");
    assert_eq!(preview.row(1).height, 3 * LINE_HEIGHT);
    assert_eq!(preview.row(4).top, PAD + 34 + 3 * LINE_HEIGHT);
    assert_eq!(
        preview.visible(0, 500).map(|r| r.index).collect::<Vec<_>>(),
        [0, 1, 4]
    );
    for layout in [
        doc.layout(2..3, None),
        doc.layout(0..0, Some(1)),
        doc.layout(1..4, Some(1)),
    ] {
        assert!((1..4).all(|i| layout.row(i).preview.is_none()));
        assert_eq!(layout.row(4).top, PAD + 34 + 3 * 26);
        assert_eq!(layout.height(), layout.row(4).top + 34 + PAD);
    }
}

#[test]
fn bounds_rendering_to_viewport() {
    let doc = Buffer::new(format!("```\n{}```", "line\n".repeat(10000)));
    let layout = doc.layout(500..501, None);
    let rows: Vec<_> = layout
        .visible(layout.row(500).top, 78)
        .map(|r| r.index)
        .collect();
    assert_eq!(rows, (498..505).collect::<Vec<_>>());
    assert_eq!(
        layout
            .visible(layout.height() - 100, 100)
            .last()
            .unwrap()
            .index,
        doc.len() - 1
    );
}

#[test]
fn table_and_code_can_expand_independently() {
    let doc = Buffer::new("|a|b|\n|-|-|\n|1|2|\n```\na\nb\n```\nend".into());
    let preview = doc.layout(0..0, None);
    assert_eq!(preview.row(0).line_numbers(), "1\n2\n3");
    assert_eq!(preview.row(3).line_numbers(), "4\n5\n6\n7");
    assert_eq!(preview.row(3).top, PAD + 3 * LINE_HEIGHT);
    assert_eq!(preview.row(7).top, PAD + 7 * LINE_HEIGHT);
    let table = doc.layout(1..2, None);
    assert_eq!(table.row(3).top, PAD + 78);
    assert_eq!(table.row(7).top, PAD + 7 * LINE_HEIGHT);
    for layout in [
        doc.layout(2..4, None),
        doc.layout(4..5, Some(0)),
        doc.layout(1..2, Some(3)),
    ] {
        assert_eq!(layout.row(7).top, PAD + 7 * LINE_HEIGHT);
        assert_eq!(layout.visible(0, 500).count(), 8);
    }
}

#[test]
fn table_reserves_space_for_the_separator_line() {
    let doc = Buffer::new("|a|b|\n|-|-|\n|1|2|\n|3|4|\n|5|6|\n|7|8|\nend".into());
    let preview = doc.layout(0..0, None);
    assert_eq!(preview.row(0).height, 6 * LINE_HEIGHT);
    assert_eq!(preview.row(6).top, PAD + 6 * LINE_HEIGHT);
    let source = doc.layout(3..4, None);
    assert_eq!(source.row(3).line_numbers(), "4");
    assert_eq!(source.row(6).top, PAD + 6 * LINE_HEIGHT);
}

#[test]
fn unclosed_code_reserves_space_for_the_header_and_padding() {
    let doc = Buffer::new("```rust\nfn main() {}".into());
    let preview = doc.layout(0..0, None);
    assert_eq!(preview.row(0).height, 2 * LINE_HEIGHT + 16);
    assert_eq!(preview.height(), doc.layout(1..2, None).height() + 16);
}

#[test]
fn nested_list_items_edit_one_line_at_a_time() {
    let doc = Buffer::new("- parent\n  1. first\n     - child\n  2. second\n- sibling".into());
    let layout = doc.layout(1..2, Some(2));
    let rows: Vec<_> = layout.visible(0, 500).collect();
    assert_eq!(rows.len(), 5);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row.index, i);
        assert_eq!(row.group, None);
        assert_eq!(row.height, LINE_HEIGHT);
    }
}

#[test]
fn list_children_keep_multiline_code_and_table_spans() {
    let doc =
        Buffer::new("- code\n  ```\n  literal\n  ```\n- table\n  |a|b|\n  |:-|--|\n  |1|2|".into());
    let layout = doc.layout(2..3, Some(6));
    for i in 0..8 {
        assert_eq!(layout.row(i).preview.is_none(), i != 0 && i != 4);
    }
}

#[test]
fn quotes_edit_per_line_except_for_code_and_tables() {
    let doc = Buffer::new(
        "> first\n> > nested\n> > next\n> ```\n> literal\n> ```\n> |a|b|\n> |:-|--|\n> |1|2|\n> last".into(),
    );
    let layout = doc.layout(1..2, Some(2));
    for i in [0, 1, 2, 9] {
        assert_eq!(layout.row(i).index, i);
        assert_eq!(layout.row(i).group, None);
    }
    assert_eq!(layout.row(3).line_numbers(), "4\n5\n6");
    assert_eq!(layout.row(6).line_numbers(), "7\n8\n9");
}
