//! The kinds of chart that Office has had since 2016, which it lays out by rules of their own. The
//! distances were taken from exports of PowerPoint with labels of 9 points.
use super::{
    Chart, ChartPlanner, LayoutError,
    axes::ticks,
    bar_names::BarNames,
    geometry::Rectangle,
    legend::LegendEntry,
    scale::{Scale, axis_label},
    text::{ChartMeasurement, LabelKind},
};
use crate::{
    charts::{RULE_COLOR, RULE_WIDTH, chartex, modern::Modern},
    layout::RuleRole,
};

/// The space between the edge of the chart and the text next to it.
pub(super) const MARGIN: f64 = 5.4;
/// The space between the labels of an axis and the plot.
pub(super) const LABEL_GAP: f64 = 6.5;
/// The space at the edge of the plot of a chart without an axis there.
pub(super) const PLOT_MARGIN: f64 = 6.6;
/// The height of a legend above or beneath the plot, and the middle of its text from the edge.
const LEGEND_HEIGHT: f64 = 28.9;
const LEGEND_MIDDLE: f64 = 18.1;
/// The space on either side of a legend beside the plot, and the distance of its entries.
const LEGEND_SPACE: [f64; 2] = [7.4, 11.0];
const LEGEND_PITCH: f64 = 18.0;
/// The further space at both sides and at the top of a chart with two axes.
const SECOND_AXIS: [f64; 2] = [6.5, 1.1];
/// The size of a key of the legend.
const KEY: f64 = 7.0;
const KEY_GAP: f64 = 3.9;
const ENTRY_GAP: f64 = 7.5;

/// The parts of a chart of a newer kind.
pub(super) struct Arrangement {
    bounds: Rectangle,
    pub plot: Rectangle,
    title: Rectangle,
    entries: Vec<LegendEntry>,
    /// The height of a line of its labels.
    pub line: f64,
}

/// The names in the legend, each with the place of its colour.
fn entries(chart: &Chart, kind: Modern) -> Vec<(String, usize)> {
    let names: Vec<String> = match kind {
        Modern::Waterfall => chartex::STEPS.map(String::from).to_vec(),
        Modern::Treemap | Modern::Sunburst => {
            chart.tree().into_iter().map(|node| node.name).collect()
        }
        Modern::BoxWhisker => chart
            .series
            .iter()
            .map(|series| series.name.clone())
            .collect(),
        _ => {
            let first = chart.series.iter().take(1);
            first.map(|series| series.name.clone()).collect()
        }
    };
    names
        .into_iter()
        .enumerate()
        .map(|(index, name)| (name, index))
        .collect()
}

impl ChartMeasurement<'_, '_> {
    /// Places the title and the legend, and leaves the rest to the plot and its labels.
    fn arrange(
        &mut self,
        chart: &Chart,
        kind: Modern,
        bounds: Rectangle,
    ) -> Result<Arrangement, LayoutError> {
        let size = chart.label_size;
        let line = self.line_height(size)?;
        let mut plot = bounds;
        let mut title = Rectangle::default();
        if !chart.title.trim().is_empty() {
            let height = self.line_height(chart.title_size())?;
            title = Rectangle::new(bounds.left, bounds.top + MARGIN + 0.7, bounds.width, height);
            plot.top += MARGIN + height;
            plot.height -= MARGIN + height;
        }
        let mut placed = Vec::new();
        let names = entries(chart, kind);
        if chart.legend.enabled && !names.is_empty() {
            let mut widths = Vec::new();
            for (name, _) in &names {
                widths.push(self.text_width(name, size)? + 0.5);
            }
            let position = super::legend::position(chart);
            let count = names.len() as f64;
            let entry = KEY + KEY_GAP;
            if matches!(position, "left" | "right") {
                let widest = widths.iter().copied().fold(0.0, f64::max);
                let width = (entry + widest).min(bounds.width * 0.4);
                let taken = width + LEGEND_SPACE[0] + LEGEND_SPACE[1];
                let left = if position == "left" {
                    plot.left += taken;
                    bounds.left + LEGEND_SPACE[1]
                } else {
                    bounds.left + bounds.width - LEGEND_SPACE[1] - width
                };
                plot.width -= taken;
                let mut middle = plot.center()[1] - (count - 1.0) / 2.0 * LEGEND_PITCH;
                for index in 0..names.len() {
                    let text = [
                        left + entry,
                        middle - line / 2.0,
                        width - entry,
                        line + 0.01,
                    ];
                    placed.push(LegendEntry {
                        index,
                        key: [left, middle - KEY / 2.0],
                        text: Rectangle::new(text[0], text[1], text[2], text[3]),
                    });
                    middle += LEGEND_PITCH;
                }
            } else {
                let middle = if position == "top" {
                    plot.top += LEGEND_HEIGHT;
                    plot.top - LEGEND_HEIGHT + LEGEND_MIDDLE
                } else {
                    bounds.top + bounds.height - LEGEND_MIDDLE
                };
                plot.height -= LEGEND_HEIGHT;
                let whole: f64 =
                    widths.iter().sum::<f64>() + count * entry + (count - 1.0) * ENTRY_GAP;
                let share = ((bounds.width - 2.0 * MARGIN) / whole).min(1.0);
                let mut left = bounds.left + (bounds.width - whole * share) / 2.0;
                for (index, width) in widths.iter().enumerate() {
                    let width = ((width + entry) * share - entry).max(1.0);
                    let text = [left + entry, middle - line / 2.0, width, line + 0.01];
                    placed.push(LegendEntry {
                        index,
                        key: [left, middle - KEY / 2.0],
                        text: Rectangle::new(text[0], text[1], text[2], text[3]),
                    });
                    left += entry + width + ENTRY_GAP * share;
                }
            }
        }
        Ok(Arrangement {
            bounds,
            plot,
            title,
            entries: placed,
            line,
        })
    }
}

