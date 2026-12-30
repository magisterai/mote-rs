use super::{Error, escape};
use crate::{
    layout::overflow,
    model::{Content, Document, ElementKind},
    presentation::{Deck, font_name},
    xml::HEADER,
};
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};

pub(super) struct Relationship {
    pub kind: &'static str,
    pub target: String,
    pub external: bool,
}
pub(super) fn relationships(values: &[Relationship]) -> Result<String, Error> {
    let mut output = format!(
        r#"{HEADER}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#
    );
    for (index, value) in values.iter().enumerate() {
        let target = escape(&value.target)?;
        let mode = if value.external {
            r#" TargetMode="External""#
        } else {
            ""
        };
        let kind = if value.kind == "core-properties" {
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties"
                .into()
        } else if value.kind.starts_with("http") {
            value.kind.to_owned()
        } else {
            format!(
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/{}",
                value.kind
            )
        };
        output.push_str(&format!(
            r#"<Relationship Id="rId{}" Type="{kind}" Target="{target}"{mode}/>"#,
            index + 1
        ));
    }
    output.push_str("</Relationships>");
    Ok(output)
}
fn relation(kind: &'static str, target: impl Into<String>) -> Relationship {
    Relationship {
        kind,
        target: target.into(),
        external: false,
    }
}
fn render_template(source: &str, values: &[(&str, String)]) -> Result<String, Error> {
    let source = source.replace(">\n<", "><");
    let mut remaining = source.trim_end();
    let mut output = String::new();
    // Scan only the template. Authored values may themselves contain tokens.
    while let Some((literal, token)) = remaining.split_once("{{") {
        output.push_str(literal);
        let (name, rest) = token
            .split_once("}}")
            .ok_or_else(|| Error("unterminated PPTX template token".into()))?;
        let (_, value) = values
            .iter()
            .find(|(key, _)| *key == name)
            .ok_or_else(|| Error(format!("unknown PPTX template token: {name}")))?;
        output.push_str(value);
        remaining = rest;
    }
    output.push_str(remaining);
    Ok(output)
}
pub(super) fn write(
    document: &Document,
    deck: &mut Deck,
    measurer: &mut crate::measurement::TextMeasurer<'_>,
    images: &crate::media::ImageCatalog,
    fonts: &crate::office::EmbeddedFonts,
) -> Result<Vec<u8>, Error> {
    let mut parts = BTreeMap::new();
    for (name, value) in [
        (
            "ppt/slideLayouts/slideLayout1.xml",
            include_str!("templates/blank-layout.xml"),
        ),
        (
            "ppt/presProps.xml",
            include_str!("templates/presentation-properties.xml"),
        ),
        (
            "ppt/viewProps.xml",
            include_str!("templates/view-properties.xml"),
        ),
        (
            "ppt/tableStyles.xml",
            include_str!("templates/table-styles.xml"),
        ),
    ] {
        parts.insert(name.to_owned(), render_template(value, &[])?);
    }
    parts.insert(
        "docProps/core.xml".into(),
        render_template(
            include_str!("templates/core-properties.xml"),
            &[(
                "title",
                escape(&{
                    let title = crate::properties::text(&document.metadata, "title");
                    if title.is_empty() {
                        crate::properties::text(&document.properties, "title")
                    } else {
                        title
                    }
                })?,
            )],
        )?,
    );
    parts.insert(
        "_rels/.rels".into(),
        relationships(&[
            relation("officeDocument", "ppt/presentation.xml"),
            relation("core-properties", "docProps/core.xml"),
            relation("extended-properties", "docProps/app.xml"),
        ])?,
    );
    parts.insert(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
        relationships(&[
            relation("slideLayout", "../slideLayouts/slideLayout1.xml"),
            relation("theme", "../theme/theme1.xml"),
        ])?,
    );
    parts.insert(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
        relationships(&[relation("slideMaster", "../slideMasters/slideMaster1.xml")])?,
    );
    let default_tab = (crate::layout::tab_interval(document) * 12700.0).round() as i64;
    let master_values = [
        ("content_width", (deck.width - 914400).max(0)),
        ("body_height", (deck.height - 2332037).max(0)),
        ("footer_y", (deck.height - 501650).max(0)),
        ("footer_center", ((deck.width - 2895600) / 2).max(0)),
        ("slide_number_x", (deck.width - 2590800).max(0)),
        ("default_tab", default_tab),
    ]
    .map(|(name, value)| (name, value.to_string()));
    let master = render_template(include_str!("templates/slide-master.xml"), &master_values)?;
    parts.insert("ppt/slideMasters/slideMaster1.xml".into(), master);
    let color_names: Vec<_> = (0..deck.theme.colors.len())
        .map(|index| format!("color_{index}"))
        .collect();
    let mut theme_values = vec![
        (
            "heading_font",
            escape(&font_name(document, &deck.theme.heading))?,
        ),
        ("body_font", escape(&font_name(document, &deck.theme.body))?),
    ];
    theme_values.extend(
        color_names
            .iter()
            .zip(&deck.theme.colors)
            .map(|(name, color)| (name.as_str(), color.clone())),
    );
    let theme = render_template(include_str!("templates/theme.xml"), &theme_values)?;
    parts.insert("ppt/theme/theme1.xml".into(), theme);
    let mut slide_ids = String::new();
    let mut presentation_relations = vec![relation("slideMaster", "slideMasters/slideMaster1.xml")];
    let mut chart_parts = Vec::new();
    let mut notes_count = 0;
    let mut next_shape = 2;
    let mut pictures = super::pictures::Pictures::new(images);
    for (index, slide) in deck.slides.iter().enumerate() {
        let number = index + 1;
        slide_ids.push_str(&format!(
            r#"<p:sldId id="{}" r:id="rId{}"/>"#,
            256 + index,
            index + 2
        ));
        presentation_relations.push(relation("slide", format!("slides/slide{number}.xml")));
        let mut output = format!("{HEADER}<p:sld {}><p:cSld>", super::ROOT_ATTRIBUTES);
        let mut relations = vec![relation("slideLayout", "../slideLayouts/slideLayout1.xml")];
        let (background, picture) = pictures.background(
            &slide.background,
            [deck.width, deck.height],
            &deck.theme.colors[1],
            &mut next_shape,
            &mut relations,
        )?;
        output.push_str(&background);
        output.push_str("<p:spTree>");
        output.push_str(super::GROUP);
        output.push_str(&picture);
        let mut items = Vec::new();
        super::groups::items(
            &slide.element.children,
            &format!("page[{index}].content"),
            &mut items,
        );
        let mut timeline = super::timing::Timeline::default();
        let mut identifiers = std::collections::BTreeMap::new();
        for item in items {
            let (content, path) = match item {
                super::groups::Item::Open(group) => {
                    timeline.record(next_shape, group);
                    output.push_str(&super::groups::open(group, &mut next_shape)?);
                    continue;
                }
                super::groups::Item::Close => {
                    output.push_str("</p:grpSp>");
                    continue;
                }
                super::groups::Item::Object(content, path) => (content, path),
            };
            let Content::Element(element) = content else {
                return Err(Error(
                    "PPTX currently requires positioned slide objects".into(),
                ));
            };
            super::numbering::warn(element, &mut deck.warnings);
            // Every writer of an object takes the next shape identifier first.
            if !(element.kind == ElementKind::Box && element.children.is_empty()) {
                timeline.record(next_shape, element);
            }
            if element.kind == ElementKind::Shape {
                identifiers.insert(
                    crate::properties::text(&element.attributes, "name"),
                    next_shape,
                );
                let shape = super::shapes::write(
                    element,
                    document,
                    &deck.theme,
                    measurer,
                    &mut next_shape,
                    &mut relations,
                )?;
                output.push_str(&shape.markup);
                if shape.text_is_cut_off {
                    deck.warnings
                        .push(overflow::slide_frame_text(element, &path));
                }
                continue;
            }
            if element.kind == ElementKind::Line {
                output.push_str(&super::shapes::connector(element, &mut next_shape)?);
                continue;
            }
            if element.kind != ElementKind::Box {
                return Err(Error(format!(
                    "PPTX does not yet support {} slide objects",
                    element.kind.as_text()
                )));
            }
            if element.children.is_empty() {
                deck.warnings.push("PPTX omits empty boxes".into());
                continue;
            }
            if let [Content::Element(chart)] = element.children.as_slice()
                && chart.kind == ElementKind::Chart
            {
                output.push_str(&super::charts::write(
                    document,
                    element,
                    chart,
                    &deck.theme,
                    &mut next_shape,
                    &mut relations,
                    &mut chart_parts,
                )?);
                continue;
            }
            if let [Content::Element(table)] = element.children.as_slice()
                && table.kind == ElementKind::Table
            {
                let mut resolved = crate::presentation::tables::SlideTable::resolve(
                    document,
                    element,
                    table,
                    &deck.theme,
                )
                .map_err(Error)?;
                if resolved.grid.column_count == 0 {
                    // The identifier is taken as for a table that is written.
                    next_shape += 1;
                    deck.warnings.push("PPTX omits empty tables".into());
                    continue;
                }
                resolved.heights = crate::layout::presentation::tables::row_heights(
                    document,
                    &resolved,
                    &deck.theme,
                    measurer,
                )
                .map_err(|error| Error(error.to_string()))?;
                output.push_str(&super::tables::write(
                    document,
                    element,
                    &resolved,
                    &deck.theme,
                    &mut next_shape,
                    &mut relations,
                )?);
                // The native layout of the table gives its warnings.
                deck.warnings.extend(
                    crate::layout::presentation::tables::place(
                        document,
                        element,
                        table,
                        &deck.theme,
                        measurer,
                        &mut crate::layout::TextPage::default(),
                        &overflow::slide_object(element, &path),
                    )
                    .map_err(|error| Error(error.to_string()))?,
                );
                continue;
            }
            let mut placeholder;
            let element = if let Some(image) = crate::presentation::images::child(element) {
                if let Some(picture) =
                    pictures.write(element, image, &mut next_shape, &mut relations)?
                {
                    output.push_str(&picture);
                    continue;
                }
                placeholder = element.clone();
                let label = crate::media::replacement(&image.attributes);
                placeholder.children = vec![Content::Text(label)];
                &placeholder
            } else {
                if crate::layout::presentation::prepare_box(
                    document,
                    element,
                    &deck.theme,
                    measurer,
                )
                .map_err(|error| Error(error.to_string()))?
                .fitted
                .is_cut_off()
                {
                    deck.warnings
                        .push(overflow::slide_frame_text(element, &path));
                }
                element
            };
            output.push_str(&super::boxes::write(
                element,
                document,
                &deck.theme,
                measurer,
                &mut deck.warnings,
                &mut next_shape,
                &mut relations,
                slide.placeholder(element),
            )?);
        }
        if let Some(title) = slide.hidden_title() {
            output.push_str(&super::boxes::hidden_title(&title, &mut next_shape)?);
        }
        if !slide.notes.is_empty() {
            notes_count += 1;
            relations.push(relation(
                "notesSlide",
                format!("../notesSlides/notesSlide{notes_count}.xml"),
            ));
            parts.insert(
                format!("ppt/notesSlides/notesSlide{notes_count}.xml"),
                super::notes::write(
                    &slide.notes,
                    document,
                    &deck.theme,
                    measurer,
                    &mut deck.warnings,
                    &mut next_shape,
                )?,
            );
            parts.insert(
                format!("ppt/notesSlides/_rels/notesSlide{notes_count}.xml.rels"),
                relationships(&[
                    relation("slide", format!("../slides/slide{number}.xml")),
                    relation("notesMaster", "../notesMasters/notesMaster1.xml"),
                ])?,
            );
        }
        output = super::shapes::attach(&output, &identifiers)?;
        output.push_str("</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>");
        if let Some(duration) =
            crate::properties::number(&slide.element.attributes, "advance_after")
        {
            output.push_str(&super::timing::advance(duration));
        }
        output.push_str(&timeline.write([deck.width, deck.height]));
        output.push_str("</p:sld>");
        for relation in relations
            .iter_mut()
            .filter(|relation| relation.kind == "slide")
        {
            let holds = |labels: &Vec<String>| labels.contains(&relation.target);
            if let Some(index) = deck.slides.iter().position(|slide| holds(&slide.labels)) {
                relation.target = format!("slide{}.xml", index + 1);
            }
        }
        parts.insert(format!("ppt/slides/slide{number}.xml"), output);
        parts.insert(
            format!("ppt/slides/_rels/slide{number}.xml.rels"),
            relationships(&relations)?,
        );
    }
    for (kind, target) in [
        ("presProps", "presProps.xml"),
        ("viewProps", "viewProps.xml"),
        ("theme", "theme/theme1.xml"),
        ("tableStyles", "tableStyles.xml"),
    ] {
        presentation_relations.push(relation(kind, target));
    }
    if notes_count > 0 {
        presentation_relations.push(relation("notesMaster", "notesMasters/notesMaster1.xml"));
        parts.insert(
            "ppt/notesMasters/notesMaster1.xml".into(),
            super::notes::master(),
        );
        parts.insert(
            "ppt/notesMasters/_rels/notesMaster1.xml.rels".into(),
            relationships(&[relation("theme", "../theme/theme1.xml")])?,
        );
    }
    let (embedded_fonts, font_files) = super::fonts::write(fonts, &mut presentation_relations)?;
    parts.insert(
        "ppt/_rels/presentation.xml.rels".into(),
        relationships(&presentation_relations)?,
    );
    let presentation = render_template(
        include_str!("templates/presentation.xml"),
        &[
            ("slide_ids", slide_ids),
            ("default_tab", default_tab.to_string()),
            (
                "embeds_fonts",
                if fonts.is_empty() {
                    String::new()
                } else {
                    r#" embedTrueTypeFonts="1""#.into()
                },
            ),
            ("embedded_fonts", embedded_fonts),
            ("width", deck.width.to_string()),
            ("height", deck.height.to_string()),
        ],
    )?;
    parts.insert("ppt/presentation.xml".into(), presentation);
    let titles = (1..=deck.slides.len())
        .map(|number| format!("<vt:lpstr>Slide {number}</vt:lpstr>"))
        .collect::<String>();
    parts.insert(
        "docProps/app.xml".into(),
        render_template(
            include_str!("templates/application-properties.xml"),
            &[
                ("slide_count", deck.slides.len().to_string()),
                ("titles", titles),
                ("notes_count", notes_count.to_string()),
            ],
        )?,
    );
    let mut types = format!(
        r#"{HEADER}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#
    );
    for (extension, kind) in [
        ("png", "png"),
        ("jpg", "jpeg"),
        ("jpeg", "jpeg"),
        ("gif", "gif"),
    ] {
        types.push_str(&format!(
            r#"<Default Extension="{extension}" ContentType="image/{kind}"/>"#
        ));
    }
    if !font_files.is_empty() {
        types.push_str(super::fonts::CONTENT_TYPE);
    }
    if !chart_parts.is_empty() {
        types.push_str(r#"<Default Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/>"#);
    }
    for (name, kind) in [
        ("docProps/core.xml", "package.core-properties+xml"),
        ("docProps/app.xml", "extended-properties+xml"),
        (
            "ppt/presentation.xml",
            "presentationml.presentation.main+xml",
        ),
        (
            "ppt/slideMasters/slideMaster1.xml",
            "presentationml.slideMaster+xml",
        ),
        (
            "ppt/slideLayouts/slideLayout1.xml",
            "presentationml.slideLayout+xml",
        ),
        ("ppt/theme/theme1.xml", "theme+xml"),
        ("ppt/presProps.xml", "presentationml.presProps+xml"),
        ("ppt/viewProps.xml", "presentationml.viewProps+xml"),
        ("ppt/tableStyles.xml", "presentationml.tableStyles+xml"),
    ] {
        let prefix = if kind.starts_with("package.") {
            "application/vnd.openxmlformats-"
        } else {
            "application/vnd.openxmlformats-officedocument."
        };
        types.push_str(&format!(
            r#"<Override PartName="/{name}" ContentType="{prefix}{kind}"/>"#
        ));
    }
    if notes_count > 0 {
        types.push_str(r#"<Override PartName="/ppt/notesMasters/notesMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml"/>"#);
    }
    for number in 1..=deck.slides.len() {
        types.push_str(&format!(r#"<Override PartName="/ppt/slides/slide{number}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#));
    }
    for number in 1..=notes_count {
        types.push_str(&format!(r#"<Override PartName="/ppt/notesSlides/notesSlide{number}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml"/>"#));
    }
    for chart in &chart_parts {
        for part in chart.charts() {
            types.push_str(&format!(
                r#"<Override PartName="/ppt/charts/{}" ContentType="{}"/>"#,
                part.name, part.content_type
            ));
            parts.insert(format!("ppt/charts/{}", part.name), part.content.clone());
        }
        parts.insert(
            format!("ppt/charts/_rels/{}.rels", chart.chart.name),
            chart.relationships.clone(),
        );
    }
    types.push_str("</Types>");
    parts.insert("[Content_Types].xml".into(), types);
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, value) in parts {
        archive.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )?;
        archive.write_all(value.as_bytes())?;
    }
    let workbooks = chart_parts.into_iter().map(|chart| {
        (
            format!("ppt/embeddings/{}", chart.workbook_name),
            std::sync::Arc::<[u8]>::from(chart.workbook),
        )
    });
    let font_files = font_files
        .into_iter()
        .map(|(name, bytes)| (name, bytes.into()));
    let files = pictures
        .media
        .into_iter()
        .chain(workbooks)
        .chain(font_files);
    for (name, bytes) in files {
        archive.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )?;
        archive.write_all(&bytes)?;
    }
    Ok(archive.finish()?.into_inner())
}
