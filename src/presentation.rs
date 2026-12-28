//! Resolved pages without a body, shared by editable and native output.
pub(crate) mod animation;
pub(crate) mod backgrounds;
pub(crate) mod images;
pub(crate) mod layouts;
pub(crate) mod pages;
mod simplified;
pub(crate) mod stacks;
pub(crate) mod support;
pub(crate) mod tables;
pub(crate) mod text;
use crate::{
    model::{Document, Element, ElementKind, Properties, Value},
    properties::{object, text},
};

/// The font of a slide where nothing states another.
pub(crate) const BODY_FONT: &str = "Aptos";

pub(crate) struct Deck {
    pub slides: Vec<Slide>,
    pub width: i64,
    pub height: i64,
    pub theme: Theme,
    pub warnings: Vec<String>,
    /// The time in seconds at which the slides are rendered. Without one a
    /// slide is rendered as authored, its effects disregarded.
    pub time: Option<f64>,
}
pub(crate) struct Slide {
    pub element: Element,
    /// The width and the height of the page.
    pub size: [i64; 2],
    /// The area in which the page stacks what has no place.
    area: [i64; 4],
    /// The header and the footer, with the edge of the page to which each is
    /// next and its distance from the edge.
    stories: Vec<Story>,
    /// Whether the last object of the page is its footer.
    has_footer: bool,
    pub background: backgrounds::Background,
    /// What is said while the page is shown.
    pub notes: String,
}
impl Slide {
    /// The title that the section of the page states, unless a heading of the
    /// page shows it.
    pub fn hidden_title(&self) -> Option<String> {
        let stated = text(&self.element.attributes, "title");
        let is_shown = |title: &Element| crate::tables::plain_text(&title.children) == stated;
        (!stated.trim().is_empty() && !title(&self.element).is_some_and(is_shown)).then_some(stated)
    }

    /// The placeholder of PowerPoint that an object of the page is: the title,
    /// which the outline and a screen reader state, or the footer.
    pub fn placeholder(&self, object: &Element) -> Option<&'static str> {
        let is = |other: Option<&Element>| other.is_some_and(|other| std::ptr::eq(other, object));
        if is(title(&self.element)) && self.hidden_title().is_none() {
            return Some(r#"type="title""#);
        }
        let last = match self.element.children.last() {
            Some(crate::model::Content::Element(last)) => Some(last),
            _ => None,
        };
        (self.has_footer && is(last)).then_some(r#"type="ftr" sz="quarter" idx="11""#)
    }
}
/// A header or a footer of a slide.
pub(crate) struct Story {
    text: Element,
    is_header: bool,
    /// Where the first line of a header or the last line of a footer stands, as
    /// a document places it.
    baseline: f64,
}
/// A slide before its loose content has places.
struct Draft {
    element: Element,
    size: [i64; 2],
    area: [i64; 4],
}
impl Deck {
    /// Resolves the slides of a presentation: the pages of a document without a body.
    pub fn resolve(
        document: &Document,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
    ) -> Result<Self, String> {
        let parts = pages::parts(document).unwrap_or_default();
        let count = parts.iter().filter(|part| part.body == Some(false)).count();
        let numbers: Vec<_> = (1..=count).collect();
        let mut deck = Self::of_pages(document, &parts, &numbers, count)?;
        deck.add_stories(document, &parts, measurer)?;
        if count < parts.len() {
            deck.warnings
                .push("the text of the document is left out of the presentation".into());
        }
        let is_first_size = |slide: &Slide| slide.size == [deck.width, deck.height];
        if !deck.slides.iter().all(is_first_size) {
            deck.warnings
                .push("a presentation has one page size, and takes that of its first page".into());
        }
        Ok(deck)
    }