/// Bars, levels or boxes that stand upon named categories beside an axis of values.
struct Columns {
    /// A plain chart of columns that has the same range of values.
    plain: Chart,
    names: Vec<String>,
}

fn columns(chart: &Chart, kind: Modern) -> Columns {
    let mut plain = chart.clone();
    plain.kind = "column".into();
    let first = |values: Vec<f64>, plain: &mut Chart| {
        plain.series.truncate(1);
        if let Some(series) = plain.series.first_mut() {
            series.values = values;
        }
    };
    let names = match kind {
        Modern::Waterfall => {
            let steps = chart.steps();
            first(
                steps.iter().flat_map(|step| [step.from, step.to]).collect(),
                &mut plain,
            );
            chart.categories.clone()
        }
        Modern::Histogram => {
            let bins = chart.bins();
            first(
                bins.iter().map(|bin| bin.count as f64).collect(),
                &mut plain,
            );
            bins.into_iter().map(|bin| bin.label).collect()
        }
        Modern::Pareto => {
            let ranking = chart.ranking().into_iter();
            let name = |(index, _)| chart.categories.get(index).cloned().unwrap_or_default();
            ranking.map(name).collect()
        }
        _ => Vec::new(),
    };
    Columns { plain, names }
}

impl ChartPlanner<'_, '_> {
    pub(super) fn modern_chart(
        &mut self,
        chart: &Chart,
        kind: Modern,
        bounds: Rectangle,
    ) -> Result<(), LayoutError> {
        self.area(bounds, &chart.chart_area.fill, &chart.chart_area.border);
        let mut arrangement = self.measurement.arrange(chart, kind, bounds)?;
        match kind {
            Modern::Treemap => self.treemap(chart, &arrangement)?,
            Modern::Sunburst => self.sunburst(chart, &arrangement)?,
            Modern::Funnel => self.funnel(chart, &mut arrangement)?,
            _ => self.columns(chart, kind, &mut arrangement)?,
        }
        let Arrangement {
            title,
            entries: placed,
            ..
        } = arrangement;
        let style = &chart.title_style;
        self.title(title, &chart.title, style, chart.title_size(), 0.0)?;
        let names = entries(chart, kind);
        for entry in placed {
            let (name, color) = &names[entry.index];
            let color = chart.color(*color).to_owned();
            let [left, top] = entry.key;
            self.fill(Rectangle::new(left, top, KEY, KEY), &color);
            if kind == Modern::BoxWhisker {
                self.frame(Rectangle::new(left, top, KEY, KEY));
            }
            self.label(
                LabelKind::Legend,
                entry.text,
                name,
                chart.label_size,
                "left",
            )?;
        }
        Ok(())
    }

    pub(super) fn hairline(&mut self, start: [f64; 2], end: [f64; 2], color: &str) {
        let width = RULE_WIDTH as f64 / 12700.0;
        self.rule(start, end, width, color, RuleRole::Generic);
    }

