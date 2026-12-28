use super::{Error, check_attributes, paragraph_properties::Line, values};
use crate::model::Properties;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ListLayout {
    pub left: i64,
    pub level_indent: i64,
    pub hanging: i64,
    pub spacing_before: Option<i64>,
    pub spacing_after: i64,
    pub line: Option<Line>,
    /// Whether the space that the style gives paragraphs before them is taken back.
    pub drops_spacing_before: bool,
}

impl ListLayout {
    pub fn from_list(attributes: &Properties) -> Result<Self, Error> {
        Self {
            left: 720,
            level_indent: 360,
            hanging: 360,
            spacing_before: None,
            spacing_after: 40,
            line: None,
            drops_spacing_before: false,
        }
        .apply(attributes)
    }

    pub fn for_item(self, attributes: &Properties, level: u8) -> Result<Self, Error> {
        let mut layout = self.apply(attributes)?;
        layout.left = layout.left_at_level(level)?;
        if let Some(indent) = attributes.get("indent")
            && let Some(left) = values::object(indent)?.get("left")
        {
            // An item-level left indent is an absolute position.
            layout.left = values::twips(left)?;
        }
        Ok(layout)
    }

    pub fn left_at_level(self, level: u8) -> Result<i64, Error> {
        let left = self.left + i64::from(level) * self.level_indent;
        if left > i64::from(i32::MAX) {
            return Err(Error::InvalidValue(
                "list indentation exceeds the Word integer range".into(),
            ));
        }
        Ok(left)
    }

    fn apply(mut self, attributes: &Properties) -> Result<Self, Error> {
        if attributes
            .get("tight")
            .map(values::boolean)
            .transpose()?
            .unwrap_or(false)
        {
            self.spacing_after = 0;
        }
        if let Some(indent) = attributes.get("indent") {
            let indent = values::object(indent)?;
            check_attributes(
                indent,
                &["left", "hanging", "level", "right"],
                "list.indent",
            );
            for (name, target) in [
                ("left", &mut self.left),
                ("hanging", &mut self.hanging),
                ("level", &mut self.level_indent),
            ] {
                if let Some(value) = indent.get(name) {
                    *target = values::twips(value)?;
                }
            }
        }
        if let Some(spacing) = attributes.get("spacing") {
            let spacing = values::object(spacing)?;
            check_attributes(spacing, &["after", "before", "line"], "list.spacing");
            if let Some(after) = spacing.get("after") {
                self.spacing_after = values::twips(after)?;
            }
            if let Some(before) = spacing.get("before") {
                self.spacing_before = Some(values::twips(before)?);
            }
            if let Some(line) = spacing.get("line") {
                self.line = Some(Line::from_value(line)?);
            }
        }
        Ok(self)
    }

    /// The spacing of the items.
    pub fn spacing(self) -> String {
        let before = self
            .spacing_before
            .or(self.drops_spacing_before.then_some(0))
            .map(|before| format!(" w:before=\"{before}\""))
            .unwrap_or_default();
        let line = self.line.map(Line::attributes).unwrap_or_default();
        format!(
            "<w:spacing{before} w:after=\"{}\"{line}/>",
            self.spacing_after
        )
    }

    pub fn collect_paragraph_properties(self, children: &mut crate::xml::OrderedChildren) {
        children.push(self.spacing());
        children.push(format!(
            "<w:ind w:left=\"{}\" w:hanging=\"{}\"/>",
            self.left, self.hanging
        ));
    }
}

pub(super) fn nesting_level(attributes: &Properties, fallback: u8) -> Result<u8, Error> {
    let Some(value) = attributes.get("level") else {
        // Word knows nine levels, and what lies deeper stands in the ninth.
        if fallback > 8 {
            super::diagnostics::ignore("list", "level", "Word has nine levels of a list");
        }
        return Ok(fallback.min(8));
    };
    let level = values::number(value)?;
    if level.fract() != 0.0 || !(1.0..=9.0).contains(&level) {
        return Err(Error::InvalidValue(
            "Word list levels must be integers from 1 through 9".into(),
        ));
    }
    Ok(level as u8 - 1)
}
