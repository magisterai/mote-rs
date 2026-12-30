//! Resolved chart data and appearance shared by editable and native output.
pub(crate) mod appearance;
pub(crate) mod chartex;
mod data;
pub(crate) use data::validate_document;
pub(crate) use data::warnings as data_warnings;
pub(crate) mod drawingml;
mod mixed;
pub(crate) mod modern;
pub(crate) mod parts;
pub(crate) use mixed::warnings as mixture_warnings;
pub(crate) mod support;
pub(crate) mod workbook;

use crate::drawings::length_in_drawing_units as drawing_units;
use crate::{
    model::{Element, Properties, Value},
    properties::object,
};
use appearance::{Border, DataLabels, Gridlines, Legend, ShapeProperties};
use std::{error::Error as StandardError, fmt};

fn is_line(kind: &str) -> bool {
    matches!(
        kind,
        "line" | "stacked_line" | "percent_stacked_line" | "radar"
    )
}

/// Whether a chart shows the parts of one series as sectors, and has no axes.
fn is_circular(kind: &str) -> bool {
    matches!(kind, "pie" | "doughnut" | "pie_of_pie" | "bar_of_pie")
}

#[derive(Debug)]
pub(crate) enum Error {
    InvalidValue(String),
    Xml(crate::xml::InvalidCharacter),
    Io(std::io::Error),
    Archive(zip::result::ZipError),
}
impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue(message) => formatter.write_str(message),
            Self::Xml(error) => error.fmt(formatter),
            Self::Io(error) => error.fmt(formatter),
            Self::Archive(error) => error.fmt(formatter),
        }
    }
}
impl StandardError for Error {}
impl From<crate::xml::InvalidCharacter> for Error {
    fn from(error: crate::xml::InvalidCharacter) -> Self {
        Self::Xml(error)
    }
}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        Self::Archive(error)
    }
}

/// What a series is drawn as in a chart of another kind, in the order in which Office draws
/// them.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Form {
    Area,
    Column,
    Line,
}
impl Form {
    pub const ALL: [(Self, &str); 3] = [
        (Self::Area, "area"),
        (Self::Column, "column"),
        (Self::Line, "line"),
    ];
    fn named(name: &str) -> Option<Self> {
        let known = Self::ALL.iter().find(|(_, known)| *known == name);
        known.map(|(form, _)| *form)
    }
}

#[derive(Clone, Default)]
pub(crate) struct Series {
    /// The place of the series among those of the chart.
    pub index: usize,
    pub name: String,
    pub values: Vec<f64>,
    /// The places along the horizontal axis of a scatter chart.
    pub places: Vec<f64>,
    /// The sizes of the bubbles of a bubble chart.
    pub sizes: Vec<f64>,
    /// Another form than that of the chart. The points of a scatter chart are joined where it
    /// is a line.
    pub form: Option<Form>,
    pub is_smooth: Option<bool>,
    pub has_markers: Option<bool>,
    pub is_secondary: bool,
}
impl Series {
    pub fn is_line(&self) -> bool {
        self.form == Some(Form::Line)
    }
    /// Whether the line of the series is a curve through its points.
    pub fn is_smooth(&self) -> bool {
        self.is_smooth == Some(true)
    }
    pub fn has_markers(&self) -> bool {
        self.has_markers != Some(false)
    }
}
#[derive(Clone, Default)]
pub(crate) struct TitleStyle {
    pub size: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub color: Option<String>,
    pub font: Option<String>,
}
impl TitleStyle {
    fn from_value(value: Option<&Value>) -> Self {
        let Some(Value::Object(fields)) = value else {
            return Self::default();
        };
        let flag = |name: &str| fields.get(name).map(|value| boolean(Some(value)));
        Self {
            size: drawing_units(fields.get("size")).map(|units| units as f64 / 12700.0),
            bold: flag("bold"),
            italic: flag("italic"),
            color: Some(color(fields.get("color"))).filter(|color| !color.is_empty()),
            font: Some(text(fields.get("font"))).filter(|font| !font.is_empty()),
        }
    }
}
/// The ends of a value axis and the distance between its labels, where they are stated.
#[derive(Clone, Copy, Default)]
pub(crate) struct Range {
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub step: Option<f64>,
}
impl Range {
    fn from_axis(axis: Option<&Properties>) -> Self {
        let number = |name| match axis?.get(name) {
            Some(Value::Number(number)) if number.is_finite() => Some(*number),
            _ => None,
        };
        Self {
            minimum: number("minimum"),
            maximum: number("maximum"),
            step: number("step").filter(|step| *step > 0.0),
        }
    }
    pub fn is_stated(&self) -> bool {
        self.minimum.is_some() || self.maximum.is_some() || self.step.is_some()
    }
}
#[derive(Clone)]
pub(crate) struct Chart {
    pub kind: String,
    pub title: String,
    pub title_style: TitleStyle,
    pub categories: Vec<String>,
    /// The names of each category from the outermost of those about it to its own.
    pub paths: Vec<Vec<String>>,
    /// The categories of a waterfall whose bars begin at zero.
    pub totals: Vec<String>,
    /// The number or the width of the ranges of a histogram.
    pub bins: Option<usize>,
    pub bin_width: Option<f64>,
    pub series: Vec<Series>,
    pub legend: Legend,
    pub category_title: String,
    pub value_title: String,
    pub category_title_style: TitleStyle,
    pub value_title_style: TitleStyle,
    /// A hidden axis has neither labels nor a line nor a title.
    pub category_visible: bool,
    pub value_visible: bool,
    pub value_range: Range,
    /// The range of the horizontal axis of a scatter chart.
    pub place_range: Range,
    pub secondary_title: String,
    pub secondary_title_style: TitleStyle,
    pub secondary_visible: bool,
    pub secondary_range: Range,
    pub colors: Vec<String>,
    pub chart_area: ShapeProperties,
    pub plot_area: Option<ShapeProperties>,
    pub gridlines: Gridlines,
    pub data_labels: DataLabels,
    /// The size in points of the axis labels, legend entries and data labels.
    pub label_size: f64,
    pub gap_width: Option<i64>,
    pub overlap: Option<i64>,
    /// How many of the last parts of a pie stand in the plot beside it.
    pub split: Option<usize>,
    pub width: i64,
    pub height: i64,
}
const PALETTE: [&str; 6] = ["2563EB", "059669", "D97706", "DC2626", "7C3AED", "0891B2"];

