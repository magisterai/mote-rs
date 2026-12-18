//! The documentation site: HTML pages with their Markdown beside them, an index
//! for language models, and a search index, generated from the site pages, the
//! specification and the agent skill.
mod examples;
mod highlight;
mod icons;
mod markdown;

use crate::{
    Outcome,
    arguments::{Arguments, unknown},
    repository,
};
use icons::icon;
use markdown::{Heading, LinkTargets, Section};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const HELP: &str = "Usage: cargo xtask site [--check] [--repaint]

Generate the documentation site in docs/html/ from the navigation in
docs/site/navigation.json. Each page is written as HTML with its Markdown beside
it; llms.txt, llms-full.txt and the search index are written beside them. The
stylesheet, the script and the fonts in docs/html/assets/ are authored there and
left unchanged.

Each Mote example of a guide or of the skill is compiled and painted, and its
output is shown beneath it. An example whose source is unchanged keeps its
published images.

Options:
  --check    Report every generated file that differs from docs/html/ and
             change nothing; the exit status is nonzero if any differs.
  --repaint  Paint every example again, as after a change to the renderer.
";

const OUTPUT: &str = "docs/html";
const NAVIGATION: &str = "docs/site/navigation.json";
const EXAMPLE_IMAGES: &str = "assets/examples/";

pub(crate) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            other => escaped.push(other),
        }
    }
    escaped
}

struct Site {
    title: String,
    description: String,
    repository: String,
    branch: String,
    tabs: Vec<Tab>,
    pages: Vec<Page>,
}

struct Tab {
    name: String,
    groups: Vec<Group>,
}

struct Group {
    name: String,
    pages: Vec<usize>,
}

struct Page {
    /// The path of the page within the site, without an extension.
    path: String,
    /// The path of the source within the repository.
    source: String,
    icon: String,
    title: String,
    description: String,
    tab: usize,
    group: String,
    body: String,
}

impl Page {
    fn root(&self) -> String {
        "../".repeat(self.path.matches('/').count())
    }
}

/// The relative reference from one site path to another; both are relative to
/// the root of the site.
fn relative(from: &str, to: &str) -> String {
    let mut directories: Vec<&str> = from.split('/').collect();
    directories.pop();
    let parts: Vec<&str> = to.split('/').collect();
    let mut common = 0;
    while common < directories.len()
        && common + 1 < parts.len()
        && directories[common] == parts[common]
    {
        common += 1;
    }
    format!(
        "{}{}",
        "../".repeat(directories.len() - common),
        parts[common..].join("/")
    )
}

