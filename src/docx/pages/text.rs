//! The text of an object, written from the paragraphs that a slide resolves.
use super::{super::numbering::ListBullet, Error, Writer, xml};
use crate::{
    drawings::paragraphs::{DrawingListMarker, DrawingParagraph},
    layout::{
        Capitalization, LineSpacing, SLIDE_LINE_HEIGHT, TabAlignment, TabStop, TextRun, TextStyle,
        drawing_text::{Shrinking, TextFrame, within_frame},
    },
    measurement::FontVariant,
    model::{Content, Element, ElementKind, Properties, Value},
    numbering::NumberSigns,
    presentation::{font_name, text::TextDefaults},
    shared::Shared,
    xml::OrderedChildren,
};

/// The share of an exact line that Word keeps above the baseline.
const WORD_SHARE_ABOVE: f64 = 0.8;
/// PowerPoint kerns text from twelve points, which Word states in half points.
const KERNED_FROM: usize = 24;

/// The children of `w:rPr` that a slide states, in the sequence of CT_RPr.
const RUN_PROPERTIES: &[&str] = &[
    "w:rFonts",
    "w:b",
    "w:i",
    "w:caps",
    "w:smallCaps",
    "w:strike",
    "w:dstrike",
    "w:color",
    "w:spacing",
    "w:kern",
    "w:sz",
    "w:szCs",
    "w:u",
    "w:shd",
    "w:vertAlign",
];

pub(super) struct WrittenText {
    pub paragraphs: String,
    /// The distance in points by which Word sets the first baseline lower than
    /// a slide does.
    pub drop: f64,
}

/// The lists that the paragraphs of an object continue, by their level.
type Lists = std::collections::BTreeMap<usize, OpenList>;

struct OpenList {
    look: Look,
    /// The number of the item that would go on with it.
    next: u64,
    numbering: usize,
}

/// What the items of one list have in common.
#[derive(PartialEq)]
enum Look {
    Bullet(String),
    Number(String, NumberSigns),
}

impl Writer<'_, '_> {
    pub(super) fn text(
        &mut self,
        content: &[Content],
        attributes: &Properties,
        shrinking: Shrinking,
        frame: TextFrame,
    ) -> Result<WrittenText, Error> {
        let paragraphs = crate::presentation::text::resolve(
            self.document,
            content,
            attributes,
            self.theme,
            TextDefaults::Resolved,
        )
        .map_err(|error| Error::Unsupported(error.to_string()))?;
        let alignment = crate::properties::text(attributes, "alignment");
        let paragraphs = within_frame(&paragraphs, &alignment, shrinking, frame);
        let mut paragraphs: Vec<_> = paragraphs.iter().flat_map(divided).collect();
        // Word takes the greater of the spaces between two paragraphs, where a slide
        // adds them.
        for index in 1..paragraphs.len() {
            let before = std::mem::take(&mut paragraphs[index].style.spacing_before);
            paragraphs[index - 1].style.spacing_after += before;
        }
        let mut lists = Lists::new();
        let mut output = String::new();
        for paragraph in &paragraphs {
            output.push_str(&self.paragraph(paragraph, &mut lists)?);
        }
        if output.is_empty() {
            output.push_str("<w:p/>");
        }
        let drop = match paragraphs.first() {
            Some(first) => {
                let share = crate::layout::slide_share_above(&largest(first), self.measurer)
                    .map_err(|error| Error::Unsupported(error.to_string()))?;
                (WORD_SHARE_ABOVE - share) * line_height(first)
            }
            None => 0.0,
        };
        Ok(WrittenText {
            paragraphs: output,
            drop,
        })
    }

