use std::cell::OnceCell;
use std::fmt::Write;
use std::ops::Range;

use crate::views::main_view::markdown::{self, Preview};
use crate::views::main_view::spelling::{self, Checker, Misspelling};

const PAD: usize = 18;

pub struct Buffer {
    pub text: String,
    pub words: usize,
    height: usize,
    source_height: usize,
    blocks: Vec<Block>,
    rows: Vec<Row>,
}

struct Block {
    lines: Range<usize>,
    top: usize,
    source_top: usize,
    height: usize,
    preview: Preview,
}

struct Row {
    byte: usize,
    utf16: usize,
    block: usize,
    errors: OnceCell<Vec<Misspelling>>,
}

impl Buffer {
    pub fn new(text: String) -> Self {
        let mut rows = Vec::new();
        let (mut byte, mut utf16, mut top) = (0, 0, PAD);
        let mut source_top = PAD;
        let mut blocks = Vec::new();
        let mut lines = text.split('\n');

        for (count, preview) in markdown::parse(&text) {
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

        Buffer {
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

        return &self.text[self.rows[index].byte..end];
    }

    pub fn clear_spelling(&mut self) {
        for row in &mut self.rows {
            row.errors.take();
        }
    }

    pub fn errors(&self, index: usize, checker: &Checker) -> &[Misspelling] {
        let row = &self.rows[index];

        if matches!(self.blocks[row.block].preview, Preview::Code(..)) {
            return &[];
        }

        return row
            .errors
            .get_or_init(|| spelling::errors(self.line(index), checker));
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

pub struct Layout<'a> {
    doc: &'a Buffer,
    selected: Range<usize>,
    hover: Option<usize>,
}

pub struct DisplayRow<'a> {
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

        return source as isize - preview as isize;
    }

    fn top(&self, i: usize) -> usize {
        let base = self.doc.blocks.get(i).map_or(self.doc.height, |b| b.top);

        let mut shift = self.delta(i.clamp(self.selected.start, self.selected.end))
            - self.delta(self.selected.start);

        if let Some(h) = self.hover.filter(|&h| h < i) {
            shift += self.delta(h + 1) - self.delta(h);
        }

        return base.checked_add_signed(shift).unwrap();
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
            return DisplayRow {
                index,
                top: self.top(i) + (index - block.lines.start) * LINE_HEIGHT,
                height: LINE_HEIGHT,
                group,
                count: 1,
                preview: None,
            };
        }

        return DisplayRow {
            index: block.lines.start,
            top: self.top(i),
            height: block.height,
            group,
            count: block.lines.len(),
            preview: Some(&block.preview),
        };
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

            return Some(row);
        })
    }
}