/// Joins a reference to the directory of a repository path, or returns None
/// if the reference leaves the repository.
fn normalize(directory: &str, reference: &str) -> Option<String> {
    let mut parts: Vec<&str> = directory
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    for part in reference.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

fn directory_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

fn string_field(value: &Value, name: &str) -> Option<String> {
    value.get(name).and_then(Value::as_str).map(str::to_owned)
}

/// Removes frontmatter, a leading title and the index line of a specification
/// chapter, which the site supplies in its own navigation.
fn strip_framing(text: &str) -> (BTreeMap<String, String>, Option<String>, String) {
    let mut fields = BTreeMap::new();
    let mut rest = text;
    if let Some(after) = rest.strip_prefix("---\n")
        && let Some((frontmatter, body)) = after.split_once("\n---\n")
    {
        for line in frontmatter.lines() {
            if let Some((name, value)) = line.split_once(": ") {
                fields.insert(name.trim().to_owned(), value.trim().to_owned());
            }
        }
        rest = body;
    }
    rest = rest.trim_start_matches('\n');
    let mut title = None;
    if let Some(after) = rest.strip_prefix("# ") {
        let (line, body) = after.split_once('\n').unwrap_or((after, ""));
        title = Some(line.trim().to_owned());
        rest = body.trim_start_matches('\n');
    }
    if rest.starts_with("[Specification index](") || rest.starts_with("[Documentation](") {
        rest = rest.split_once("\n\n").map_or("", |(_, body)| body);
    }
    (fields, title, rest.to_owned())
}

fn load(repository: &Path) -> Result<Site, String> {
    let text = fs::read_to_string(repository.join(NAVIGATION))
        .map_err(|error| format!("{NAVIGATION}: {error}"))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|error| format!("{NAVIGATION}: {error}"))?;
    let field = |value: &Value, name: &str| {
        string_field(value, name).ok_or_else(|| format!("{NAVIGATION}: {name} is required"))
    };
    let mut site = Site {
        title: field(&value, "title")?,
        description: field(&value, "description")?,
        repository: field(&value, "repository")?,
        branch: field(&value, "branch")?,
        tabs: Vec::new(),
        pages: Vec::new(),
    };
    let mut paths = BTreeSet::new();
    for tab in value["tabs"].as_array().into_iter().flatten() {
        let mut groups = Vec::new();
        for group in tab["groups"].as_array().into_iter().flatten() {
            let name = field(group, "name")?;
            let mut members = Vec::new();
            for entry in group["pages"].as_array().into_iter().flatten() {
                let path = field(entry, "path")?;
                let source = field(entry, "source")?;
                let icon = string_field(entry, "icon").unwrap_or_default();
                if !icon.is_empty() && !icons::exists(&icon) {
                    return Err(format!("{NAVIGATION}: {path}: unknown icon {icon}"));
                }
                if !paths.insert(path.clone()) {
                    return Err(format!("{NAVIGATION}: {path} is listed twice"));
                }
                let text = fs::read_to_string(repository.join(&source))
                    .map_err(|error| format!("{source}: {error}"))?;
                let (fields, heading, body) = strip_framing(&text);
                let title = string_field(entry, "title")
                    .or_else(|| fields.get("title").cloned())
                    .or(heading)
                    .ok_or_else(|| format!("{source}: the page has no title"))?;
                let description = string_field(entry, "description")
                    .or_else(|| fields.get("description").cloned())
                    .ok_or_else(|| format!("{source}: the page has no description"))?;
                members.push(site.pages.len());
                site.pages.push(Page {
                    path,
                    source,
                    icon,
                    title,
                    description,
                    tab: site.tabs.len(),
                    group: name.clone(),
                    body,
                });
            }
            groups.push(Group {
                name,
                pages: members,
            });
        }
        site.tabs.push(Tab {
            name: field(tab, "name")?,
            groups,
        });
    }
    if site.pages.first().map(|page| page.path.as_str()) != Some("index") {
        return Err(format!("{NAVIGATION}: the first page must be index"));
    }
    Ok(site)
}

/// A rendered page and what the site-wide files need from it.
struct Output {
    html: String,
    markdown: String,
    headings: Vec<Heading>,
    sections: Vec<Section>,
}

struct Generation {
    files: BTreeMap<String, Vec<u8>>,
    problems: Vec<String>,
}

