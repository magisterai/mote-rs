//! The Markdown of one page, rendered to HTML and rewritten as the Markdown that
//! is published beside it.
//!
//! Both forms come from one parse. A link is rewritten in the HTML by its event
//! and in the Markdown by its source range, so that the published Markdown keeps
//! the text that its author wrote, with the links of the site in place.

use super::{escape, highlight::highlight, icons::icon};
use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::{collections::HashMap, ops::Range};

/// The HTML and Markdown targets of a rewritten link.
pub(crate) struct LinkTargets {
    pub html: String,
    pub markdown: String,
}

/// Rewrites the target of a link, or of an image when the flag is set. None
/// leaves the target as written.
pub(crate) type Rewrite<'rewrite> = dyn FnMut(&str, bool) -> Option<LinkTargets> + 'rewrite;

/// The rendered output of a code block, shown beneath it.
pub(crate) struct ExampleOutput {
    /// The references of the images, relative to the page.
    pub images: Vec<String>,
    pub slides: bool,
}

/// Renders the example of a code block, given its information string and its
/// content. None leaves the block without output.
pub(crate) type Example<'example> = dyn FnMut(&str, &str) -> Option<ExampleOutput> + 'example;

pub(crate) struct Heading {
    pub level: u8,
    pub text: String,
    pub anchor: String,
}

/// The text of a page between two headings, for the search index.
pub(crate) struct Section {
    pub heading: Option<Heading>,
    pub text: String,
}

pub(crate) struct Rendered {
    pub html: String,
    pub markdown: String,
    pub headings: Vec<Heading>,
    pub sections: Vec<Section>,
}

/// The anchor of a heading, as GitHub derives it, so that a link written for
/// the repository reaches the same heading on the site.
pub(crate) fn anchor(text: &str) -> String {
    text.chars()
        .filter_map(|character| {
            if character.is_alphanumeric() || character == '-' || character == '_' {
                Some(character.to_lowercase().next().unwrap_or(character))
            } else if character == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

struct Renderer<'rewrite, 'borrow> {
    rewrite: &'borrow mut Rewrite<'rewrite>,
    replacements: Vec<(Range<usize>, String)>,
    anchors: HashMap<String, usize>,
    headings: Vec<Heading>,
    sections: Vec<Section>,
}

impl Renderer<'_, '_> {
    fn unique_anchor(&mut self, text: &str) -> String {
        let base = anchor(text);
        let count = self.anchors.entry(base.clone()).or_insert(0);
        *count += 1;
        if *count == 1 {
            base
        } else {
            format!("{base}-{}", *count - 1)
        }
    }

    fn record_text(&mut self, text: &str) {
        if let Some(section) = self.sections.last_mut() {
            section.text.push_str(text);
        }
    }

    /// Rewrites a link or an image, and records the Markdown replacement of its
    /// target within the source range of the element.
    fn link<'event>(
        &mut self,
        source: &str,
        event: Event<'event>,
        range: &Range<usize>,
    ) -> Event<'event> {
        let (image, destination) = match &event {
            Event::Start(Tag::Link { dest_url, .. }) => (false, dest_url.to_string()),
            Event::Start(Tag::Image { dest_url, .. }) => (true, dest_url.to_string()),
            _ => return event,
        };
        let Some(targets) = (self.rewrite)(&destination, image) else {
            return event;
        };
        let written = &source[range.clone()];
        if let Some(position) = written.rfind("](") {
            let start = range.start + position + 2;
            let target = &source[start..range.end];
            let offset = usize::from(target.starts_with('<'));
            if target[offset..].starts_with(&destination) {
                let begin = start + offset;
                self.replacements
                    .push((begin..begin + destination.len(), targets.markdown));
            }
        }
        match event {
            Event::Start(Tag::Link {
                link_type,
                title,
                id,
                ..
            }) => Event::Start(Tag::Link {
                link_type,
                dest_url: targets.html.into(),
                title,
                id,
            }),
            Event::Start(Tag::Image {
                link_type,
                title,
                id,
                ..
            }) => Event::Start(Tag::Image {
                link_type,
                dest_url: targets.html.into(),
                title,
                id,
            }),
            other => other,
        }
    }
}

/// A card grid is written as a fenced block of the language `cards`, one card
/// to a line: `icon | title | target | description`.
struct Card {
    icon: String,
    title: String,
    target: String,
    description: String,
}

fn parse_cards(content: &str) -> Vec<Card> {
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut fields = line.splitn(4, '|').map(str::trim);
            Card {
                icon: fields.next().unwrap_or_default().to_owned(),
                title: fields.next().unwrap_or_default().to_owned(),
                target: fields.next().unwrap_or_default().to_owned(),
                description: fields.next().unwrap_or_default().to_owned(),
            }
        })
        .collect()
}

