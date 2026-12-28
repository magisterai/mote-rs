use super::Error;
pub(super) use crate::xml::HEADER;

pub(super) fn escape(text: &str) -> Result<String, Error> {
    crate::xml::escape(text).map_err(|error| Error::InvalidValue(error.to_string()))
}

pub(super) fn word_part(name: &str, content: &str) -> String {
    // The effects of text belong to a later version of the format.
    let later = if content.contains("<w14:") {
        concat!(
            r#" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" mc:Ignorable="w14""#
        )
    } else {
        ""
    };
    format!(
        "{HEADER}<w:{name} xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"{later}>{content}</w:{name}>"
    )
}

pub(super) use crate::xml::WORD_ROOT_ATTRIBUTES as ROOT_ATTRIBUTES;
