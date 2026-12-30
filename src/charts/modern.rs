//! The kinds of chart that Office has had since 2016, and what their values amount to: the bars
//! of a waterfall, the ranges of a histogram, the quartiles of a box and the tree of categories.
use super::Chart;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Modern {
    Waterfall,
    Funnel,
    Histogram,
    Pareto,
    BoxWhisker,
    Treemap,
    Sunburst,
}

/// The number of bars into which a histogram may divide its values.
const MAXIMUM_BINS: usize = 1000;

impl Modern {
    pub fn named(kind: &str) -> Option<Self> {
        Some(match kind {
            "waterfall" => Self::Waterfall,
            "funnel" => Self::Funnel,
            "histogram" => Self::Histogram,
            "pareto" => Self::Pareto,
            "box_whisker" => Self::BoxWhisker,
            "treemap" => Self::Treemap,
            "sunburst" => Self::Sunburst,
            _ => return None,
        })
    }
    /// Whether the chart divides a whole among the leaves of a tree of categories.
    pub fn is_tree(self) -> bool {
        matches!(self, Self::Treemap | Self::Sunburst)
    }
}

/// A bar of a waterfall: the levels between which it reaches.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Step {
    pub from: f64,
    pub to: f64,
    pub is_total: bool,
}
impl Step {
    /// The place of its colour among those of the chart: a rise, a fall or a total.
    pub fn color(self) -> usize {
        match self {
            Self { is_total: true, .. } => 2,
            Self { from, to, .. } if to < from => 1,
            _ => 0,
        }
    }
}

/// A range of a histogram, which holds its upper end. The first one holds its lower end too.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Bin {
    pub label: String,
    pub count: usize,
}

/// What a box shows of its values.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Summary {
    pub quartiles: [f64; 3],
    pub whiskers: [f64; 2],
    pub mean: f64,
    pub outliers: Vec<f64>,
}

/// A category with those within it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Node {
    pub name: String,
    pub value: f64,
    /// Its place among all nodes, each of which goes before those within it.
    pub index: usize,
    pub children: Vec<Node>,
}

impl Chart {
    pub fn modern(&self) -> Option<Modern> {
        Modern::named(&self.kind)
    }

    fn first_values(&self) -> &[f64] {
        self.series.first().map_or(&[], |series| &series.values)
    }

    /// Whether a category is one of the stated totals of a waterfall.
    pub fn is_total(&self, index: usize) -> bool {
        let category = self.categories.get(index);
        category.is_some_and(|category| self.totals.contains(category))
    }

    pub fn steps(&self) -> Vec<Step> {
        let mut level = 0.0;
        let values = self.first_values().iter().enumerate();
        values
            .map(|(index, &value)| {
                let is_total = self.is_total(index);
                let from = if is_total { 0.0 } else { level };
                level = from + value;
                Step {
                    from,
                    to: level,
                    is_total,
                }
            })
            .collect()
    }

    /// The ranges of a histogram. Without a stated number or width they follow Scott's rule.
    pub fn bins(&self) -> Vec<Bin> {
        let values = self.first_values();
        let least = values.iter().copied().fold(f64::INFINITY, f64::min);
        let most = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if values.is_empty() {
            return Vec::new();
        }
        let span = most - least;
        let (width, count) = match (self.bin_width, self.bins) {
            (Some(width), _) => (width, (span / width - 1e-9).ceil()),
            (None, Some(count)) => (span / count as f64, count as f64),
            _ => {
                let width = scott(values);
                (width, (span / width - 1e-9).ceil())
            }
        };
        let (width, count) = if width > 0.0 && width.is_finite() && count >= 1.0 {
            (width, (count as usize).min(MAXIMUM_BINS))
        } else {
            (1.0, 1)
        };
        let edge = |index: usize| least + width * index as f64;
        let mut bins: Vec<Bin> = (0..count)
            .map(|index| {
                let opening = if index == 0 { '[' } else { '(' };
                let ends = [edge(index), edge(index + 1)].map(plain);
                Bin {
                    label: format!("{opening}{}, {}]", ends[0], ends[1]),
                    count: 0,
                }
            })
            .collect();
        for value in values {
            let place = ((value - least) / width - 1e-9).ceil() as usize;
            bins[place.max(1).min(count) - 1].count += 1;
        }
        bins
    }

    /// The places of the values from the greatest to the least, each with the share of the whole
    /// that it and those before it have.
    pub fn ranking(&self) -> Vec<(usize, f64)> {
        let values = self.first_values();
        let mut order: Vec<usize> = (0..values.len()).collect();
        order.sort_by(|first, second| values[*second].total_cmp(&values[*first]));
        let total: f64 = values.iter().sum();
        let mut sum = 0.0;
        order
            .into_iter()
            .map(|index| {
                sum += values[index];
                (index, if total == 0.0 { 0.0 } else { sum / total })
            })
            .collect()
    }