    fn columns(
        &mut self,
        chart: &Chart,
        kind: Modern,
        arrangement: &mut Arrangement,
    ) -> Result<(), LayoutError> {
        let Columns { plain, names } = columns(chart, kind);
        let count = if kind == Modern::BoxWhisker {
            1
        } else {
            names.len()
        };
        let scale = self.column_axes(chart, kind, &plain, names, arrangement)?;
        let plot = arrangement.plot;
        let up = |value: f64| plot.top + plot.height * (1.0 - scale.visible_ratio(value));
        let gap = chart.gap_width.map(|gap| gap.clamp(0, 500) as f64 / 100.0);
        let gap = gap.unwrap_or(chartex::gap_width(kind));
        let slot = plot.width / count.max(1) as f64;
        let width = slot / (1.0 + gap);
        if kind == Modern::BoxWhisker {
            let whole = Rectangle::new(
                plot.left + (slot - width) / 2.0,
                plot.top,
                width,
                plot.height,
            );
            self.boxes(chart, scale, whole);
            return Ok(());
        }
        let left = |index: usize| plot.left + slot * index as f64 + (slot - width) / 2.0;
        let bar = |index: usize, from: f64, to: f64| {
            let (top, bottom) = (up(from.max(to)), up(from.min(to)));
            Rectangle::new(left(index), top, width, bottom - top)
        };
        let mut labels = Vec::new();
        let has_labels = chart.data_labels.enabled;
        match kind {
            Modern::Waterfall => {
                let steps = chart.steps();
                for (index, step) in steps.iter().enumerate() {
                    let bounds = bar(index, step.from, step.to);
                    let color = chart.color(step.color()).to_owned();
                    self.fill(bounds, &color);
                    if index + 1 < steps.len() && scale.shows(step.to, step.to) {
                        let level = up(step.to);
                        let start = [bounds.left + width, level];
                        self.hairline(start, [left(index + 1), level], chartex::LINE);
                    }
                    let value = step.to - step.from;
                    if scale.shows(step.from.min(step.to), step.from.max(step.to)) {
                        labels.push((bounds, value < 0.0, self.words(chart, index, value)));
                    }
                }
            }
            Modern::Histogram => {
                for (index, bin) in chart.bins().iter().enumerate() {
                    let bounds = bar(index, 0.0, bin.count as f64);
                    let label = (bounds, false, bin.count.to_string());
                    // A line in the colour of the page parts a bar from its neighbours.
                    self.tile(bounds, chart.color(0));
                    if bin.count > 0 {
                        labels.push(label);
                    }
                }
            }
            _ => {
                let mut line = Vec::new();
                for (index, (place, share)) in chart.ranking().into_iter().enumerate() {
                    let value = chart.series[0].values[place];
                    let bounds = bar(index, 0.0, value);
                    self.fill(bounds, chart.color(0));
                    if scale.shows(value.min(0.0), value.max(0.0)) {
                        labels.push((bounds, value < 0.0, self.words(chart, place, value)));
                    }
                    line.push([
                        plot.category_center(count, index),
                        plot.top + plot.height * (1.0 - share),
                    ]);
                }
                self.path(line, false, None, Some((chart.color(1), 2.0)));
            }
        }
        for (bounds, is_below, text) in labels.into_iter().filter(|_| has_labels) {
            let line = arrangement.line;
            let top = if is_below {
                bounds.top + bounds.height
            } else {
                bounds.top - line
            };
            let room = Rectangle::new(plot.category_center(1, 0), top, 0.0, line + 0.01);
            let width = self.measurement.text_width(&text, chart.label_size)? + 2.0;
            let center = bounds.left + bounds.width / 2.0;
            let room = Rectangle::new(center - width / 2.0, room.top, width, room.height);
            self.label(LabelKind::Data, room, &text, chart.label_size, "center")?;
        }
        Ok(())
    }

