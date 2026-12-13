// Inline parsing and its regression tests come from prompt-ui/src/components/markdown/span/lib.rs.
#[derive(Clone, PartialEq, Debug)]
pub enum SpanPart {
    Text(String),
    Italic(Vec<SpanPart>),
    Bold(Vec<SpanPart>),
    #[allow(unused)]
    BoldItalic(Vec<SpanPart>),
    Code(String),
}

pub fn process_markdown_span(markdown: &str) -> Vec<SpanPart> {
    process_span(markdown.chars().collect())
}

pub fn process_span(mut contained_chars: Vec<char>) -> Vec<SpanPart> {
    contained_chars.reverse();

    let mut parts_list: Vec<SpanPart> = Vec::default();

    let mut plain_characters: Vec<char> = Vec::default();

    while let Some(current_char) = contained_chars.pop() {
        if !matches!(current_char, '`' | '*' | '_') {
            plain_characters.push(current_char);
            continue;
        }

        if current_char == '`' {
            if let Some(code_span) = process_code_span(&mut contained_chars) {
                if !plain_characters.is_empty() {
                    parts_list.push(SpanPart::Text(plain_characters.iter().collect()));
                    plain_characters.clear();
                }

                parts_list.push(code_span);
                continue;
            }

            plain_characters.push(current_char);
            continue;
        }

        let Some(next_char) = contained_chars.pop() else {
            plain_characters.push(current_char);
            continue;
        };

        if next_char != current_char {
            contained_chars.push(next_char);
            if let Some(emphasis_span) = process_italic_span(current_char, &mut contained_chars) {
                if !plain_characters.is_empty() {
                    parts_list.push(SpanPart::Text(plain_characters.iter().collect()));
                    plain_characters.clear();
                }
                parts_list.push(emphasis_span);
                continue;
            }

            plain_characters.push(current_char);
            continue;
        }

        let Some(next_next_char) = contained_chars.pop() else {
            plain_characters.push(current_char);
            contained_chars.push(next_char);
            continue;
        };

        if next_next_char != current_char {
            contained_chars.push(next_next_char);
            if let Some(bold_span) = process_bold_span(current_char, &mut contained_chars) {
                if !plain_characters.is_empty() {
                    parts_list.push(SpanPart::Text(plain_characters.iter().collect()));
                    plain_characters.clear();
                }
                parts_list.push(bold_span);
                continue;
            }

            plain_characters.push(current_char);
            contained_chars.push(current_char);
            continue;
        }

        let Some(next_next_next_char) = contained_chars.pop() else {
            plain_characters.push(current_char);
            contained_chars.push(next_next_char);
            contained_chars.push(next_char);
            continue;
        };

        if next_next_next_char != current_char {
            contained_chars.push(next_next_next_char);

            if let Some(bold_italic_span) =
                process_bold_italic_span(current_char, &mut contained_chars)
            {
                if !plain_characters.is_empty() {
                    parts_list.push(SpanPart::Text(plain_characters.iter().collect()));
                    plain_characters.clear();
                }
                parts_list.push(bold_italic_span);
                continue;
            }

            plain_characters.push(current_char);
            contained_chars.push(next_next_char);
            contained_chars.push(next_char);
            continue;
        }

        plain_characters.push(current_char);
        contained_chars.push(next_next_next_char);
        contained_chars.push(next_next_char);
        contained_chars.push(next_char);
    }

    if !plain_characters.is_empty() {
        parts_list.push(SpanPart::Text(plain_characters.iter().collect()));
    }

    parts_list
}

fn process_code_span(contained_chars: &mut Vec<char>) -> Option<SpanPart> {
    let mut code_characters: Vec<char> = Vec::default();

    while let Some(next_char) = contained_chars.pop() {
        if next_char == '`' {
            return Some(SpanPart::Code(code_characters.iter().collect()));
        }

        code_characters.push(next_char);
    }

    while let Some(returned_char) = code_characters.pop() {
        contained_chars.push(returned_char);
    }

    None
}

fn process_italic_span(delimiter_char: char, char_list: &mut Vec<char>) -> Option<SpanPart> {
    let mut contained_chars: Vec<char> = Vec::default();

    while let Some(next_char) = char_list.pop() {
        if next_char != delimiter_char {
            contained_chars.push(next_char);
            continue;
        }

        let Some(after_char) = char_list.pop() else {
            return Some(SpanPart::Italic(process_span(contained_chars)));
        };

        if delimiter_char != after_char {
            char_list.push(after_char);
            return Some(SpanPart::Italic(process_span(contained_chars)));
        }

        let Some(after_after_char) = char_list.pop() else {
            char_list.push(after_char);
            char_list.push(next_char);

            while let Some(returned_char) = contained_chars.pop() {
                char_list.push(returned_char);
            }

            return None;
        };

        if delimiter_char == after_after_char {
            contained_chars.push(after_after_char);
            contained_chars.push(after_char);
            return Some(SpanPart::Italic(process_span(contained_chars)));
        }

        contained_chars.push(next_char);
        contained_chars.push(after_char);
        char_list.push(after_after_char);
    }

    while let Some(returned_char) = contained_chars.pop() {
        char_list.push(returned_char);
    }
    None
}