fn generate(repository: &Path, repaint: bool) -> Result<Generation, String> {
    let site = load(repository)?;
    let sources: HashMap<&str, &str> = site
        .pages
        .iter()
        .map(|page| (page.source.as_str(), page.path.as_str()))
        .collect();
    let mut files = BTreeMap::new();
    let mut problems = Vec::new();
    let mut images: BTreeMap<String, String> = BTreeMap::new();
    let mut outputs = Vec::new();
    let mut examples = examples::Examples::new(repository, &repository.join(OUTPUT), repaint)?;
    for page in &site.pages {
        let directory = directory_of(&page.source);
        // The examples of the guides and of the skill compile against the
        // skill fixtures, as their tests check; those of the specification
        // include deliberate errors and name assets that do not exist.
        let rendered_examples =
            page.source.starts_with("docs/site/") || page.source.starts_with("skills/mote/");
        let mut example_count = 0;
        let mut example = |info: &str, content: &str| -> Option<markdown::ExampleOutput> {
            let mut words = info.split_whitespace();
            if !rendered_examples || words.next() != Some("mote") {
                return None;
            }
            example_count += 1;
            let words: Vec<&str> = words.collect();
            if words.contains(&"source") || words.contains(&"docx") {
                return None;
            }
            let name = format!("{}-{example_count}", page.path.replace('/', "-"));
            let rendered = examples.render(&name, words.contains(&"lua"), content);
            Some(markdown::ExampleOutput {
                images: rendered
                    .images
                    .iter()
                    .map(|image| relative(&page.path, image))
                    .collect(),
                slides: rendered.slides,
            })
        };
        let mut rewrite = |target: &str, image: bool| -> Option<LinkTargets> {
            if target.is_empty()
                || target.starts_with('#')
                || target.contains("://")
                || target.starts_with("mailto:")
            {
                return None;
            }
            let (path, fragment) = match target.split_once('#') {
                Some((path, fragment)) => (path, format!("#{fragment}")),
                None => (target, String::new()),
            };
            let Some(resolved) = normalize(directory, path) else {
                problems.push(format!("{}: {target} leaves the repository", page.source));
                return None;
            };
            if image {
                if !repository.join(&resolved).is_file() {
                    problems.push(format!(
                        "{}: the image {target} does not exist",
                        page.source
                    ));
                    return None;
                }
                let name = resolved.rsplit('/').next().unwrap_or(&resolved);
                let asset = format!("assets/images/{name}");
                if let Some(previous) = images.insert(asset.clone(), resolved.clone())
                    && previous != resolved
                {
                    problems.push(format!("{asset} would hold both {previous} and {resolved}"));
                }
                let reference = relative(&page.path, &asset);
                return Some(LinkTargets {
                    html: reference.clone(),
                    markdown: reference,
                });
            }
            if let Some(site_path) = sources.get(resolved.as_str()) {
                let reference = relative(&page.path, site_path);
                return Some(LinkTargets {
                    html: format!("{reference}.html{fragment}"),
                    markdown: format!("{reference}.md{fragment}"),
                });
            }
            let file = repository.join(&resolved);
            if !file.exists() {
                problems.push(format!("{}: the link {target} has no target", page.source));
                return None;
            }
            let kind = if file.is_dir() { "tree" } else { "blob" };
            let address = format!(
                "{}/{kind}/{}/{resolved}{fragment}",
                site.repository, site.branch
            );
            Some(LinkTargets {
                html: address.clone(),
                markdown: address,
            })
        };
        let rendered = markdown::render(&page.body, &mut rewrite, &mut example);
        outputs.push(Output {
            html: rendered.html,
            markdown: rendered.markdown,
            headings: rendered.headings,
            sections: rendered.sections,
        });
    }
    let (mut example_images, mut example_problems) = examples.finish();
    problems.append(&mut example_problems);
    files.append(&mut example_images);
    for (asset, source) in &images {
        let bytes =
            fs::read(repository.join(source)).map_err(|error| format!("{source}: {error}"))?;
        files.insert(asset.clone(), bytes);
    }
    for (index, page) in site.pages.iter().enumerate() {
        let output = &outputs[index];
        files.insert(
            format!("{}.md", page.path),
            page_markdown(&site, index, output).into_bytes(),
        );
        files.insert(
            format!("{}.html", page.path),
            page_html(&site, index, output).into_bytes(),
        );
    }
    files.insert("llms.txt".into(), llms_index(&site).into_bytes());
    files.insert(
        "llms-full.txt".into(),
        llms_full(&site, &outputs).into_bytes(),
    );
    files.insert(
        "assets/search-index.js".into(),
        search_index(&site, &outputs).into_bytes(),
    );
    Ok(Generation { files, problems })
}

fn neighbours(site: &Site, index: usize) -> (Option<&Page>, Option<&Page>) {
    let previous = index.checked_sub(1).map(|previous| &site.pages[previous]);
    (previous, site.pages.get(index + 1))
}

