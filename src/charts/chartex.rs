//! The chart parts of Office 2016, which it calls extended. Each has a part for its style and one
//! for its colours, without which PowerPoint refuses the package. Two of its elements differ from
//! the published schema, where the files that Office writes do: `autoUpdate` has a prefix, and
//! `axisId`, `binCount` and `binSize` hold their number as `val`.
mod style;
use super::{
    Chart, Error, RULE_COLOR, RULE_WIDTH, Range, TitleStyle, drawingml::Options, modern::Modern,
    workbook,
};
use crate::xml::{HEADER, escape};
pub(crate) use style::{colors, style};

pub(crate) const CONTENT_TYPE: &str = "application/vnd.ms-office.chartex+xml";
pub(crate) const STYLE_TYPE: &str = "application/vnd.ms-office.chartstyle+xml";
pub(crate) const COLORS_TYPE: &str = "application/vnd.ms-office.chartcolorstyle+xml";
pub(crate) const GRAPHIC_DATA_URI: &str =
    "http://schemas.microsoft.com/office/drawing/2014/chartex";
/// The kinds of the relationships to the chart, to its style and to its colours.
pub(crate) const RELATIONSHIP: &str =
    "http://schemas.microsoft.com/office/2014/relationships/chartEx";
pub(crate) const STYLE_RELATIONSHIP: &str =
    "http://schemas.microsoft.com/office/2011/relationships/chartStyle";
pub(crate) const COLORS_RELATIONSHIP: &str =
    "http://schemas.microsoft.com/office/2011/relationships/chartColorStyle";
/// What a program shows that does not know these charts.
pub(crate) const FALLBACK: &str = "This chart needs Office 2016 or later.";
/// The colour of the labels upon a tile, a ring or a bar of a funnel.
pub(crate) const LABEL_ON_FILL: &str = "FFFFFF";
/// The colour of the lines about a box and between the bars of a waterfall.
pub(crate) const LINE: &str = "595959";
/// The name of each colour of a waterfall.
pub(crate) const STEPS: [&str; 3] = ["Increase", "Decrease", "Total"];

impl Modern {
    /// The namespace that a reader of the chart must know, and the prefix for it.
    pub fn requirement(self) -> (&'static str, &'static str) {
        if self == Self::Funnel {
            (
                "cx2",
                "http://schemas.microsoft.com/office/drawing/2015/10/21/chartex",
            )
        } else {
            (
                "cx1",
                "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex",
            )
        }
    }
}

/// Sets the drawing of a chart beside what stands for it where the chart is not known.
pub(crate) fn with_fallback(kind: Modern, drawing: &str, fallback: &str) -> String {
    let (prefix, namespace) = kind.requirement();
    format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:{prefix}="{namespace}" Requires="{prefix}">{drawing}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#
    )
}

pub(crate) fn write(chart: &Chart, kind: Modern, options: &Options) -> Result<String, Error> {
    let writer = Writer {
        chart,
        kind,
        options,
    };
    let title = if chart.title.is_empty() {
        String::new()
    } else {
        let size = chart.title_size();
        format!(
            r#"<cx:title pos="t" align="ctr" overlay="0">{}</cx:title>"#,
            writer.rich(&chart.title, &chart.title_style, size)?
        )
    };
    let area = |fill: &str| -> Result<String, Error> {
        Ok(if fill.is_empty() {
            "<cx:spPr><a:noFill/><a:ln><a:noFill/></a:ln></cx:spPr>".into()
        } else {
            format!(
                r#"<cx:spPr><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:ln><a:noFill/></a:ln></cx:spPr>"#,
                escape(fill)?
            )
        })
    };
    let plot = chart.plot_area.as_ref().map(|area| area.fill.as_str());
    let border = &chart.chart_area.border;
    let mut space = area(&chart.chart_area.fill)?;
    if border.enabled {
        let width = if border.width > 0 {
            border.width
        } else {
            12700
        };
        let color = if border.color.is_empty() {
            "D1D5DB"
        } else {
            &border.color
        };
        space = space.replace("<a:ln><a:noFill/></a:ln>", &line(width, color)?);
    }
    Ok(format!(
        r#"{HEADER}<cx:chartSpace xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:cx="{GRAPHIC_DATA_URI}"><cx:chartData><cx:externalData r:id="rId1" cx:autoUpdate="0"/>{}</cx:chartData><cx:chart>{title}<cx:plotArea><cx:plotAreaRegion>{}{}</cx:plotAreaRegion>{}</cx:plotArea>{}</cx:chart>{space}</cx:chartSpace>"#,
        writer.data()?,
        plot.filter(|fill| !fill.is_empty())
            .map(|fill| area(fill).map(|area| format!("<cx:plotSurface>{area}</cx:plotSurface>")))
            .transpose()?
            .unwrap_or_default(),
        writer.series()?,
        writer.axes()?,
        writer.legend()?,
    ))
}

