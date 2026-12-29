//! The style that PowerPoint gives a table which states no borders, `Medium Style 2`. Its cells
//! have a tint of the first accent, and its outer rows and columns the accent itself.
use super::{CellFormat, option_enabled};
use crate::{
    formatting::StyleResolver,
    model::{Document, Properties, Unit, Value},
    presentation::Theme,
    properties::object,
    tables::GridCell,
};

const ACCENT: usize = 4;
const TINT: f64 = 0.2;
const BAND_TINT: f64 = 0.4;
const THICK_LINE: f64 = 3.0;

/// The regions of a table that its style treats apart.
#[derive(Default)]
pub(crate) struct Regions {
    pub first_row: bool,
    pub last_row: bool,
    pub first_column: bool,
    pub last_column: bool,
    pub banded_rows: bool,
    pub banded_columns: bool,
}

impl Regions {
    pub fn of(properties: &Properties) -> Self {
        let banding = object(properties, "banding");
        let banded = |names: [&str; 3]| {
            let is_enabled = |banding| names.iter().any(|name| option_enabled(banding, name));
            banding.is_some_and(is_enabled)
        };
        Self {
            first_row: option_enabled(properties, "first_row"),
            last_row: option_enabled(properties, "last_row"),
            first_column: option_enabled(properties, "first_column"),
            last_column: option_enabled(properties, "last_column"),
            banded_rows: option_enabled(properties, "banded_rows")
                || banded(["rows", "odd", "even"]),
            banded_columns: option_enabled(properties, "banded_columns")
                || banded(["columns", "odd_column", "even_column"]),
        }
    }

    /// Whether a cell has the accent itself, with bold letters upon it.
    pub(super) fn is_outer(&self, cell: &GridCell, rows: usize, columns: usize) -> bool {
        self.first_row && cell.origin_row == 0
            || self.last_row && cell.origin_row + cell.row_span >= rows
            || self.first_column && cell.origin_column == 0
            || self.last_column && cell.origin_column + cell.column_span >= columns
    }

    fn is_banded(&self, cell: &GridCell) -> bool {
        let is_odd = |index: usize, first: bool| (index + usize::from(first)).is_multiple_of(2);
        self.banded_rows && is_odd(cell.origin_row, self.first_row)
            || self.banded_columns && is_odd(cell.origin_column, self.first_column)
    }

    /// The format of a cell beneath the one that the document states.
    pub(super) fn format(
        &self,
        document: &Document,
        theme: &Theme,
        cell: &GridCell,
        [rows, columns]: [usize; 2],
    ) -> CellFormat {
        let accent = &theme.colors[ACCENT];
        let mut format = CellFormat::default();
        let fill = if self.is_outer(cell, rows, columns) {
            format.text.insert("bold".into(), Value::Boolean(true));
            // The writer states the color of a declared style on each text.
            let normal = StyleResolver::new(document).resolve_style("Normal");
            if !normal.run.contains_key("color") {
                let color = Value::String(theme.colors[1].clone());
                format.text.insert("color".into(), color);
            }
            accent.clone()
        } else if self.is_banded(cell) {
            tinted(accent, BAND_TINT)
        } else {
            tinted(accent, TINT)
        };
        format.cell.insert("fill".into(), Value::String(fill));
        format
    }

    /// The thick line below the first row and above the last one.
    pub(super) fn border(&self, cell: &GridCell, side: &str, rows: usize) -> Option<Properties> {
        let is_thick = match side {
            "bottom" => self.first_row && cell.origin_row == 0,
            "top" => self.last_row && cell.origin_row + cell.row_span >= rows,
            _ => false,
        };
        let width = Value::Length {
            value: THICK_LINE,
            unit: Unit::Point,
        };
        is_thick.then(|| Properties::from([("width".into(), width)]))
    }
}

/// A share of a color in white, mixed as light is.
fn tinted(color: &str, share: f64) -> String {
    let Ok(value) = u32::from_str_radix(color.trim_start_matches('#'), 16) else {
        return color.into();
    };
    let channel = |shift: u32| {
        let encoded = f64::from((value >> shift) & 255) / 255.0;
        let linear = if encoded <= 0.04045 {
            encoded / 12.92
        } else {
            ((encoded + 0.055) / 1.055).powf(2.4)
        };
        let tinted = linear * share + 1.0 - share;
        let encoded = if tinted <= 0.0031308 {
            tinted * 12.92
        } else {
            1.055 * tinted.powf(1.0 / 2.4) - 0.055
        };
        format!("{:02X}", (encoded * 255.0).round() as u8)
    };
    [16, 8, 0].map(channel).concat()
}
