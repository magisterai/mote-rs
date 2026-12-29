use super::{Error, escape, package::Relationship};
use crate::{
    drawings::drawingml::thousandths,
    drawings::paragraphs::DrawingParagraph,
    layout::{Capitalization, LineSpacing, TabAlignment, TextRun, TextStyle},
    measurement::FontVariant,
    model::{Content, Document, Properties},
    presentation::font_name,
    xml::{DRAWING_RUN_PROPERTIES, OrderedChildren},
};
use std::collections::BTreeMap;

/// Writes the paragraphs of a frame. Where a style beneath has bold letters, each text states
/// its weight.
pub(super) fn write(
    document: &Document,
    content: &[Content],
    attributes: &Properties,
    theme: &crate::presentation::Theme,
    states_weight: bool,
    relationships: &mut Vec<Relationship>,
) -> Result<String, Error> {
    let paragraphs = crate::presentation::text::resolve(
        document,
        content,
        attributes,
        theme,
        crate::presentation::text::TextDefaults::Inherited,
    )
    .map_err(|error| Error(error.to_string()))?;
    if paragraphs.is_empty() {
        return Ok("<a:p/>".into());
    }
    let mut output = String::new();
    for paragraph in paragraphs {
        output.push_str("<a:p>");
        output.push_str(&properties(&paragraph)?);
        if let Some(checked) = paragraph.task {
            let mut style = TextStyle::default();
            style.measurement.font = "MS Gothic".into();
            style.measurement.size_points = 0.0;
            style.color.clear();
            output.push_str(&run_xml(
                document,
                &TextRun::new(if checked { "☒" } else { "☐" }, style),
                None,
                states_weight,
            )?);
            let mut style = TextStyle::default();
            style.measurement.font.clear();
            style.measurement.size_points = 0.0;
            style.color.clear();
            output.push_str(&run_xml(
                document,
                &TextRun::new(" ", style),
                None,
                states_weight,
            )?);
        }
        let mut link_ids = BTreeMap::new();
        let mut at_start = true;
        for (index, run) in paragraph.runs.iter().enumerate() {
            if let Some(element) = &run.math {
                let equation = crate::math::convert(
                    element,
                    crate::math::Options {
                        presentation: true,
                        ..Default::default()
                    },
                )?;
                if equation.xml.is_empty() {
                    output.push_str(&run_xml(document, run, None, states_weight)?);
                } else {
                    output.push_str(&equation.xml);
                }
                at_start = false;
                continue;
            }
            if is_break(run) && !run.preserve_space {
                let line_break = format!("<a:br>{}</a:br>", mark("a:rPr", Some(&run.style)));
                output.push_str(&line_break.repeat(run.text.matches('\n').count()));
                at_start = true;
                continue;
            }
            let mut run = run.clone();
            if !run.preserve_space {
                if run.text.trim().is_empty() && !run.synthetic_tab {
                    let next = paragraph.runs[index + 1..]
                        .iter()
                        .find(|next| !next.text.trim().is_empty() || next.text.contains('\n'));
                    if at_start || next.is_some_and(is_break) {
                        continue;
                    }
                    run.text = " ".into();
                } else if at_start && !run.synthetic_tab {
                    run.text = run.text.trim_start_matches([' ', '\t', '\r', '\n']).into();
                }
            }
            let link = run.link.as_ref().or(run.internal_target.as_ref());
            let relationship = link.map(|target| {
                *link_ids.entry(target.clone()).or_insert_with(|| {
                    let external = run.link.is_some();
                    relationships.push(Relationship {
                        // The package puts the slide in the place of its label.
                        kind: if external { "hyperlink" } else { "slide" },
                        target: target.clone(),
                        external,
                    });
                    relationships.len()
                })
            });
            let link = relationship.map(|identifier| (identifier, theme.colors[10].as_str()));
            output.push_str(&run_xml(document, &run, link, states_weight)?);
            at_start = run.preserve_space && run.text.ends_with('\n');
        }
        // An empty line at the end has the height that this states. Any other line would
        // move by it.
        let style = match paragraph.runs.last() {
            None => Some(&paragraph.style.text),
            Some(run) => (is_break(run) && !run.preserve_space).then_some(&run.style),
        };
        output.push_str(&mark("a:endParaRPr", style));
        output.push_str("</a:p>");
    }
    Ok(output)
}
/// Writes the properties of a break or of the end of a paragraph. Their size alone
/// bears on a line, which PowerPoint measures in the font of the theme.
fn mark(name: &str, style: Option<&TextStyle>) -> String {
    let size = style.map_or(0.0, |style| style.measurement.size_points);
    if size > 0.0 {
        let size = crate::xml::drawing_font_size(size);
        format!(r#"<{name} lang="en-US" sz="{size}"/>"#)
    } else {
        format!(r#"<{name} lang="en-US"/>"#)
    }
}
/// Whether a run is nothing but one line break or several.
fn is_break(run: &TextRun) -> bool {
    run.text.contains('\n') && run.text.trim().is_empty()
}
fn properties(paragraph: &DrawingParagraph) -> Result<String, Error> {
    let style = &paragraph.style;
    let mut attributes = String::new();
    let mut children = String::new();
    if let Some(marker) = &paragraph.marker {
        attributes.push_str(&format!(" lvl=\"{}\"", marker.level));
    }
    let alignment = match style.alignment.as_str() {
        "left" => "l",
        "center" => "ctr",
        "right" => "r",
        "justify" => "just",
        _ => "l",
    };
    if !alignment.is_empty() {
        attributes.push_str(&format!(" algn=\"{alignment}\""));
    }
    for (name, value) in [
        ("marL", style.indent_left),
        ("marR", style.indent_right),
        ("indent", style.first_line),
    ] {
        if value != 0.0 {
            attributes.push_str(&format!(" {name}=\"{}\"", (value * 12700.0).round() as i64));
        }
    }
    let line = match style.line_spacing {
        LineSpacing::Multiple(value) if value != 1.0 => Some(("spcPct", value * 100000.0)),
        LineSpacing::Exact(value) | LineSpacing::AtLeast(value) => Some(("spcPts", value * 100.0)),
        _ => None,
    };
    if let Some((name, value)) = line {
        children.push_str(&format!(
            "<a:lnSpc><a:{name} val=\"{}\"/></a:lnSpc>",
            value.round() as i64
        ));
    }
    for (name, value) in [
        ("spcBef", style.spacing_before),
        ("spcAft", style.spacing_after),
    ] {
        if value != 0.0 {
            children.push_str(&format!(
                "<a:{name}><a:spcPts val=\"{}\"/></a:{name}>",
                (value * 100.0).round() as i64
            ));
        }
    }
    if let Some(marker) = &paragraph.marker {
        if paragraph.task.is_some() {
            children.push_str("<a:buNone/>");
        } else if marker.ordered {
            let format = match marker.format.as_str() {
                "lower_alpha" => "alphaLcPeriod",
                "upper_alpha" => "alphaUcPeriod",
                "lower_roman" => "romanLcPeriod",
                "upper_roman" => "romanUcPeriod",
                _ => "arabicPeriod",
            };
            let start = if marker.number > 1 {
                format!(" startAt=\"{}\"", marker.number)
            } else {
                String::new()
            };
            children.push_str(&format!("<a:buAutoNum type=\"{format}\"{start}/>"));
        } else {
            // PowerPoint takes these two for pictures unless they stand in Wingdings.
            let (font, sign) = match marker.text.as_str() {
                "▪" => (Some("Wingdings"), "§"),
                "✔" => (Some("Wingdings"), "ü"),
                sign => (crate::numbering::bullet_font(sign), sign),
            };
            if let Some(font) = font {
                children.push_str(&format!("<a:buFont typeface=\"{font}\"/>"));
            }
            children.push_str(&format!("<a:buChar char=\"{}\"/>", escape(sign)?));
        }
    }
    if !style.tab_stops.is_empty() {
        children.push_str("<a:tabLst>");
        for stop in &style.tab_stops {
            let alignment = match stop.alignment {
                TabAlignment::Left => "l",
                TabAlignment::Center => "ctr",
                TabAlignment::Right => "r",
                TabAlignment::Decimal => "dec",
            };
            let position = (stop.position * 12700.0).round() as i64;
            children.push_str(&format!(r#"<a:tab pos="{position}" algn="{alignment}"/>"#));
        }
        children.push_str("</a:tabLst>");
    }
    Ok(if attributes.is_empty() && children.is_empty() {
        String::new()
    } else if children.is_empty() {
        format!("<a:pPr{attributes}/>")
    } else {
        format!("<a:pPr{attributes}>{children}</a:pPr>")
    })
}
fn run_xml(
    document: &Document,
    run: &TextRun,
    link: Option<(usize, &str)>,
    states_weight: bool,
) -> Result<String, Error> {
    if run.text.is_empty() {
        return Ok(String::new());
    }
    // Every slide number has the same identifier, which need differ only among
    // the kinds of a field.
    let (begin, end) = if run.current_page_field.is_some() {
        (
            r#"<a:fld id="{5C9D7A36-1F0B-4C6E-9B52-6D6F74650001}" type="slidenum">"#,
            "</a:fld>",
        )
    } else {
        ("<a:r>", "</a:r>")
    };
    let mut click = String::new();
    if let Some((identifier, theme_color)) = link {
        let tooltip = match &run.tooltip {
            Some(tooltip) => format!(" tooltip=\"{}\"", escape(tooltip)?),
            None => String::new(),
        };
        let action = if run.internal_target.is_some() {
            " action=\"ppaction://hlinksldjump\""
        } else {
            ""
        };
        // PowerPoint shows a link in the color of the theme unless this says otherwise.
        let own_color = if run.style.color == theme_color {
            ""
        } else {
            concat!(
                r#"<a:extLst><a:ext uri="{A12FA001-AC4F-418D-AE19-62706E023703}">"#,
                r#"<ahyp:hlinkClr xmlns:ahyp="http://schemas.microsoft.com/office/drawing/2018/hyperlinkcolor" val="tx"/>"#,
                "</a:ext></a:extLst>"
            )
        };
        click = format!(
            "<a:hlinkClick r:id=\"rId{identifier}\"{action}{tooltip}>{own_color}</a:hlinkClick>"
        );
    }
    Ok(format!(
        "{begin}{}<a:t>{}</a:t>{end}",
        run_properties(document, run, &click, states_weight)?,
        escape(&run.text)?
    ))
}

/// Writes the properties of the text of a run, with what a click on it does.
fn run_properties(
    document: &Document,
    run: &TextRun,
    click: &str,
    states_weight: bool,
) -> Result<String, Error> {
    let style = &run.style;
    let mut output = String::from("<a:rPr lang=\"en-US\"");
    if matches!(
        style.measurement.variant,
        FontVariant::Bold | FontVariant::BoldItalic
    ) {
        output.push_str(" b=\"1\"");
    } else if states_weight {
        output.push_str(" b=\"0\"");
    }
    if matches!(
        style.measurement.variant,
        FontVariant::Italic | FontVariant::BoldItalic
    ) {
        output.push_str(" i=\"1\"");
    }
    if style.underline {
        let underline = crate::properties::UnderlineStyle::from_name(&style.underline_style)
            .unwrap_or(crate::properties::UnderlineStyle::Single)
            .drawing();
        output.push_str(&format!(" u=\"{underline}\""));
    }
    if style.double_strike {
        output.push_str(" strike=\"dblStrike\"");
    } else if style.strike {
        output.push_str(" strike=\"sngStrike\"");
    }
    if style.subscript {
        output.push_str(" baseline=\"-25000\"");
    }
    if style.superscript {
        output.push_str(" baseline=\"30000\"");
    }
    if style.capitalization == Capitalization::Upper {
        output.push_str(" cap=\"all\"");
    } else if style.small_caps {
        output.push_str(" cap=\"small\"");
    }
    if style.spacing.added != 0 {
        output.push_str(&format!(" spc=\"{}\"", style.spacing.added / 10));
    }
    if style.measurement.size_points > 0.0 {
        output.push_str(&format!(
            " sz=\"{}\"",
            crate::xml::drawing_font_size(style.measurement.size_points)
        ));
    }
    output.push('>');
    let mut children = OrderedChildren::new(DRAWING_RUN_PROPERTIES);
    if !style.color.is_empty() {
        let color = escape(&style.color)?;
        let color = match style.alpha {
            255 => format!("<a:srgbClr val=\"{color}\"/>"),
            alpha => format!(
                "<a:srgbClr val=\"{color}\"><a:alpha val=\"{}\"/></a:srgbClr>",
                thousandths(alpha)
            ),
        };
        children.push(format!("<a:solidFill>{color}</a:solidFill>"));
    }
    if style.underline && !style.underline_color.is_empty() {
        children.push(format!(
            "<a:uFill><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:uFill>",
            escape(&style.underline_color)?
        ));
    }
    if let Some(shadow) = &style.shadow {
        children.push(crate::drawings::drawingml::text_shadow(
            shadow,
            shadow_size(style),
        ));
    }
    if let Some(color) = &style.highlight {
        children.push(format!(
            "<a:highlight><a:srgbClr val=\"{}\"/></a:highlight>",
            escape(color)?
        ));
    }
    if !style.measurement.font.is_empty() {
        children.push(format!(
            "<a:latin typeface=\"{}\"/>",
            escape(&font_name(document, &style.measurement.font))?
        ));
    }
    if !click.is_empty() {
        children.push(click.to_owned());
    }
    output.push_str(&children.write());
    output.push_str("</a:rPr>");
    Ok(output)
}

/// The size of a text for its shadow, where the text may leave it to the deck.
fn shadow_size(style: &TextStyle) -> f64 {
    match style.full_size() {
        0.0 => 18.0,
        size => size,
    }
}
