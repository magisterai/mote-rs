//! The logical structure of a PDF, by which assistive software reads its text in order.
//!
//! Each piece of content that belongs to a part of the document is marked, and a tree of the
//! parts refers to the marks. What belongs to none is marked as an artifact, which is not read.
use super::Objects;
use crate::layout::{Part, Role};
use pdf_writer::{
    Content, Finish, Name, Pdf, Ref, Str, TextStr,
    types::{ListNumbering, StructRole, TableHeaderScope},
};
use std::{collections::HashMap, sync::Arc};

/// What an element of the tree stands for.
enum Kind {
    Part(Arc<Part>),
    Link,
    Formula(String),
}
enum Child {
    Element(usize),
    /// Marked content of a page, or of a stream that the page draws.
    Content {
        page: usize,
        stream: Option<Ref>,
        identifier: i32,
    },
    Annotation {
        page: usize,
        reference: Ref,
    },
}
struct Element {
    kind: Kind,
    parent: Option<usize>,
    children: Vec<Child>,
}
/// What a stream or an annotation belongs to, by the number that it states.
enum Owner {
    Stream(Vec<usize>),
    Annotation(usize),
}

#[derive(Default)]
pub(super) struct Structure {
    elements: Vec<Element>,
    outermost: Vec<usize>,
    /// The elements of the parts, which pages may divide, by the address of each part.
    known: HashMap<*const Part, usize>,
    owners: Vec<Owner>,
    /// Whether a link stands in a header or a footer, which is not read.
    pub has_loose_links: bool,
}

impl Structure {
    fn add(&mut self, kind: Kind, parent: Option<usize>) -> usize {
        let index = self.elements.len();
        self.elements.push(Element {
            kind,
            parent,
            children: Vec::new(),
        });
        match parent {
            Some(parent) => self.elements[parent].children.push(Child::Element(index)),
            None => self.outermost.push(index),
        }
        index
    }
    fn part(&mut self, part: &Arc<Part>, parent: Option<usize>) -> usize {
        if let Some(index) = self.known.get(&Arc::as_ptr(part)) {
            return *index;
        }
        let index = self.add(Kind::Part(part.clone()), parent);
        self.known.insert(Arc::as_ptr(part), index);
        index
    }
    /// Puts an annotation into an element, and returns the number that it is to state.
    pub fn annotation(&mut self, element: usize, page: usize, reference: Ref) -> i32 {
        self.elements[element]
            .children
            .push(Child::Annotation { page, reference });
        self.owners.push(Owner::Annotation(element));
        self.owners.len() as i32 - 1
    }
    /// The figures that state nothing of what they show.
    pub fn undescribed_figures(&self) -> usize {
        let is_silent = |element: &&Element| {
            matches!(&element.kind, Kind::Part(part)
                if part.role == Role::Figure && part.description.is_empty())
        };
        self.elements.iter().filter(is_silent).count()
    }
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Writes the tree and returns its root.
    pub fn write(mut self, document: &mut Pdf, objects: &mut Objects, pages: &[Ref]) -> Ref {
        self.order_cells();
        let root = objects.allocate();
        let whole = objects.allocate();
        let references: Vec<_> = self.elements.iter().map(|_| objects.allocate()).collect();
        let owners: Vec<_> = self
            .owners
            .iter()
            .map(|owner| match owner {
                Owner::Annotation(element) => references[*element],
                Owner::Stream(elements) => {
                    let list = objects.allocate();
                    let of_marks = elements.iter().map(|element| references[*element]);
                    document.indirect(list).array().items(of_marks);
                    list
                }
            })
            .collect();
        let mut tree = document
            .indirect(root)
            .start::<pdf_writer::writers::StructTreeRoot>();
        tree.child(whole);
        let mut numbered = tree.parent_tree();
        let mut numbers = numbered.nums();
        for (key, owner) in owners.iter().enumerate() {
            numbers.insert(key as i32, *owner);
        }
        numbers.finish();
        numbered.finish();
        tree.parent_tree_next_key(owners.len() as i32);
        tree.finish();
        document
            .struct_element(whole)
            .kind(StructRole::Document)
            .parent(root)
            .children()
            .items(self.outermost.iter().map(|index| references[*index]));
        for (element, reference) in self.elements.iter().zip(&references) {
            let parent = element.parent.map_or(whole, |parent| references[parent]);
            element.write(document, *reference, parent, &references, pages);
        }
        root
    }

