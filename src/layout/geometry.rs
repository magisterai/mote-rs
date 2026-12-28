use super::{LayoutError, style_values};
use crate::model::{Document, Properties};

/// Word sets columns that state no gap half an inch apart.
const DEFAULT_COLUMN_GAP: f64 = 36.0;

/// Physical page and equal-column geometry, expressed in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageGeometry {
    pub width: f64,
    pub height: f64,
    pub margin_top: f64,
    pub margin_right: f64,
    pub margin_bottom: f64,
    pub margin_left: f64,
    pub header_space: f64,
    pub footer_space: f64,
    pub column_count: usize,
    pub column_gap: f64,
    pub column_separator: bool,
    /// What other pages of a section leave to their headers and footers.
    pub page_margins: PageMargins,
}
/// The upper and the lower margin of the pages whose headers and footers are not those
/// of every other page.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PageMargins {
    pub first: Option<[f64; 2]>,
    pub even: Option<[f64; 2]>,
    /// The page of the document on which the section begins.
    pub first_page: usize,
    /// What a page adds to its place in the document for its number.
    pub numbering_offset: i64,
}
impl Default for PageGeometry {
    fn default() -> Self {
        Self {
            width: 612.0,
            height: 792.0,
            margin_top: 72.0,
            margin_right: 72.0,
            margin_bottom: 72.0,
            margin_left: 72.0,
            header_space: 36.0,
            footer_space: 36.0,
            column_count: 1,
            column_gap: DEFAULT_COLUMN_GAP,
            column_separator: false,
            page_margins: PageMargins::default(),
        }
    }
}
impl PageGeometry {
    pub fn from_document(document: &Document) -> Result<Self, LayoutError> {
        let (width, height) = match style_values::text(&document.page, "size")
            .to_lowercase()
            .as_str()
        {
            "legal" | "us_legal" => (612.0, 1008.0),
            "tabloid" | "ledger" => (792.0, 1224.0),
            "a3" => (841.9, 1190.55),
            "a4" => (595.3, 841.9),
            "a5" => (419.55, 595.3),
            "16:9" | "wide" | "widescreen" => (960.0, 540.0),
            "4:3" | "standard" => (720.0, 540.0),
            _ => (612.0, 792.0),
        };
        for name in ["width", "height"] {
            if let Some(value) = document.page.get(name)
                && style_values::points(value).is_none()
            {
                return Err(LayoutError::InvalidGeometry(
                    "the size of a page must be a length that a page can have",
                ));
            }
        }
        let mut geometry = Self {
            width: distance(&document.page, "width", width),
            height: distance(&document.page, "height", height),
            ..Default::default()
        };
        if style_values::text(&document.page, "orientation") == "landscape"
            && geometry.height > geometry.width
        {
            std::mem::swap(&mut geometry.width, &mut geometry.height);
        }
        geometry.header_space = distance(&document.margin, "header", 36.0);
        geometry.footer_space = distance(&document.margin, "footer", 36.0);
        geometry.margin_top = distance(&document.margin, "top", 72.0);
        geometry.margin_bottom = distance(&document.margin, "bottom", 72.0);
        geometry.margin_left = distance(&document.margin, "left", 72.0);
        geometry.margin_right = distance(&document.margin, "right", 72.0);
        geometry.column_count = document.columns.count.unwrap_or(1).max(1) as usize;
        geometry.column_gap = distance(&document.columns.properties, "gap", DEFAULT_COLUMN_GAP);
        geometry.column_separator =
            style_values::boolean(&document.columns.properties, "separator");
        geometry.validate()?;
        Ok(geometry)
    }
    pub fn from_section(section: &crate::model::Section) -> Result<Self, LayoutError> {
        let mut document = Document {
            page: section.page.clone(),
            margin: section.margin.clone(),
            columns: section.columns.clone(),
            ..Default::default()
        };
        let mut first = [72.0; 2];
        let mut even = [72.0; 2];
        for (index, (side, kind, story)) in [
            ("top", "header", &section.header),
            ("bottom", "footer", &section.footer),
        ]
        .into_iter()
        .enumerate()
        {
            if !document.margin.contains_key(kind)
                && let Some(distance) = story.properties.get("distance")
            {
                document.margin.insert(kind.into(), distance.clone());
            }
            let stated = distance(&document.margin, side, 72.0);
            let space = distance(&document.margin, kind, 36.0);
            // A page without a header has its text at the margin, however far from the
            // edge a header would stand.
            let reserving = |story: &crate::model::HeaderFooter| {
                let height = distance(&story.properties, "height", 0.0);
                if height > 0.0 {
                    stated.max(space + height)
                } else {
                    stated
                }
            };
            first[index] = reserving(story.first.as_deref().unwrap_or(story));
            even[index] = reserving(story.even.as_deref().unwrap_or(story));
            let margin = reserving(story);
            document.margin.insert(
                side.into(),
                crate::model::Value::Length {
                    value: margin,
                    unit: crate::model::Unit::Point,
                },
            );
        }
        let has = |pages: fn(&crate::model::HeaderFooter) -> bool| section.stories().any(pages);
        Ok(Self {
            page_margins: PageMargins {
                first: has(|story| story.first.is_some()).then_some(first),
                even: has(|story| story.even.is_some()).then_some(even),
                ..Default::default()
            },
            ..Self::from_document(&document)?
        })
    }
    /// The geometry of a page of the document, which its header and its footer decide.
    pub fn on_page(mut self, page: usize) -> Self {
        let margins = self.page_margins;
        let first = margins.first.filter(|_| margins.is_first(page));
        let even = margins
            .even
            .filter(|_| margins.number(page).is_multiple_of(2));
        if let Some([top, bottom]) = first.or(even) {
            (self.margin_top, self.margin_bottom) = (top, bottom);
        }
        self
    }
    pub fn content_width(&self) -> f64 {
        self.width - self.margin_left - self.margin_right
    }
    pub fn content_bottom(&self) -> f64 {
        self.height - self.margin_bottom
    }
    pub fn column_width(&self) -> f64 {
        let width = (self.content_width()
            - (self.column_count.saturating_sub(1)) as f64 * self.column_gap)
            / self.column_count.max(1) as f64;
        if width < 1.0 {
            self.content_width()
        } else {
            width
        }
    }
    pub fn column_left(&self, index: usize) -> f64 {
        self.margin_left + index as f64 * (self.column_width() + self.column_gap)
    }
    pub fn validate(&self) -> Result<(), LayoutError> {
        if [
            self.width,
            self.height,
            self.margin_top,
            self.margin_right,
            self.margin_bottom,
            self.margin_left,
            self.header_space,
            self.footer_space,
            self.column_gap,
        ]
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
            || self.column_count == 0
            || self.content_width() <= 0.0
            || self.content_bottom() <= self.margin_top
        {
            return Err(LayoutError::InvalidGeometry(
                "page geometry must have finite positive content dimensions",
            ));
        }
        Ok(())
    }
}
impl PageMargins {
    pub fn is_first(&self, page: usize) -> bool {
        page == self.first_page
    }
    pub fn number(&self, page: usize) -> usize {
        (page as i64 + self.numbering_offset).max(1) as usize
    }
}
fn distance(properties: &Properties, name: &str, fallback: f64) -> f64 {
    properties
        .get(name)
        .and_then(style_values::points)
        .unwrap_or(fallback)
}
