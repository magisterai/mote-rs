//! Charts of which a series is drawn as a line, or measured by an axis of its own.
use super::{Chart, Error};
use crate::{
    model::{Properties, Value},
    properties::{object, text},
};

/// The kinds whose series may state these: those with upright value axes and categories.
pub(super) fn may_mix(kind: &str) -> bool {
    kind.contains("column") || kind.contains("area") || kind.contains("line")
}

/// Whether two value axes measure the series of a chart.
pub(super) fn has_two_axes(attributes: &Properties) -> bool {
    let kind = text(attributes, "kind");
    let Some(Value::Array(series)) = object(attributes, "data").and_then(|data| data.get("series"))
    else {
        return false;
    };
    let is_secondary = |series: &Value| match series {
        Value::Object(fields) => text(fields, "axis") == "secondary",
        _ => false,
    };
    (kind.is_empty() || may_mix(&kind))
        && series.iter().any(is_secondary)
        && !series.iter().all(is_secondary)
}

/// The kinds and the axes that series state without effect.
pub(crate) fn warnings(attributes: &Properties, path: &str) -> Vec<String> {
    let kind = text(attributes, "kind");
    let kind = if kind.is_empty() { "column" } else { &kind };
    let Some(Value::Array(series)) = object(attributes, "data").and_then(|data| data.get("series"))
    else {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    for (index, series) in series.iter().enumerate() {
        let Value::Object(fields) = series else {
            continue;
        };
        for (name, known) in [("kind", "line"), ("axis", "secondary")] {
            let stated = text(fields, name);
            if stated.is_empty() {
                continue;
            }
            let path = format!("{path}.data.series entry {} {name}", index + 1);
            let is_joined = kind == "scatter" && name == "kind";
            if !may_mix(kind) && !is_joined {
                warnings.push(format!("{path} has no effect on {kind} charts"));
            } else if stated != known {
                warnings.push(format!("{path} has no effect unless it is {known:?}"));
            }
        }
    }
    warnings
}

impl Chart {
    pub fn is_mixed(&self) -> bool {
        !self.is_scatter()
            && self
                .series
                .iter()
                .any(|series| series.is_line || series.is_secondary)
    }

    /// Leaves out what the kind of the chart does not know. A chart measures by its
    /// first axis where no series does.
    pub(super) fn settle_mixture(&mut self) -> Result<(), Error> {
        let mixes = may_mix(&self.kind);
        let all_secondary = self.series.iter().all(|series| series.is_secondary);
        let (is_line, is_scatter) = (self.is_line(), self.is_scatter());
        for series in &mut self.series {
            series.is_line &= mixes && !is_line || is_scatter;
            series.is_secondary &= mixes && !all_secondary;
        }
        let measured = |series: &super::Series| series.is_line && !series.is_secondary;
        if self.kind.contains("percent_stacked")
            && self.series.iter().any(measured)
            && !self.series.iter().all(measured)
        {
            return Err(Error::InvalidValue(format!(
                "a line in a {} chart requires axis = \"secondary\", since the first axis measures shares",
                self.kind
            )));
        }
        Ok(())
    }

    fn part(&self, belongs: impl Fn(&super::Series) -> bool) -> Self {
        let mut part = self.clone();
        part.colors = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, series)| belongs(series))
            .map(|(index, _)| self.color(index).to_owned())
            .collect();
        part.series.retain(belongs);
        part
    }

    /// The series that one of the two value axes measures. The arguments for the
    /// value axis state the first of them.
    pub fn of_axis(&self, secondary: bool) -> Self {
        let mut part = self.part(|series| series.is_secondary == secondary);
        for series in &mut part.series {
            series.is_secondary = false;
        }
        if secondary {
            part.value_range = self.secondary_range;
        }
        if !self.is_scatter() && part.series.iter().all(|series| series.is_line) {
            part.into_lines()
        } else {
            part
        }
    }

    /// The series of a chart with one axis, those of its own kind before the lines.
    pub fn kinds(&self) -> Vec<Self> {
        let own = self.part(|series| !series.is_line);
        let lines = self.part(|series| series.is_line).into_lines();
        [own, lines]
            .into_iter()
            .filter(|part| !part.series.is_empty())
            .collect()
    }

    fn into_lines(mut self) -> Self {
        self.kind = "line".into();
        for series in &mut self.series {
            series.is_line = false;
        }
        self
    }
}
