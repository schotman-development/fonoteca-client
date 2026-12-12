//! What stands on the Booklets shelf: all of an album's scanned pictures as
//! one booklet to page through, and each document on its own.

use opensubsonic::{Booklet, BookletKind};

const SCANS_TITLE: &str = "Scans";

/// One tile of the shelf, read page by page.
#[derive(Debug, PartialEq)]
pub(super) enum Entry {
    /// The pictures, a page each, in the server's order. Never empty.
    Scans(Vec<Booklet>),
    Document(Booklet),
}

impl Entry {
    pub(super) fn title(&self) -> &str {
        match self {
            Entry::Scans(_) => SCANS_TITLE,
            Entry::Document(document) => &document.name,
        }
    }

    /// What a tile says under the title: the kind of a document, and how
    /// many pages there are.
    pub(super) fn caption(&self) -> String {
        let pages = match self.page_count() {
            Some(1) => Some("1 page".to_owned()),
            Some(count) => Some(format!("{count} pages")),
            None => None,
        };
        match self {
            Entry::Scans(_) => pages.unwrap_or_default(),
            Entry::Document(document) => {
                let kind = kind_label(document.kind);
                // A count the server did not give is not made up.
                match pages.filter(|_| document.pages.is_some()) {
                    Some(pages) => format!("{kind} · {pages}"),
                    None => kind.to_owned(),
                }
            }
        }
    }

    /// How many pages there are to turn. A document the server could not
    /// count has no count, and is turned until the server says there is no
    /// such page.
    pub(super) fn page_count(&self) -> Option<u32> {
        match self {
            Entry::Scans(scans) => Some(scans.len() as u32),
            Entry::Document(document) => document.pages.map(|pages| pages.max(1)),
        }
    }

    /// The booklet, and the page of it, that the server draws for page
    /// `page`, counted from 1 and no further than the count.
    pub(super) fn source(&self, page: u32) -> (&str, u32) {
        match self {
            Entry::Scans(scans) => (&scans[page as usize - 1].id, 1),
            Entry::Document(document) => (&document.id, page),
        }
    }
}

fn kind_label(kind: BookletKind) -> &'static str {
    match kind {
        BookletKind::Booklet => "Booklet",
        BookletKind::Libretto => "Libretto",
        BookletKind::Artwork => "Artwork",
        BookletKind::Other => "File",
    }
}

fn is_scan(item: &Booklet) -> bool {
    item.content_type.starts_with("image/")
}

/// The shelf for an album's files: the documents in the server's order, with
/// the scans where the first of them was.
pub(super) fn shelf(items: Vec<Booklet>) -> Vec<Entry> {
    let first_scan = items.iter().position(is_scan);
    let (scans, documents): (Vec<_>, Vec<_>) = items.into_iter().partition(is_scan);
    let mut entries: Vec<Entry> = documents.into_iter().map(Entry::Document).collect();
    // Nothing before the first scan is a scan, so its place among the files
    // is its place among the entries.
    if let Some(at) = first_scan {
        entries.insert(at, Entry::Scans(scans));
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn file(id: &str, kind: &str, content_type: &str, pages: Option<u32>) -> Booklet {
        serde_json::from_value(json!({
            "id": id, "name": id, "kind": kind, "contentType": content_type,
            "size": 1, "pages": pages,
        }))
        .unwrap()
    }

    fn scan(id: &str) -> Booklet {
        file(id, "artwork", "image/jpeg", None)
    }

    fn pdf(id: &str, pages: Option<u32>) -> Booklet {
        file(id, "booklet", "application/pdf", pages)
    }

    #[test]
    fn the_scans_are_one_entry_where_the_first_was_and_each_document_its_own() {
        let entries = shelf(vec![
            pdf("a", Some(2)),
            scan("s1"),
            pdf("b", None),
            file("s2", "libretto", "image/png", None),
        ]);
        let titles: Vec<&str> = entries.iter().map(Entry::title).collect();
        assert_eq!(titles, ["a", "Scans", "b"]);
        assert_eq!(entries[1].page_count(), Some(2));
        assert_eq!(entries[1].source(1), ("s1", 1));
        assert_eq!(entries[1].source(2), ("s2", 1));
        assert_eq!(entries[2].source(7), ("b", 7));
    }

    #[test]
    fn a_shelf_without_scans_or_without_anything_has_no_scans_entry() {
        assert_eq!(
            shelf(vec![pdf("a", None)]),
            [Entry::Document(pdf("a", None))]
        );
        assert!(shelf(Vec::new()).is_empty());
    }

    #[test]
    fn a_tile_names_the_kind_of_a_document_and_counts_the_pages() {
        let caption = |item: Booklet| shelf(vec![item])[0].caption();
        assert_eq!(caption(pdf("a", Some(32))), "Booklet · 32 pages");
        assert_eq!(
            caption(file("a", "libretto", "application/pdf", Some(1))),
            "Libretto · 1 page"
        );
        assert_eq!(caption(pdf("a", None)), "Booklet");
        assert_eq!(caption(file("a", "sheet", "text/plain", None)), "File");
        assert_eq!(caption(scan("a")), "1 page");
        assert_eq!(shelf(vec![scan("a"), scan("b")])[0].caption(), "2 pages");
    }

    #[test]
    fn a_document_without_a_count_has_none() {
        assert_eq!(shelf(vec![pdf("a", Some(0))])[0].page_count(), Some(1));
        assert_eq!(shelf(vec![pdf("a", Some(12))])[0].page_count(), Some(12));
        assert_eq!(shelf(vec![pdf("a", None)])[0].page_count(), None);
    }
}
