//! A table of songs that a page lists, such as a playlist's: the columns that fit it, and the rows
//! the filter leaves in the order of the column sorted by.

use opensubsonic::Child;

use crate::browse::{
    COLUMNS, COVER, LOVED, TITLE, Table, filtered, saved_table, song_text, sorted,
};
use crate::next::view::table::{DEFAULT_PAGE_WIDTH, Heading, columns_that_fit, headings};
use crate::next::view::tracks::{Row, row};

const SHOWN: [&str; 4] = [TITLE, "Artists", "Album", "Duration"];

pub struct SongTable {
    table: Table,
    page_width: f32,
}

/// The columns the Columns menu offers: the cover, the title and the heart are always there.
fn optional() -> impl Iterator<Item = usize> {
    (0..COLUMNS.len()).filter(|&at| ![COVER, TITLE, LOVED].contains(&COLUMNS[at].title))
}

impl Default for SongTable {
    fn default() -> Self {
        let mut table = saved_table(COLUMNS, &None, &None, false);
        for at in optional() {
            table.shown[at] = SHOWN.contains(&COLUMNS[at].title);
        }
        Self {
            table,
            page_width: DEFAULT_PAGE_WIDTH,
        }
    }
}

pub struct Listed {
    pub headings: Vec<Heading>,
    pub rows: Vec<Row>,
    /// The song each row shows, as an index into the songs asked about.
    pub order: Vec<usize>,
}

impl SongTable {
    pub fn set_page_width(&mut self, width: f32) {
        self.page_width = width;
    }

    pub fn is_sorted(&self) -> bool {
        self.table.sort.is_some()
    }

    /// Back to the songs' own order.
    pub fn unsort(&mut self) {
        self.table.sort = None;
        self.table.descending = false;
    }

    /// The columns of `COLUMNS` drawn, the title's first.
    fn drawn(&self) -> Vec<usize> {
        let title = COLUMNS.iter().position(|column| column.title == TITLE);
        let wanted: Vec<usize> = title
            .into_iter()
            .chain(optional().filter(|&at| self.table.shown[at]))
            .collect();
        let widths: Vec<f32> = wanted.iter().map(|&c| COLUMNS[c].width).collect();
        let fitting = columns_that_fit(&widths, self.page_width);
        wanted[..fitting].to_vec()
    }

    /// Each column the menu offers and whether it is shown.
    pub fn column_choices(&self) -> Vec<(&'static str, bool)> {
        optional()
            .map(|at| (COLUMNS[at].title, self.table.shown[at]))
            .collect()
    }

    /// Shows or hides the column at `choice` of the Columns menu.
    pub fn toggle_column(&mut self, choice: usize) {
        if let Some(at) = optional().nth(choice) {
            self.table.shown[at] = !self.table.shown[at];
        }
    }

    /// Sorts by the heading at `heading`, or turns the order around when it already is.
    pub fn sort_by_heading(&mut self, heading: usize) {
        if let Some(&column) = self.drawn().get(heading) {
            self.table.click(column, COLUMNS[column].is_count, false);
        }
    }

    pub fn list(&self, songs: &[Child], filter: &str) -> Listed {
        let drawn = self.drawn();
        let passing = filtered(songs, filter, song_text);
        let order = sorted(songs, passing, COLUMNS, &self.table);
        Listed {
            headings: headings(COLUMNS, &self.table, &drawn, self.page_width),
            rows: order
                .iter()
                .enumerate()
                .map(|(place, &song)| row(&songs[song], &drawn, place))
                .collect(),
            order,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::view::table::Sorted;

    fn song(title: &str) -> Child {
        Child {
            title: title.into(),
            ..Child::default()
        }
    }

    fn titles(listed: &Listed) -> Vec<&str> {
        listed.rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn songs_are_filtered_and_sorted_by_the_heading_pressed() {
        let songs = [song("Brook"), song("Alder"), song("Birch")];
        let mut table = SongTable::default();
        assert_eq!(titles(&table.list(&songs, "")), ["Brook", "Alder", "Birch"]);
        table.sort_by_heading(0);
        let listed = table.list(&songs, "b");
        assert_eq!(titles(&listed), ["Birch", "Brook"]);
        assert_eq!(listed.order, [2, 0]);
        assert_eq!(listed.headings[0].sorted, Sorted::Ascending);
        table.unsort();
        assert_eq!(table.list(&songs, "").order, [0, 1, 2]);
    }

    #[test]
    fn a_narrow_page_has_fewer_columns_and_cells_to_match() {
        let mut table = SongTable::default();
        table.set_page_width(412.0);
        let listed = table.list(&[song("Alder")], "");
        assert_eq!(listed.headings.len(), 1);
        assert!(listed.rows[0].cells.is_empty());
        table.set_page_width(1440.0);
        assert_eq!(table.list(&[], "").headings.len(), SHOWN.len());
    }
}