fn callout(kind: BlockQuoteKind) -> (&'static str, &'static str, &'static str) {
    match kind {
        BlockQuoteKind::Note => ("note", "Note", "info"),
        BlockQuoteKind::Tip => ("tip", "Tip", "lightbulb"),
        BlockQuoteKind::Important => ("important", "Important", "star"),
        BlockQuoteKind::Warning => ("warning", "Warning", "triangle-alert"),
        BlockQuoteKind::Caution => ("caution", "Caution", "octagon-alert"),
    }
}

fn language_label(language: &str) -> &str {
    match language {
        "mote" => "Mote",
        "lua" => "Lua",
        "json" => "JSON",
        "sh" | "shell" | "bash" => "Shell",
        "csv" => "CSV",
        "rust" => "Rust",
        "toml" => "TOML",
        "markdown" | "md" => "Markdown",
        "" | "text" => "Text",
        other => other,
    }
}

fn code_block(info: &str, content: &str) -> String {
    let language = info.split_whitespace().next().unwrap_or("");
    let mut label = language_label(language).to_owned();
    if language == "mote" && info.split_whitespace().any(|word| word == "lua") {
        label.push_str(" · --lua");
    }
    if language == "mote" && info.split_whitespace().any(|word| word == "docx") {
        label.push_str(" · Word");
    }
    let content = content.strip_suffix('\n').unwrap_or(content);
    format!(
        "<div class=\"code-block\"><div class=\"code-header\"><span class=\"code-language\">{label}</span>\
<button class=\"copy-code\" type=\"button\" aria-label=\"Copy code\">{copy}<span>Copy</span></button></div>\
<pre><code class=\"language-{language}\">{code}</code></pre></div>\n",
        label = escape(&label),
        copy = icon("copy"),
        language = escape(language),
        code = highlight(language, content),
    )
}

fn example_output(output: &ExampleOutput) -> String {
    let kind = if output.slides { "slides" } else { "pages" };
    let many = if output.images.len() > 1 {
        " example-many"
    } else {
        ""
    };
    let mut html = format!(
        "<div class=\"example-output example-{kind}{many}\"><span class=\"example-label\">Output</span><div class=\"example-images\">"
    );
    for image in &output.images {
        html.push_str(&format!(
            "<img src=\"{image}\" srcset=\"{image} 2x\" alt=\"The output of the example above, rendered by Mote.\" loading=\"lazy\">",
            image = escape(image)
        ));
    }
    html.push_str("</div></div>\n");
    html
}

/// Renders the Markdown of a page. The cards of a `cards` block take their
/// targets through the same rewrite as links.
pub(crate) fn render(
    source: &str,
    rewrite: &mut Rewrite<'_>,
    example: &mut Example<'_>,
) -> Rendered {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;
    let mut renderer = Renderer {
        rewrite,
        replacements: Vec::new(),
        anchors: HashMap::new(),
        headings: Vec::new(),
        sections: vec![Section {
            heading: None,
            text: String::new(),
        }],
    };
    let mut events: Vec<Event> = Vec::new();
    let mut heading: Option<(u8, String, Vec<Event>)> = None;
    let mut code: Option<(String, String, Range<usize>)> = None;
    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        if let Some((_, content, _)) = &mut code {
            match event {
                Event::Text(text) => content.push_str(&text),
                Event::End(TagEnd::CodeBlock) => {
                    let (info, content, range) = code.take().expect("a code block is open");
                    if info.trim() == "cards" {
                        let (html, markdown) = render_cards(&content, renderer.rewrite);
                        events.push(Event::Html(html.into()));
                        renderer.replacements.push((range, markdown));
                    } else {
                        renderer.record_text(&content);
                        let mut html = code_block(&info, &content);
                        if let Some(output) = example(&info, &content)
                            && !output.images.is_empty()
                        {
                            html.push_str(&example_output(&output));
                        }
                        events.push(Event::Html(html.into()));
                    }
                }
                _ => {}
            }
            continue;
        }
        if let Some((_, text, inner)) = &mut heading {
            match event {
                Event::End(TagEnd::Heading(_)) => {
                    let (level, text, inner) = heading.take().expect("a heading is open");
                    let text = text.trim().to_owned();
                    let anchor = renderer.unique_anchor(&text);
                    events.push(Event::Html(format!("<h{level} id=\"{anchor}\">").into()));
                    events.extend(inner);
                    events.push(Event::Html(
                        format!(
                            "<a class=\"anchor\" href=\"#{anchor}\" aria-label=\"Link to this section\">{}</a></h{level}>\n",
                            icon("link")
                        )
                        .into(),
                    ));
                    if level == 2 || level == 3 {
                        renderer.headings.push(Heading {
                            level,
                            text: text.clone(),
                            anchor: anchor.clone(),
                        });
                    }
                    renderer.sections.push(Section {
                        heading: Some(Heading {
                            level,
                            text,
                            anchor,
                        }),
                        text: String::new(),
                    });
                }
                other => {
                    if let Event::Text(value) | Event::Code(value) = &other {
                        text.push_str(value);
                    }
                    inner.push(renderer.link(source, other, &range));
                }
            }
            continue;
        }
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some((level as u8, String::new(), Vec::new()));
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let info = match kind {
                    CodeBlockKind::Fenced(info) => info.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some((info, String::new(), range));
            }
            Event::Start(Tag::Table(_)) => {
                events.push(Event::Html("<div class=\"table-wrap\">".into()));
                events.push(event);
            }
            Event::End(TagEnd::Table) => {
                events.push(event);
                events.push(Event::Html("</div>\n".into()));
            }
            Event::Start(Tag::BlockQuote(Some(kind))) => {
                let (class, title, name) = callout(kind);
                events.push(Event::Html(
                    format!(
                        "<div class=\"callout callout-{class}\"><div class=\"callout-icon\">{}</div><div class=\"callout-body\"><p class=\"callout-title\">{title}</p>\n",
                        icon(name)
                    )
                    .into(),
                ));
            }
            Event::End(TagEnd::BlockQuote(Some(_))) => {
                events.push(Event::Html("</div></div>\n".into()));
            }
            Event::Text(ref text) | Event::Code(ref text) => {
                renderer.record_text(text);
                events.push(event);
            }
            Event::SoftBreak | Event::HardBreak => {
                renderer.record_text(" ");
                events.push(event);
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::TableCell) => {
                renderer.record_text(" ");
                events.push(event);
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => {
                events.push(renderer.link(source, event, &range));
            }
            other => events.push(other),
        }
    }
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, events.into_iter());
    let mut markdown = source.to_owned();
    renderer
        .replacements
        .sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, replacement) in renderer.replacements {
        markdown.replace_range(range, &replacement);
    }
    Rendered {
        html,
        markdown,
        headings: renderer.headings,
        sections: renderer.sections,
    }
}

