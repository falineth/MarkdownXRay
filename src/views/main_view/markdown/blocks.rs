// Adapted from prompt-ui/src/components/markdown/lib.rs. The editor records
// consumed lines before grouping list items so every row remains addressable.
#[derive(Clone, PartialEq)]
pub enum MarkdownBlock {
    Heading(u8, String),
    BlankLine(),
    HorizontalRule(),
    UnorderedListItem(String, String),
    OrderedListItem(String, String),
    BlockQuote(String),
    Paragraph(String),
    Table(Vec<Vec<String>>),
    CodeBlock(Vec<String>),
}

pub(super) fn read_next_block(line: String, lines: &mut Vec<String>) -> Result<(), MarkdownBlock> {
    let line = as_blank_line(line)?;
    let line = as_unordered_list(line, lines)?;
    let line = as_heading_block(line, lines)?;
    let line = as_table_block(line, lines)?;
    let line = as_horizontal_rule(line)?;
    let line = as_blockquote(line, lines)?;
    let line = as_ordered_list(line, lines)?;
    let line = as_codeblock(line, lines)?;
    Err(MarkdownBlock::Paragraph(line))
}

fn as_blank_line(line: String) -> Result<String, MarkdownBlock> {
    if line.is_empty() {
        return Err(MarkdownBlock::BlankLine());
    }

    Ok(line)
}

fn as_heading_block(line: String, lines: &mut Vec<String>) -> Result<String, MarkdownBlock> {
    if let Some(heading_text) = line.strip_prefix("# ") {
        return Err(MarkdownBlock::Heading(1, heading_text.trim().to_string()));
    }

    if let Some(heading_text) = line.strip_prefix("## ") {
        return Err(MarkdownBlock::Heading(2, heading_text.trim().to_string()));
    }

    if let Some(heading_text) = line.strip_prefix("### ") {
        return Err(MarkdownBlock::Heading(3, heading_text.trim().to_string()));
    }

    if let Some(heading_text) = line.strip_prefix("#### ") {
        return Err(MarkdownBlock::Heading(4, heading_text.trim().to_string()));
    }

    if let Some(heading_text) = line.strip_prefix("##### ") {
        return Err(MarkdownBlock::Heading(5, heading_text.trim().to_string()));
    }

    if let Some(heading_text) = line.strip_prefix("###### ") {
        return Err(MarkdownBlock::Heading(6, heading_text.trim().to_string()));
    }

    if let Some(next_line) = lines.pop() {
        if !next_line.is_empty() && next_line.as_bytes().iter().all(|&byte| byte == b'=') {
            return Err(MarkdownBlock::Heading(1, line));
        }

        if !next_line.is_empty() && next_line.as_bytes().iter().all(|&byte| byte == b'-') {
            return Err(MarkdownBlock::Heading(2, line));
        }

        lines.push(next_line);
    }

    Ok(line)
}

fn as_table_block(line: String, lines: &mut Vec<String>) -> Result<String, MarkdownBlock> {
    if !line.starts_with("|") || !line.ends_with("|") {
        return Ok(line);
    }

    let pipe_count = line.as_bytes().iter().filter(|&&c| c == b'|').count();

    if pipe_count < 3 {
        return Ok(line);
    }

    let row = line
        .split("|")
        .skip(1)
        .take(pipe_count - 1)
        .map(|cell| cell.to_string())
        .collect::<Vec<_>>();

    let column_count = row.len();

    let Some(header_marker_line) = lines.pop() else {
        return Ok(line);
    };

    if !header_marker_line.starts_with("|") || !header_marker_line.ends_with("|") {
        lines.push(header_marker_line);
        return Ok(line);
    }

    if header_marker_line
        .as_bytes()
        .iter()
        .filter(|&&c| c == b'|')
        .count()
        != column_count + 1
    {
        lines.push(header_marker_line);
        return Ok(line);
    }

    if !header_marker_line
        .split("|")
        .skip(1)
        .take(column_count)
        .all(|cell| {
            let bytes = cell.trim().as_bytes();
            (bytes.first() == Some(&b'-') || bytes.first() == Some(&b':'))
                && bytes.iter().skip(1).all(|&byte| byte == b'-')
        })
    {
        lines.push(header_marker_line);
        return Ok(line);
    }

    let mut table_rows: Vec<Vec<String>> = Vec::default();
    table_rows.push(row);

    while let Some(next_line) = lines.pop() {
        if !next_line.starts_with("|") || !next_line.ends_with("|") {
            lines.push(next_line);
            return Err(MarkdownBlock::Table(table_rows));
        }

        if next_line.as_bytes().iter().filter(|&&c| c == b'|').count() != column_count + 1 {
            lines.push(next_line);
            return Err(MarkdownBlock::Table(table_rows));
        }

        let next_row = next_line
            .split("|")
            .skip(1)
            .take(column_count)
            .map(|cell| cell.to_string())
            .collect::<Vec<_>>();
        table_rows.push(next_row);
    }

    Err(MarkdownBlock::Table(table_rows))
}