fn line(width: i64, color: &str) -> Result<String, Error> {
    Ok(format!(
        r#"<a:ln w="{width}"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln>"#,
        escape(color)?
    ))
}

/// The line about a tile, a sector or a bar of a histogram, in the colour of the page.
const TILE_BORDER: &str =
    r#"<a:ln w="9525"><a:solidFill><a:schemeClr val="bg1"/></a:solidFill></a:ln>"#;

struct Writer<'chart> {
    chart: &'chart Chart,
    kind: Modern,
    options: &'chart Options,
}

impl Writer<'_> {
    /// The look of some labels. The properties of the end of the paragraph are those that count.
    fn look(&self, color: &str) -> Result<String, Error> {
        let properties = format!(
            r#"sz="{}" b="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="{}"/>"#,
            crate::xml::drawing_font_size(self.chart.label_size),
            escape(color)?,
            escape(&self.options.font)?
        );
        Ok(format!(
            r#"<cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr {properties}</a:defRPr></a:pPr><a:endParaRPr lang="en-US" {properties}</a:endParaRPr></a:p></cx:txPr>"#
        ))
    }

    fn rich(&self, text: &str, style: &TitleStyle, size: f64) -> Result<String, Error> {
        let flag = |value: Option<bool>| u8::from(value == Some(true));
        let color = style.color.as_deref().unwrap_or(&self.options.text_color);
        let font = style.font.as_deref().unwrap_or(&self.options.font);
        Ok(format!(
            r#"<cx:tx><cx:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr lang="en-US" sz="{}" b="{}" i="{}"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="{}"/></a:rPr><a:t>{}</a:t></a:r></a:p></cx:rich></cx:tx>"#,
            crate::xml::drawing_font_size(size),
            flag(style.bold),
            flag(style.italic),
            escape(color)?,
            escape(font)?,
            escape(text)?
        ))
    }

    fn data(&self) -> Result<String, Error> {
        let mut output = String::new();
        let is_box = self.kind == Modern::BoxWhisker;
        let shown = if is_box { self.chart.series.len() } else { 1 };
        for (index, series) in self.chart.series.iter().take(shown).enumerate() {
            output.push_str(&format!(r#"<cx:data id="{index}">"#));
            if !is_box && self.kind != Modern::Histogram {
                output.push_str(&self.categories(series.values.len())?);
            }
            let dimension = if self.kind.is_tree() { "size" } else { "val" };
            let column = workbook::value_column(self.chart, index);
            output.push_str(&format!(
                r#"<cx:numDim type="{dimension}"><cx:f>{}</cx:f><cx:lvl ptCount="{}" formatCode="General">"#,
                workbook::range_reference(column, series.values.len()),
                series.values.len()
            ));
            for (index, value) in series.values.iter().enumerate() {
                output.push_str(&format!(r#"<cx:pt idx="{index}">{value}</cx:pt>"#));
            }
            output.push_str("</cx:lvl></cx:numDim></cx:data>");
        }
        Ok(output)
    }

    /// The categories, the innermost names of their paths before the others.
    fn categories(&self, count: usize) -> Result<String, Error> {
        let depth = self.chart.depth();
        let first = workbook::cell_reference(1, 2);
        let last = workbook::range_reference(depth, count);
        let last = last.rsplit(['!', ':']).next().unwrap_or_default();
        let mut output = format!(r#"<cx:strDim type="cat"><cx:f>{first}:{last}</cx:f>"#);
        for level in (0..depth).rev() {
            output.push_str(&format!(r#"<cx:lvl ptCount="{count}">"#));
            for index in 0..count {
                let path = self.chart.paths.get(index);
                let name = path.and_then(|path| path.get(level));
                if let Some(name) = name.filter(|name| !name.is_empty()) {
                    output.push_str(&format!(
                        r#"<cx:pt idx="{index}">{}</cx:pt>"#,
                        escape(name)?
                    ));
                }
            }
            output.push_str("</cx:lvl>");
        }
        output.push_str("</cx:strDim>");
        Ok(output)
    }

    fn series(&self) -> Result<String, Error> {
        let mut output = String::new();
        let layout = match self.kind {
            Modern::Waterfall => "waterfall",
            Modern::Funnel => "funnel",
            Modern::Histogram | Modern::Pareto => "clusteredColumn",
            Modern::BoxWhisker => "boxWhisker",
            Modern::Treemap => "treemap",
            Modern::Sunburst => "sunburst",
        };
        let is_box = self.kind == Modern::BoxWhisker;
        let shown = if is_box { self.chart.series.len() } else { 1 };
        for (index, series) in self.chart.series.iter().take(shown).enumerate() {
            let name = workbook::cell_reference(workbook::value_column(self.chart, index), 1);
            output.push_str(&format!(
                r#"<cx:series layoutId="{layout}" uniqueId="{{{:08X}-0000-4000-8000-{:012X}}}"><cx:tx><cx:txData><cx:f>{name}</cx:f><cx:v>{}</cx:v></cx:txData></cx:tx>{}{}<cx:dataId val="{index}"/>{}</cx:series>"#,
                index + 1,
                self.options.part_number,
                escape(&series.name)?,
                self.fills(index)?,
                self.labels()?,
                self.properties(),
            ));
        }
        if self.kind == Modern::Pareto {
            output.push_str(&format!(
                r#"<cx:series layoutId="paretoLine" ownerIdx="0" uniqueId="{{000000FF-0000-4000-8000-{:012X}}}"><cx:spPr>{}</cx:spPr><cx:axisId val="2"/></cx:series>"#,
                self.options.part_number,
                line(25400, self.chart.color(1))?
            ));
        }
        Ok(output)
    }

    /// The colour of a series, or those of its points.
    fn fills(&self, index: usize) -> Result<String, Error> {
        let fill = |color: &str| -> Result<String, Error> {
            Ok(format!(
                r#"<a:solidFill><a:srgbClr val="{}"/></a:solidFill>"#,
                escape(color)?
            ))
        };
        let points: Vec<(usize, usize)> = match self.kind {
            Modern::Waterfall => {
                let steps = self.chart.steps().into_iter().enumerate();
                steps.map(|(index, step)| (index, step.color())).collect()
            }
            Modern::Treemap | Modern::Sunburst => {
                let branches = self.chart.tree().into_iter().enumerate();
                branches.map(|(color, node)| (node.index, color)).collect()
            }
            Modern::BoxWhisker => {
                return Ok(format!(
                    "<cx:spPr>{}{}</cx:spPr>",
                    fill(self.chart.color(index))?,
                    line(RULE_WIDTH, LINE)?
                ));
            }
            _ => {
                let fill = fill(self.chart.color(0))?;
                let border = if self.kind == Modern::Histogram {
                    TILE_BORDER
                } else {
                    ""
                };
                return Ok(format!("<cx:spPr>{fill}{border}</cx:spPr>"));
            }
        };
        points
            .into_iter()
            .map(|(point, color)| {
                let fill = fill(self.chart.color(color))?;
                let border = if self.kind.is_tree() { TILE_BORDER } else { "" };
                Ok(format!(
                    r#"<cx:dataPt idx="{point}"><cx:spPr>{fill}{border}</cx:spPr></cx:dataPt>"#
                ))
            })
            .collect()
    }

    fn labels(&self) -> Result<String, Error> {
        let labels = &self.chart.data_labels;
        if !labels.enabled || self.kind == Modern::BoxWhisker {
            return Ok(String::new());
        }
        let position = match self.kind {
            Modern::Treemap => "inEnd",
            Modern::Funnel | Modern::Sunburst => "ctr",
            _ => "outEnd",
        };
        let is_on_fill = self.kind.is_tree() || self.kind == Modern::Funnel;
        let color = if is_on_fill {
            LABEL_ON_FILL
        } else {
            &self.options.text_color
        };
        let shows = [labels.series, labels.category, labels.value].map(u8::from);
        Ok(format!(
            r#"<cx:dataLabels pos="{position}">{}<cx:visibility seriesName="{}" categoryName="{}" value="{}"/><cx:separator>, </cx:separator></cx:dataLabels>"#,
            self.look(color)?,
            shows[0],
            shows[1],
            shows[2]
        ))
    }

    fn properties(&self) -> String {
        match self.kind {
            Modern::Waterfall => {
                let totals = (0..self.chart.categories.len())
                    .filter(|index| self.chart.is_total(*index))
                    .map(|index| format!(r#"<cx:idx val="{index}"/>"#));
                let totals: String = totals.collect();
                format!("<cx:layoutPr><cx:visibility connectorLines=\"1\"/><cx:subtotals>{totals}</cx:subtotals></cx:layoutPr>")
            }
            Modern::Histogram => {
                let stated = match (self.chart.bin_width, self.chart.bins) {
                    (Some(width), _) => format!(r#"<cx:binSize val="{width}"/>"#),
                    (None, Some(count)) => format!(r#"<cx:binCount val="{count}"/>"#),
                    _ => String::new(),
                };
                format!(r#"<cx:layoutPr><cx:binning intervalClosed="r">{stated}</cx:binning></cx:layoutPr>"#)
            }
            Modern::Pareto => {
                r#"<cx:layoutPr><cx:aggregation/></cx:layoutPr><cx:axisId val="1"/>"#.into()
            }
            Modern::BoxWhisker => r#"<cx:layoutPr><cx:visibility meanLine="0" meanMarker="1" nonoutliers="0" outliers="1"/><cx:statistics quartileMethod="exclusive"/></cx:layoutPr>"#.into(),
            Modern::Treemap => r#"<cx:layoutPr><cx:parentLabelLayout val="overlapping"/></cx:layoutPr>"#.into(),
            Modern::Funnel | Modern::Sunburst => String::new(),
        }
    }

    fn axes(&self) -> Result<String, Error> {
        if self.kind.is_tree() {
            return Ok(String::new());
        }
        let chart = self.chart;
        let labels = self.look(&self.options.axis_label_color)?;
        let gap = chart.gap_width.map(|gap| gap.clamp(0, 500) as f64 / 100.0);
        let gap = gap.unwrap_or(gap_width(self.kind));
        let title = |text: &str, style: &TitleStyle| -> Result<String, Error> {
            if text.is_empty() {
                return Ok(String::new());
            }
            let text = self.rich(text, style, style.axis_title_size())?;
            Ok(format!("<cx:title>{text}</cx:title>"))
        };
        let is_named = self.kind != Modern::BoxWhisker && chart.category_visible;
        let mut output = format!(
            r#"<cx:axis id="0"{}><cx:catScaling gapWidth="{gap}"/>{}<cx:tickLabels/><cx:spPr>{}</cx:spPr>{labels}</cx:axis>"#,
            if is_named { "" } else { r#" hidden="1""# },
            title(&chart.category_title, &chart.category_title_style)?,
            line(RULE_WIDTH, RULE_COLOR)?
        );
        if self.kind == Modern::Funnel {
            return Ok(output);
        }
        let Range {
            minimum,
            maximum,
            step,
        } = chart.value_range;
        let scaling: String = [("max", maximum), ("min", minimum), ("majorUnit", step)]
            .into_iter()
            .filter_map(|(name, bound)| Some(format!(r#" {name}="{}""#, bound?)))
            .collect();
        let gridlines = if chart.gridlines.major {
            let width = if chart.gridlines.width > 0 {
                chart.gridlines.width
            } else {
                RULE_WIDTH
            };
            let color = if chart.gridlines.color.is_empty() {
                RULE_COLOR
            } else {
                &chart.gridlines.color
            };
            format!(
                "<cx:majorGridlines><cx:spPr>{}</cx:spPr></cx:majorGridlines>",
                line(width, color)?
            )
        } else {
            String::new()
        };
        const NO_LINE: &str = "<cx:spPr><a:ln><a:noFill/></a:ln></cx:spPr>";
        output.push_str(&format!(
            r#"<cx:axis id="1"{}><cx:valScaling{scaling}/>{}{gridlines}<cx:tickLabels/>{NO_LINE}{labels}</cx:axis>"#,
            if chart.value_visible { "" } else { r#" hidden="1""# },
            title(&chart.value_title, &chart.value_title_style)?,
        ));
        if self.kind == Modern::Pareto {
            output.push_str(&format!(
                r#"<cx:axis id="2"><cx:valScaling max="1" min="0"/><cx:units unit="percentage"/><cx:tickLabels/>{NO_LINE}{labels}</cx:axis>"#
            ));
        }
        Ok(output)
    }

    fn legend(&self) -> Result<String, Error> {
        if !self.chart.legend.enabled {
            return Ok(String::new());
        }
        let position = match self.chart.legend.position.as_str() {
            "t" | "top" => "t",
            "l" | "left" => "l",
            "r" | "right" => "r",
            _ => "b",
        };
        let look = self.look(&self.options.text_color)?;
        Ok(format!(
            r#"<cx:legend pos="{position}" align="ctr" overlay="0">{look}</cx:legend>"#
        ))
    }
}

/// The space between two bars as a multiple of the width of a bar.
pub(crate) fn gap_width(kind: Modern) -> f64 {
    match kind {
        Modern::Histogram => 0.0,
        Modern::Funnel => 0.06,
        Modern::BoxWhisker => 1.0,
        _ => 0.5,
    }
}