fn page_markdown(site: &Site, index: usize, output: &Output) -> String {
    let page = &site.pages[index];
    let mut text = format!(
        "# {}\n\n> {}\n\n{}",
        page.title,
        page.description,
        output.markdown.trim_end()
    );
    let (previous, next) = neighbours(site, index);
    let mut links = Vec::new();
    if let Some(previous) = previous {
        links.push(format!(
            "Previous: [{}]({}.md)",
            previous.title,
            relative(&page.path, &previous.path)
        ));
    }
    if let Some(next) = next {
        links.push(format!(
            "Next: [{}]({}.md)",
            next.title,
            relative(&page.path, &next.path)
        ));
    }
    links.push(format!(
        "Index of every page: [llms.txt]({})",
        relative(&page.path, "llms.txt")
    ));
    text.push_str(&format!("\n\n---\n\n{}\n", links.join(" · ")));
    text
}

fn sidebar(site: &Site, current: usize) -> String {
    let page = &site.pages[current];
    let mut html = String::new();
    for group in &site.tabs[page.tab].groups {
        html.push_str(&format!(
            "<div class=\"sidebar-group\"><p class=\"sidebar-heading\">{}</p><ul>",
            escape(&group.name)
        ));
        for &member in &group.pages {
            let target = &site.pages[member];
            let active = if member == current {
                " class=\"active\" aria-current=\"page\""
            } else {
                ""
            };
            html.push_str(&format!(
                "<li><a href=\"{}.html\"{active}>{}<span>{}</span></a></li>",
                relative(&page.path, &target.path),
                if target.icon.is_empty() {
                    String::new()
                } else {
                    icon(&target.icon)
                },
                escape(&target.title)
            ));
        }
        html.push_str("</ul></div>");
    }
    html
}

fn tabs(site: &Site, current: usize) -> String {
    let page = &site.pages[current];
    site.tabs
        .iter()
        .enumerate()
        .filter_map(|(index, tab)| {
            let first = tab.groups.iter().flat_map(|group| &group.pages).next()?;
            let active = if index == page.tab {
                " class=\"active\""
            } else {
                ""
            };
            Some(format!(
                "<a href=\"{}.html\"{active}>{}</a>",
                relative(&page.path, &site.pages[*first].path),
                escape(&tab.name)
            ))
        })
        .collect()
}

fn contents(output: &Output) -> String {
    if output.headings.is_empty() {
        return String::new();
    }
    let mut html = format!(
        "<aside class=\"toc\" aria-label=\"On this page\"><p class=\"toc-heading\">{}On this page</p><ul>",
        icon("list")
    );
    for heading in &output.headings {
        html.push_str(&format!(
            "<li class=\"toc-level-{}\"><a href=\"#{}\">{}</a></li>",
            heading.level,
            heading.anchor,
            escape(&heading.text)
        ));
    }
    html.push_str("</ul></aside>");
    html
}

fn pager(site: &Site, index: usize) -> String {
    let page = &site.pages[index];
    let (previous, next) = neighbours(site, index);
    let mut html = String::from("<nav class=\"pager\" aria-label=\"Pages\">");
    if let Some(previous) = previous {
        html.push_str(&format!(
            "<a class=\"pager-previous\" href=\"{}.html\"><span class=\"pager-label\">Previous</span><span class=\"pager-title\">{}{}</span></a>",
            relative(&page.path, &previous.path),
            icon("chevron-left"),
            escape(&previous.title)
        ));
    }
    if let Some(next) = next {
        html.push_str(&format!(
            "<a class=\"pager-next\" href=\"{}.html\"><span class=\"pager-label\">Next</span><span class=\"pager-title\">{}{}</span></a>",
            relative(&page.path, &next.path),
            escape(&next.title),
            icon("chevron-right")
        ));
    }
    html.push_str("</nav>");
    html
}