impl Chart {
    pub fn is_scatter(&self) -> bool {
        matches!(self.kind.as_str(), "scatter" | "bubble")
    }
    pub fn is_bubble(&self) -> bool {
        self.kind == "bubble"
    }
    pub fn is_radar(&self) -> bool {
        matches!(self.kind.as_str(), "radar" | "filled_radar")
    }
    pub fn is_circular(&self) -> bool {
        is_circular(&self.kind)
    }
    /// Whether the values are points that lines join.
    pub fn is_line(&self) -> bool {
        is_line(&self.kind)
    }
    pub fn from_element(element: &Element) -> Result<Self, Error> {
        let attributes = &element.attributes;
        let kind = text_or(attributes.get("kind"), "column");
        let (mut paths, mut series) = data::resolve(object(attributes, "data"))?;
        let last = |path: &Vec<String>| path.last().cloned().unwrap_or_default();
        let mut categories: Vec<String> = paths.iter().map(last).collect();
        for (name, member) in [("smooth", 0), ("markers", 1)] {
            let Some(stated) = attributes.get(name).map(|value| boolean(Some(value))) else {
                continue;
            };
            for series in &mut series {
                let own = match member {
                    0 => &mut series.is_smooth,
                    _ => &mut series.has_markers,
                };
                own.get_or_insert(stated);
            }
        }
        if kind == "stock" && !matches!(series.len(), 3 | 4) {
            return Err(Error::InvalidValue(
                "a stock chart has the series high, low and close, or open, high, low and close"
                    .into(),
            ));
        }
        if matches!(kind.as_str(), "scatter" | "bubble") {
            categories.clear();
            paths.clear();
        }
        let axis = object(attributes, "axis");
        let axis_table = |name| axis.and_then(|axis| object(axis, name));
        let axis_visible = |name| {
            axis_table(name)
                .and_then(|axis| axis.get("visible"))
                .is_none_or(|value| boolean(Some(value)))
        };
        let axis_title = |name| {
            axis_table(name)
                .filter(|_| axis_visible(name) && !kind.contains("radar"))
                .map(|axis| {
                    let title = match axis.get("title") {
                        Some(Value::Object(fields)) => text(fields.get("text")),
                        value => text(value),
                    };
                    if title.is_empty() {
                        text(axis.get("name"))
                    } else {
                        title
                    }
                })
                .unwrap_or_default()
        };
        let axis_title_style =
            |name| TitleStyle::from_value(axis_table(name).and_then(|axis| axis.get("title")));
        // A percentage scale and a chart without axes have no free value range.
        let ranged = !kind.contains("percent_stacked") && !is_circular(&kind);
        let range = |name| Range::from_axis(axis_table(name));
        let mut chart = Self {
            category_visible: axis_visible("category"),
            value_visible: axis_visible("value"),
            value_range: if ranged {
                range("value")
            } else {
                Range::default()
            },
            place_range: range("category"),
            secondary_title: axis_title("secondary"),
            secondary_title_style: axis_title_style("secondary"),
            secondary_visible: axis_visible("secondary"),
            secondary_range: range("secondary"),
            title: match attributes.get("title") {
                Some(Value::Object(fields)) => text(fields.get("text")),
                value => text(value),
            },
            title_style: TitleStyle::from_value(attributes.get("title")),
            category_title: axis_title("category"),
            value_title: axis_title("value"),
            category_title_style: axis_title_style("category"),
            value_title_style: axis_title_style("value"),
            colors: appearance::colors(attributes.get("colors")),
            chart_area: ShapeProperties {
                fill: color(attributes.get("background")),
                border: Border::from_value(attributes.get("border")),
            },
            plot_area: object(attributes, "plot_area").map(ShapeProperties::from_properties),
            gridlines: Gridlines::from_value(attributes.get("gridlines")),
            data_labels: DataLabels::of_kind(attributes.get("data_labels"), &kind),
            label_size: object(attributes, "text")
                .and_then(|text| drawing_units(text.get("size")))
                .map(|units| units as f64 / 12700.0)
                .filter(|size| *size > 0.0)
                .unwrap_or(DEFAULT_LABEL_SIZE),
            gap_width: integer(attributes.get("gap_width")),
            overlap: integer(attributes.get("overlap")),
            split: integer(attributes.get("split"))
                .and_then(|count| usize::try_from(count).ok())
                .filter(|count| *count > 0),
            width: drawing_units(attributes.get("width")).unwrap_or(5486400),
            height: drawing_units(attributes.get("height")).unwrap_or(3200400),
            legend: Legend::from_value(attributes.get("legend"), &kind, series.len()),
            totals: match attributes.get("totals") {
                Some(Value::Array(names)) => names.iter().map(Value::to_text).collect(),
                _ => Vec::new(),
            },
            bins: integer(attributes.get("bins"))
                .and_then(|count| usize::try_from(count).ok())
                .filter(|count| *count > 0),
            bin_width: match attributes.get("bin_width") {
                Some(Value::Number(width)) if *width > 0.0 => Some(*width),
                _ => None,
            },
            kind,
            categories,
            paths,
            series,
        };
        chart.settle_mixture()?;
        chart.settle_modern();
        Ok(chart)
    }
    pub fn color(&self, index: usize) -> &str {
        self.colors
            .get(index)
            .map(String::as_str)
            .filter(|color| !color.is_empty())
            .unwrap_or(PALETTE[index % PALETTE.len()])
    }
    /// The colour of the sector which stands for the second plot of a divided pie: that after the
    /// last category, or a paler one where the palette begins anew, as another sector has it.
    pub fn others_color(&self, count: usize) -> String {
        let color = self.color(count);
        let is_stated = self
            .colors
            .get(count)
            .is_some_and(|color| !color.is_empty());
        let channel = |start: usize| u8::from_str_radix(color.get(start..start + 2)?, 16).ok();
        match [0, 2, 4].map(channel) {
            [Some(red), Some(green), Some(blue)] if !is_stated && count >= PALETTE.len() => {
                let [red, green, blue] = [red, green, blue].map(|value| value / 2 + 128);
                format!("{red:02X}{green:02X}{blue:02X}")
            }
            _ => color.into(),
        }
    }
    /// The ratio of the label size to the size for which the frames and
    /// reserves of native output were measured, by which native output scales
    /// them.
    pub fn label_scale(&self) -> f64 {
        self.label_size / MEASURED_LABEL_SIZE
    }
    /// The part of a point by which labels smaller than those measured change a
    /// distance that Word and PowerPoint do not scale with the label size. The
    /// distances were measured in exports of charts with labels of 9 points.
    pub fn small_label_shift(&self, points_per_scale: f64) -> f64 {
        points_per_scale * (1.0 - self.label_scale()).max(0.0)
    }
    pub fn title_size(&self) -> f64 {
        self.title_style.size.unwrap_or(DEFAULT_TITLE_SIZE)
    }
    pub fn category_label_position(&self) -> &'static str {
        if self
            .series
            .iter()
            .any(|series| series.values.iter().any(|value| *value < 0.0))
        {
            "low"
        } else {
            "nextTo"
        }
    }
}
pub(crate) const DEFAULT_LABEL_SIZE: f64 = 9.0;
/// The label size at which the label frames and reserves of native output were
/// measured against Office.
pub(crate) const MEASURED_LABEL_SIZE: f64 = 10.0;
/// The sizes that chart style 201, which Office gives a new chart, states for the
/// chart title and for an axis title.
pub(crate) const DEFAULT_TITLE_SIZE: f64 = 14.0;
pub(crate) const DEFAULT_AXIS_TITLE_SIZE: f64 = 10.0;
/// The title size at which the title frames and reserves of native output were
/// measured against Office, which draws a title of no stated size at 18 points.
pub(crate) const MEASURED_TITLE_SIZE: f64 = 18.0;
impl TitleStyle {
    pub fn axis_title_size(&self) -> f64 {
        self.size.unwrap_or(DEFAULT_AXIS_TITLE_SIZE)
    }
    /// The ratio by which native output scales the frame of an axis title.
    pub fn axis_title_scale(&self) -> f64 {
        self.axis_title_size() / MEASURED_TITLE_SIZE
    }
}
/// A distance of native output that was measured against Office for a title of
/// 18 points, at a title of the given size. Word and PowerPoint exports of
/// titles of 10 and 14 points give the part of a point by which the distance
/// changes for each point of size, which is less than the proportion of the
/// sizes would give.
pub(crate) fn title_distance(measured: f64, points_per_point: f64, size: f64) -> f64 {
    (measured - points_per_point * (MEASURED_TITLE_SIZE - size)).max(0.6 * size)
}
/// The colour and width of an unstyled gridline or category axis line in Office's
/// default chart style, which tints black text to 15% luminance offset by 85%.
pub(crate) const RULE_COLOR: &str = "D9D9D9";
pub(crate) const RULE_WIDTH: i64 = 9525;
/// The colours of a stock chart: the lines, and the bars of a price that rose and of one that
/// fell.
pub(crate) const STOCK_LINE: &str = "595959";
pub(crate) const STOCK_RISE: &str = "FFFFFF";
pub(crate) const STOCK_FALL: &str = "595959";
/// A stated step that divides the value range into more intervals than these is
/// rejected, since its labels and gridlines could not be told apart.
pub(crate) const MAXIMUM_VALUE_INTERVALS: f64 = 100.0;
/// A Word chart takes its text colour from the default Office theme, whose dark
/// text colour is black.
pub(crate) const WORD_TEXT_COLOR: &str = "000000";