fn render_cards(content: &str, rewrite: &mut Rewrite<'_>) -> (String, String) {
    let cards = parse_cards(content);
    let mut html = String::from("<div class=\"cards\">\n");
    let mut markdown = String::new();
    for card in &cards {
        let targets = rewrite(&card.target, false).unwrap_or_else(|| LinkTargets {
            html: card.target.clone(),
            markdown: card.target.clone(),
        });
        html.push_str(&format!(
            "<a class=\"card\" href=\"{href}\"><span class=\"card-icon\">{icon}</span><span class=\"card-title\">{title}</span><span class=\"card-description\">{description}</span></a>\n",
            href = escape(&targets.html),
            icon = icon(&card.icon),
            title = escape(&card.title),
            description = escape(&card.description),
        ));
        markdown.push_str(&format!(
            "- [{}]({}): {}\n",
            card.title, targets.markdown, card.description
        ));
    }
    html.push_str("</div>\n");
    let markdown = markdown.trim_end().to_owned();
    (html, markdown)
}

#[cfg(test)]
mod tests {
    use super::{LinkTargets, anchor, render};

    #[test]
    fn an_anchor_follows_the_rule_of_github() {
        assert_eq!(
            anchor("1. Content and directives"),
            "1-content-and-directives"
        );
        assert_eq!(anchor("The `#set` directive"), "the-set-directive");
    }

    #[test]
    fn a_link_is_rewritten_in_both_forms_and_the_rest_is_kept() {
        let mut rewrite = |target: &str, _image: bool| {
            (target == "charts.md").then(|| LinkTargets {
                html: "charts.html".into(),
                markdown: "language/charts.md".into(),
            })
        };
        let rendered = render(
            "See [charts](charts.md) and [elsewhere](https://example.com).\n",
            &mut rewrite,
            &mut |_: &str, _: &str| None,
        );
        assert!(rendered.html.contains("href=\"charts.html\""));
        assert_eq!(
            rendered.markdown,
            "See [charts](language/charts.md) and [elsewhere](https://example.com).\n"
        );
    }

    #[test]
    fn a_heading_receives_an_anchor_and_enters_the_contents() {
        let mut rewrite = |_: &str, _: bool| None;
        let rendered = render(
            "## Data\n\nText.\n\n## Data\n",
            &mut rewrite,
            &mut |_: &str, _: &str| None,
        );
        assert!(rendered.html.contains("<h2 id=\"data\">"));
        assert!(rendered.html.contains("<h2 id=\"data-1\">"));
        assert_eq!(rendered.headings.len(), 2);
    }

    #[test]
    fn a_card_block_becomes_a_grid_and_a_list() {
        let mut rewrite = |_: &str, _: bool| None;
        let rendered = render(
            "```cards\nzap | Quickstart | quickstart.md | Render a first document.\n```\n",
            &mut rewrite,
            &mut |_: &str, _: &str| None,
        );
        assert!(
            rendered
                .html
                .contains("class=\"card\" href=\"quickstart.md\"")
        );
        assert_eq!(
            rendered.markdown,
            "- [Quickstart](quickstart.md): Render a first document.\n"
        );
    }
}
