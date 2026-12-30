//! Markup parsing, inline delimiters, and block/container boundaries.

use super::expressions::ArgumentListKind;
use super::{Call, Diagnostic, MAXIMUM_DEPTH, Node, NodeKind, Parser, Span};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MarkupBoundary {
    Source,
    TableCell,
    Body,
    BracedBody,
    Delimited(&'static str),
    Line,
    ListItem { marker_column: usize },
}

/// What the innermost block allows of the text between two inline markers.
#[derive(Clone, Copy)]
pub(super) enum InlineExtent {
    Paragraph,
    Line,
    ListItem { marker_column: usize },
}

impl Parser<'_> {
    pub(super) fn parse_markup(
        &mut self,
        boundary: MarkupBoundary,
    ) -> Result<Vec<Node>, Diagnostic> {
        self.enter_nested_construct()?;
        let previous_delimiter = self.closing_delimiter;
        self.closing_delimiter = match boundary {
            MarkupBoundary::Body => Some(']'),
            MarkupBoundary::BracedBody => Some('}'),
            MarkupBoundary::Source => None,
            _ => previous_delimiter,
        };
        let previous_extent = self.inline_extent;
        self.inline_extent = match boundary {
            MarkupBoundary::Source | MarkupBoundary::Body | MarkupBoundary::BracedBody => {
                InlineExtent::Paragraph
            }
            MarkupBoundary::Line | MarkupBoundary::TableCell => InlineExtent::Line,
            MarkupBoundary::ListItem { marker_column } => InlineExtent::ListItem { marker_column },
            MarkupBoundary::Delimited(_) => previous_extent,
        };
        let mut nodes = Vec::new();
        let content_start = self.position;
        let mut continuation_start = false;
        loop {
            if boundary == MarkupBoundary::BracedBody && self.peek_character() == Some('}') {
                self.advance_character();
                break;
            }
            if boundary == MarkupBoundary::Body && self.peek_character() == Some(']') {
                self.advance_character();
                break;
            }
            match boundary {
                MarkupBoundary::Delimited(marker)
                    if self.starts_with(marker)
                        && !(matches!(marker, "*" | "_")
                            && self.marker_run(self.position) == 2) =>
                {
                    self.position += marker.len();
                    break;
                }
                _ => {}
            }
            if boundary == MarkupBoundary::Line
                && (matches!(self.peek_character(), None | Some('\r' | '\n'))
                    || self.peek_character() == self.closing_delimiter)
            {
                break;
            }
            let Some(mut character) = self.peek_character() else {
                if boundary == MarkupBoundary::BracedBody {
                    return Err(self.error("missing closing '}' for iteration body"));
                }
                if boundary == MarkupBoundary::Body {
                    return Err(self.error("missing closing ']' for content body"));
                }
                if let MarkupBoundary::Delimited(_) = boundary {
                    return Err(self.unclosed_marker());
                }
                break;
            };
            let start = self.position;
            if matches!(boundary, MarkupBoundary::Delimited(_)) && self.ends_inline_content() {
                return Err(self.unclosed_marker());
            }
            if let MarkupBoundary::ListItem { marker_column } = boundary {
                if Some(character) == self.closing_delimiter {
                    break;
                }
                if matches!(character, '\r' | '\n') {
                    let Some(paragraph_break) = self.consume_list_continuation(marker_column)
                    else {
                        break;
                    };
                    nodes.push(Node {
                        kind: if paragraph_break {
                            NodeKind::ParagraphBreak
                        } else {
                            NodeKind::LineBreak { hard: false }
                        },
                        span: self.span(start),
                    });
                    continuation_start = true;
                    continue;
                }
            }
            if (matches!(
                boundary,
                MarkupBoundary::Source | MarkupBoundary::Body | MarkupBoundary::BracedBody
            ) && (self.is_at_line_start() || start == content_start))
                || continuation_start
            {
                continuation_start = false;
                self.skip_horizontal_whitespace();
                if let Some(node) = self.parse_code_fence() {
                    nodes.push(node);
                    continue;
                }
                if let Some(node) = self.parse_footnote_definition()? {
                    nodes.push(node);
                    continue;
                }
                if let Some(node) = self.parse_markdown_table()? {
                    nodes.push(node);
                    continue;
                }
                if let Some(node) = self.parse_underlined_heading()? {
                    nodes.push(node);
                    continue;
                }
                let line = self.source[self.position..]
                    .split(|character| {
                        matches!(character, '\r' | '\n')
                            || Some(character) == self.closing_delimiter
                    })
                    .next()
                    .unwrap_or_default();
                let trimmed = line.trim_end();
                let marker = trimmed.as_bytes().first().copied();
                if trimmed.len() >= 3
                    && matches!(marker, Some(b'-' | b'*' | b'_' | b'+'))
                    && trimmed.bytes().all(|byte| Some(byte) == marker)
                {
                    self.position += line.len();
                    nodes.push(Node {
                        kind: if marker == Some(b'+') {
                            NodeKind::PageBreak
                        } else {
                            NodeKind::Divider
                        },
                        span: self.span(start),
                    });
                    continue;
                }
                if let Some(node) = self.parse_heading()? {
                    nodes.push(node);
                    continue;
                }
                if let Some(node) = self.parse_list_item()? {
                    nodes.push(node);
                    continue;
                }
                if let Some(node) = self.parse_blockquote()? {
                    nodes.push(node);
                    continue;
                }
                if self.peek_character() == Some('#') {
                    character = '#';
                } else {
                    self.position = start;
                }
            }
            if matches!(character, '$' | '\\')
                && let Some(node) = self.parse_math()
            {
                nodes.push(node);
                continue;
            }
            if self.starts_with("![")
                && let Some(node) = self.parse_markdown_image()
            {
                nodes.push(node);
                continue;
            }
            if character == '['
                && let Some(node) = self.parse_footnote_reference()
            {
                nodes.push(node);
                continue;
            }
            if character == '['
                && let Some(node) = self.parse_markdown_link()
            {
                nodes.push(node);
                continue;
            }
            if matches!(character, '<' | 'h')
                && let Some(node) = self.parse_autolink()
            {
                nodes.push(node);
                continue;
            }
            match character {
                '\r' | '\n' => {
                    self.consume_line_ending();
                    let after_first = self.position;
                    self.skip_horizontal_whitespace();
                    if matches!(self.peek_character(), Some('\r' | '\n')) {
                        self.consume_line_ending();
                        self.skip_horizontal_whitespace();
                        nodes.push(Node {
                            kind: NodeKind::ParagraphBreak,
                            span: self.span(start),
                        });
                    } else {
                        self.position = after_first;
                        let hard = if let Some(Node {
                            kind: NodeKind::Text(text),
                            ..
                        }) = nodes.last_mut()
                        {
                            text.ends_with("  ")
                        } else {
                            false
                        };
                        nodes.push(Node {
                            kind: NodeKind::LineBreak { hard },
                            span: self.span(start),
                        });
                    }
                }
                '#' => {
                    self.advance_character();
                    let name = self.parse_path()?;
                    if self.peek_character() == Some('-') {
                        return Err(self.error("names use underscores, not hyphens"));
                    }
                    if matches!(name.as_str(), "if" | "for") {
                        nodes.push(self.parse_control(&name, start)?);
                        continue;
                    }
                    if name == "set" {
                        self.skip_horizontal_whitespace();
                        let target = self.parse_path()?;
                        if target.contains('.') || self.peek_character() == Some('-') {
                            return Err(self.error("set requires an element name with underscores"));
                        }
                        self.skip_horizontal_whitespace();
                        if self.peek_character() != Some('(') {
                            return Err(self.error("set requires named properties in parentheses"));
                        }
                        let arguments = self.parse_arguments(ArgumentListKind::Call)?;
                        if self.peek_character() == Some('[') {
                            return Err(self.error("set does not accept a content body"));
                        }
                        nodes.push(Node {
                            kind: NodeKind::Set(Call {
                                from_markdown: false,
                                name: target,
                                arguments,
                                bodies: Vec::new(),
                            }),
                            span: self.span(start),
                        });
                        continue;
                    }
                    if name == "function" {
                        nodes.push(self.parse_function(start)?);
                        continue;
                    }
                    let style_arguments = self.parse_style_arguments(&name)?;
                    let has_arguments =
                        style_arguments.is_some() || self.peek_character() == Some('(');
                    let arguments = match style_arguments {
                        Some(arguments) => arguments,
                        None if has_arguments => self.parse_arguments(ArgumentListKind::Call)?,
                        None => Vec::new(),
                    };
                    let mut bodies = Vec::new();
                    while self.peek_character() == Some('[') {
                        self.advance_character();
                        bodies.push(if name == "link" {
                            self.parse_link_text()?
                        } else {
                            self.parse_markup(MarkupBoundary::Body)?
                        });
                    }
                    let kind = if has_arguments || !bodies.is_empty() {
                        NodeKind::Call(Call {
                            from_markdown: false,
                            name,
                            arguments,
                            bodies,
                        })
                    } else {
                        NodeKind::Reference(name)
                    };
                    nodes.push(Node {
                        kind,
                        span: self.span(start),
                    });
                }
                '*' | '_' | '~' => {
                    if let Some(node) = self.parse_marked_content(character)? {
                        nodes.push(node);
                    } else {
                        // A marker that nothing closes is text.
                        self.advance_character();
                        if character == '~' {
                            nodes.push(Node {
                                kind: NodeKind::Text("~".into()),
                                span: self.span(start),
                            });
                        } else {
                            push_text(&mut nodes, character, self.span(start), self.source);
                        }
                    }
                }
                '`' => {
                    if let Some(node) = self.parse_code_span() {
                        nodes.push(node);
                    } else {
                        self.advance_character();
                        push_text(&mut nodes, character, self.span(start), self.source);
                    }
                }
                '<' => {
                    self.advance_character();
                    nodes.push(Node {
                        kind: NodeKind::Text(character.to_string()),
                        span: self.span(start),
                    });
                }
                '\\' => {
                    self.advance_character();
                    match self.peek_character() {
                        Some('\r' | '\n') => {
                            self.consume_line_ending();
                            nodes.push(Node {
                                kind: NodeKind::LineBreak { hard: true },
                                span: self.span(start),
                            });
                        }
                        Some(value) => {
                            self.advance_character();
                            nodes.push(Node {
                                kind: NodeKind::Text(value.to_string()),
                                span: self.span(start),
                            });
                        }
                        None => push_text(&mut nodes, '\\', self.span(start), self.source),
                    }
                }
                ']' => {
                    self.advance_character();
                    nodes.push(Node {
                        kind: NodeKind::Text("]".into()),
                        span: self.span(start),
                    });
                }
                '$' if super::math::dollar_can_open(self.source, self.position) => {
                    self.advance_character();
                    nodes.push(Node {
                        kind: NodeKind::Text("$".into()),
                        span: self.span(start),
                    });
                }
                _ => {
                    self.advance_character();
                    push_text(&mut nodes, character, self.span(start), self.source);
                }
            }
        }
        self.depth -= 1;
        self.closing_delimiter = previous_delimiter;
        self.inline_extent = previous_extent;
        Ok(nodes)
    }

    /// The content between the markers that begin at the position, or none if no marker closes it
    /// before its block ends.
    fn parse_marked_content(&mut self, character: char) -> Result<Option<Node>, Diagnostic> {
        let is_double = self.marker_run(self.position) >= 2 && !self.emphasis_encloses_strong();
        let marker = match (character, is_double) {
            ('*', true) => "**",
            ('*', false) => "*",
            ('_', true) => "__",
            ('_', false) => "_",
            (_, true) => "~~",
            _ => return Ok(None),
        };
        let start = self.position;
        // Markers that nothing closes may nest without end, which no text means.
        let is_too_deep = self.depth + 1 >= MAXIMUM_DEPTH / 2;
        if is_too_deep || self.unclosed_markers.contains(&(start, marker.len())) {
            return Ok(None);
        }
        let state = (self.depth, self.closing_delimiter, self.inline_extent);
        self.position += marker.len();
        let body = match self.parse_markup(MarkupBoundary::Delimited(marker)) {
            Ok(body) => body,
            Err(diagnostic) if !self.found_unclosed_marker => return Err(diagnostic),
            Err(_) => {
                self.found_unclosed_marker = false;
                // The content is read again, and each marker within it that nothing closes is
                // known by then, so that the time stays bounded.
                self.unclosed_markers.insert((start, marker.len()));
                self.position = start;
                (self.depth, self.closing_delimiter, self.inline_extent) = state;
                return Ok(None);
            }
        };
        let kind = match marker {
            "**" | "__" => NodeKind::Strong(body),
            "~~" => NodeKind::Call(Call {
                from_markdown: true,
                name: "strike".into(),
                arguments: Vec::new(),
                bodies: vec![body],
            }),
            _ => NodeKind::Emphasis(body),
        };
        Ok(Some(Node {
            kind,
            span: self.span(start),
        }))
    }

    fn unclosed_marker(&mut self) -> Diagnostic {
        self.found_unclosed_marker = true;
        self.error("missing closing marker for inline content")
    }

    /// Whether the block that holds inline content ends at the position.
    fn ends_inline_content(&mut self) -> bool {
        let character = self.peek_character();
        if character.is_some() && character == self.closing_delimiter {
            return true;
        }
        if !matches!(character, Some('\r' | '\n')) {
            return false;
        }
        let start = self.position;
        let ends = match self.inline_extent {
            InlineExtent::Line => true,
            InlineExtent::ListItem { marker_column } => {
                self.consume_list_continuation(marker_column) != Some(false)
            }
            InlineExtent::Paragraph => {
                self.consume_line_ending();
                self.skip_horizontal_whitespace();
                matches!(self.peek_character(), None | Some('\r' | '\n'))
            }
        };
        let ends = ends || self.begins_block();
        self.position = start;
        ends
    }

    /// Whether a heading, a quotation, a list item, or a code fence begins at the position.
    fn begins_block(&self) -> bool {
        let line = &self.source[self.position..];
        let is_marked = |rest: &str| rest.starts_with([' ', '\t']);
        let after = |marker: char| line.trim_start_matches(marker);
        let number = line.trim_start_matches(|character: char| character.is_ascii_digit());
        line.starts_with('>')
            || line.starts_with("```")
            || line.starts_with("~~~")
            || (line.starts_with('#') && is_marked(after('#')))
            || line.strip_prefix(['-', '+']).is_some_and(is_marked)
            || (number.len() < line.len() && number.strip_prefix(['.', ')']).is_some_and(is_marked))
    }

    /// The number of equal characters from a position on. Two asterisks within
    /// emphasis begin or end strong text, and do not end the emphasis.
    fn marker_run(&self, position: usize) -> usize {
        let mut characters = self.source[position..].chars();
        let Some(marker) = characters.next() else {
            return 0;
        };
        1 + characters
            .take_while(|character| *character == marker)
            .count()
    }

    /// Whether the three markers at the position open emphasis about strong
    /// text, as in `***a** b*`, for the strong text then ends first.
    fn emphasis_encloses_strong(&self) -> bool {
        if self.marker_run(self.position) != 3 {
            return false;
        }
        let bytes = self.source.as_bytes();
        let marker = bytes[self.position];
        let mut position = self.position + 3;
        while position < bytes.len() {
            if bytes[position] == b'\\' {
                position += 2;
            } else if bytes[position] == marker {
                return self.marker_run(position) == 2;
            } else {
                position += 1;
            }
        }
        false
    }

    fn parse_heading(&mut self) -> Result<Option<Node>, Diagnostic> {
        let start = self.position;
        while self.peek_character() == Some('#') {
            self.advance_character();
        }
        let level = self.position - start;
        if level == 0 || !matches!(self.peek_character(), Some(' ' | '\t')) {
            self.position = start;
            return Ok(None);
        }
        self.skip_horizontal_whitespace();
        let body = self.parse_markup(MarkupBoundary::Line)?;
        Ok(Some(Node {
            kind: NodeKind::Heading {
                level,
                marker: "#".into(),
                body,
            },
            span: self.span(start),
        }))
    }

    fn parse_underlined_heading(&mut self) -> Result<Option<Node>, Diagnostic> {
        let start = self.position;
        let line_end = self.source[start..]
            .find(['\r', '\n'])
            .map(|offset| start + offset)
            .unwrap_or(self.source.len());
        let line = &self.source[start..line_end];
        if line.trim().is_empty()
            || ["#", ">", "```", "~~~", "- ", "+ "]
                .iter()
                .any(|prefix| line.starts_with(prefix))
            || self
                .closing_delimiter
                .is_some_and(|delimiter| line.contains(delimiter))
        {
            return Ok(None);
        }
        let after_digits = line.trim_start_matches(|character: char| character.is_ascii_digit());
        if after_digits.len() != line.len()
            && [". ", ".\t", ") ", ")\t"]
                .iter()
                .any(|sign| after_digits.starts_with(sign))
        {
            return Ok(None);
        }
        let mut delimiter_start = line_end;
        if self.source[delimiter_start..].starts_with("\r\n") {
            delimiter_start += 2;
        } else if delimiter_start < self.source.len() {
            delimiter_start += 1;
        }
        let delimiter_end = self.source[delimiter_start..]
            .find(|character| {
                matches!(character, '\r' | '\n') || Some(character) == self.closing_delimiter
            })
            .map(|offset| delimiter_start + offset)
            .unwrap_or(self.source.len());
        let delimiter = self.source[delimiter_start..delimiter_end].trim();
        let level = match delimiter.as_bytes().first() {
            Some(b'=') if delimiter.len() >= 2 && delimiter.bytes().all(|byte| byte == b'=') => 1,
            Some(b'-') if delimiter.len() >= 2 && delimiter.bytes().all(|byte| byte == b'-') => 2,
            _ => return Ok(None),
        };
        let body = self.parse_markup(MarkupBoundary::Line)?;
        self.position = delimiter_end;
        Ok(Some(Node {
            kind: NodeKind::Heading {
                level,
                marker: "setext".into(),
                body,
            },
            span: self.span(start),
        }))
    }

    fn parse_code_span(&mut self) -> Option<Node> {
        let start = self.position;
        let marker_length = self.source[start..]
            .bytes()
            .take_while(|byte| *byte == b'`')
            .count();
        let marker = &self.source[start..start + marker_length];
        let content_start = start + marker_length;
        let closing = self.source[content_start..].find(marker)? + content_start;
        let mut text = &self.source[content_start..closing];
        if text.len() >= 2
            && text.starts_with(' ')
            && text.ends_with(' ')
            && !text.trim().is_empty()
        {
            text = &text[1..text.len() - 1];
        }
        self.position = closing + marker_length;
        Some(Node {
            kind: NodeKind::Code(text.to_owned()),
            span: self.span(start),
        })
    }

    fn parse_blockquote(&mut self) -> Result<Option<Node>, Diagnostic> {
        if self.peek_character() != Some('>') {
            return Ok(None);
        }
        let start = self.position;
        self.advance_character();
        self.skip_horizontal_whitespace();
        let body = self.parse_markup(MarkupBoundary::Line)?;
        Ok(Some(Node {
            kind: NodeKind::Blockquote(body),
            span: self.span(start),
        }))
    }

    fn parse_list_item(&mut self) -> Result<Option<Node>, Diagnostic> {
        let start = self.position;
        let marker_column = self.source_column(start);
        match self.peek_character() {
            Some('-' | '+') => {
                self.advance_character();
            }
            Some(character) if character.is_ascii_digit() => {
                while self
                    .peek_character()
                    .is_some_and(|character| character.is_ascii_digit())
                {
                    self.advance_character();
                }
                if !matches!(self.peek_character(), Some('.' | ')')) {
                    self.position = start;
                    return Ok(None);
                }
                self.advance_character();
            }
            _ => return Ok(None),
        }
        if !matches!(self.peek_character(), Some(' ' | '\t')) {
            self.position = start;
            return Ok(None);
        }
        let mut marker = self.source[start..self.position].to_owned();
        self.skip_horizontal_whitespace();
        let checked = if ["[ ] ", "[x] ", "[X] ", "[ ]\t", "[x]\t", "[X]\t"]
            .iter()
            .any(|prefix| self.starts_with(prefix))
        {
            let checked = !self.starts_with("[ ]");
            marker.push(' ');
            marker.push_str(&self.source[self.position..self.position + 3]);
            self.position += 3;
            self.skip_horizontal_whitespace();
            Some(checked)
        } else {
            None
        };
        let body = self.parse_markup(MarkupBoundary::ListItem { marker_column })?;
        Ok(Some(Node {
            kind: NodeKind::ListItem {
                marker,
                checked,
                body,
            },
            span: self.span(start),
        }))
    }

    // A continuation must be farther right than the item's marker, even across blank lines.
    fn consume_list_continuation(&mut self, marker_column: usize) -> Option<bool> {
        let start = self.position;
        let mut line_endings = 0;
        while matches!(self.peek_character(), Some('\r' | '\n')) {
            self.consume_line_ending();
            line_endings += 1;
            self.skip_horizontal_whitespace();
        }
        if matches!(self.peek_character(), None | Some(']'))
            || self.source_column(self.position) <= marker_column
        {
            self.position = start;
            return None;
        }
        Some(line_endings > 1)
    }

    fn source_column(&self, position: usize) -> usize {
        self.source[..position]
            .rsplit(['\r', '\n'])
            .next()
            .unwrap_or("")
            .chars()
            .count()
    }
}

fn push_text(nodes: &mut Vec<Node>, character: char, span: Span, source: &str) {
    if let Some(Node {
        kind: NodeKind::Text(text),
        span: previous,
    }) = nodes.last_mut()
        && text != "<"
        && text != "]"
        && (text != "$" || !super::math::dollar_can_open(source, previous.start))
        && text != "~"
        && previous.end == span.start
        && previous.end - previous.start == text.len()
    {
        text.push(character);
        previous.end = span.end;
    } else {
        nodes.push(Node {
            kind: NodeKind::Text(character.to_string()),
            span,
        });
    }
}
