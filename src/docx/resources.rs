use super::{Error, package, xml};

/// Relationships accumulated in content order during one package emission.
pub(super) struct Resources {
    relationships: Vec<Relationship>,
    pub notes: super::notes::NoteCollection,
    pub controls: super::controls::Controls,
    pub comments: Vec<crate::model::Element>,
    pub anchors: crate::references::Catalog,
    pub next_bookmark: usize,
    pub caption_sequences: std::collections::BTreeMap<String, u64>,
    pub pending_bookmarks: Vec<crate::shared::Shared<crate::model::Element>>,
    relationship_offset: usize,
    drawing_count: usize,
    pub charts: Vec<crate::charts::parts::ChartParts>,
    pub stories: Vec<super::sections::StoryPart>,
    /// Whether a header or a footer is that of the pages with an even number.
    pub has_even_pages: bool,
    pub warnings: Vec<String>,
    pub active_text: super::run_properties::RunFormatting,
    pub images: crate::media::ImageCatalog,
    /// The width in points that a picture of no stated size takes at most.
    pub picture_width: f64,
    pub media: Vec<(String, crate::media::ImageAsset)>,
}
pub(super) struct Relationship {
    kind: &'static str,
    target: String,
    external: bool,
}
impl Default for Resources {
    fn default() -> Self {
        Self {
            relationships: Vec::new(),
            notes: Default::default(),
            controls: Default::default(),
            comments: Vec::new(),
            anchors: Default::default(),
            next_bookmark: 0,
            caption_sequences: Default::default(),
            pending_bookmarks: Vec::new(),
            relationship_offset: 4,
            drawing_count: 0,
            charts: Vec::new(),
            stories: Vec::new(),
            has_even_pages: false,
            warnings: Vec::new(),
            active_text: Default::default(),
            images: Default::default(),
            picture_width: f64::INFINITY,
            media: Vec::new(),
        }
    }
}
impl Resources {
    pub fn in_main_story(&self) -> bool {
        self.relationship_offset == 4
    }
    pub fn story(&mut self, kind: &'static str, name: &str) -> String {
        self.relationships.push(Relationship {
            kind,
            target: name.into(),
            external: false,
        });
        format!("rId{}", self.relationships.len() + self.relationship_offset)
    }
    pub fn enter_story(&mut self) -> Vec<Relationship> {
        self.relationship_offset = 0;
        std::mem::take(&mut self.relationships)
    }
    pub fn leave_story(&mut self, parent: Vec<Relationship>) -> Result<Option<String>, Error> {
        let result = if self.relationships.is_empty() {
            Ok(None)
        } else {
            self.relationships().map(Some)
        };
        self.relationships = parent;
        self.relationship_offset = 4;
        result
    }
    pub fn next_drawing(&mut self) -> usize {
        self.drawing_count += 1;
        self.drawing_count
    }
    pub fn image(&mut self, asset: crate::media::ImageAsset) -> (String, String, usize) {
        let identifier = self.media.len() + 1;
        let name = format!("media/image{identifier}{}", asset.extension);
        self.media.push((name.clone(), asset));
        self.relationships.push(Relationship {
            kind: "image",
            target: name.clone(),
            external: false,
        });
        (
            format!("rId{}", self.relationships.len() + self.relationship_offset),
            name,
            self.next_drawing(),
        )
    }
    pub fn hyperlink(&mut self, target: &str) -> String {
        self.relationships.push(Relationship {
            kind: "hyperlink",
            target: target.into(),
            external: true,
        });
        format!("rId{}", self.relationships.len() + self.relationship_offset)
    }
    pub fn relationships(&self) -> Result<String, Error> {
        let mut output = if self.relationship_offset == 4 {
            package::DOCUMENT_RELATIONSHIPS.replace("</Relationships>", "")
        } else {
            format!(
                r#"{}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
                xml::HEADER
            )
        };
        for (index, relationship) in self.relationships.iter().enumerate() {
            let mode = if relationship.external {
                " TargetMode=\"External\""
            } else {
                ""
            };
            let base = if relationship.kind.starts_with("http") {
                ""
            } else {
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/"
            };
            output.push_str(&format!(
                r#"<Relationship Id="rId{}" Type="{base}{}" Target="{}"{mode}/>"#,
                index + 1 + self.relationship_offset,
                relationship.kind,
                xml::escape(&relationship.target)?
            ));
        }
        output.push_str("</Relationships>");
        Ok(output)
    }
}