    /// The label of a value, with the names that the chart asks for.
    pub(super) fn words(&self, chart: &Chart, index: usize, value: f64) -> String {
        let labels = &chart.data_labels;
        let series = chart.series.first().map(|series| series.name.clone());
        let category = chart.categories.get(index).cloned();
        let value = labels.value.then(|| crate::charts::modern::plain(value));
        [
            series.filter(|_| labels.series),
            category.filter(|_| labels.category),
            value,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    }

    /// Draws the axes, and takes their labels and titles from the plot.
    fn column_axes(
        &mut self,
        chart: &Chart,
        kind: Modern,
        plain: &Chart,
        names: Vec<String>,
        arrangement: &mut Arrangement,
    ) -> Result<Scale, LayoutError> {
        let (size, line) = (chart.label_size, arrangement.line);
        let mut plot = arrangement.plot;
        let is_titled = !chart.title.trim().is_empty();
        let has_shares = kind == Modern::Pareto;
        let (aside, above) = if has_shares {
            (SECOND_AXIS[0], SECOND_AXIS[1])
        } else {
            (0.0, 0.0)
        };
        // The labels at both ends of the value axis reach beyond the plot by half a line.
        let half = if chart.value_visible { line / 2.0 } else { 1.2 };
        let top = if is_titled { 3.5 } else { MARGIN } + above + half;
        plot.top += top;
        plot.height -= top;
        let has_names = kind != Modern::BoxWhisker && chart.category_visible;
        let category_title = title_room(self, &chart.category_title, &chart.category_title_style)?;
        let value_title = title_room(self, &chart.value_title, &chart.value_title_style)?;
        let foot = MARGIN + category_title + if has_names { LABEL_GAP } else { half };
        plot.height -= foot;
        // The labels of the values take their width before the names take their height.
        let scale = Scale::for_chart(plain, 0.0, plot.height.max(1.0), false).validate()?;
        let mut widest: f64 = 0.0;
        let unit = scale.label_unit();
        for value in ticks(scale) {
            let text = axis_label(value, unit, false);
            widest = widest.max(self.measurement.text_width(&text, size)?);
        }
        let right = if has_shares {
            MARGIN + aside + LABEL_GAP + self.measurement.text_width("100%", size)?
        } else {
            PLOT_MARGIN
        };
        let left = value_title
            + if chart.value_visible {
                MARGIN + aside + widest + LABEL_GAP
            } else {
                PLOT_MARGIN
            };
        let edge = plot.left;
        plot.left += left;
        plot.width = (plot.width - left - right).max(1.0);
        let mut bar_names = BarNames::default();
        if has_names {
            let bounds = arrangement.bounds;
            bar_names = BarNames::arrange(self, names, size, bounds, &mut plot)?;
        }
        plot.height = (plot.height - bar_names.height).max(1.0);
        let scale = Scale::for_chart(plain, 0.0, plot.height, false).validate()?;
        if let Some(area) = &chart.plot_area {
            self.area(plot, &area.fill, &area.border);
        }
        let (grid_width, grid_color) = super::axes::grid_line(chart);
        for value in ticks(scale) {
            let height = plot.top + plot.height * (1.0 - scale.ratio(value));
            if chart.gridlines.major {
                self.rule(
                    [plot.left, height],
                    [plot.left + plot.width, height],
                    grid_width,
                    &grid_color,
                    RuleRole::ChartGridline,
                );
            }
            if chart.value_visible {
                let bounds = Rectangle::new(
                    plot.left - LABEL_GAP - widest - 2.0,
                    height - line / 2.0,
                    widest + 2.0,
                    line + 0.01,
                );
                let text = axis_label(value, scale.label_unit(), false);
                self.axis_label(LabelKind::ValueAxis, bounds, &text, size, "right")?;
            }
        }
        if has_shares {
            for tenth in 0..=10 {
                let bounds = Rectangle::new(
                    plot.left + plot.width + LABEL_GAP,
                    plot.top + plot.height * (1.0 - tenth as f64 / 10.0) - line / 2.0,
                    right - LABEL_GAP,
                    line + 0.01,
                );
                let text = format!("{}%", tenth * 10);
                self.axis_label(LabelKind::ValueAxis, bounds, &text, size, "left")?;
            }
        }
        let foot = plot.top + plot.height;
        self.hairline(
            [plot.left, foot],
            [plot.left + plot.width, foot],
            RULE_COLOR,
        );
        let mut beneath = foot;
        if has_names {
            bar_names.draw(self, chart, plot)?;
            beneath += LABEL_GAP + bar_names.height;
        }
        arrangement.plot = plot;
        self.axis_titles(chart, edge, beneath, plot)?;
        Ok(scale)
    }

    fn axis_titles(
        &mut self,
        chart: &Chart,
        edge: f64,
        beneath: f64,
        plot: Rectangle,
    ) -> Result<(), LayoutError> {
        let style = &chart.category_title_style;
        let size = style.axis_title_size();
        let height = self.measurement.line_height(size)?;
        let bounds = Rectangle::new(plot.left, beneath + TITLE_GAP, plot.width, height);
        self.title(bounds, &chart.category_title, style, size, 0.0)?;
        let style = &chart.value_title_style;
        let size = style.axis_title_size();
        let height = self.measurement.line_height(size)?;
        let bounds = Rectangle::new(
            edge + MARGIN + height / 2.0 - plot.height / 2.0,
            plot.top + (plot.height - height) / 2.0,
            plot.height,
            height,
        );
        self.title(bounds, &chart.value_title, style, size, -90.0)
    }

    /// Draws a label upon a filled form.
    pub(super) fn label_on_fill(
        &mut self,
        bounds: Rectangle,
        text: &str,
        size: f64,
        alignment: &str,
        rotation: f64,
    ) -> Result<(), LayoutError> {
        let color = std::mem::replace(
            &mut self.measurement.color,
            chartex::LABEL_ON_FILL.to_owned(),
        );
        let result = self.text(bounds, text, size, alignment, rotation);
        self.measurement.color = color;
        result
    }
}

/// The space between the title of an axis and its labels.
const TITLE_GAP: f64 = 6.0;

/// The room that the title of an axis takes.
fn title_room(
    planner: &mut ChartPlanner<'_, '_>,
    title: &str,
    style: &crate::charts::TitleStyle,
) -> Result<f64, LayoutError> {
    if title.trim().is_empty() {
        return Ok(0.0);
    }
    let height = planner.measurement.line_height(style.axis_title_size())?;
    Ok(height + TITLE_GAP)
}
