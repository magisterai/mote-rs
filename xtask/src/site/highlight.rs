//! The highlighting of code blocks on the site: Mote, Lua, JSON and shell.
//!
//! The highlighting marks tokens for the reader and makes no claim to parse
//! the language. A Mote body in square brackets is prose, so that only
//! directives, strings, numbers and argument names are marked there.

use super::escape;

const LUA_KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "for", "function", "if", "in", "local", "not",
    "or", "repeat", "return", "then", "until", "while",
];
const CONSTANTS: &[&str] = &["true", "false", "nil", "null"];

/// Returns the highlighted HTML of a code block in the given language.
pub(crate) fn highlight(language: &str, code: &str) -> String {
    match language {
        "mote" => highlight_mote(code),
        "lua" => highlight_lua_lines(code),
        "json" => highlight_json(code),
        "sh" | "shell" | "bash" | "console" => highlight_shell(code),
        _ => escape(code),
    }
}

fn span(class: &str, text: &str) -> String {
    format!("<span class=\"token-{class}\">{}</span>", escape(text))
}

fn is_identifier_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

fn is_identifier(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Reads a quoted string beginning at `start`, with backslash escapes.
fn string_end(characters: &[char], start: usize) -> usize {
    let quote = characters[start];
    let mut index = start + 1;
    while index < characters.len() {
        match characters[index] {
            '\\' => index += 2,
            character if character == quote => return index + 1,
            '\n' => return index,
            _ => index += 1,
        }
    }
    characters.len()
}

fn number_end(characters: &[char], start: usize) -> usize {
    let mut index = start;
    while index < characters.len()
        && (characters[index].is_ascii_digit() || characters[index] == '.')
    {
        index += 1;
    }
    index
}

fn collect(characters: &[char], range: std::ops::Range<usize>) -> String {
    characters[range].iter().collect()
}

/// A Mote source alternates between markup and the Lua body of a function
/// definition, which runs from a line beginning `#function` to a line `end`.
fn highlight_mote(code: &str) -> String {
    let mut output = String::new();
    let mut lua: Vec<&str> = Vec::new();
    let mut in_function = false;
    for line in code.split_inclusive('\n') {
        if in_function {
            lua.push(line);
            if line.trim_end() == "end" {
                in_function = false;
                output.push_str(&highlight_lua_lines(&lua.concat()));
                lua.clear();
            }
        } else if line.trim_start().starts_with("#function ") {
            in_function = true;
            output.push_str(&highlight_markup(line));
        } else {
            output.push_str(&highlight_markup(line));
        }
    }
    if !lua.is_empty() {
        output.push_str(&highlight_lua_lines(&lua.concat()));
    }
    output
}

/// The markup of one line. A Markdown heading line is marked whole; elsewhere
/// the depth of parentheses distinguishes arguments from prose.
fn highlight_markup(line: &str) -> String {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') {
        let marker = trimmed
            .chars()
            .take_while(|character| *character == '#')
            .count();
        if trimmed[marker..].starts_with(' ') && marker <= 6 {
            let (text, ending) = split_line_ending(line);
            return format!("{}{ending}", span("heading", text));
        }
    }
    let characters: Vec<char> = line.chars().collect();
    let mut output = String::new();
    let mut index = 0;
    let mut depth = 0usize;
    while index < characters.len() {
        let character = characters[index];
        if character == '\\' && index + 1 < characters.len() {
            output.push_str(&escape(&collect(&characters, index..index + 2)));
            index += 2;
        } else if character == '#'
            && index + 1 < characters.len()
            && is_identifier_start(characters[index + 1])
        {
            let mut end = index + 1;
            while end < characters.len()
                && (is_identifier(characters[end]) || characters[end] == '.')
            {
                end += 1;
            }
            while end > index + 1 && characters[end - 1] == '.' {
                end -= 1;
            }
            output.push_str(&span("directive", &collect(&characters, index..end)));
            index = end;
        } else if character == '"' && (depth > 0 || precedes_style_name(&characters, index)) {
            let end = string_end(&characters, index);
            output.push_str(&span("string", &collect(&characters, index..end)));
            index = end;
        } else if depth > 0 && character.is_ascii_digit() {
            let end = number_end(&characters, index);
            output.push_str(&span("number", &collect(&characters, index..end)));
            index = end;
        } else if depth > 0 && is_identifier_start(character) {
            let mut end = index;
            while end < characters.len() && is_identifier(characters[end]) {
                end += 1;
            }
            let word = collect(&characters, index..end);
            let mut next = end;
            while next < characters.len() && characters[next] == ' ' {
                next += 1;
            }
            let assigns = next < characters.len()
                && characters[next] == '='
                && characters.get(next + 1) != Some(&'=');
            if assigns {
                output.push_str(&span("property", &word));
            } else if CONSTANTS.contains(&word.as_str()) {
                output.push_str(&span("constant", &word));
            } else {
                output.push_str(&escape(&word));
            }
            index = end;
        } else {
            match character {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            output.push_str(&escape(&character.to_string()));
            index += 1;
        }
    }
    output
}

/// A quoted style name follows a directive and a space, as in
/// `#style "Lead"` or `#paragraph "Lead"[...]`.
fn precedes_style_name(characters: &[char], index: usize) -> bool {
    let before: String = characters[..index].iter().collect();
    let before = before.trim_end();
    before.ends_with("extends")
        || before
            .rsplit(|character: char| character.is_whitespace())
            .next()
            .is_some_and(|word| word.starts_with('#') && word.len() > 1)
}

fn split_line_ending(line: &str) -> (&str, &str) {
    match line.strip_suffix('\n') {
        Some(text) => (text, "\n"),
        None => (line, ""),
    }
}

fn highlight_lua_lines(code: &str) -> String {
    let characters: Vec<char> = code.chars().collect();
    let mut output = String::new();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '-' && characters.get(index + 1) == Some(&'-') {
            let mut end = index;
            while end < characters.len() && characters[end] != '\n' {
                end += 1;
            }
            output.push_str(&span("comment", &collect(&characters, index..end)));
            index = end;
        } else if character == '"' || character == '\'' {
            let end = string_end(&characters, index);
            output.push_str(&span("string", &collect(&characters, index..end)));
            index = end;
        } else if character.is_ascii_digit() {
            let end = number_end(&characters, index);
            output.push_str(&span("number", &collect(&characters, index..end)));
            index = end;
        } else if character == '#'
            && index + 1 < characters.len()
            && is_identifier_start(characters[index + 1])
        {
            let mut end = index + 1;
            while end < characters.len() && is_identifier(characters[end]) {
                end += 1;
            }
            output.push_str(&span("directive", &collect(&characters, index..end)));
            index = end;
        } else if is_identifier_start(character) {
            let mut end = index;
            while end < characters.len() && is_identifier(characters[end]) {
                end += 1;
            }
            let word = collect(&characters, index..end);
            if LUA_KEYWORDS.contains(&word.as_str()) {
                output.push_str(&span("keyword", &word));
            } else if CONSTANTS.contains(&word.as_str()) {
                output.push_str(&span("constant", &word));
            } else if characters.get(end) == Some(&'(') {
                output.push_str(&span("function", &word));
            } else {
                output.push_str(&escape(&word));
            }
            index = end;
        } else {
            output.push_str(&escape(&character.to_string()));
            index += 1;
        }
    }
    output
}