    /// Gives the slides the headers and the footers of their pages, which the
    /// layout of a document places by itself.
    fn add_stories(
        &mut self,
        document: &Document,
        parts: &[crate::model::Section],
        measurer: &mut crate::measurement::TextMeasurer<'_>,
    ) -> Result<(), String> {
        let pages = parts.iter().filter(|part| part.body == Some(false));
        let anchors = crate::references::Catalog::build(document);
        let mut warnings = std::collections::BTreeSet::new();
        let total = self.slides.len();
        for (index, (slide, part)) in self.slides.iter_mut().zip(pages).enumerate() {
            let geometry = crate::layout::PageGeometry::from_section(part)
                .map_err(|error| error.to_string())?;
            for (is_header, story) in [(true, &part.header), (false, &part.footer)] {
                let place = (geometry, index + 1, total);
                let baselines =
                    crate::layout::stories::baselines(story, is_header, place, document, measurer)
                        .map_err(|error| error.to_string())?;
                let baseline = if is_header {
                    baselines.first()
                } else {
                    baselines.last()
                };
                let text = pages::story(document, part, is_header);
                if let (Some(mut text), Some(baseline)) = (text, baseline) {
                    simplified::simplify(&mut text.children, &anchors, &mut warnings);
                    crate::containment::contain_story(&mut text.children, &mut warnings);
                    crate::layout::fields::resolve(
                        &mut text.children,
                        index + 1,
                        total,
                        None,
                        &Default::default(),
                    );
                    slide.stories.push(Story {
                        text,
                        is_header,
                        baseline: *baseline,
                    });
                }
            }
        }
        self.warnings.extend(warnings);
        Ok(())
    }

    /// Resolves the parts of a document that are pages without a body, of which
    /// each has a number.
    pub fn of_pages(
        document: &Document,
        parts: &[crate::model::Section],
        numbers: &[usize],
        total: usize,
    ) -> Result<Self, String> {
        let mut drafts = Vec::new();
        for part in parts.iter().filter(|part| part.body == Some(false)) {
            let geometry = crate::layout::PageGeometry::from_section(part)
                .map_err(|error| error.to_string())?;
            let [crate::model::Content::Element(slide)] = part.content.as_slice() else {
                continue;
            };
            let mut element = slide.clone();
            crate::layout::fields::resolve(
                &mut element.children,
                numbers.get(drafts.len()).copied().unwrap_or(1),
                total,
                None,
                &Default::default(),
            );
            let [Some(width), Some(height)] = [geometry.width, geometry.height].map(|value| {
                units(Some(&Value::Length {
                    value,
                    unit: crate::model::Unit::Point,
                }))
            }) else {
                return Err("the page size exceeds the range of drawing units".into());
            };
            drafts.push(Draft {
                element,
                size: [width, height],
                area: pages::area(&geometry),
            });
        }
        let theme = Theme::of_styles(document);
        let is_deck = pages::parts(document)
            .is_some_and(|parts| parts.iter().all(|part| part.body == Some(false)));
        let warnings = if is_deck {
            support::style_warnings(document).into_iter().collect()
        } else {
            Vec::new()
        };
        Self::build(document, theme, drafts, warnings)
    }