    fn paragraph(
        &mut self,
        paragraph: &DrawingParagraph,
        lists: &mut Lists,
    ) -> Result<String, Error> {
        let style = &paragraph.style;
        let mut properties = super::super::paragraph_properties::children();
        // A formula needs the room that its parts take.
        let rule = if paragraph.runs.iter().any(|run| run.math.is_some()) {
            "atLeast"
        } else {
            "exact"
        };
        properties.push(format!(
            r#"<w:spacing w:before="{}" w:after="{}" w:line="{}" w:lineRule="{rule}"/>"#,
            twips(style.spacing_before),
            twips(style.spacing_after),
            twips(line_height(paragraph)).max(1)
        ));
        let first = match style.first_line {
            line if line < 0.0 => format!(r#" w:hanging="{}""#, twips(-line)),
            line if line > 0.0 => format!(r#" w:firstLine="{}""#, twips(line)),
            _ => String::new(),
        };
        properties.push(format!(
            r#"<w:ind w:left="{}" w:right="{}"{first}/>"#,
            twips(style.indent_left),
            twips(style.indent_right)
        ));
        let alignment = match style.alignment.as_str() {
            "center" => "center",
            "right" => "right",
            "justify" => "both",
            _ => "left",
        };
        properties.push(format!(r#"<w:jc w:val="{alignment}"/>"#));
        if !style.tab_stops.is_empty() {
            let stops: String = style.tab_stops.iter().map(tab_stop).collect();
            properties.push(format!("<w:tabs>{stops}</w:tabs>"));
        }
        match &paragraph.marker {
            Some(marker) if paragraph.task.is_none() => {
                let level = marker.level.min(8);
                let numbering = self.numbering(marker, style, lists)?;
                properties.push(format!(
                    r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{numbering}"/></w:numPr>"#
                ));
            }
            _ => lists.clear(),
        }
        // The mark gives a bullet or a number its look.
        let mark = paragraph
            .runs
            .iter()
            .find(|run| !run.text.trim().is_empty())
            .map_or(&style.text, |run| &run.style);
        properties.push(format!("<w:rPr>{}</w:rPr>", self.run_properties(mark)?));
        let mut output = format!("<w:p><w:pPr>{}</w:pPr>", properties.write());
        if let Some(checked) = paragraph.task {
            let mut mark = style.text.clone();
            mark.measurement.font = "MS Gothic".into();
            let sign = if checked { "☒" } else { "☐" };
            output.push_str(&self.run(&TextRun::new(sign, mark))?);
            output.push_str(&self.run(&TextRun::new(" ", style.text.clone()))?);
        }
        let mut at_start = true;
        for run in &paragraph.runs {
            let mut run = run.clone();
            if at_start && !run.preserve_space {
                run.text = run.text.trim_start_matches([' ', '\r', '\n']).into();
            }
            if run.text.is_empty() && run.math.is_none() {
                continue;
            }
            at_start = run.text.ends_with('\n');
            output.push_str(&self.run(&run)?);
        }
        output.push_str("</w:p>");
        Ok(output)
    }

    /// The numbering of a list item, which begins where the first of its level
    /// stands and goes on with the others.
    fn numbering(
        &mut self,
        marker: &DrawingListMarker,
        style: &crate::layout::ParagraphStyle,
        lists: &mut Lists,
    ) -> Result<usize, Error> {
        let level = marker.level.min(8);
        lists.retain(|other, _| *other <= level);
        let look = if marker.ordered {
            Look::Number(marker.format.clone(), marker.signs.clone())
        } else {
            Look::Bullet(marker.text.clone())
        };
        let next = marker.number + 1;
        if let Some(list) = lists.get_mut(&level)
            && list.look == look
            && list.next == marker.number
        {
            list.next = next;
            return Ok(list.numbering);
        }
        let list = Element {
            kind: if marker.ordered {
                ElementKind::OrderedList
            } else {
                ElementKind::List
            },
            attributes: Properties::from([
                ("format".into(), Value::String(marker.format.clone())),
                ("start".into(), Value::Number(marker.number.max(1) as f64)),
                (
                    "opening".into(),
                    Value::String(marker.signs.opening.clone()),
                ),
                ("ending".into(), Value::String(marker.signs.ending.clone())),
            ]),
            ..crate::presentation::pages::blank(Vec::new())
        };
        let layout = super::super::list_layout::ListLayout {
            spacing_before: None,
            line: None,
            left: twips(style.indent_left),
            level_indent: 0,
            hanging: twips(-style.first_line),
            spacing_after: 0,
            drops_spacing_before: false,
        };
        let bullet = ListBullet {
            stated: Some(marker.text.clone()),
            is_slide: true,
        };
        let numbering = self
            .state
            .numbering
            .for_list(&list, bullet, layout, level as u8)?;
        lists.insert(
            level,
            OpenList {
                look,
                next,
                numbering,
            },
        );
        Ok(numbering)
    }

    fn run(&mut self, run: &TextRun) -> Result<String, Error> {
        if let Some(element) = &run.math {
            let options = crate::math::Options {
                size_half_points: (run.style.full_size() * 2.0).round() as i64,
                color: run.style.color.clone(),
                presentation: false,
            };
            let equation = crate::math::convert(element, options)
                .map_err(|error| Error::InvalidValue(error.to_string()))?;
            self.state.resources.warnings.extend(equation.warnings);
            if !equation.xml.is_empty() {
                return Ok(equation.xml);
            }
        }
        let properties = self.run_properties(&run.style)?;
        if run.current_page_field.is_some() {
            return Ok(format!(
                r#"<w:fldSimple w:instr=" PAGE "><w:r><w:rPr>{properties}</w:rPr><w:t>{}</w:t></w:r></w:fldSimple>"#,
                xml::escape(&run.text)?
            ));
        }
        let mut content = String::new();
        for (line_index, line) in run.text.split('\n').enumerate() {
            if line_index > 0 {
                content.push_str("<w:br/>");
            }
            for (part_index, part) in line.split('\t').enumerate() {
                if part_index > 0 {
                    content.push_str("<w:tab/>");
                }
                if !part.is_empty() {
                    let part = xml::escape(part)?;
                    content.push_str(&format!(r#"<w:t xml:space="preserve">{part}</w:t>"#));
                }
            }
        }
        let output = format!("<w:r><w:rPr>{properties}</w:rPr>{content}</w:r>");
        let Some(url) = &run.link else {
            return Ok(output);
        };
        let relationship = self.state.resources.hyperlink(url);
        let tooltip = match &run.tooltip {
            Some(tooltip) => format!(r#" w:tooltip="{}""#, xml::escape(tooltip)?),
            None => String::new(),
        };
        Ok(format!(
            r#"<w:hyperlink r:id="{relationship}"{tooltip} w:history="1">{output}</w:hyperlink>"#
        ))
    }

    fn run_properties(&self, style: &TextStyle) -> Result<String, Error> {
        let mut children = OrderedChildren::new(RUN_PROPERTIES);
        let font = xml::escape(&font_name(self.document, &style.measurement.font))?;
        children.push(format!(
            r#"<w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:cs="{font}"/>"#
        ));
        let variant = style.measurement.variant;
        for (name, stated) in [
            (
                "b",
                matches!(variant, FontVariant::Bold | FontVariant::BoldItalic),
            ),
            (
                "i",
                matches!(variant, FontVariant::Italic | FontVariant::BoldItalic),
            ),
            ("caps", style.capitalization == Capitalization::Upper),
            ("smallCaps", style.small_caps),
            ("strike", style.strike && !style.double_strike),
            ("dstrike", style.double_strike),
        ] {
            if stated {
                children.push(format!("<w:{name}/>"));
            }
        }
        if !style.color.is_empty() {
            children.push(format!(
                r#"<w:color w:val="{}"/>"#,
                xml::escape(&style.color)?
            ));
        }
        if style.spacing.added != 0 {
            let twips = (f64::from(style.spacing.added) / 50.0).round();
            children.push(format!(r#"<w:spacing w:val="{twips}"/>"#));
        }
        children.push(format!(r#"<w:kern w:val="{KERNED_FROM}"/>"#));
        let size = (style.full_size() * 2.0).round().max(1.0) as i64;
        children.push(format!(r#"<w:sz w:val="{size}"/>"#));
        children.push(format!(r#"<w:szCs w:val="{size}"/>"#));
        if style.underline {
            let underline = crate::properties::UnderlineStyle::from_name(&style.underline_style)
                .unwrap_or(crate::properties::UnderlineStyle::Single)
                .word();
            let color = if style.underline_color.is_empty() {
                String::new()
            } else {
                format!(r#" w:color="{}""#, xml::escape(&style.underline_color)?)
            };
            children.push(format!(r#"<w:u w:val="{underline}"{color}/>"#));
        }
        if let Some(color) = &style.highlight {
            let color = xml::escape(color)?;
            children.push(format!(
                r#"<w:shd w:val="clear" w:color="auto" w:fill="{color}"/>"#
            ));
        }
        for (name, stated) in [
            ("superscript", style.superscript),
            ("subscript", style.subscript),
        ] {
            if stated {
                children.push(format!(r#"<w:vertAlign w:val="{name}"/>"#));
            }
        }
        Ok(children.write() + &crate::docx::run_properties::effects(style))
    }
}

/// Divides a paragraph at its line breaks where the lines between them have texts
/// of several sizes, since Word gives all lines of a paragraph one exact height.
fn divided(paragraph: &DrawingParagraph) -> Vec<DrawingParagraph> {
    let is_break = |run: &TextRun| run.text == "\n" && !run.preserve_space;
    let mut parts: Vec<_> = paragraph
        .runs
        .split(is_break)
        .map(|runs| DrawingParagraph {
            runs: runs.to_vec(),
            ..paragraph.clone()
        })
        .collect();
    let size = |part: &DrawingParagraph| largest(part).full_size();
    if parts.iter().all(|part| size(part) == size(&parts[0])) {
        return vec![paragraph.clone()];
    }
    let last = parts.len() - 1;
    for (index, part) in parts.iter_mut().enumerate() {
        if index > 0 {
            part.style.spacing_before = 0.0;
            part.style.first_line = 0.0;
            part.marker = None;
            part.task = None;
        }
        if index < last {
            part.style.spacing_after = 0.0;
        }
    }
    parts
}

fn twips(points: f64) -> i64 {
    (points * 20.0).round() as i64
}

/// The style of the largest text of a paragraph, which sets the height of its
/// lines.
fn largest(paragraph: &DrawingParagraph) -> Shared<TextStyle> {
    paragraph
        .runs
        .iter()
        .filter(|run| !run.text.trim().is_empty())
        .map(|run| &run.style)
        .max_by(|first, second| first.full_size().total_cmp(&second.full_size()))
        .unwrap_or(&paragraph.style.text)
        .clone()
}

fn line_height(paragraph: &DrawingParagraph) -> f64 {
    let single = SLIDE_LINE_HEIGHT * largest(paragraph).full_size();
    match paragraph.style.line_spacing {
        LineSpacing::Multiple(multiple) if multiple > 0.0 => single * multiple,
        LineSpacing::Multiple(_) => single,
        LineSpacing::Exact(points) => points,
        LineSpacing::AtLeast(points) => single.max(points),
    }
}

fn tab_stop(stop: &TabStop) -> String {
    let alignment = match stop.alignment {
        TabAlignment::Left => "left",
        TabAlignment::Center => "center",
        TabAlignment::Right => "right",
        TabAlignment::Decimal => "decimal",
    };
    let position = twips(stop.position);
    format!(r#"<w:tab w:val="{alignment}" w:pos="{position}"/>"#)
}
