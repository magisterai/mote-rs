//! The names beneath the bars of the newer charts. PowerPoint sets them level, in two rows by
//! turns, at a slant or upright, whichever first has room.
use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::Rectangle,
    modern::{LABEL_GAP, MARGIN},
    text::LabelKind,
};

#[derive(Clone, Copy, Default, PartialEq)]
enum Direction {
    #[default]
    Level,
    Staggered,
    Slanted,
    Upright,
}

/// The names with the height that they take beneath their gap from the axis.
#[derive(Default)]
pub(super) struct BarNames {
    names: Vec<String>,
    direction: Direction,
    /// The width within which each of them is set.
    room: f64,
    line: f64,
    pub height: f64,
}

/// The space that two level names need between them.
const LEVEL_SPACE: f64 = 2.0;
/// What a name in one of two rows may take beyond the width of its bar with the space about it.
const STAGGERED_SHARE: f64 = 0.23;
const STAGGERED_SPACE: f64 = 8.0;
/// The width of a bar from which names keep to two rows and break into lines, and the width at
/// which the share gives way to the fixed space.
const WRAPPED_SLOT: f64 = 49.0;
const WIDE_SLOT: f64 = 70.0;
/// The lines of text that a slanted name needs in the width of its bar.
const SLANTED_LINES: f64 = 1.8;
/// The sine and the cosine of the slant.
const SLANT: [f64; 2] = [0.5, 0.866_025_403_784_438_6];
/// The parts of the height of the chart that slanted and upright names may take.
const SLANTED_SHARE: f64 = 0.23;
const UPRIGHT_SHARE: f64 = 0.32;

impl BarNames {
    /// Chooses how the names stand in a plot of a width, and moves the left edge of the plot
    /// where the first slanted name would leave the chart.
    pub fn arrange(
        planner: &mut ChartPlanner<'_, '_>,
        names: Vec<String>,
        size: f64,
        whole: Rectangle,
        plot: &mut Rectangle,
    ) -> Result<Self, LayoutError> {
        let line = planner.measurement.line_height(size)?;
        let mut widest: f64 = 0.0;
        let mut first = 0.0;
        for (index, name) in names.iter().enumerate() {
            let width = planner.measurement.text_width(name, size)?;
            widest = widest.max(width);
            if index == 0 {
                first = width;
            }
        }
        let count = names.len().max(1) as f64;
        let slot = plot.width / count;
        let staggered = slot
            + if slot < WIDE_SLOT {
                slot * STAGGERED_SHARE
            } else {
                STAGGERED_SPACE
            };
        let slanted = widest * SLANT[0] + line * SLANT[1];
        let (direction, room, height) = if names.len() < 2 || widest + LEVEL_SPACE <= slot {
            (Direction::Level, slot, line)
        } else if widest <= staggered || slot >= WRAPPED_SLOT {
            (Direction::Staggered, staggered, 2.0 * line)
        } else if slot >= SLANTED_LINES * line && slanted <= whole.height * SLANTED_SHARE {
            let end = whole.left + MARGIN + first * SLANT[1] + line * SLANT[0];
            let left = (end - slot / 2.0).max(plot.left);
            let right = plot.left + plot.width;
            plot.left = left.min(right - 1.0);
            plot.width = right - plot.left;
            (Direction::Slanted, widest, slanted)
        } else {
            let room = widest.min(whole.height * UPRIGHT_SHARE);
            (Direction::Upright, room, room)
        };
        Ok(Self {
            names,
            direction,
            room,
            line,
            height,
        })
    }

    pub fn draw(
        &self,
        planner: &mut ChartPlanner<'_, '_>,
        chart: &Chart,
        plot: Rectangle,
    ) -> Result<(), LayoutError> {
        let (size, line, room) = (chart.label_size, self.line, self.room);
        let top = plot.top + plot.height + LABEL_GAP;
        let count = self.names.len();
        for (index, name) in self.names.iter().enumerate() {
            let across = plot.category_center(count, index);
            // A name may take further lines, for which PowerPoint keeps no room.
            let level = |top: f64| Rectangle::new(across - room / 2.0, top, room, line + 0.01);
            let lines = planner.measurement.text_plan(name, size, "center", room)?;
            let height = super::text::text_height(&lines) + 0.01;
            let (bounds, alignment, degrees) = match self.direction {
                Direction::Level => (level(top), "center", 0.0),
                Direction::Staggered => {
                    let row = if index % 2 == 0 { line } else { 0.0 };
                    let mut bounds = level(top + row);
                    bounds.height = height;
                    (bounds, "center", 0.0)
                }
                Direction::Slanted => {
                    // The upper corner at the end of the name lies beneath the middle of its bar.
                    let end = [across - line * SLANT[0] / 2.0, top + line * SLANT[1] / 2.0];
                    let middle = [
                        end[0] - room * SLANT[1] / 2.0,
                        end[1] + room * SLANT[0] / 2.0,
                    ];
                    let bounds = Rectangle::new(
                        middle[0] - room / 2.0,
                        middle[1] - line / 2.0,
                        room,
                        line + 0.01,
                    );
                    (bounds, "right", -30.0)
                }
                Direction::Upright => {
                    let slot = (plot.width / count.max(1) as f64).max(line) + 0.01;
                    let bounds =
                        Rectangle::new(across - room / 2.0, top + (room - slot) / 2.0, room, slot);
                    (bounds, "right", -90.0)
                }
            };
            planner.turned_axis_label(
                LabelKind::Category,
                bounds,
                name,
                size,
                alignment,
                degrees,
            )?;
        }
        Ok(())
    }
}
