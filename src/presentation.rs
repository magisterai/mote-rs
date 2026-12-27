//! Resolved deck geometry and defaults shared by editable and native slides.
pub(crate) mod animation;
pub(crate) mod automatic;
pub(crate) mod backgrounds;
pub(crate) mod fields;
pub(crate) mod images;
pub(crate) mod layouts;
pub(crate) mod pages;
mod segmentation;
mod simplified;
pub(crate) mod stacks;
pub(crate) mod support;
pub(crate) mod tables;
pub(crate) mod text;
use crate::{
    model::{Document, Element, ElementKind, Properties, Value},
    properties::{object, text},
};

pub(crate) struct Deck {
    pub slides: Vec<Slide>,
    pub width: i64,
    pub height: i64,
    pub size_type: &'static str,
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
    /// The area in which a page without a body stacks what has no place.
    area: Option<[i64; 4]>,
    /// The header and the footer, with the edge of the page to which each is
    /// next and its distance from the edge.
    stories: Vec<Story>,
    pub background: backgrounds::Background,
    pub metadata: fields::SlideMetadata,
}
/// The size of the slides of a declared deck, and the name of the size in PPTX.
#[derive(Clone, Copy)]
struct DeckSize {
    width: i64,
    height: i64,
    name: &'static str,
}
const WIDE: DeckSize = DeckSize {
    width: 12192000,
    height: 6858000,
    name: "screen16x9",
};
fn deck_size(presentation: &crate::model::Presentation) -> Result<DeckSize, String> {
    let dimension = |name: &str| {
        presentation
            .dimensions
            .get(name)
            .map(|value| units(Some(value)).ok_or_else(|| format!("invalid presentation {name}")))
            .transpose()
    };
    let size = match (dimension("width")?, dimension("height")?) {
        (Some(width), Some(height)) => DeckSize {
            width,
            height,
            name: "custom",
        },
        _ if text(&presentation.properties, "size") == "standard" => DeckSize {
            width: 9144000,
            height: 6858000,
            name: "screen4x3",
        },
        _ => WIDE,
    };
    if size.width <= 0 || size.height <= 0 {
        return Err("presentation dimensions must be positive".into());
    }
    Ok(size)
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
    /// The area in which loose content is stacked as it stands. Without one,
    /// the content is divided among frames in which its text shrinks.
    area: Option<[i64; 4]>,
}
impl Deck {
    /// Resolves the slides of a source: its pages without a body, or else what
    /// its boundaries divide into slides.
    pub fn resolve(
        document: &Document,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
    ) -> Result<Self, String> {
        match pages::parts(document) {
            Some(parts) if !pages::is_deck(document) => {
                let count = parts.iter().filter(|part| part.body == Some(false)).count();
                let numbers: Vec<_> = (1..=count).collect();
                let mut deck = Self::of_pages(document, &parts, &numbers, count, measurer)?;
                deck.add_stories(document, &parts, measurer)?;
                if parts.iter().any(|part| part.body != Some(false)) {
                    deck.warnings
                        .push("the text of the document is left out of the presentation".into());
                }
                let sizes = deck.slides.iter().map(|slide| slide.size);
                if sizes.clone().any(|size| size != [deck.width, deck.height]) {
                    deck.warnings.push(
                        "a presentation has one page size, and takes that of its first page".into(),
                    );
                }
                Ok(deck)
            }
            _ => Self::of_segments(document, measurer),
        }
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
        Ok(())
    }