    fn build(
        document: &Document,
        theme: Theme,
        drafts: Vec<Draft>,
        mut warnings: Vec<String>,
    ) -> Result<Self, String> {
        let mut places = Vec::new();
        let mut slides = Vec::new();
        let anchors = crate::references::Catalog::build(document);
        let mut simplifications = std::collections::BTreeSet::new();
        for Draft {
            mut element,
            size,
            area,
        } in drafts
        {
            let notes = pages::take_notes(&mut element);
            simplified::simplify(&mut element.children, &anchors, &mut simplifications);
            let layouts = layouts::Layouts::resolve(&document.layouts, size)?;
            if let Some(resolved) = layouts.apply(&element)? {
                element = resolved;
            }
            images::contain_by_default(&mut element.children);
            slides.push(element);
            places.push((size, area, notes));
        }
        warnings.extend(simplifications);
        warnings.extend(support::slide_warnings(&slides));
        let [width, height] = places
            .first()
            .map_or([12192000, 6858000], |(size, ..)| *size);
        Ok(Self {
            slides: slides
                .into_iter()
                .zip(places)
                .map(|(element, (size, area, notes))| Slide {
                    background: backgrounds::Background::resolve(document, &element),
                    notes,
                    has_footer: false,
                    element,
                    size,
                    area,
                    stories: Vec::new(),
                })
                .collect(),
            width,
            height,
            theme,
            warnings,
            time: document.time,
        })
    }
}

impl Deck {
    /// Replaces each box of several pieces by a group of boxes stacked down
    /// its frame. The step follows the loading of the pictures, whose
    /// proportions give their heights.
    pub fn stack(
        &mut self,
        document: &Document,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
        images: &crate::media::ImageCatalog,
    ) -> Result<(), String> {
        let mut measures = stacks::Measures {
            document,
            theme: &self.theme,
            measurer,
            images,
        };
        for slide in &mut self.slides {
            let mut content = std::mem::take(&mut slide.element.children);
            // What is painted first lies behind the rest.
            content.sort_by_key(|node| {
                !matches!(node, crate::model::Content::Element(object)
                    if crate::drawings::lies_behind(object))
            });
            content = stacks::page(content, slide.area, &mut measures, &mut self.warnings)?;
            for mut story in std::mem::take(&mut slide.stories) {
                let [left, _, width, _] = slide.area;
                let height = stacks::fit_height(&mut story.text, [left, 0, width], &mut measures)?;
                let own = measures.baselines(&story.text)?;
                let own = if story.is_header {
                    own.first()
                } else {
                    own.last()
                };
                let own = own.copied().unwrap_or(story.baseline);
                let top = ((story.baseline - own) * 12700.0).round() as i64;
                let bounds = stacks::position([left, top, width, height]);
                story.text.attributes.insert("position".into(), bounds);
                content.push(crate::model::Content::Element(story.text));
                slide.has_footer = !story.is_header;
            }
            slide.element.children = stacks::elements(content, &mut measures, &mut self.warnings)?;
        }
        Ok(())
    }
}

/// The box that holds the title of a slide: the first that is named so, or
/// that holds a heading and nothing else.
pub(crate) fn title(slide: &Element) -> Option<&Element> {
    let is_title = |element: &&Element| {
        let mut content = element.children.iter().filter(|node| node.is_meaningful());
        let is_heading = content.next().is_some_and(is_heading) && content.next().is_none();
        element.kind == ElementKind::Box
            && (is_heading || text(&element.attributes, "name") == "title")
    };
    let elements = slide.children.iter().filter_map(|node| match node {
        crate::model::Content::Element(element) => Some(element),
        crate::model::Content::Text(_) => None,
    });
    elements.into_iter().find(is_title)
}

fn is_heading(node: &crate::model::Content) -> bool {
    matches!(node, crate::model::Content::Element(element) if element.kind == ElementKind::Heading)
}

/// Returns the left, top, right and bottom, in drawing units, of the smallest
/// rectangle about the frame of an object or about the objects of a group.
pub(crate) fn extent(element: &Element) -> Option<[i64; 4]> {
    match element.kind {
        ElementKind::Group => element
            .children
            .iter()
            .filter_map(|child| match child {
                crate::model::Content::Element(child) => extent(child),
                crate::model::Content::Text(_) => None,
            })
            .reduce(|first, second| {
                [
                    first[0].min(second[0]),
                    first[1].min(second[1]),
                    first[2].max(second[2]),
                    first[3].max(second[3]),
                ]
            }),
        ElementKind::Line => {
            let endpoint = |name| {
                let fields = object(&element.attributes, name);
                ["x", "y"]
                    .map(|field| units(fields.and_then(|fields| fields.get(field))).unwrap_or(0))
            };
            let (start, end) = (endpoint("from"), endpoint("to"));
            Some([
                start[0].min(end[0]),
                start[1].min(end[1]),
                start[0].max(end[0]),
                start[1].max(end[1]),
            ])
        }
        _ => box_bounds(&element.attributes)
            .ok()
            .map(|[left, top, width, height]| [left, top, left + width, top + height]),
    }
}

pub(crate) fn box_bounds(attributes: &Properties) -> Result<[i64; 4], String> {
    let position = object(attributes, "position").ok_or("box position is missing")?;
    let coordinate = |name: &str, fallback| {
        position
            .get(name)
            .map(|value| units(Some(value)).ok_or_else(|| format!("invalid box position.{name}")))
            .transpose()
            .map(|value| value.unwrap_or(fallback))
    };
    Ok([
        coordinate("x", 0)?,
        coordinate("y", 0)?,
        coordinate("width", 3657600)?,
        coordinate("height", 1828800)?,
    ])
}

pub(crate) fn units(value: Option<&Value>) -> Option<i64> {
    crate::drawings::length_in_drawing_units(value)
}
pub(crate) fn color(value: Option<&Value>) -> Option<String> {
    crate::properties::hex_color(&value?.to_text())
}
pub(crate) fn font_name(document: &Document, name: &str) -> String {
    document
        .fonts
        .get(name)
        .map(|font| text(&font.properties, "latin"))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| name.into())
}
pub(crate) struct Theme {
    pub colors: [String; 12],
    pub heading: String,
    pub body: String,
    /// The size of text where a style of the document states one, in points.
    pub size: Option<f64>,
}
impl Theme {
    /// The theme of the pages of a document, which have the text of its styles:
    /// its font, color and size are those of `Normal`.
    fn of_styles(document: &Document) -> Self {
        let mut theme = Self::resolve(document);
        let styles = crate::layout::LayoutStyleResolver::for_drawing_text(document);
        // A page beside a text looks as the text does where no style is stated.
        let has_text = pages::parts(document)
            .is_some_and(|parts| parts.iter().any(|part| part.body != Some(false)));
        if has_text {
            theme.body = styles.default_text().measurement.font;
            theme.heading.clone_from(&theme.body);
            theme.colors[0] = "000000".into();
        }
        let states_size = ["default_size", "size"]
            .iter()
            .any(|name| document.defaults.contains_key(*name));
        let styled = |font: &str, color: &str, name: &str| {
            let mut base = styles.default_text();
            if !states_size {
                base.measurement.size_points = 0.0;
            }
            base.measurement.font = font.into();
            base.color = color.into();
            styles
                .drawing_paragraph(&base, &Properties::new(), name)
                .text
        };
        let normal = styled(&theme.body, &theme.colors[0], "Normal");
        // A heading has the font that `Normal` states, or else its own.
        let stated = styled("", "", "Normal").measurement.font;
        let font = if stated.is_empty() {
            &theme.heading
        } else {
            &stated
        };
        theme.heading = styled(font, "", "Heading1").measurement.font;
        theme.body = normal.measurement.font;
        theme.colors[0] = normal.color;
        let link = styled("", "", "Hyperlink").color;
        if !link.is_empty() {
            theme.colors[10] = link;
        }
        theme.size = Some(normal.measurement.size_points).filter(|size| *size > 0.0);
        theme
    }

