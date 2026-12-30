//! Treemaps and sunbursts, which divide a whole among a tree of categories. PowerPoint sets the
//! greater parts before the lesser ones in both.
use super::{Chart, ChartPlanner, LayoutError, geometry::Rectangle, modern::Arrangement};
use crate::charts::modern::Node;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The space between the plot and the edge of the chart, and beneath its title.
const MARGIN: f64 = 5.8;
const TITLE_SPACE: f64 = 3.9;
/// The space between the edge of a tile and its label.
const LABEL_INSET: f64 = 3.6;
/// The space that a label leaves of the width of its ring.
const LABEL_SPACE: f64 = 2.0;
/// The least width of a label in units of its size, so that no line holds a single letter alone.
const LEAST_LABEL: f64 = 1.0;
/// The part of the height of a label that the inner arc of its sector must have.
const LEAST_ARC: f64 = 0.9;
/// The width of the lines between tiles and between sectors.
const LINE: f64 = 0.75;

fn sorted(nodes: &[Node]) -> Vec<&Node> {
    let mut nodes: Vec<&Node> = nodes.iter().filter(|node| node.value > 0.0).collect();
    nodes.sort_by(|first, second| second.value.total_cmp(&first.value));
    nodes
}

/// The width of a tile for each point of its height to which PowerPoint comes as near as it can. It
/// was derived from the division of eleven trees.
const PROPORTION: f64 = 0.8;

/// Divides a rectangle among values in descending order, in rows along its shorter side as long
/// as their tiles come nearer to that proportion.
fn tiles(values: &[f64], bounds: Rectangle) -> Vec<Rectangle> {
    let mut room = bounds;
    let mut output = Vec::new();
    let mut rest = values;
    while !rest.is_empty() {
        let whole: f64 = rest.iter().sum();
        let side = room.width.min(room.height);
        let area = room.width * room.height / whole;
        let is_wide = room.width >= room.height;
        let worst = |count: usize| {
            let depth = rest[..count].iter().sum::<f64>() * area / side;
            let distance = |value: &f64| {
                let length = value * area / depth;
                let proportion = if is_wide {
                    depth / length
                } else {
                    length / depth
                };
                (proportion / PROPORTION).max(PROPORTION / proportion)
            };
            rest[..count].iter().map(distance).fold(0.0, f64::max)
        };
        let mut count = 1;
        while count < rest.len() && worst(count + 1) <= worst(count) {
            count += 1;
        }
        let sum: f64 = rest[..count].iter().sum();
        let depth = sum * area / side;
        let mut along = 0.0;
        for value in &rest[..count] {
            let length = side * value / sum;
            output.push(if is_wide {
                Rectangle::new(room.left, room.top + along, depth, length)
            } else {
                Rectangle::new(room.left + along, room.top, length, depth)
            });
            along += length;
        }
        if is_wide {
            room.left += depth;
            room.width = (room.width - depth).max(0.0);
        } else {
            room.top += depth;
            room.height = (room.height - depth).max(0.0);
        }
        rest = &rest[count..];
    }
    output
}

/// The label of a leaf, which alone states a value.
fn words(chart: &Chart, node: &Node) -> String {
    let labels = &chart.data_labels;
    let mut words = Vec::new();
    if labels.series
        && let Some(series) = chart.series.first()
    {
        words.push(series.name.clone());
    }
    if labels.category {
        words.push(node.name.clone());
    }
    if labels.value && node.children.is_empty() {
        words.push(crate::charts::modern::plain(node.value));
    }
    words.join(", ")
}

impl ChartPlanner<'_, '_> {
    fn tree_plot(&mut self, chart: &Chart, arrangement: &Arrangement) -> Rectangle {
        let mut plot = arrangement.plot;
        let top = if chart.title.trim().is_empty() {
            MARGIN
        } else {
            TITLE_SPACE
        };
        plot.left += MARGIN;
        plot.width = (plot.width - 2.0 * MARGIN).max(1.0);
        plot.top += top;
        plot.height = (plot.height - top - MARGIN).max(1.0);
        if let Some(area) = &chart.plot_area {
            self.area(plot, &area.fill, &area.border);
        }
        plot
    }

    pub(super) fn treemap(
        &mut self,
        chart: &Chart,
        arrangement: &Arrangement,
    ) -> Result<(), LayoutError> {
        let plot = self.tree_plot(chart, arrangement);
        let tree = chart.tree();
        let roots = sorted(&tree);
        let values: Vec<f64> = roots.iter().map(|node| node.value).collect();
        for (root, bounds) in roots.iter().zip(tiles(&values, plot)) {
            let place = tree.iter().position(|node| node.index == root.index);
            let color = chart.color(place.unwrap_or_default()).to_owned();
            self.branch(chart, root, bounds, &color)?;
            // The name of the branch needs a line above that of the leaf at the foot.
            let rows = 2.0 * arrangement.line + 3.0 * LABEL_INSET;
            if !root.children.is_empty() && rows <= bounds.height {
                self.tile_label(chart, root, bounds, true)?;
            }
        }
        Ok(())
    }

    /// Fills a tile, with a line about it in the colour of the page.
    pub(super) fn tile(&mut self, bounds: Rectangle, color: &str) {
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let (right, foot) = (bounds.left + bounds.width, bounds.top + bounds.height);
        let points = vec![
            [bounds.left, bounds.top],
            [right, bounds.top],
            [right, foot],
            [bounds.left, foot],
        ];
        let background = self.background.clone();
        self.path(points, true, Some(color), Some((&background, LINE)));
    }