/// Office's default chart style draws axis labels in the text colour with its HSL
/// luminance scaled by 65% and offset by 35%, as `lumMod` and `lumOff` define.
pub(crate) fn axis_label_color(text_color: &str) -> String {
    let color = crate::properties::hex_color(text_color).unwrap_or(WORD_TEXT_COLOR.into());
    let [red, green, blue] = [0, 2, 4].map(|start| {
        f64::from(u8::from_str_radix(&color[start..start + 2], 16).unwrap_or_default()) / 255.0
    });
    let maximum = red.max(green).max(blue);
    let minimum = red.min(green).min(blue);
    let lightness = (maximum + minimum) / 2.0;
    let delta = maximum - minimum;
    let saturation = if delta == 0.0 {
        0.0
    } else {
        delta / (1.0 - (2.0 * lightness - 1.0).abs())
    };
    let hue = if delta == 0.0 {
        0.0
    } else if maximum == red {
        ((green - blue) / delta).rem_euclid(6.0)
    } else if maximum == green {
        (blue - red) / delta + 2.0
    } else {
        (red - green) / delta + 4.0
    };
    let lightness = (lightness * 0.65 + 0.35).clamp(0.0, 1.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let secondary = chroma * (1.0 - (hue.rem_euclid(2.0) - 1.0).abs());
    let (red, green, blue) = match hue as u8 {
        0 => (chroma, secondary, 0.0),
        1 => (secondary, chroma, 0.0),
        2 => (0.0, chroma, secondary),
        3 => (0.0, secondary, chroma),
        4 => (secondary, 0.0, chroma),
        _ => (chroma, 0.0, secondary),
    };
    let offset = lightness - chroma / 2.0;
    [red, green, blue]
        .map(|channel| format!("{:02X}", ((channel + offset) * 255.0).round() as u8))
        .concat()
}

fn text(value: Option<&Value>) -> String {
    value
        .map(|value| value.to_text().trim().to_owned())
        .unwrap_or_default()
}
fn text_or(value: Option<&Value>, fallback: &str) -> String {
    let text = text(value);
    if text.is_empty() {
        fallback.into()
    } else {
        text
    }
}
fn boolean(value: Option<&Value>) -> bool {
    text(value) == "true"
}
fn color(value: Option<&Value>) -> String {
    crate::properties::hex_color(&text(value)).unwrap_or_default()
}
fn integer(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(number) if number.is_finite() => Some(*number as i64),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}