    pub(crate) fn apply_chart_palette(&self, chart: &mut crate::charts::Chart) {
        let mut colors = self.colors[4..10].to_vec();
        colors.resize(colors.len().max(chart.colors.len()), String::new());
        for (index, color) in chart.colors.iter().enumerate() {
            if !color.is_empty() {
                colors[index] = color.clone();
            }
        }
        chart.colors = colors;
    }

    /// The colors of every presentation, and the fonts that a document declares.
    fn resolve(document: &Document) -> Self {
        let mut theme = Self {
            colors: [
                "111827", "FFFFFF", "1F2937", "F9FAFB", "2563EB", "059669", "D97706", "DC2626",
                "7C3AED", "0891B2", "2563EB", "7C3AED",
            ]
            .map(str::to_owned),
            heading: "Aptos Display".into(),
            body: BODY_FONT.into(),
            size: None,
        };
        // A font keeps the name of its declaration, which may name its files.
        let declared = |names: &[&str]| {
            names
                .iter()
                .find(|name| {
                    let font = document.fonts.get(**name);
                    font.is_some_and(|font| !text(&font.properties, "latin").is_empty())
                })
                .map(|name| (*name).to_owned())
        };
        theme.heading = declared(&["display", "heading"]).unwrap_or(theme.heading);
        theme.body = declared(&["body", "default"])
            .or_else(|| {
                let name = text(&document.defaults, "default_font");
                (!name.is_empty()).then_some(name)
            })
            .unwrap_or(theme.body);
        theme
    }
}
