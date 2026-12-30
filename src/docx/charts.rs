use super::{Error, resources::Resources, xml};
use crate::{
    charts::{self, Chart, chartex, parts::ChartParts},
    model::Element,
};

pub(super) fn write(element: &Element, resources: &mut Resources) -> Result<String, Error> {
    let chart = Chart::from_element(element)?;
    let Graphic {
        modern,
        uri,
        reference,
    } = graphic(&chart, "Aptos", charts::WORD_TEXT_COLOR, resources)?;
    let identifier = resources.next_drawing();
    let name = super::values::first_text(&element.attributes, &["name"])
        .unwrap_or_else(|| format!("Chart {identifier}"));
    let mut paragraph = Default::default();
    super::paragraph_properties::fit_drawing(&mut paragraph);
    let paragraph = super::paragraph_properties::write(&paragraph)?;
    let paragraph = if paragraph.is_empty() {
        paragraph
    } else {
        format!("<w:pPr>{paragraph}</w:pPr>")
    };
    let (bookmarks, identifiers) = super::references::start_pending(resources)?;
    let name = xml::escape(&name)?;
    let (width, height) = (chart.width, chart.height);
    let drawing = |uri: &str, graphic: &str| {
        format!(
            r#"<w:drawing><wp:inline><wp:extent cx="{width}" cy="{height}"/><wp:docPr id="{identifier}" name="{name}"/><wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri="{uri}">{graphic}</a:graphicData></a:graphic></wp:inline></w:drawing>"#
        )
    };
    let mut content = drawing(uri, &reference);
    if let Some(kind) = modern {
        let notice = drawing(super::shapes::SHAPE_URI, &notice(width, height));
        content = chartex::with_fallback(kind, &content, &notice);
    }
    let output = format!(
        "<w:p>{paragraph}{bookmarks}<w:r>{content}</w:r>{}</w:p>",
        super::references::end_pending(&identifiers)
    );
    Ok(output)
}
/// The box that stands for a chart where a program does not know its kind.
pub(super) fn notice(width: i64, height: i64) -> String {
    format!(
        r#"<wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr anchor="ctr"/></wps:wsp>"#,
        chartex::FALLBACK
    )
}
/// The reference of a drawing to a chart.
pub(super) struct Graphic {
    pub modern: Option<charts::modern::Modern>,
    pub uri: &'static str,
    pub reference: String,
}
/// Adds the parts of a chart to the package, and returns the reference of a
/// drawing to them.
pub(super) fn graphic(
    chart: &Chart,
    font: &str,
    text_color: &str,
    resources: &mut Resources,
) -> Result<Graphic, Error> {
    let number = resources.charts.len() + 1;
    let options = charts::drawingml::Options {
        part_number: number,
        font: font.into(),
        text_color: text_color.into(),
        axis_label_color: charts::axis_label_color(text_color),
    };
    let part = ChartParts::write(chart, &options)?;
    let relationship = resources.story(part.relationship(), &format!("charts/{}", part.chart.name));
    let (uri, reference) = part.reference(&relationship);
    let modern = part.modern;
    resources.charts.push(part);
    Ok(Graphic {
        modern,
        uri,
        reference,
    })
}
impl From<charts::Error> for Error {
    fn from(error: charts::Error) -> Self {
        match error {
            charts::Error::Io(error) => Self::Io(error),
            charts::Error::Archive(error) => Self::Archive(error),
            _ => Self::InvalidValue(error.to_string()),
        }
    }
}
