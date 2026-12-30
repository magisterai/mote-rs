//! The parts that a chart adds to a package, beside a workbook that holds its data.
use super::{Chart, Error, chartex, drawingml, modern::Modern, workbook};
use crate::xml::HEADER;

/// A part in the folder of the charts.
pub(crate) struct Part {
    pub name: String,
    pub content_type: &'static str,
    pub content: String,
}

pub(crate) struct ChartParts {
    pub chart: Part,
    pub relationships: String,
    /// The style and the colours that a chart of the newer kinds has beside it.
    pub companions: Vec<Part>,
    pub workbook_name: String,
    pub workbook: Vec<u8>,
    pub modern: Option<Modern>,
}

impl ChartParts {
    pub fn write(chart: &Chart, options: &drawingml::Options) -> Result<Self, Error> {
        let number = options.part_number;
        let workbook_name = format!("chart{number}.xlsx");
        let modern = chart.modern();
        let (main, companions) = match modern {
            None => {
                let main = Part {
                    name: format!("chart{number}.xml"),
                    content_type: drawingml::CONTENT_TYPE,
                    content: drawingml::write(chart, options)?,
                };
                (main, Vec::new())
            }
            Some(kind) => {
                let main = Part {
                    name: format!("chartEx{number}.xml"),
                    content_type: chartex::CONTENT_TYPE,
                    content: chartex::write(chart, kind, options)?,
                };
                let style = Part {
                    name: format!("style{number}.xml"),
                    content_type: chartex::STYLE_TYPE,
                    content: chartex::style(),
                };
                let colors = Part {
                    name: format!("colors{number}.xml"),
                    content_type: chartex::COLORS_TYPE,
                    content: chartex::colors(chart),
                };
                (main, vec![style, colors])
            }
        };
        let mut relationships = format!(
            r#"{HEADER}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/package" Target="../embeddings/{workbook_name}"/>"#
        );
        let kinds = [chartex::STYLE_RELATIONSHIP, chartex::COLORS_RELATIONSHIP];
        for (index, (part, kind)) in companions.iter().zip(kinds).enumerate() {
            relationships.push_str(&format!(
                r#"<Relationship Id="rId{}" Type="{kind}" Target="{}"/>"#,
                index + 2,
                part.name
            ));
        }
        relationships.push_str("</Relationships>");
        Ok(Self {
            chart: main,
            relationships,
            companions,
            workbook_name,
            workbook: workbook::write(chart)?,
            modern,
        })
    }

    /// The kind of the relationship by which a page refers to the chart.
    pub fn relationship(&self) -> &'static str {
        if self.modern.is_some() {
            chartex::RELATIONSHIP
        } else {
            "chart"
        }
    }

    /// The reference of a drawing to the chart, and what its data are.
    pub fn reference(&self, relationship: &str) -> (&'static str, String) {
        let (uri, prefix) = if self.modern.is_some() {
            (chartex::GRAPHIC_DATA_URI, "cx")
        } else {
            (drawingml::GRAPHIC_DATA_URI, "c")
        };
        let reference = format!(
            r#"<{prefix}:chart xmlns:{prefix}="{uri}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="{relationship}"/>"#
        );
        (uri, reference)
    }

    /// The parts in the folder of the charts.
    pub fn charts(&self) -> impl Iterator<Item = &Part> {
        std::iter::once(&self.chart).chain(&self.companions)
    }
}
