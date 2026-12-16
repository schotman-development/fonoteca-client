//! The Compositions page without a window: every composition as a table row, narrowed by what was
//! typed and ordered by the column the person pressed.

use opensubsonic::Composition;

use crate::browse::{
    COMPOSITION, COVER, LOVED, PIECE_COLUMNS, Table, composition_text, count, filtered,
    saved_table, sorted, titles, years,
};
use crate::next::view::table::{
    DEFAULT_PAGE_WIDTH, Heading, columns_that_fit, headings, joined, sort_label,
};
use crate::prefs::Prefs;
use crate::rows::labels;

pub struct State {
    table: Table,
    filter_text: String,
    /// How wide the page is, which decides how wide the columns are.
    page_width: f32,
    /// Whether each piece passes the filters, in the order of the pieces, where any narrow the list.
    allowed: Option<Vec<bool>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            table: saved_table(PIECE_COLUMNS, &None, &None, false),
            filter_text: String::new(),
            page_width: DEFAULT_PAGE_WIDTH,
            allowed: None,
        }
    }
}

/// The columns the table draws after its first: the cover and the heart are not columns of text.
fn is_optional(column: usize) -> bool {
    ![COVER, COMPOSITION, LOVED].contains(&PIECE_COLUMNS[column].title)
}

impl State {
    /// The columns of `PIECE_COLUMNS` the table draws, the composition's first: those it shows
    /// that fit the page.
    fn drawn_columns(&self) -> Vec<usize> {
        let title = PIECE_COLUMNS
            .iter()
            .position(|column| column.title == COMPOSITION);
        let shown: Vec<usize> = title
            .into_iter()
            .chain(self.table.shown().into_iter().filter(|&c| is_optional(c)))
            .collect();
        let wanted: Vec<f32> = shown.iter().map(|&c| PIECE_COLUMNS[c].width).collect();
        shown[..columns_that_fit(&wanted, self.page_width)].to_vec()
    }

    pub fn set_filter_text(&mut self, text: String) {
        self.filter_text = text;
    }

    pub fn filter_text(&self) -> &str {
        &self.filter_text
    }

    /// Takes what the filters say of each piece, which `order` leaves the others out by.
    pub fn set_allowed(&mut self, allowed: Option<Vec<bool>>) {
        self.allowed = allowed;
    }

    pub fn set_page_width(&mut self, width: f32) {
        self.page_width = width;
    }

    /// Sorts by the heading at `heading`, or turns the order around when it already is.
    pub fn sort_by_heading(&mut self, heading: usize) {
        let Some(&column) = self.drawn_columns().get(heading) else {
            return;
        };
        self.sort_by_column(column);
    }

    /// The columns and the sort as this device keeps them, the old app's too.
    pub fn restore_table(&mut self, saved: &Prefs) {
        self.table = saved_table(
            PIECE_COLUMNS,
            &saved.composition_columns,
            &saved.composition_sort,
            saved.composition_descending,
        );
    }

    pub fn keep_table(&self, saved: &mut Prefs) {
        let (columns, sort) = titles(PIECE_COLUMNS, &self.table);
        saved.composition_columns = Some(columns);
        saved.composition_sort = sort;
        saved.composition_descending = self.table.descending;
    }

    /// The columns the Columns menu offers, each with whether it is shown.
    pub fn column_choices(&self) -> Vec<(usize, &'static str, bool)> {
        (0..PIECE_COLUMNS.len())
            .filter(|&column| is_optional(column))
            .map(|column| {
                (
                    column,
                    PIECE_COLUMNS[column].title,
                    self.table.shown[column],
                )
            })
            .collect()
    }

    pub fn toggle_column(&mut self, column: usize) {
        self.table.shown[column] = !self.table.shown[column];
    }

    /// The columns there are to sort by, the composition's first, each with its heading's sign
    /// of how the table is sorted by it.
    pub fn sort_choices(&self) -> Vec<(usize, String)> {
        self.drawn_columns()
            .into_iter()
            .map(|column| {
                let title = PIECE_COLUMNS[column].title;
                let label = match (self.table.sort == Some(column), self.table.descending) {
                    (false, _) => title.to_owned(),
                    (true, false) => format!("{title} \u{2191}"),
                    (true, true) => format!("{title} \u{2193}"),
                };
                (column, label)
            })
            .collect()
    }

    pub fn sort_by_column(&mut self, column: usize) {
        self.table
            .click(column, PIECE_COLUMNS[column].is_count, false);
    }

    /// The compositions that pass the filter, as indexes into `pieces`, in the table's order.
    pub fn order(&self, pieces: &[Composition]) -> Vec<usize> {
        let mut passing = filtered(pieces, &self.filter_text, composition_text);
        if let Some(allowed) = &self.allowed {
            passing.retain(|&at| allowed.get(at).copied().unwrap_or(true));
        }
        sorted(pieces, passing, PIECE_COLUMNS, &self.table)
    }
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub title: String,
    pub cover: String,
    pub is_loved: bool,
    /// The table fills every other row.
    pub is_striped: bool,
    /// One text for each column after the title's.
    pub cells: Vec<String>,
    /// The phone's second line: who wrote it, and when.
    pub detail: String,
    /// The phone's note: how many performances the library holds.
    pub note: String,
}

pub struct View {
    pub count: String,
    pub sort_label: String,
    pub headings: Vec<Heading>,
    pub rows: Vec<Row>,
    /// The composition each row shows, as an index into the compositions asked about.
    pub order: Vec<usize>,
}