    /// Draws the leaves of a branch within its tile.
    fn branch(
        &mut self,
        chart: &Chart,
        node: &Node,
        bounds: Rectangle,
        color: &str,
    ) -> Result<(), LayoutError> {
        if node.children.is_empty() {
            self.tile(bounds, color);
            return self.tile_label(chart, node, bounds, false);
        }
        let children = sorted(&node.children);
        let values: Vec<f64> = children.iter().map(|node| node.value).collect();
        for (child, bounds) in children.into_iter().zip(tiles(&values, bounds)) {
            self.branch(chart, child, bounds, color)?;
        }
        Ok(())
    }

    /// Sets the name of a branch at the top of its tile, or that of a leaf at the foot, where
    /// the tile has room for it.
    fn tile_label(
        &mut self,
        chart: &Chart,
        node: &Node,
        bounds: Rectangle,
        is_branch: bool,
    ) -> Result<(), LayoutError> {
        let text = words(chart, node);
        let room = bounds.width - 2.0 * LABEL_INSET;
        let Some(height) = self.wrapped_height(chart, &text, room)? else {
            return Ok(());
        };
        if height + 2.0 * LABEL_INSET > bounds.height {
            return Ok(());
        }
        let top = if is_branch {
            bounds.top + LABEL_INSET
        } else {
            bounds.top + bounds.height - LABEL_INSET - height
        };
        let bounds = Rectangle::new(bounds.left + LABEL_INSET, top, room, height + 0.01);
        self.label_on_fill(bounds, &text, chart.label_size, "left", 0.0)
    }

    /// The height of a label that is broken into lines of a width, where it has room at all.
    fn wrapped_height(
        &mut self,
        chart: &Chart,
        text: &str,
        width: f64,
    ) -> Result<Option<f64>, LayoutError> {
        let size = chart.label_size;
        if !chart.data_labels.enabled || text.is_empty() || width < LEAST_LABEL * size {
            return Ok(None);
        }
        let lines = self.measurement.text_plan(text, size, "left", width)?;
        Ok(Some(super::text::text_height(&lines)))
    }

    pub(super) fn sunburst(
        &mut self,
        chart: &Chart,
        arrangement: &Arrangement,
    ) -> Result<(), LayoutError> {
        let plot = self.tree_plot(chart, arrangement);
        let radius = plot.width.min(plot.height) / 2.0;
        // The hole within the rings is as wide as one of them.
        let ring = Ring {
            center: plot.center(),
            width: radius / (chart.depth() as f64 + 1.0),
        };
        let tree = chart.tree();
        let whole: f64 = tree.iter().map(|node| node.value).sum();
        let mut angle = -FRAC_PI_2;
        for root in sorted(&tree) {
            let place = tree.iter().position(|node| node.index == root.index);
            let color = chart.color(place.unwrap_or_default()).to_owned();
            let end = angle + TAU * root.value / whole;
            self.sector(chart, &ring, root, 1, [angle, end], &color)?;
            angle = end;
        }
        Ok(())
    }

    fn sector(
        &mut self,
        chart: &Chart,
        ring: &Ring,
        node: &Node,
        level: usize,
        [start, end]: [f64; 2],
        color: &str,
    ) -> Result<(), LayoutError> {
        let inner = ring.width * level as f64;
        let background = self.background.clone();
        self.path(
            ring_points(ring.center, inner + ring.width, inner, start, end),
            true,
            Some(color),
            Some((&background, LINE)),
        );
        let mut angle = start;
        for child in sorted(&node.children) {
            let next = angle + (end - start) * child.value / node.value;
            self.sector(chart, ring, child, level + 1, [angle, next], color)?;
            angle = next;
        }
        let text = words(chart, node);
        let middle = (start + end) / 2.0;
        let distance = inner + ring.width / 2.0;
        // The label lies along the radius, so that its lines need the length of the arc.
        let Some(height) = self.wrapped_height(chart, &text, ring.width - LABEL_SPACE)? else {
            return Ok(());
        };
        if end - start < PI && (end - start) * inner < height * LEAST_ARC {
            return Ok(());
        }
        let bounds = Rectangle::new(
            ring.center[0] + middle.cos() * distance - ring.width / 2.0,
            ring.center[1] + middle.sin() * distance - height / 2.0,
            ring.width,
            height + 0.01,
        );
        // A label at the left is turned by half so that it does not stand on its head.
        let turned = if middle.cos() < 0.0 {
            middle + PI
        } else {
            middle
        };
        let degrees = (turned.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
        self.label_on_fill(bounds, &text, chart.label_size, "center", degrees)
    }
}

/// The outline of a sector between two circles.
fn ring_points(center: [f64; 2], outer: f64, inner: f64, start: f64, end: f64) -> Vec<[f64; 2]> {
    let steps = crate::drawings::curves::of_arc(outer, end - start);
    let point = |radius: f64, index: usize| {
        let angle = start + (end - start) * index as f64 / steps as f64;
        [
            center[0] + angle.cos() * radius,
            center[1] + angle.sin() * radius,
        ]
    };
    let there = (0..=steps).map(|index| point(outer, index));
    there
        .chain((0..=steps).rev().map(|index| point(inner, index)))
        .collect()
}

struct Ring {
    center: [f64; 2],
    width: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_come_near_to_squares_as_in_powerpoint() {
        let fruit = tiles(
            &[30.0, 18.0, 12.0, 6.0],
            Rectangle::new(0.0, 0.0, 226.0, 238.0),
        );
        assert_eq!(fruit[0].height, fruit[1].height);
        assert!((fruit[0].height - 173.1).abs() < 0.1);
        assert!((fruit[2].width - 150.7).abs() < 0.1);
        let area: f64 = fruit.iter().map(|tile| tile.width * tile.height).sum();
        assert!((area - 226.0 * 238.0).abs() < 1e-6);
    }
}