    /// Resolves the parts of a document that are pages without a body, of which
    /// each has a number.
    pub fn of_pages(
        document: &Document,
        parts: &[crate::model::Section],
        numbers: &[usize],
        total: usize,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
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
            drafts.push(Draft {
                element,
                size: [geometry.width, geometry.height]
                    .map(|points| (points * 12700.0).round() as i64),
                area: Some(pages::area(&geometry)),
            });
        }
        let theme = if pages::is_deck(document) {
            Theme::resolve(document)
        } else {
            Theme::of_styles(document)
        };
        let is_deck = pages::parts(document)
            .is_some_and(|parts| parts.iter().all(|part| part.body == Some(false)));
        let warnings = if is_deck {
            support::style_warnings(document).into_iter().collect()
        } else {
            Vec::new()
        };
        Self::build(document, theme, drafts, "custom", warnings, measurer)
    }

    fn of_segments(
        document: &Document,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
    ) -> Result<Self, String> {
        let properties = &document.presentation.properties;
        let DeckSize {
            width,
            height,
            name: size_type,
        } = deck_size(&document.presentation)?;
        let mut warnings = Vec::new();
        for name in properties.keys() {
            if ![
                "size",
                "width",
                "height",
                "background",
                "theme",
                "footer",
                "date",
                "slide_number",
                "render_at",
                "field_text",
            ]
            .contains(&name.as_str())
            {
                warnings.push(format!(
                    "presentation.{name} is retained without an output effect"
                ));
            }
        }
        let mut slides = segmentation::slides(&document.content);
        if slides.is_empty() {
            slides.push(pages::blank(Vec::new()));
        }
        let draft = |element| Draft {
            element,
            size: [width, height],
            area: None,
        };
        let drafts = slides.into_iter().map(draft).collect();
        warnings.extend(support::document_warnings(document));
        warnings.extend(support::style_warnings(document));
        let theme = Theme::resolve(document);
        Self::build(document, theme, drafts, size_type, warnings, measurer)
    }

    fn build(
        document: &Document,
        theme: Theme,
        drafts: Vec<Draft>,
        size_type: &'static str,
        mut warnings: Vec<String>,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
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
            pages::take_notes(&mut element);
            simplified::simplify(&mut element.children, &anchors, &mut simplifications);
            let layouts = layouts::Layouts::resolve(&document.presentation, size)?;
            if let Some(resolved) = layouts.apply(&element)? {
                element = resolved;
            } else if area.is_none() {
                element.children = automatic::elements(&element.children, size, |chart, size| {
                    crate::layout::charts::automatic_frame_fits(
                        document, chart, &theme, size, measurer,
                    )
                    .map_err(|error| error.to_string())
                })?;
            }
            images::contain_by_default(&mut element.children);
            slides.push(element);
            places.push((size, area));
        }
        warnings.extend(simplifications);
        warnings.extend(support::slide_warnings(&slides));
        let today = fields::current_date(document, &slides, &mut warnings);
        let [width, height] = places
            .first()
            .map_or([12192000, 6858000], |(size, _)| *size);
        Ok(Self {
            slides: slides
                .into_iter()
                .zip(places)
                .map(|(element, (size, area))| Slide {
                    metadata: fields::SlideMetadata::resolve(document, &element, &today),
                    background: backgrounds::Background::resolve(document, &element),
                    element,
                    size,
                    area,
                    stories: Vec::new(),
                })
                .collect(),
            width,
            height,
            size_type,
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
            if let Some(area) = slide.area {
                content = stacks::page(content, area, &mut measures, &mut self.warnings)?;
                for mut story in std::mem::take(&mut slide.stories) {
                    let [left, _, width, _] = area;
                    let height =
                        stacks::fit_height(&mut story.text, [left, 0, width], &mut measures)?;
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
                }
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
        let mut content = element
            .children
            .iter()
            .filter(|node| automatic::meaningful(node));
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
    pub name: String,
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
        let font = if normal.measurement.font == theme.body {
            &theme.heading
        } else {
            &normal.measurement.font
        };
        theme.heading = styled(font, "", "Heading1").measurement.font;
        theme.body = normal.measurement.font;
        theme.colors[0] = normal.color;
        theme.size = Some(normal.measurement.size_points).filter(|size| *size > 0.0);
        theme
    }

    /// The background that the theme gives every page, unless it is the white of
    /// the paper.
    pub(crate) fn stated_background(&self) -> Option<&String> {
        Some(&self.colors[1]).filter(|color| !color.eq_ignore_ascii_case("FFFFFF"))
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

    fn resolve(document: &Document) -> Self {
        let mut theme = Self {
            name: "Mote".into(),
            colors: [
                "111827", "FFFFFF", "1F2937", "F9FAFB", "2563EB", "059669", "D97706", "DC2626",
                "7C3AED", "0891B2", "2563EB", "7C3AED",
            ]
            .map(str::to_owned),
            heading: "Aptos Display".into(),
            body: "Aptos".into(),
            size: None,
        };
        let declared = |names: &[&str]| {
            names.iter().find_map(|name| {
                document
                    .fonts
                    .get(*name)
                    .map(|font| text(&font.properties, "latin"))
                    .filter(|name| !name.is_empty())
            })
        };
        theme.heading = declared(&["display", "heading"]).unwrap_or(theme.heading);
        theme.body = declared(&["body", "default"])
            .or_else(|| {
                let name = text(&document.defaults, "default_font");
                (!name.is_empty()).then(|| font_name(document, &name))
            })
            .unwrap_or(theme.body);
        if let Some(properties) = object(&document.presentation.properties, "theme") {
            let name = text(properties, "name");
            if !name.is_empty() {
                theme.name = name;
            }
            if let Some(colors) = object(properties, "colors") {
                for (index, names) in [
                    vec!["dark1", "text"],
                    vec!["light1", "background"],
                    vec!["dark2"],
                    vec!["light2"],
                    vec!["accent1"],
                    vec!["accent2"],
                    vec!["accent3"],
                    vec!["accent4"],
                    vec!["accent5"],
                    vec!["accent6"],
                    vec!["hyperlink", "hlink"],
                    vec!["followed_hyperlink", "fol_hlink"],
                ]
                .iter()
                .enumerate()
                {
                    if let Some(color) = names.iter().find_map(|name| color(colors.get(*name))) {
                        theme.colors[index] = color;
                    }
                }
            }
            if let Some(fonts) = object(properties, "fonts") {
                for (names, target) in [
                    (["heading", "major"], &mut theme.heading),
                    (["body", "minor"], &mut theme.body),
                ] {
                    if let Some(name) = names
                        .iter()
                        .map(|name| text(fonts, name))
                        .find(|name| !name.is_empty())
                    {
                        *target = font_name(document, &name);
                    }
                }
            }
        }
        theme
    }
}