fn page_html(site: &Site, index: usize, output: &Output) -> String {
    let page = &site.pages[index];
    let root = page.root();
    let name = page.path.rsplit('/').next().unwrap_or(&page.path);
    let document_title = if page.path == "index" {
        site.title.clone()
    } else {
        format!("{} · {}", page.title, site.title)
    };
    let markdown = page_markdown(site, index, output).replace("</script", "<\\/script");
    let source = format!("{}/blob/{}/{}", site.repository, site.branch, page.source);
    format!(
        r##"<!doctype html>
<html lang="en" data-root="{root}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{document_title}</title>
<meta name="description" content="{description}">
<link rel="alternate" type="text/markdown" href="{name}.md" title="This page as Markdown">
<link rel="alternate" type="text/plain" href="{root}llms.txt" title="An index of every page for language models">
<link rel="stylesheet" href="{root}assets/site.css">
<script>document.documentElement.dataset.theme=localStorage.getItem("mote-theme")||(matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light")</script>
<script defer src="{root}assets/site.js"></script>
</head>
<body>
<header class="topbar">
<div class="topbar-row">
<button class="menu-toggle" type="button" aria-label="Open the navigation" aria-expanded="false">{menu}</button>
<a class="brand" href="{root}index.html"><svg class="brand-mark" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="10"/><circle class="brand-mote" cx="15.6" cy="8.4" r="2.7"/></svg><span>{site_title}</span></a>
<button class="search-trigger" type="button" aria-label="Search the documentation">{search}<span>Search…</span><kbd>⌘K</kbd></button>
<nav class="topbar-links" aria-label="Site">
<a href="{root}llms.txt" title="An index of every page for language models">llms.txt</a>
<a href="{repository}" aria-label="The repository on GitHub">{github}</a>
<button class="theme-toggle" type="button" aria-label="Change the colour theme">{sun}{moon}</button>
</nav>
</div>
<nav class="tabs" aria-label="Sections">{tabs}</nav>
</header>
<div class="layout">
<aside class="sidebar" aria-label="Pages"><nav>{sidebar}</nav></aside>
<main class="content">
<header class="page-header">
<p class="eyebrow">{group}</p>
<div class="title-row">
<h1>{title}</h1>
<div class="copy-page">
<button class="copy-page-button" type="button">{copy}<span>Copy page</span></button><button class="copy-page-menu-button" type="button" aria-label="More page options" aria-expanded="false">{chevron}</button>
<div class="copy-page-menu" hidden>
<button type="button" data-action="copy">{copy}<span><strong>Copy page</strong><small>Copy this page as Markdown for a language model</small></span></button>
<a href="{name}.md" data-action="view">{markdown_icon}<span><strong>View as Markdown</strong><small>Open this page as plain text</small></span></a>
<a href="{root}llms.txt">{list}<span><strong>llms.txt</strong><small>An index of every page</small></span></a>
<a href="{source}">{github}<span><strong>View source</strong><small>The source of this page on GitHub</small></span></a>
</div>
</div>
</div>
<p class="description">{description}</p>
</header>
<article class="prose">
{body}</article>
{pager}
<footer class="page-footer"><span>{site_title} documentation</span><a href="{source}">{github}Edit this page</a></footer>
</main>
{contents}
</div>
<div class="search-dialog" hidden>
<div class="search-panel" role="dialog" aria-modal="true" aria-label="Search">
<div class="search-input-row">{search}<input type="search" placeholder="Search the documentation" aria-label="Search the documentation" autocomplete="off" spellcheck="false"><kbd>Esc</kbd></div>
<ul class="search-results" role="listbox"></ul>
</div>
</div>
<script type="text/markdown" id="page-markdown">{markdown}</script>
</body>
</html>
"##,
        description = escape(&page.description),
        menu = icon("menu"),
        site_title = escape(&site.title),
        search = icon("search"),
        repository = site.repository,
        github = icon("github"),
        sun = icon("sun"),
        moon = icon("moon"),
        tabs = tabs(site, index),
        sidebar = sidebar(site, index),
        group = escape(&page.group),
        title = escape(&page.title),
        copy = icon("copy"),
        chevron = icon("chevron-down"),
        markdown_icon = icon("markdown"),
        list = icon("list"),
        body = output.html,
        pager = pager(site, index),
        contents = contents(output),
    )
}

fn llms_index(site: &Site) -> String {
    let mut text = format!(
        "# {}\n\n> {}\n\nEvery page of this site is published as HTML and as Markdown at the same path: replace `.html` with `.md`. The file [llms-full.txt](llms-full.txt) holds every page in one file.\n",
        site.title, site.description
    );
    for tab in &site.tabs {
        for group in &tab.groups {
            text.push_str(&format!("\n## {} · {}\n\n", tab.name, group.name));
            for &member in &group.pages {
                let page = &site.pages[member];
                text.push_str(&format!(
                    "- [{}]({}.md): {}\n",
                    page.title, page.path, page.description
                ));
            }
        }
    }
    text
}

fn llms_full(site: &Site, outputs: &[Output]) -> String {
    let mut text = format!("# {}\n\n> {}\n", site.title, site.description);
    for (page, output) in site.pages.iter().zip(outputs) {
        text.push_str(&format!(
            "\n\n<!-- {}.md -->\n\n# {}\n\n> {}\n\n{}\n",
            page.path,
            page.title,
            page.description,
            output.markdown.trim_end()
        ));
    }
    text
}

/// The text of a section in the search index is bounded, since a match
/// within its first part suffices to find the section.
const SECTION_TEXT_LIMIT: usize = 1200;

fn search_index(site: &Site, outputs: &[Output]) -> String {
    let mut entries = Vec::new();
    for (page, output) in site.pages.iter().zip(outputs) {
        let tab = &site.tabs[page.tab].name;
        for section in &output.sections {
            let text: String = section
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(SECTION_TEXT_LIMIT)
                .collect();
            let entry = match &section.heading {
                None => json!({
                    "page": page.title,
                    "group": format!("{tab} · {}", page.group),
                    "url": format!("{}.html", page.path),
                    "text": format!("{} {text}", page.description),
                }),
                Some(heading) => json!({
                    "page": page.title,
                    "heading": heading.text,
                    "group": format!("{tab} · {}", page.group),
                    "url": format!("{}.html#{}", page.path, heading.anchor),
                    "text": text,
                }),
            };
            entries.push(entry);
        }
    }
    format!(
        "window.MOTE_SEARCH={};\n",
        serde_json::to_string(&entries).expect("the search index serializes")
    )
}

/// The stylesheet, the script and the fonts are authored in the output
/// directory, and every other file there is generated.
fn authored(path: &str) -> bool {
    matches!(path, "assets/site.css" | "assets/site.js") || path.starts_with("assets/fonts/")
}

fn existing(directory: &Path) -> Result<BTreeSet<String>, String> {
    let mut paths = BTreeSet::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries {
            let path = entry.map_err(|error| error.to_string())?.path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(relative) = path.strip_prefix(directory) {
                let relative = relative.to_string_lossy().replace('\\', "/");
                if !authored(&relative) && !relative.ends_with(".DS_Store") {
                    paths.insert(relative);
                }
            }
        }
    }
    Ok(paths)
}