    /// The tree of the categories, each branch with the sum of its leaves.
    pub fn tree(&self) -> Vec<Node> {
        let mut roots: Vec<Node> = Vec::new();
        for (path, value) in self.paths.iter().zip(self.first_values()) {
            let mut level = &mut roots;
            let names: Vec<&String> = path.iter().filter(|name| !name.is_empty()).collect();
            for (depth, name) in names.iter().enumerate() {
                // Two leaves may have one name, as each is a row of the data.
                let is_leaf = depth + 1 == names.len();
                let known = level.iter().position(|node| node.name == **name);
                let place = known.filter(|_| !is_leaf).unwrap_or_else(|| {
                    level.push(Node {
                        name: name.to_string(),
                        ..Node::default()
                    });
                    level.len() - 1
                });
                level[place].value += value.max(0.0);
                level = &mut level[place].children;
            }
        }
        number(&mut roots, &mut 0);
        roots
    }

    /// Leaves out what the kind of the chart does not know.
    pub(super) fn settle_modern(&mut self) {
        let kind = self.modern();
        if kind.is_some_and(Modern::is_tree) {
            return self.gather_branches();
        }
        // Only a tree has branches about its categories.
        for (path, category) in self.paths.iter_mut().zip(&self.categories) {
            *path = vec![category.clone()];
        }
        if matches!(kind, Some(Modern::BoxWhisker | Modern::Funnel)) {
            self.category_title.clear();
        }
    }

    /// Brings the rows of each branch together, as Office takes a branch anew where another one
    /// stands between its rows.
    fn gather_branches(&mut self) {
        let Some(series) = self.series.first_mut() else {
            return;
        };
        let mut rows: Vec<(Vec<String>, f64)> = Vec::new();
        for (path, value) in self.paths.iter().zip(&series.values) {
            let shared = |other: &[String]| {
                let pairs = other.iter().zip(path);
                pairs.take_while(|(first, second)| first == second).count()
            };
            let nearest = rows.iter().map(|row| shared(&row.0)).max().unwrap_or(0);
            let last = rows.iter().rposition(|row| shared(&row.0) == nearest);
            let place = last
                .filter(|_| nearest > 0)
                .map_or(rows.len(), |last| last + 1);
            rows.insert(place, (path.clone(), *value));
        }
        let last = |row: &(Vec<String>, f64)| row.0.last().cloned().unwrap_or_default();
        self.categories = rows.iter().map(last).collect();
        (self.paths, series.values) = rows.into_iter().unzip();
    }

    /// The greatest number of names in the path of a category.
    pub fn depth(&self) -> usize {
        self.paths.iter().map(Vec::len).max().unwrap_or(1).max(1)
    }
}

fn number(nodes: &mut [Node], next: &mut usize) {
    for node in nodes {
        node.index = *next;
        *next += 1;
        number(&mut node.children, next);
    }
}

/// The width that Scott's rule gives the ranges of some values, in two digits.
fn scott(values: &[f64]) -> f64 {
    let count = values.len() as f64;
    if count < 2.0 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / count;
    let squares: f64 = values.iter().map(|value| (value - mean).powi(2)).sum();
    let width = 3.5 * (squares / (count - 1.0)).sqrt() / count.cbrt();
    if width <= 0.0 {
        return 0.0;
    }
    let unit = 10.0_f64.powf(width.log10().floor() - 1.0);
    (width / unit).round() * unit
}

/// A number without the noise of its computation.
pub(crate) fn plain(value: f64) -> String {
    let text = format!("{value:.9}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// The quartiles of some values, which count neither end, and what lies beyond the whiskers: a
/// value farther from the box than one and a half times its height.
pub(crate) fn summary(values: &[f64]) -> Option<Summary> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let count = sorted.len();
    let quartile = |share: f64| {
        let place = (share * (count as f64 + 1.0)).clamp(1.0, count as f64);
        let before = place.floor() as usize;
        let after = (before + 1).min(count);
        let (low, high) = (sorted[before - 1], sorted[after - 1]);
        low + (high - low) * place.fract()
    };
    if count == 0 {
        return None;
    }
    let quartiles = [0.25, 0.5, 0.75].map(quartile);
    let reach = 1.5 * (quartiles[2] - quartiles[0]);
    let is_near = |value: &&f64| (quartiles[0] - reach..=quartiles[2] + reach).contains(*value);
    let near: Vec<f64> = sorted.iter().filter(is_near).copied().collect();
    let outliers = sorted.iter().filter(|value| !is_near(value)).copied();
    Some(Summary {
        quartiles,
        whiskers: [
            near.first().copied().unwrap_or(quartiles[0]),
            near.last().copied().unwrap_or(quartiles[2]),
        ],
        mean: sorted.iter().sum::<f64>() / count as f64,
        outliers: outliers.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scotts_rule_gives_the_ranges_that_powerpoint_shows() {
        let values = [
            1, 3, 4, 4, 5, 6, 6, 7, 7, 7, 8, 8, 9, 9, 10, 11, 12, 14, 15, 19,
        ];
        assert_eq!(plain(scott(&values.map(f64::from))), "5.6");
        assert_eq!(scott(&[3.0, 3.0]), 0.0);
    }

    #[test]
    fn quartiles_leave_out_both_ends_and_whiskers_what_lies_far_away() {
        let summary = summary(&[12.0, 15.0, 17.0, 18.0, 20.0, 22.0, 24.0, 29.0, 61.0]).unwrap();
        assert_eq!(summary.quartiles, [16.0, 20.0, 26.5]);
        assert_eq!(summary.whiskers, [12.0, 29.0]);
        assert_eq!(summary.outliers, [61.0]);
    }
}
