//! Content that is painted on a sheet of its own before it is turned or displaced.
use super::{PngOptions, RenderError, clipping::Clips};
use crate::layout::{PageOperation, TextPage};
use tiny_skia::Pixmap;

/// How much larger than the largest page a sheet may be.
const MAXIMUM_PAGES: f64 = 4.0;

/// What is painted on: a page, or a sheet that is laid upon it later.
pub(super) struct Canvas {
    pub pixels: Pixmap,
    pub clips: Clips,
    /// Where the page begins, in pixels.
    pub origin: [i32; 2],
}

impl Canvas {
    pub fn new([width, height]: [u32; 2], origin: [i32; 2]) -> Result<Self, RenderError> {
        Ok(Self {
            pixels: Pixmap::new(width, height)
                .ok_or_else(|| RenderError::Invalid("cannot allocate a drawing layer".into()))?,
            clips: Clips::new(width, height)?,
            origin,
        })
    }

    /// The sheet for the rotation or the layer that begins with the operation at the
    /// index.
    pub fn sheet(
        page: &TextPage,
        index: usize,
        page_size: [f64; 2],
        scale: f64,
        options: &PngOptions,
    ) -> Result<Self, RenderError> {
        let Sheet { size, origin } = Sheet::holding(page, index, page_size, scale);
        let pixels = f64::from(size[0]) * f64::from(size[1]);
        if pixels > MAXIMUM_PAGES * options.maximum_page_pixels as f64 {
            return Err(RenderError::Invalid(
                "turned content exceeds the pixel allocation limit".into(),
            ));
        }
        Self::new(size, origin)
    }

    /// How much farther from its corner the page begins than on the canvas below.
    pub fn shift(&self, below: &Self) -> [i32; 2] {
        [0, 1].map(|axis| self.origin[axis] - below.origin[axis])
    }
}

/// The size of a sheet for content that is turned or displaced afterward, in pixels. It
/// is larger than the page where the content passes the edges of the page before.
struct Sheet {
    pub size: [u32; 2],
    /// Where the page begins on the sheet.
    pub origin: [i32; 2],
}

impl Sheet {
    /// The sheet for the rotation or the layer that begins with the operation at the index.
    fn holding(page: &TextPage, start: usize, page_size: [f64; 2], scale: f64) -> Self {
        let mut depth = 0;
        let content = page.operations[start..].iter().take_while(|operation| {
            match operation {
                PageOperation::PushRotation { .. } | PageOperation::PushLayer { .. } => depth += 1,
                PageOperation::PopRotation | PageOperation::PopLayer => depth -= 1,
                _ => {}
            }
            depth > 0
        });
        // Nothing farther than the diagonal of the page is turned onto it.
        let farthest = page_size[0].hypot(page_size[1]);
        let mut beyond = [0.0_f64; 4];
        for edges in content.filter_map(|operation| operation.edges(&page.lines)) {
            let edges = edges.map(|edge| edge * scale);
            for axis in 0..2 {
                beyond[axis] = beyond[axis].max(-edges[axis]);
                beyond[axis + 2] = beyond[axis + 2].max(edges[axis + 2] - page_size[axis]);
            }
        }
        let beyond = beyond.map(|room| match room {
            0.0 => 0,
            room => (room + EDGE_ROOM * scale).min(farthest).ceil() as i32,
        });
        Self {
            size: [0, 1]
                .map(|axis| page_size[axis] as u32 + (beyond[axis] + beyond[axis + 2]) as u32),
            origin: [beyond[0], beyond[1]],
        }
    }
}
/// Room in points for the lines about an object, and for what letters pass.
const EDGE_ROOM: f64 = 24.0;