/// Returns the generated files that differ from the output directory, and the
/// files there that the generation no longer produces.
///
/// The image of an example depends on the fonts of the machine that paints it.
/// Unless the comparison is exact, such an image is held only to exist, so that
/// the check passes on a machine other than the one that generated the site.
fn differences(
    output: &Path,
    files: &BTreeMap<String, Vec<u8>>,
    exact: bool,
) -> Result<(Vec<String>, Vec<String>), String> {
    let changed = files
        .iter()
        .filter(|(path, bytes)| {
            let target = output.join(path);
            if !exact && path.starts_with(EXAMPLE_IMAGES) {
                return !target.is_file();
            }
            fs::read(target).ok().as_ref() != Some(*bytes)
        })
        .map(|(path, _)| path.clone())
        .collect();
    let stale = existing(output)?
        .into_iter()
        .filter(|path| !files.contains_key(path))
        .collect();
    Ok((changed, stale))
}

pub(crate) fn run(mut arguments: Arguments) -> Outcome {
    let mut check = false;
    let mut repaint = false;
    for argument in arguments.by_ref() {
        match argument.as_str() {
            "--check" => check = true,
            "--repaint" => repaint = true,
            "--help" | "-h" => {
                print!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(unknown(other)),
        }
    }
    let repository = repository();
    let generation = generate(&repository, repaint && !check)?;
    for problem in &generation.problems {
        eprintln!("warning: {problem}");
    }
    let output = repository.join(OUTPUT);
    let (changed, stale) = differences(&output, &generation.files, !check)?;
    if check {
        for path in &changed {
            println!("{OUTPUT}/{path} is out of date");
        }
        for path in &stale {
            println!("{OUTPUT}/{path} is no longer generated");
        }
        if changed.is_empty() && stale.is_empty() && generation.problems.is_empty() {
            println!("The site in {OUTPUT}/ is current.");
            return Ok(ExitCode::SUCCESS);
        }
        println!("Run cargo site to regenerate it.");
        return Ok(ExitCode::FAILURE);
    }
    for path in &changed {
        let target = output.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        fs::write(&target, &generation.files[path])
            .map_err(|error| format!("{}: {error}", target.display()))?;
    }
    for path in &stale {
        let target: PathBuf = output.join(path);
        fs::remove_file(&target).map_err(|error| format!("{}: {error}", target.display()))?;
    }
    println!(
        "Wrote {} of {} files to {OUTPUT}/ and removed {}.",
        changed.len(),
        generation.files.len(),
        stale.len()
    );
    Ok(if generation.problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::{differences, generate, normalize, relative, strip_framing};
    use crate::repository;

    #[test]
    fn a_relative_reference_climbs_only_as_far_as_it_must() {
        assert_eq!(relative("index", "quickstart"), "quickstart");
        assert_eq!(relative("language/charts", "language/tables"), "tables");
        assert_eq!(relative("language/charts", "guides/text"), "../guides/text");
        assert_eq!(
            relative("agents/references/text", "assets/images/a.png"),
            "../../assets/images/a.png"
        );
        assert_eq!(relative("guides/text", "llms.txt"), "../llms.txt");
    }

    #[test]
    fn a_reference_is_resolved_against_its_source() {
        assert_eq!(
            normalize("docs/specification", "../checklists/README.md").as_deref(),
            Some("docs/checklists/README.md")
        );
        assert_eq!(normalize("docs", "../../outside"), None);
    }

    #[test]
    fn the_framing_of_a_chapter_is_left_to_the_site() {
        let (_, title, body) =
            strip_framing("# Charts\n\n[Specification index](README.md) · Next\n\nText.\n");
        assert_eq!(title.as_deref(), Some("Charts"));
        assert_eq!(body, "Text.\n");
        let (fields, title, body) =
            strip_framing("---\ntitle: Quickstart\ndescription: First steps.\n---\n\nText.\n");
        assert_eq!(fields["title"], "Quickstart");
        assert_eq!(fields["description"], "First steps.");
        assert_eq!(title, None);
        assert_eq!(body, "Text.\n");
    }

    /// The published site follows its sources: a change to a page, to the
    /// specification or to the skill regenerates the site in the same commit.
    #[test]
    fn the_published_site_is_current_and_every_link_resolves() {
        let generation = generate(&repository(), false).unwrap();
        assert!(generation.problems.is_empty(), "{:#?}", generation.problems);
        let (changed, stale) =
            differences(&repository().join(super::OUTPUT), &generation.files, false).unwrap();
        assert!(
            changed.is_empty() && stale.is_empty(),
            "run cargo site: {changed:?} differ and {stale:?} are stale"
        );
    }
}
