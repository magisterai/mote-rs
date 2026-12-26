//! The sizes and the places that a font asks for its superscripts and subscripts.
use ttf_parser::Face;

/// The figures of a font for the scripts of its text, as parts of the size of the
/// text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontScripts {
    pub size: f64,
    /// The distance of a superscript above the baseline.
    pub rise: f64,
    /// The distance of a subscript below the baseline.
    pub depth: f64,
    /// The reach of the letters above the baseline and below it, and the gap that
    /// the font keeps between two lines.
    pub ascent: f64,
    pub descent: f64,
    pub gap: f64,
}

/// The figures of the fonts of Office in units of 2048 to the em, in the order of
/// the fields above. A font that takes the place of one of them has others. Word
/// draws Times and Courier in Times New Roman and Courier New.
const OFFICE: [(&str, [u16; 6]); 11] = [
    ("aptos", [1229, 717, 154, 1923, 577, 0]),
    ("arial", [1331, 977, 283, 1854, 434, 67]),
    ("calibri", [1331, 976, 286, 1950, 550, 0]),
    ("cambria", [1331, 503, 156, 1946, 455, 0]),
    ("courier", [1331, 865, 285, 1705, 615, 0]),
    ("courier new", [1331, 865, 285, 1705, 615, 0]),
    ("georgia", [1331, 542, 155, 1878, 449, 0]),
    ("helvetica", [1331, 976, 286, 1577, 471, 0]),
    ("times", [1331, 928, 293, 1825, 443, 87]),
    ("times new roman", [1331, 928, 293, 1825, 443, 87]),
    ("verdana", [1331, 928, 293, 2059, 430, 0]),
];

/// The figures of a font that states none.
const USUAL: [u16; 3] = [1331, 717, 286];

impl FontScripts {
    /// Returns the figures of a font of Office.
    pub(super) fn of_office(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        let (_, figures) = OFFICE.iter().find(|(family, _)| *family == name)?;
        Some(Self::new(figures.map(f64::from), 2048.0))
    }
    /// Returns the figures of a face, or those of most fonts where it states none.
    pub(super) fn of_face(face: &Face<'_>) -> Self {
        let em = f64::from(face.units_per_em());
        let usual = USUAL.map(|units| f64::from(units) / 2048.0 * em);
        let stated = |metrics: Option<ttf_parser::ScriptMetrics>, usual: [f64; 2]| {
            metrics
                .filter(|metrics| metrics.y_size > 0)
                .map_or(usual, |metrics| {
                    [f64::from(metrics.y_size), f64::from(metrics.y_offset)]
                })
        };
        let [size, rise] = stated(face.superscript_metrics(), [usual[0], usual[1]]);
        let [_, depth] = stated(face.subscript_metrics(), [usual[0], usual[2]]);
        let header = face.tables().hhea;
        Self::new(
            [
                size,
                rise,
                depth,
                header.ascender.into(),
                -f64::from(header.descender),
                header.line_gap.into(),
            ],
            em,
        )
    }
    fn new(figures: [f64; 6], em: f64) -> Self {
        let [size, rise, depth, ascent, descent, gap] = figures.map(|figure| figure / em);
        Self {
            size,
            rise,
            depth,
            ascent,
            descent,
            gap,
        }
    }
}