fn highlight_json(code: &str) -> String {
    let characters: Vec<char> = code.chars().collect();
    let mut output = String::new();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '"' {
            let end = string_end(&characters, index);
            let mut next = end;
            while next < characters.len() && characters[next].is_whitespace() {
                next += 1;
            }
            let class = if characters.get(next) == Some(&':') {
                "property"
            } else {
                "string"
            };
            output.push_str(&span(class, &collect(&characters, index..end)));
            index = end;
        } else if character.is_ascii_digit() || character == '-' {
            let end = number_end(&characters, index + 1);
            output.push_str(&span("number", &collect(&characters, index..end)));
            index = end;
        } else if is_identifier_start(character) {
            let mut end = index;
            while end < characters.len() && is_identifier(characters[end]) {
                end += 1;
            }
            output.push_str(&span("constant", &collect(&characters, index..end)));
            index = end;
        } else {
            output.push_str(&escape(&character.to_string()));
            index += 1;
        }
    }
    output
}

/// A shell line marks its command, its options and a trailing comment.
fn highlight_shell(code: &str) -> String {
    let mut output = String::new();
    for line in code.split_inclusive('\n') {
        let (text, ending) = split_line_ending(line);
        let (command, comment) = match text.find(" #") {
            Some(position) => (&text[..position], &text[position..]),
            None if text.trim_start().starts_with('#') => ("", text),
            None => (text, ""),
        };
        let mut first = true;
        for (position, piece) in command.split(' ').enumerate() {
            if position > 0 {
                output.push(' ');
            }
            if piece.is_empty() {
                continue;
            }
            if first {
                output.push_str(&span("function", piece));
                first = false;
            } else if piece.starts_with('-') {
                output.push_str(&span("property", piece));
            } else if piece == "|" || piece == ">" {
                output.push_str(&span("keyword", piece));
                first = true;
            } else {
                output.push_str(&escape(piece));
            }
        }
        if !comment.is_empty() {
            output.push_str(&span("comment", comment));
        }
        output.push_str(ending);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::highlight;

    #[test]
    fn a_directive_its_arguments_and_its_prose_are_marked_apart() {
        let html = highlight("mote", "#span(bold = true, size = pt(12))[in the text]");
        assert!(html.contains("<span class=\"token-directive\">#span</span>"));
        assert!(html.contains("<span class=\"token-property\">bold</span>"));
        assert!(html.contains("<span class=\"token-constant\">true</span>"));
        assert!(html.contains("<span class=\"token-number\">12</span>"));
        assert!(html.ends_with("[in the text]"));
    }

    #[test]
    fn a_function_body_is_highlighted_as_lua() {
        let html = highlight("mote", "#function double(x)\n  return x * 2\nend\n");
        assert!(html.contains("<span class=\"token-keyword\">return</span>"));
        assert!(html.contains("<span class=\"token-keyword\">end</span>"));
    }

    #[test]
    fn a_markdown_heading_is_marked_whole() {
        assert_eq!(
            highlight("mote", "# Results\n"),
            "<span class=\"token-heading\"># Results</span>\n"
        );
    }
}