fn process_bold_span(delimiter_char: char, char_list: &mut Vec<char>) -> Option<SpanPart> {
    let mut contained_chars: Vec<char> = Vec::default();

    while let Some(next_char) = char_list.pop() {
        if next_char != delimiter_char {
            contained_chars.push(next_char);
            continue;
        }

        let Some(after_char) = char_list.pop() else {
            char_list.push(next_char);

            while let Some(returned_char) = contained_chars.pop() {
                char_list.push(returned_char);
            }

            return None;
        };

        if delimiter_char != after_char {
            contained_chars.push(next_char);
            char_list.push(after_char);
            continue;
        }

        let Some(after_after_char) = char_list.pop() else {
            return Some(SpanPart::Bold(process_span(contained_chars)));
        };

        if delimiter_char == after_after_char {
            contained_chars.push(after_after_char);
            return Some(SpanPart::Bold(process_span(contained_chars)));
        }

        char_list.push(after_after_char);
        return Some(SpanPart::Bold(process_span(contained_chars)));
    }

    while let Some(returned_char) = contained_chars.pop() {
        char_list.push(returned_char);
    }

    None
}

fn process_bold_italic_span(delimiter_char: char, char_list: &mut Vec<char>) -> Option<SpanPart> {
    let mut contained_chars: Vec<char> = Vec::default();

    let mut contains_italic = false;

    let mut contains_bold = false;

    while let Some(next_char) = char_list.pop() {
        if next_char != delimiter_char {
            contained_chars.push(next_char);
            continue;
        }

        let Some(after_char) = char_list.pop() else {
            if contains_bold {
                contained_chars.insert(0, delimiter_char);
                contained_chars.insert(0, delimiter_char);
                return Some(SpanPart::Italic(process_span(contained_chars)));
            }

            char_list.push(next_char);

            while let Some(returned_char) = contained_chars.pop() {
                char_list.push(returned_char);
            }

            return None;
        };

        if delimiter_char != after_char {
            if contains_bold {
                char_list.push(after_char);

                contained_chars.insert(0, delimiter_char);
                contained_chars.insert(0, delimiter_char);
                return Some(SpanPart::Italic(process_span(contained_chars)));
            }

            contains_italic = true;
            contained_chars.push(next_char);
            char_list.push(after_char);
            continue;
        }

        let Some(after_after_char) = char_list.pop() else {
            if contains_italic {
                contained_chars.insert(0, delimiter_char);
                return Some(SpanPart::Bold(process_span(contained_chars)));
            }

            char_list.push(after_char);
            char_list.push(next_char);

            while let Some(returned_char) = contained_chars.pop() {
                char_list.push(returned_char);
            }

            return None;
        };

        if delimiter_char != after_after_char {
            if contains_italic {
                char_list.push(after_after_char);

                contained_chars.insert(0, delimiter_char);
                return Some(SpanPart::Bold(process_span(contained_chars)));
            }

            contains_bold = true;
            contained_chars.push(next_char);
            contained_chars.push(after_char);
            char_list.push(after_after_char);
            continue;
        }

        return Some(SpanPart::BoldItalic(process_span(contained_chars)));
    }

    while let Some(returned_char) = contained_chars.pop() {
        char_list.push(returned_char);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn just_text() {
        let parts = process_markdown_span("one two three");
        assert_eq!(format!("{parts:?}"), r#"[Text("one two three")]"#);
    }

    #[test]
    fn just_single_star() {
        let parts = process_markdown_span("*");
        assert_eq!(format!("{parts:?}"), r#"[Text("*")]"#);
    }

    #[test]
    fn just_double_star() {
        let parts = process_markdown_span("**");
        assert_eq!(format!("{parts:?}"), r#"[Text("**")]"#);
    }

    #[test]
    fn code_start() {
        let parts = process_markdown_span("`one` two three");
        assert_eq!(format!("{parts:?}"), r#"[Code("one"), Text(" two three")]"#);
    }

    #[test]
    fn code_middle() {
        let parts = process_markdown_span("one `two` three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one "), Code("two"), Text(" three")]"#
        );
    }

    #[test]
    fn code_end() {
        let parts = process_markdown_span("one two `three`");
        assert_eq!(format!("{parts:?}"), r#"[Text("one two "), Code("three")]"#);
    }

    #[test]
    fn italic_start() {
        let parts = process_markdown_span("*one* two three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Italic([Text("one")]), Text(" two three")]"#
        );
    }

    #[test]
    fn italic_middle() {
        let parts = process_markdown_span("one *two* three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one "), Italic([Text("two")]), Text(" three")]"#
        );
    }

    #[test]
    fn italic_end() {
        let parts = process_markdown_span("one two *three*");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one two "), Italic([Text("three")])]"#
        );
    }

    #[test]
    fn bold_start() {
        let parts = process_markdown_span("**one** two three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Bold([Text("one")]), Text(" two three")]"#
        );
    }

    #[test]
    fn bold_middle() {
        let parts = process_markdown_span("one **two** three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one "), Bold([Text("two")]), Text(" three")]"#
        );
    }

    #[test]
    fn bold_end() {
        let parts = process_markdown_span("one two **three**");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one two "), Bold([Text("three")])]"#
        );
    }

    #[test]
    fn nested_italic_bold_middle() {
        let parts = process_markdown_span("*one **two** three*");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Italic([Text("one "), Bold([Text("two")]), Text(" three")])]"#
        );
    }

    #[test]
    fn nested_bold_italic_middle() {
        let parts = process_markdown_span("**one *two* three**");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Bold([Text("one "), Italic([Text("two")]), Text(" three")])]"#
        );
    }

    #[test]
    fn nested_italic_bold_end() {
        let parts = process_markdown_span("*one **two three***");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Italic([Text("one "), Bold([Text("two three")])])]"#
        );
    }

    #[test]
    fn nested_italic_bold_bold_end() {
        let parts = process_markdown_span("*one **two** three **four***");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Italic([Text("one "), Bold([Text("two")]), Text(" three "), Bold([Text("four")])])]"#
        );
    }

    #[test]
    fn nested_bold_italic_end() {
        let parts = process_markdown_span("**one *two three***");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Bold([Text("one "), Italic([Text("two three")])])]"#
        );
    }

    #[test]
    fn nested_bold_italic_italic_end() {
        let parts = process_markdown_span("**one *two* three *four***");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Bold([Text("one "), Italic([Text("two")]), Text(" three "), Italic([Text("four")])])]"#
        );
    }

    #[test]
    fn nested_italic_bold_start() {
        let parts = process_markdown_span("***one two** three* four");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Italic([Bold([Text("one two")]), Text(" three")]), Text(" four")]"#
        );
    }

    #[test]
    fn nested_italic_bold_start_till_end() {
        let parts = process_markdown_span("***one two** three*");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Italic([Bold([Text("one two")]), Text(" three")])]"#
        );
    }

    #[test]
    fn nested_bold_italic_start() {
        let parts = process_markdown_span("***one two* three** four");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Bold([Italic([Text("one two")]), Text(" three")]), Text(" four")]"#
        );
    }

    #[test]
    fn nested_bold_italic_start_till_end() {
        let parts = process_markdown_span("***one two* three**");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Bold([Italic([Text("one two")]), Text(" three")])]"#
        );
    }

    #[test]
    fn italic_bold_start() {
        let parts = process_markdown_span("***one two*** three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[BoldItalic([Text("one two")]), Text(" three")]"#
        );
    }

    #[test]
    fn italic_bold_middle() {
        let parts = process_markdown_span("one ***two*** three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one "), BoldItalic([Text("two")]), Text(" three")]"#
        );
    }

    #[test]
    fn italic_bold_end() {
        let parts = process_markdown_span("one ***two three***");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one "), BoldItalic([Text("two three")])]"#
        );
    }

    #[test]
    fn no_close_code() {
        let parts = process_markdown_span("one`two");
        assert_eq!(format!("{parts:?}"), r#"[Text("one`two")]"#);
    }

    #[test]
    fn no_close_italic() {
        let parts = process_markdown_span("one*two");
        assert_eq!(format!("{parts:?}"), r#"[Text("one*two")]"#);
    }

    #[test]
    fn no_close_bold() {
        let parts = process_markdown_span("one**two");
        assert_eq!(format!("{parts:?}"), r#"[Text("one**two")]"#);
    }

    #[test]
    fn no_close_bold_italic() {
        let parts = process_markdown_span("one***two");
        assert_eq!(format!("{parts:?}"), r#"[Text("one***two")]"#);
    }

    #[test]
    fn lesser_close_at_end_bold() {
        let parts = process_markdown_span("one **two*");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one *"), Italic([Text("two")])]"#
        );
    }

    #[test]
    fn lesser_close_at_end_bold_italic() {
        let parts = process_markdown_span("one ***two**");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one *"), Bold([Text("two")])]"#
        );
    }

    #[test]
    fn excessive_stars() {
        let parts = process_markdown_span("one ****two**** three");
        assert_eq!(
            format!("{parts:?}"),
            r#"[Text("one *"), BoldItalic([Text("two")]), Text("* three")]"#
        );
    }
}