fn as_horizontal_rule(line: String) -> Result<String, MarkdownBlock> {
    if line.len() > 2
        && (line.as_bytes().iter().all(|&byte| byte == b'-')
            || line.as_bytes().iter().all(|&byte| byte == b'*'))
    {
        return Err(MarkdownBlock::HorizontalRule());
    }

    Ok(line)
}

fn as_unordered_list(line: String, lines: &mut Vec<String>) -> Result<String, MarkdownBlock> {
    let no_indenting = line.trim_start();

    if no_indenting == "-" {
        return Err(MarkdownBlock::UnorderedListItem(
            String::default(),
            String::default(),
        ));
    }

    if let Some(text) = no_indenting
        .strip_prefix("- ")
        .or_else(|| no_indenting.strip_prefix("* "))
    {
        let mut nested_lines = Vec::new();

        let indent_level = line.len() - text.len();

        while let Some(next_line) = lines.pop() {
            let next_line_start = next_line
                .as_bytes()
                .iter()
                .take(indent_level)
                .cloned()
                .collect::<Vec<_>>();

            if next_line_start.len() != indent_level
                || !next_line_start.iter().all(u8::is_ascii_whitespace)
            {
                lines.push(next_line);
                break;
            }

            let Ok(next_line_start) = std::str::from_utf8(&next_line_start) else {
                lines.push(next_line);
                break;
            };

            let Some(next_line_content) = next_line.strip_prefix(next_line_start) else {
                lines.push(next_line);
                break;
            };

            nested_lines.push(next_line_content.to_string());
        }

        return Err(MarkdownBlock::UnorderedListItem(
            text.to_string(),
            nested_lines.join("\n"),
        ));
    }

    Ok(line)
}

fn as_ordered_list(line: String, lines: &mut Vec<String>) -> Result<String, MarkdownBlock> {
    let no_indenting = line.trim_start();

    let content_indenting_level = 1 + line.len() - no_indenting.len();

    let mut byte_iter = no_indenting.as_bytes().iter().copied();

    while let Some(byte) = byte_iter.next() {
        if byte.is_ascii_digit() {
            continue;
        }

        if (byte == b'.' || byte == b')') && byte_iter.next() == Some(b' ') {
            let remaining_bytes = byte_iter.collect::<Vec<_>>();

            if let Ok(remaining_text) = String::from_utf8(remaining_bytes) {
                let mut nested_lines = Vec::new();

                while let Some(next_line) = lines.pop() {
                    if next_line.as_bytes().iter().all(u8::is_ascii_whitespace) {
                        nested_lines.push(next_line);
                        continue;
                    }

                    let next_line_start = next_line
                        .as_bytes()
                        .iter()
                        .take(content_indenting_level)
                        .cloned()
                        .collect::<Vec<_>>();

                    if next_line_start.len() != content_indenting_level
                        || !next_line_start.iter().all(u8::is_ascii_whitespace)
                    {
                        lines.push(next_line);
                        break;
                    }

                    let Ok(next_line_start) = std::str::from_utf8(&next_line_start) else {
                        lines.push(next_line);
                        break;
                    };

                    let Some(next_line_content) = next_line.strip_prefix(next_line_start) else {
                        lines.push(next_line);
                        break;
                    };

                    nested_lines.push(next_line_content.to_string());
                }

                return Err(MarkdownBlock::OrderedListItem(
                    remaining_text,
                    nested_lines.join("\n"),
                ));
            }
        }

        break;
    }

    Ok(line)
}

fn as_blockquote(line: String, lines: &mut Vec<String>) -> Result<String, MarkdownBlock> {
    let Some(text) = line.strip_prefix("> ") else {
        return Ok(line);
    };

    let mut quote_lines = vec![text.to_string()];

    while let Some(next_line) = lines.pop() {
        let Some(next_quote_line) = next_line.strip_prefix("> ") else {
            lines.push(next_line);
            break;
        };

        quote_lines.push(next_quote_line.to_string());
    }

    Err(MarkdownBlock::BlockQuote(quote_lines.join("\n")))
}

fn as_codeblock(line: String, lines: &mut Vec<String>) -> Result<String, MarkdownBlock> {
    if !line.trim_start().starts_with("```") {
        return Ok(line);
    }

    let mut code_lines: Vec<String> = Vec::default();

    while let Some(next_line) = lines.pop() {
        if next_line.trim_start().starts_with("```") {
            break;
        }

        code_lines.push(next_line);
    }

    Err(MarkdownBlock::CodeBlock(code_lines))
}
