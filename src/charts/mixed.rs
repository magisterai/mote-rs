//! Charts of which a series is drawn as a line, or measured by an axis of its own.
use super::{Chart, Error, Form};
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

/// Whether some series of a chart is a line.
pub(super) fn has_lines(attributes: &Properties) -> bool {
    let data = object(attributes, "data");
    let Some(Value::Array(series)) = data.and_then(|data| data.get("series")) else {
        return false;
    };
    let is_line = |series: &Value| match series {
        Value::Object(fields) => text(fields, "kind") == "line",
        _ => false,
    };
    series.iter().any(is_line)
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
        for (name, known) in [
            ("kind", &["line", "column", "area"][..]),
            ("axis", &["secondary"][..]),
        ] {
            let stated = text(fields, name);
            if stated.is_empty() {
                continue;
            }
            let path = format!("{path}.data.series entry {} {name}", index + 1);
            let is_joined = kind == "scatter" && stated == "line";
            if !may_mix(kind) && !is_joined {
                warnings.push(format!("{path} has no effect on {kind} charts"));
            } else if !known.contains(&stated.as_str()) {
                let known = known.join(", ");
                warnings.push(format!("{path} has no effect unless it is one of {known}"));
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
                .any(|series| series.form.is_some() || series.is_secondary)
    }

    /// Leaves out what the kind of the chart does not know. A chart measures by its
    /// first axis where no series does.
    pub(super) fn settle_mixture(&mut self) -> Result<(), Error> {
        let mixes = may_mix(&self.kind);
        let all_secondary = self.series.iter().all(|series| series.is_secondary);
        let own = self.form();
        let is_scatter = self.kind == "scatter";
        for series in &mut self.series {
            series.form = series
                .form
                .filter(|form| mixes && Some(*form) != own || is_scatter && *form == Form::Line);
            series.is_secondary &= mixes && !all_secondary;
        }
        let measured = |series: &super::Series| series.form.is_some() && !series.is_secondary;
        if self.kind.contains("percent_stacked")
            && self.series.iter().any(measured)
            && !self.series.iter().all(measured)
        {
            return Err(Error::InvalidValue(format!(
                "a series of another kind in a {} chart requires axis = \"secondary\", since the first axis measures shares",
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
        // A second axis may measure series of one form alone.
        let form = part.series.first().and_then(|series| series.form);
        match form {
            Some(form)
                if !self.is_scatter()
                    && part.series.iter().all(|series| series.form == Some(form)) =>
            {
                part.into_form(form)
            }
            _ => part,
        }
    }

    /// The form that the kind of the chart gives its series, if others can stand beside it.
    fn form(&self) -> Option<Form> {
        let forms = Form::ALL.iter();
        let mut forms = forms.filter(|(_, name)| self.kind.ends_with(name));
        forms.next().map(|(form, _)| *form)
    }

    /// The series of a chart with one axis by their forms, in the order in which Office draws
    /// them: areas, columns and lines.
    pub fn kinds(&self) -> Vec<Self> {
        let own = self.form();
        let mut parts = Vec::new();
        for (form, _) in Form::ALL {
            if own == Some(form) {
                parts.push(self.part(|series| series.form.is_none()));
            } else {
                let others = self.part(|series| series.form == Some(form));
                parts.push(others.into_form(form));
            }
        }
        if own.is_none() {
            parts.push(self.part(|series| series.form.is_none()));
        }
        parts.retain(|part| !part.series.is_empty());
        parts
    }

    fn into_form(mut self, form: Form) -> Self {
        let names = Form::ALL.iter();
        let mut names = names.filter(|(known, _)| *known == form);
        self.kind = names.next().map_or("line", |(_, name)| name).into();
        for series in &mut self.series {
            series.form = None;
        }
        self
    }
}