    /// A cell that several rows share is painted before those of its first row, and is read in
    /// its column all the same.
    fn order_cells(&mut self) {
        let columns: Vec<_> = self
            .elements
            .iter()
            .map(|element| match &element.kind {
                Kind::Part(part) => match part.role {
                    Role::Cell { column, .. } => column,
                    _ => 0,
                },
                _ => 0,
            })
            .collect();
        for element in &mut self.elements {
            if matches!(&element.kind, Kind::Part(part) if part.role == Role::Row) {
                element.children.sort_by_key(|child| match child {
                    Child::Element(index) => columns[*index],
                    _ => 0,
                });
            }
        }
    }
}

impl Element {
    fn write(
        &self,
        document: &mut Pdf,
        reference: Ref,
        parent: Ref,
        references: &[Ref],
        pages: &[Ref],
    ) {
        let mut written = document.struct_element(reference);
        written.kind(self.role()).parent(parent);
        match &self.kind {
            Kind::Formula(source) => {
                written.alt(TextStr(source));
            }
            Kind::Link => {}
            Kind::Part(part) => {
                if !part.description.is_empty() {
                    written.alt(TextStr(&part.description));
                }
                match &part.role {
                    Role::List { is_ordered } => {
                        let numbering = if *is_ordered {
                            ListNumbering::Decimal
                        } else {
                            ListNumbering::Disc
                        };
                        let mut attributes = written.attributes();
                        attributes.push().list().list_numbering(numbering);
                    }
                    Role::Cell {
                        is_header, spans, ..
                    } if *is_header || *spans != [1, 1] => {
                        let mut attributes = written.attributes();
                        let mut table = attributes.push().table();
                        if spans[0] > 1 {
                            table.col_span(spans[0] as i32);
                        }
                        if spans[1] > 1 {
                            table.row_span(spans[1] as i32);
                        }
                        if *is_header {
                            table.scope(TableHeaderScope::Column);
                        }
                    }
                    Role::Note => {
                        written.id(Str(format!("note-{}", reference.get()).as_bytes()));
                    }
                    _ => {}
                }
            }
        }
        let mut children = written.children();
        for child in &self.children {
            match child {
                Child::Element(index) => {
                    children.struct_element(references[*index]);
                }
                Child::Content {
                    page,
                    stream,
                    identifier,
                } => {
                    let mut content = children.marked_content_ref();
                    content.page(pages[*page]).marked_content_id(*identifier);
                    if let Some(stream) = stream {
                        content.stream(*stream);
                    }
                }
                Child::Annotation { page, reference } => {
                    children.object_ref().page(pages[*page]).object(*reference);
                }
            }
        }
    }
    fn role(&self) -> StructRole {
        let part = match &self.kind {
            Kind::Link => return StructRole::Link,
            Kind::Formula(_) => return StructRole::Formula,
            Kind::Part(part) => part,
        };
        match &part.role {
            Role::Decoration => StructRole::NonStruct,
            Role::Paragraph => StructRole::P,
            Role::Heading(level) => match level {
                1 => StructRole::H1,
                2 => StructRole::H2,
                3 => StructRole::H3,
                4 => StructRole::H4,
                5 => StructRole::H5,
                _ => StructRole::H6,
            },
            Role::Quotation => StructRole::BlockQuote,
            Role::Code => StructRole::Code,
            Role::Caption => StructRole::Caption,
            Role::List { .. } => StructRole::L,
            Role::ListItem => StructRole::LI,
            Role::Label => StructRole::Lbl,
            Role::ItemBody => StructRole::LBody,
            Role::Table => StructRole::Table,
            Role::Row => StructRole::TR,
            Role::Cell { is_header, .. } => {
                if *is_header {
                    StructRole::TH
                } else {
                    StructRole::TD
                }
            }
            Role::Figure => StructRole::Figure,
            Role::Note => StructRole::Note,
        }
    }
}

/// A content stream, and the elements of its marks by their numbers.
struct Stream {
    reference: Option<Ref>,
    marks: Vec<usize>,
}
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Artifact,
    Element(usize),
}
/// What is painted: text and pictures are what a part says, and a line or an area is part of a
/// figure alone.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Painted {
    Content,
    Area,
}

