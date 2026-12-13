use std::ops::Range;

use super::markdown::{parse, Preview};

const PAD: usize = 18;

struct Row {
    byte: usize,
    utf16: usize,
    top: usize,
    preview: Preview,
}

pub(super) struct Buffer {
    pub text: String,
    pub words: usize,
    pub height: usize,
    rows: Vec<Row>,
}

impl Buffer {
    pub fn new(text: String) -> Self {
        let mut rows = Vec::new();
        let (mut byte, mut utf16, mut top) = (0, 0, PAD);
        let previews = parse(&text);
        for (line, preview) in text.split('\n').zip(previews) {
            let height = preview.height();
            rows.push(Row {
                byte,
                utf16,
                top,
                preview,
            });
            top += height;
            byte += line.len() + 1;
            utf16 += line.encode_utf16().count() + 1;
        }
        let words = text
            .split_whitespace()
            .filter(|word| word.contains(char::is_alphanumeric))
            .count();
        Self {
            text,
            words,
            height: top + PAD,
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

    pub fn preview(&self, index: usize) -> &Preview {
        &self.rows[index].preview
    }

    pub fn top(&self, index: usize) -> usize {
        self.rows[index].top
    }

    pub fn start(&self, index: usize) -> usize {
        self.rows[index].utf16
    }

    // Textarea selections count UTF-16 units, Rust strings use byte offsets.
    pub fn row_at(&self, position: usize) -> usize {
        self.rows.partition_point(|row| row.utf16 <= position) - 1
    }

    pub fn visible(&self, top: usize, height: usize) -> Range<usize> {
        let first = self
            .rows
            .partition_point(|row| row.top <= top)
            .saturating_sub(3);
        let end = self.rows.partition_point(|row| row.top < top + height);
        first..(end + 2).min(self.len())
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
fn layout_is_independent_of_selection_and_fenced_markdown() {
    let doc = Buffer::new("# Title\n```md\n# literal\n```\n## End".into());
    assert!(matches!(doc.preview(2), Preview::Code(_)));
    assert!(matches!(doc.preview(4), Preview::Heading(2, _)));
    assert_eq!(doc.top(4), PAD + 48 + 3 * 26);
    assert_eq!(doc.height, doc.top(4) + 40 + PAD);
}

#[test]
fn bounds_rendering_to_viewport() {
    let doc = Buffer::new("# Title\nline\n".repeat(10_000));
    assert_eq!(doc.visible(doc.top(500), 74), 498..504);
    assert_eq!(doc.visible(doc.height - 100, 100).end, doc.len());
}
