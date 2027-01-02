//! What the parts of a page are to a reader who hears the page and does not see it.
//!
//! A part encloses the operations that paint it. What no part encloses, such as a background,
//! a border or a rule, is decoration and is passed over.
use super::{PageOperation, PaintedPath, TextPage};
use crate::{
    model::{Element, ElementKind, Properties},
    properties::{first_text, number},
};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    /// What is painted again or beside the text: a header, a footer, or the repeated rows
    /// of a table.
    Decoration,
    Paragraph,
    Heading(u8),
    Quotation,
    Code,
    Caption,
    List {
        is_ordered: bool,
    },
    ListItem,
    Label,
    ItemBody,
    Table,
    Row,
    Cell {
        is_header: bool,
        column: usize,
        /// The number of columns and of rows that the cell takes.
        spans: [usize; 2],
    },
    Figure,
    Note,
}

/// A part of a document. One that pages divide is the same part on each of them, which its
/// address tells, and not its content.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub role: Role,
    /// What a figure shows, or nothing if that is not stated.
    pub description: String,
}

impl Part {
    pub(crate) fn of(role: Role) -> Arc<Self> {
        Self::described(role, String::new())
    }
    pub(crate) fn described(role: Role, description: String) -> Arc<Self> {
        Arc::new(Self { role, description })
    }
}

/// What a source says of a picture or a drawing in words.
pub(crate) fn description(attributes: &Properties) -> String {
    first_text(attributes, &["description", "alt", "title"]).unwrap_or_default()
}

/// Paints the area and the outline of a shape. They are decoration about its text, and a figure
/// where it has none and its source says what it shows.
pub(super) fn paint_shape(element: &Element, page: &mut TextPage, paths: Vec<PaintedPath>) {
    let paths = paths.into_iter().map(PageOperation::Path);
    let named = ["description", "alt", "title", "name"];
    let stated = first_text(&element.attributes, &named).filter(|_| element.children.is_empty());
    match stated {
        Some(words) => page.within(&[Part::described(Role::Figure, words)], |page| {
            page.operations.extend(paths);
        }),
        None => page.operations.extend(paths),
    }
}

/// What a paragraph is, and its place in the lists about it.
#[derive(Debug, Clone)]
pub(crate) struct Meaning {
    pub role: Role,
    pub item: Option<ItemPlace>,
}
impl Default for Meaning {
    fn default() -> Self {
        Self {
            role: Role::Paragraph,
            item: None,
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct ItemPlace {
    /// The number of the lists about that of the item.
    pub depth: usize,
    pub is_ordered: bool,
    pub begins_list: bool,
    /// A further paragraph of an item does not begin it.
    pub begins_item: bool,
}
impl Meaning {
    pub fn of(element: &Element) -> Self {
        let role = match element.kind {
            ElementKind::Heading => {
                let level = number(&element.attributes, "level").unwrap_or(1.0);
                Role::Heading(level.clamp(1.0, 6.0) as u8)
            }
            ElementKind::Blockquote => Role::Quotation,
            ElementKind::Raw => Role::Code,
            ElementKind::Caption => Role::Caption,
            _ => Role::Paragraph,
        };
        Self { role, item: None }
    }
    pub fn item(place: ItemPlace) -> Self {
        Self {
            item: Some(place),
            ..Self::default()
        }
    }
}

/// The list, the item and the body of the item.
type OpenItem = [Arc<Part>; 3];

/// The parts about the paragraph that is painted.
#[derive(Default)]
pub(crate) struct Outline {
    items: Vec<OpenItem>,
    paragraph: Option<Arc<Part>>,
}
impl Outline {
    pub fn begin(&mut self, meaning: &Meaning) {
        self.paragraph = Some(Part::of(meaning.role.clone()));
        let Some(place) = meaning.item else {
            self.items.clear();
            return;
        };
        let open = || {
            [
                Part::of(Role::List {
                    is_ordered: place.is_ordered,
                }),
                Part::of(Role::ListItem),
                Part::of(Role::ItemBody),
            ]
        };
        // Markdown gives each nested item a list of its own, which a reader takes for one.
        let goes_on = self.items.get(place.depth).is_some_and(|[list, ..]| {
            place.depth > 0
                && list.role
                    == Role::List {
                        is_ordered: place.is_ordered,
                    }
        });
        let begins_list = place.begins_list && !goes_on;
        self.items.truncate(if begins_list {
            place.depth
        } else {
            place.depth + 1
        });
        while self.items.len() <= place.depth {
            self.items.push(open());
        }
        if place.begins_item && !begins_list {
            let [_, item, body] = open();
            let innermost = self.items.last_mut().expect("the list of the item");
            innermost[1] = item;
            innermost[2] = body;
        }
    }
    pub fn is_begun(&self) -> bool {
        self.paragraph.is_some()
    }
    pub fn paragraph(&self) -> Vec<Arc<Part>> {
        let about = self.items.iter().flatten();
        about.chain(&self.paragraph).cloned().collect()
    }
    /// The parts about the bullet or the number of the item.
    pub fn label(&self) -> Vec<Arc<Part>> {
        let mut parts: Vec<_> = self.items.iter().flatten().cloned().collect();
        // The label stands beside the body of its item.
        parts.pop();
        parts.push(Part::of(Role::Label));
        parts
    }
}

/// The parts of a table, which its cells share on all pages that it takes.
pub(crate) struct TableParts {
    table: Arc<Part>,
    rows: Vec<Arc<Part>>,
    cells: Vec<Vec<Arc<Part>>>,
}
impl TableParts {
    /// The cells of each row are told by their roles.
    pub fn new(cells: impl IntoIterator<Item = Vec<Role>>) -> Self {
        let cells: Vec<Vec<_>> = cells
            .into_iter()
            .map(|row| row.into_iter().map(Part::of).collect())
            .collect();
        Self {
            table: Part::of(Role::Table),
            rows: cells.iter().map(|_| Part::of(Role::Row)).collect(),
            cells,
        }
    }
    /// The parts about a cell, by its place among those of its row.
    pub fn cell(&self, row: usize, index: usize) -> [Arc<Part>; 3] {
        let cell = &self.cells[row][index];
        [&self.table, &self.rows[row], cell].map(Arc::clone)
    }
}

impl TextPage {
    /// Paints within the parts, of which each holds the next.
    pub(crate) fn within<Output>(
        &mut self,
        parts: &[Arc<Part>],
        paint: impl FnOnce(&mut Self) -> Output,
    ) -> Output {
        let begun = parts.iter().cloned().map(PageOperation::BeginPart);
        self.operations.extend(begun);
        let output = paint(self);
        let ended = parts.iter().map(|_| PageOperation::EndPart);
        self.operations.extend(ended);
        output
    }

    /// The same content with parts of its own, since it is painted once more elsewhere.
    pub(crate) fn with_own_parts(mut self) -> Self {
        for operation in &mut self.operations {
            if let PageOperation::BeginPart(part) = operation {
                *part = Arc::new(Part::clone(part));
            }
        }
        self
    }
}