/// Marks the content of one page as it is painted.
pub(super) struct Marking<'structure> {
    pub structure: &'structure mut Structure,
    page: usize,
    /// The parts about what is painted, with nothing for one that is decoration.
    about: Vec<Option<usize>>,
    open: Option<Mark>,
    streams: Vec<Stream>,
    /// The links of the page, by their line and their first fragment.
    pub links: HashMap<(usize, usize), usize>,
}

impl<'structure> Marking<'structure> {
    pub fn new(structure: &'structure mut Structure, page: usize) -> Self {
        Self {
            structure,
            page,
            about: Vec::new(),
            open: None,
            streams: vec![Stream {
                reference: None,
                marks: Vec::new(),
            }],
            links: HashMap::new(),
        }
    }
    pub fn begin_part(&mut self, part: &Arc<Part>) {
        let is_silent = part.role == Role::Decoration || matches!(self.about.last(), Some(None));
        let element = if is_silent {
            None
        } else {
            let parent = self.about.last().copied().flatten();
            Some(self.structure.part(part, parent))
        };
        self.about.push(element);
    }
    pub fn end_part(&mut self) {
        self.about.pop();
    }
    /// The innermost part about what is painted.
    fn innermost(&self) -> Option<usize> {
        self.about.last().copied().flatten()
    }
    pub fn link(&mut self, line: usize, fragment: usize) -> Option<usize> {
        let parent = self.innermost()?;
        let link = self.structure.add(Kind::Link, Some(parent));
        self.links.insert((line, fragment), link);
        Some(link)
    }
    /// The link of a picture, which stands within its figure.
    pub fn picture_link(&mut self, operation: usize) {
        if let Some(parent) = self.innermost() {
            let link = self.structure.add(Kind::Link, Some(parent));
            self.links.insert((usize::MAX, operation), link);
        }
    }
    pub fn formula(&mut self, source: &str) -> Option<usize> {
        let parent = self.innermost()?;
        Some(
            self.structure
                .add(Kind::Formula(source.into()), Some(parent)),
        )
    }
    fn is_within_figure(&self) -> bool {
        self.about.iter().flatten().any(|index| {
            matches!(&self.structure.elements[*index].kind, Kind::Part(part)
                if part.role == Role::Figure)
        })
    }
    /// Sees to it that what is painted next belongs to the innermost part, or is an artifact.
    pub fn mark(&mut self, content: &mut Content, painted: Painted) {
        let belongs = painted == Painted::Content || self.is_within_figure();
        self.mark_as(content, self.innermost().filter(|_| belongs));
    }
    pub fn mark_as(&mut self, content: &mut Content, element: Option<usize>) {
        let wanted = element.map_or(Mark::Artifact, Mark::Element);
        if self.open == Some(wanted) {
            return;
        }
        self.close(content);
        self.open = Some(wanted);
        let Mark::Element(element) = wanted else {
            content.begin_marked_content(Name(b"Artifact"));
            return;
        };
        let stream = self.streams.last_mut().expect("the stream of the page");
        let identifier = stream.marks.len() as i32;
        stream.marks.push(element);
        let reference = stream.reference;
        let page = self.page;
        let element = &mut self.structure.elements[element];
        element.children.push(Child::Content {
            page,
            stream: reference,
            identifier,
        });
        content
            .begin_marked_content_with_properties(element.role().to_name())
            .properties()
            .identify(identifier);
    }
    /// Ends the mark, before the state of the page changes.
    pub fn close(&mut self, content: &mut Content) {
        if self.open.take().is_some() {
            content.end_marked_content();
        }
    }
    pub fn begin_stream(&mut self, content: &mut Content, reference: Ref) {
        self.close(content);
        self.streams.push(Stream {
            reference: Some(reference),
            marks: Vec::new(),
        });
    }
    /// Ends a stream, and returns the number that it is to state.
    pub fn end_stream(&mut self, content: &mut Content) -> i32 {
        self.close(content);
        let stream = self.streams.pop().expect("a begun stream");
        self.structure.owners.push(Owner::Stream(stream.marks));
        self.structure.owners.len() as i32 - 1
    }
}