pub fn build(pieces: &[Composition], state: &State) -> View {
    let order = state.order(pieces);
    let drawn = state.drawn_columns();
    View {
        count: count(order.len(), "composition", "compositions"),
        sort_label: sort_label(PIECE_COLUMNS, &state.table),
        headings: headings(PIECE_COLUMNS, &state.table, &drawn, state.page_width),
        rows: order
            .iter()
            .enumerate()
            .map(|(place, &piece)| row(&pieces[piece], &drawn, place))
            .collect(),
        order,
    }
}

fn row(piece: &Composition, drawn: &[usize], place: usize) -> Row {
    let composers: Vec<&str> = piece
        .composers
        .iter()
        .map(|composer| composer.name.as_str())
        .collect();
    let years = years(piece.composed.as_ref());
    Row {
        title: piece.name.clone(),
        cover: piece.cover_art.clone().unwrap_or_default(),
        is_loved: piece.starred.is_some(),
        is_striped: place % 2 == 1,
        cells: drawn
            .iter()
            .skip(1)
            .map(|&column| labels(&(PIECE_COLUMNS[column].cell)(piece)))
            .collect(),
        detail: joined(&[&composers.join(", "), &years]),
        note: piece
            .album_count
            .and_then(|albums| usize::try_from(albums).ok())
            .map(|albums| count(albums, "performance", "performances"))
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;
    use crate::next::view::table::Sorted;

    fn piece(id: &str, name: &str, composer: &str, year: i64, albums: i64) -> Composition {
        from_value(json!({
            "id": id, "name": name, "albumCount": albums, "period": "Baroque", "form": "Suite",
            "composers": [{ "id": composer, "name": composer }],
            "composed": { "from": { "year": year }, "to": { "year": year } },
        }))
        .unwrap()
    }

    fn library() -> Vec<Composition> {
        vec![
            piece("1", "Suite in D", "Bach", 1731, 2),
            piece("2", "Egmont", "Beethoven", 1810, 1),
            piece("3", "Boléro", "Ravel", 1928, 3),
        ]
    }

    fn titles(view: &View) -> Vec<&str> {
        view.rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn the_table_starts_in_the_servers_order_with_its_default_columns() {
        let view = build(&library(), &State::default());
        assert_eq!(titles(&view), ["Suite in D", "Egmont", "Boléro"]);
        let labels: Vec<_> = view.headings.iter().map(|heading| heading.label).collect();
        assert_eq!(
            labels,
            [
                "Composition",
                "Composer",
                "Date",
                "Period",
                "Form",
                "Performances"
            ]
        );
        assert_eq!(view.count, "3 compositions");
        assert_eq!(view.sort_label, "Library order");
    }

    #[test]
    fn a_row_has_a_cell_for_each_column_after_the_title() {
        let view = build(&library(), &State::default());
        assert_eq!(
            view.rows[1].cells,
            ["Beethoven", "1810", "Baroque", "Suite", "1"]
        );
        assert_eq!(view.rows[1].detail, "Beethoven · 1810");
        assert_eq!(view.rows[1].note, "1 performance");
    }

    #[test]
    fn the_filter_finds_a_composition_by_its_composer_too() {
        let mut state = State::default();
        state.set_filter_text("ravel".into());
        let view = build(&library(), &state);
        assert_eq!(titles(&view), ["Boléro"]);
        assert_eq!(view.count, "1 composition");
        assert_eq!(state.filter_text(), "ravel");
    }

    #[test]
    fn pressing_a_heading_sorts_and_pressing_it_again_turns_the_order_around() {
        let mut state = State::default();
        state.sort_by_heading(2);
        let view = build(&library(), &state);
        assert_eq!(titles(&view), ["Suite in D", "Egmont", "Boléro"]);
        assert_eq!(view.headings[2].sorted, Sorted::Ascending);
        assert_eq!(view.sort_label, "Date");

        state.sort_by_heading(2);
        let view = build(&library(), &state);
        assert_eq!(titles(&view), ["Boléro", "Egmont", "Suite in D"]);
        assert_eq!(view.headings[2].sorted, Sorted::Descending);
        assert_eq!(view.sort_label, "Date, descending");

        state.sort_by_heading(1);
        assert_eq!(
            titles(&build(&library(), &state)),
            ["Suite in D", "Egmont", "Boléro"]
        );
    }

    #[test]
    fn a_heading_that_is_not_there_sorts_nothing() {
        let mut state = State::default();
        state.sort_by_heading(40);
        assert_eq!(build(&library(), &state).sort_label, "Library order");
    }

    #[test]
    fn every_second_row_is_striped_and_a_loved_one_says_so() {
        let mut pieces = library();
        pieces[0].starred = Some("2026-01-01T00:00:00Z".into());
        let view = build(&pieces, &State::default());
        let striped: Vec<_> = view.rows.iter().map(|row| row.is_striped).collect();
        assert_eq!(striped, [false, true, false]);
        assert!(view.rows[0].is_loved && !view.rows[1].is_loved);
    }

    #[test]
    fn a_narrow_page_draws_fewer_columns_and_every_row_has_a_cell_for_each() {
        let mut state = State::default();
        state.set_page_width(900.0);
        let view = build(&library(), &state);
        assert!(view.headings.len() < 6);
        assert!(
            view.rows
                .iter()
                .all(|row| row.cells.len() == view.headings.len() - 1)
        );
        assert_eq!(view.headings[0].label, "Composition");
    }
}
