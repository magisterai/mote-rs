//! The places of the lines that a font asks for below and through its text.
use super::FontVariant;

/// A horizontal line of a font, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontRule {
    /// The distance of the upper edge below the baseline, negative above it.
    pub top: f64,
    pub thickness: f64,
}

/// The underline of a font, and the line that strikes its text out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontRules {
    pub underline: FontRule,
    pub strike: FontRule,
}

/// The depth and the thickness of an underline, and the height and the thickness
/// of a strike, in units of an em.
type Units = [u16; 4];

/// The figures of the regular and of the bold face of the fonts of Office, in
/// units of 2048 to the em. A font that takes the place of one of them has
/// others, whereas Word and PowerPoint draw the lines of the font that is named.
const OFFICE: [(&str, [Units; 2]); 11] = [
    ("aptos", [[100, 50, 731, 102], [100, 50, 731, 102]]),
    ("arial", [[217, 150, 530, 102], [217, 215, 530, 102]]),
    ("calibri", [[232, 134, 512, 134], [232, 134, 512, 186]]),
    ("cambria", [[125, 116, 510, 102], [105, 156, 510, 102]]),
    ("courier new", [[477, 84, 530, 102], [477, 205, 530, 102]]),
    ("georgia", [[181, 101, 594, 101], [180, 122, 618, 122]]),
    ("helvetica", [[155, 101, 512, 102], [155, 101, 512, 102]]),
    ("times", [[155, 101, 530, 80], [136, 139, 530, 80]]),
    (
        "times new roman",
        [[223, 100, 530, 102], [223, 195, 530, 102]],
    ),
    ("verdana", [[180, 120, 679, 120], [139, 211, 773, 211]]),
    ("courier", [[365, 118, 530, 102], [295, 188, 530, 102]]),
];

impl FontRules {
    /// Returns the lines of a font of Office at a size in points.
    pub(super) fn of_office(name: &str, variant: FontVariant, size_points: f64) -> Option<Self> {
        let name = name.trim().to_lowercase();
        let (_, faces) = OFFICE.iter().find(|(family, _)| *family == name)?;
        let bold = matches!(variant, FontVariant::Bold | FontVariant::BoldItalic);
        Some(Self::new(
            faces[usize::from(bold)].map(f64::from),
            size_points / 2048.0,
        ))
    }
    /// Returns the lines of a face, or those of most fonts where it states none.
    pub(super) fn of_face(face: &ttf_parser::Face<'_>, size_points: f64) -> Self {
        let em = f64::from(face.units_per_em());
        let stated = |line: Option<ttf_parser::LineMetrics>, usual: [f64; 2]| {
            line.filter(|line| line.thickness > 0)
                .map_or(usual.map(|share| share * em), |line| {
                    [f64::from(line.position), f64::from(line.thickness)]
                })
        };
        let [underline, thickness] = stated(face.underline_metrics(), [-0.1, 0.05]);
        let [strike, strike_thickness] = stated(face.strikeout_metrics(), [0.259, 0.05]);
        Self::new(
            [-underline, thickness, strike, strike_thickness],
            size_points / em,
        )
    }
    fn new([depth, thickness, height, strike_thickness]: [f64; 4], scale: f64) -> Self {
        Self {
            underline: FontRule {
                top: depth * scale,
                thickness: thickness * scale,
            },
            strike: FontRule {
                top: -height * scale,
                thickness: strike_thickness * scale,
            },
        }
    }
    /// Returns the lines of the same font at a multiple of its size.
    pub(crate) fn scaled(self, factor: f64) -> Self {
        let scaled = |rule: FontRule| FontRule {
            top: rule.top * factor,
            thickness: rule.thickness * factor,
        };
        Self {
            underline: scaled(self.underline),
            strike: scaled(self.strike),
        }
    }
}
