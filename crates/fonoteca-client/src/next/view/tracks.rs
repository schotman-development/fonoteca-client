//! The Tracks page without a window: what the person has chosen so far, and what that shows.

use opensubsonic::Child;

use crate::browse::{
    COLUMNS, COVER, LOVED, TITLE, Table, count, duration, filtered, saved_table, song_credits,
    song_text, sorted,
};
use crate::next::route::Place;
use crate::next::ui::Route;
use crate::next::view::table::{DEFAULT_PAGE_WIDTH, columns_that_fit, fitted_widths};
use crate::rows::Credit;

/// What the page and a row take of the window's width besides the columns, as drawn: the sidebar,
/// the page's padding, the row's padding, the cover, the heart and the menu button, and the three
/// gaps between them and the columns.
/// What the phone's second line puts between who plays a song and its album.
const DETAIL_SEPARATOR: &str = " · ";

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Menu {
    #[default]
    Nothing,
    /// The menu of the song with this id.
    Song(String),
    Columns,
}

pub struct State {
    table: Table,
    filter_text: String,
    menu: Menu,
    /// The id of the song whose details are open.
    details_of: Option<String>,
    /// How wide the page is, which decides how wide the columns are.
    page_width: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            table: saved_table(COLUMNS, &None, &None, false),
            filter_text: String::new(),
            menu: Menu::Nothing,
            details_of: None,
            page_width: DEFAULT_PAGE_WIDTH,
        }
    }
}

/// The columns the table draws after its first, and the Columns menu offers: the cover, the title
/// and the heart are always there.
fn is_optional(column: usize) -> bool {
    ![COVER, TITLE, LOVED].contains(&COLUMNS[column].title)
}

impl State {
    /// The columns of `COLUMNS` the table draws, the title's first.
    fn drawn_columns(&self) -> Vec<usize> {
        let title = COLUMNS.iter().position(|column| column.title == TITLE);
        title
            .into_iter()
            .chain(self.table.shown().into_iter().filter(|&c| is_optional(c)))
            .collect()
    }

    fn optional_columns() -> Vec<usize> {
        (0..COLUMNS.len()).filter(|&c| is_optional(c)).collect()
    }

    pub fn set_filter_text(&mut self, text: String) {
        self.filter_text = text;
    }

    pub fn filter_text(&self) -> &str {
        &self.filter_text
    }

    pub fn set_page_width(&mut self, width: f32) {
        self.page_width = width;
    }

    /// Sorts by the heading at `heading`, or turns the order around when it already is.
    pub fn sort_by_heading(&mut self, heading: usize) {
        let Some(&column) = self.drawn_columns().get(heading) else {
            return;
        };
        self.table.click(column, COLUMNS[column].is_count, false);
    }

    /// Shows or hides the column at `choice` of the Columns menu.
    pub fn show_column(&mut self, choice: usize, shown: bool) {
        if let Some(&column) = Self::optional_columns().get(choice) {
            self.table.shown[column] = shown;
        }
    }

    pub fn open_columns(&mut self) {
        self.menu = Menu::Columns;
    }

    pub fn open_song_menu(&mut self, song: String) {
        self.menu = Menu::Song(song);
    }

    pub fn menu(&self) -> &Menu {
        &self.menu
    }

    pub fn close_menu(&mut self) {
        self.menu = Menu::Nothing;
    }

    /// Opens the details of the song whose menu is open, which closes the menu.
    pub fn open_details(&mut self) {
        if let Menu::Song(song) = std::mem::take(&mut self.menu) {
            self.details_of = Some(song);
        }
    }

    pub fn close_details(&mut self) {
        self.details_of = None;
    }

    /// Closes what is on top: the details over a menu over the page. False when nothing is open.
    pub fn close_overlay(&mut self) -> bool {
        let was_open = self.details_are_open() || self.menu != Menu::Nothing;
        if self.details_are_open() {
            self.close_details();
        } else {
            self.close_menu();
        }
        was_open
    }

    pub fn reset_overlays(&mut self) {
        self.details_of = None;
        self.menu = Menu::Nothing;
    }

    pub fn details_are_open(&self) -> bool {
        self.details_of.is_some()
    }

    /// The songs that pass the filter, as indexes into `songs`, in the table's order.
    pub fn order(&self, songs: &[Child]) -> Vec<usize> {
        let passing = filtered(songs, &self.filter_text, song_text);
        sorted(songs, passing, COLUMNS, &self.table)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sorted {
    No,
    Ascending,
    Descending,
}

#[derive(Debug)]
pub struct Heading {
    pub label: &'static str,
    pub sorted: Sorted,
    pub is_numeric: bool,
    pub width: f32,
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
    /// The phone's second line: who plays the song, and on what album.
    pub detail: String,
    pub length: String,
}

#[derive(Debug, PartialEq)]
pub struct ColumnChoice {
    pub label: &'static str,
    pub is_shown: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FieldStyle {
    Detail,
    Link,
    Fact,
}

#[derive(Debug, PartialEq)]
pub struct Field {
    pub name: &'static str,
    pub value: String,
    pub style: FieldStyle,
    /// Where pressing a link field leads.
    pub place: Option<Place>,
}

#[derive(Debug, PartialEq)]
pub struct Details {
    pub title: String,
    pub note: String,
    pub details: Vec<Field>,
    pub facts: Vec<Field>,
}

pub struct View {
    pub count: String,
    pub sort_label: String,
    pub headings: Vec<Heading>,
    pub rows: Vec<Row>,
    /// The song each row shows, as an index into the songs asked about.
    pub order: Vec<usize>,
    pub column_choices: Vec<ColumnChoice>,
    pub menu: Menu,
    /// The row of the song whose menu is open.
    pub menu_row: Option<Row>,
    pub details: Option<Details>,
}

pub fn build(songs: &[Child], state: &State) -> View {
    let order = state.order(songs);
    let mut drawn = state.drawn_columns();
    let wanted: Vec<f32> = drawn.iter().map(|&column| COLUMNS[column].width).collect();
    drawn.truncate(columns_that_fit(&wanted, state.page_width));
    let song_with = |id: &str| songs.iter().find(|song| song.id == id);
    let menu_song = match &state.menu {
        Menu::Song(id) => song_with(id),
        _ => None,
    };
    View {
        count: count(order.len(), "track", "tracks"),
        sort_label: sort_label(&state.table),
        headings: headings(&state.table, &drawn, state.page_width),
        rows: order
            .iter()
            .enumerate()
            .map(|(place, &song)| row(&songs[song], &drawn, place))
            .collect(),
        order,
        column_choices: State::optional_columns()
            .into_iter()
            .map(|column| ColumnChoice {
                label: COLUMNS[column].title,
                is_shown: state.table.shown[column],
            })
            .collect(),
        menu: state.menu.clone(),
        menu_row: menu_song.map(|song| row(song, &drawn, 0)),
        details: state
            .details_of
            .as_deref()
            .and_then(song_with)
            .map(details_of),
    }
}

fn sort_label(table: &Table) -> String {
    match table.sort {
        None => "Library order".to_owned(),
        Some(column) if table.descending => format!("{}, descending", COLUMNS[column].title),
        Some(column) => COLUMNS[column].title.to_owned(),
    }
}

fn headings(table: &Table, drawn: &[usize], page_width: f32) -> Vec<Heading> {
    let wanted: Vec<f32> = drawn.iter().map(|&column| COLUMNS[column].width).collect();
    let widths = fitted_widths(&wanted, page_width);
    drawn
        .iter()
        .zip(widths)
        .map(|(&column, width)| Heading {
            label: COLUMNS[column].title,
            sorted: match (table.sort == Some(column), table.descending) {
                (false, _) => Sorted::No,
                (true, false) => Sorted::Ascending,
                (true, true) => Sorted::Descending,
            },
            is_numeric: COLUMNS[column].number.is_some(),
            width,
        })
        .collect()
}

pub fn row(song: &Child, drawn: &[usize], place: usize) -> Row {
    let artists = labels(&song_credits(song));
    Row {
        title: song.title.clone(),
        cover: song.cover_art.clone().unwrap_or_default(),
        is_loved: song.starred.is_some(),
        is_striped: place % 2 == 1,
        cells: drawn
            .iter()
            .skip(1)
            .map(|&column| labels(&(COLUMNS[column].cell)(song)))
            .collect(),
        detail: joined(&[&artists, song.album.as_deref().unwrap_or_default()]),
        length: song.duration.map(duration).unwrap_or_default(),
    }
}

fn labels(credits: &[Credit]) -> String {
    let labels: Vec<&str> = credits.iter().map(|credit| credit.label.as_str()).collect();
    labels.join(", ")
}

/// `parts` with the empty ones left out.
fn joined(parts: &[&str]) -> String {
    let filled: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| !part.is_empty())
        .collect();
    filled.join(DETAIL_SEPARATOR)
}

pub fn album_place(song: &Child) -> Option<Place> {
    song.album_id
        .as_ref()
        .map(|id| Place::about(Route::Album, id))
}

pub fn artist_place(song: &Child) -> Option<Place> {
    song.artist_id
        .as_ref()
        .map(|id| Place::about(Route::Artist, id))
}

fn details_of(song: &Child) -> Details {
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let number = |value: Option<i64>| value.map(|n| n.to_string()).unwrap_or_default();
    let field = |name, value: String, style| Field {
        name,
        value,
        style,
        place: None,
    };
    let linked = |name, value: String, place: Option<Place>| Field {
        name,
        value,
        style: if place.is_some() {
            FieldStyle::Link
        } else {
            FieldStyle::Detail
        },
        place,
    };
    let fact = |name, value: String| field(name, value, FieldStyle::Fact);
    let details = vec![
        field("Title", song.title.clone(), FieldStyle::Detail),
        linked("Artist", text(&song.artist), artist_place(song)),
        linked("Album", text(&song.album), album_place(song)),
        field("Year", number(song.year), FieldStyle::Detail),
        field("Genre", text(&song.genre), FieldStyle::Detail),
        field("Track", number(song.track), FieldStyle::Detail),
        field("Disc", number(song.disc_number), FieldStyle::Detail),
        field("Plays", number(song.play_count), FieldStyle::Detail),
    ];
    let facts = vec![
        fact("Length", song.duration.map(duration).unwrap_or_default()),
        fact("Format", text(&song.suffix)),
        fact(
            "Bit rate",
            song.bit_rate
                .map(|rate| format!("{rate} kbps"))
                .unwrap_or_default(),
        ),
        fact(
            "Bit depth",
            song.bit_depth
                .map(|depth| format!("{depth}-bit"))
                .unwrap_or_default(),
        ),
        fact(
            "Sample rate",
            song.sampling_rate
                .map(|rate| format!("{} kHz", rate as f64 / 1000.0))
                .unwrap_or_default(),
        ),
        fact(
            "Size",
            song.size
                .map(|size| format!("{:.1} MB", size as f64 / 1_048_576.0))
                .unwrap_or_default(),
        ),
        fact("Added", text(&song.created).chars().take(10).collect()),
        fact("Path", text(&song.path)),
    ];
    Details {
        title: song.title.clone(),
        note: joined(&[&text(&song.artist), &text(&song.album)]),
        details: details
            .into_iter()
            .filter(|field| !field.value.is_empty())
            .collect(),
        facts: facts
            .into_iter()
            .filter(|field| !field.value.is_empty())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, title: &str, artist: &str, plays: i64) -> Child {
        Child {
            id: id.into(),
            title: title.into(),
            artist: Some(artist.into()),
            album: Some("Salt".into()),
            album_id: Some("album-1".into()),
            artist_id: Some("artist-1".into()),
            duration: Some(185),
            play_count: Some(plays),
            ..Child::default()
        }
    }

    fn library() -> Vec<Child> {
        vec![
            song("1", "Undertow", "Ines Valcourt", 3),
            song("2", "Aurora", "Oskar Brandt", 9),
            song("3", "Mistral", "Ines Valcourt", 5),
        ]
    }

    fn titles(songs: &[Child], state: &State) -> Vec<String> {
        build(songs, state)
            .rows
            .into_iter()
            .map(|row| row.title)
            .collect()
    }

    fn heading_of(state: &State, label: &str) -> usize {
        let headings = build(&[], state).headings;
        headings
            .iter()
            .position(|heading| heading.label == label)
            .unwrap()
    }

    #[test]
    fn rows_keep_the_library_order_until_a_heading_sorts_them() {
        let state = State::default();
        assert_eq!(
            titles(&library(), &state),
            ["Undertow", "Aurora", "Mistral"]
        );
    }

    #[test]
    fn a_heading_sorts_and_a_second_press_turns_the_order_around() {
        let mut state = State::default();
        state.sort_by_heading(0);
        assert_eq!(
            titles(&library(), &state),
            ["Aurora", "Mistral", "Undertow"]
        );
        state.sort_by_heading(0);
        assert_eq!(
            titles(&library(), &state),
            ["Undertow", "Mistral", "Aurora"]
        );
        assert_eq!(
            build(&library(), &state).headings[0].sorted,
            Sorted::Descending
        );
    }

    #[test]
    fn a_column_of_counts_starts_with_the_most() {
        let mut state = State::default();
        state.show_column(
            State::optional_columns()
                .iter()
                .position(|&c| COLUMNS[c].title == "Plays")
                .unwrap(),
            true,
        );
        state.sort_by_heading(heading_of(&state, "Plays"));
        assert_eq!(
            titles(&library(), &state),
            ["Aurora", "Mistral", "Undertow"]
        );
    }

    #[test]
    fn the_filter_keeps_songs_by_title_artist_or_album() {
        let mut state = State::default();
        state.set_filter_text("ines val".into());
        assert_eq!(titles(&library(), &state), ["Undertow", "Mistral"]);
        let view = build(&library(), &state);
        assert_eq!(view.count, "2 tracks");
        assert_eq!(view.order, [0, 2]);
    }

    #[test]
    fn a_column_of_the_menu_adds_a_heading_and_a_cell_to_every_row() {
        let mut state = State::default();
        let before = build(&library(), &state);
        let year = before
            .column_choices
            .iter()
            .position(|choice| choice.label == "Year")
            .unwrap();
        state.show_column(year, true);
        let after = build(&library(), &state);
        assert_eq!(after.headings.len(), before.headings.len() + 1);
        assert_eq!(after.rows[0].cells.len(), before.rows[0].cells.len() + 1);
        assert!(after.column_choices[year].is_shown);
    }

    #[test]
    fn the_title_cover_and_heart_cannot_be_hidden() {
        let state = State::default();
        let choices = build(&[], &state).column_choices;
        for always in [TITLE, COVER, LOVED] {
            assert!(choices.iter().all(|choice| choice.label != always));
        }
    }

    #[test]
    fn a_heading_or_column_that_is_not_there_changes_nothing() {
        let mut state = State::default();
        state.sort_by_heading(99);
        state.show_column(99, true);
        assert_eq!(
            titles(&library(), &state),
            ["Undertow", "Aurora", "Mistral"]
        );
    }

    #[test]
    fn every_other_row_is_striped_and_the_phone_line_names_artist_and_album() {
        let view = build(&library(), &State::default());
        let striped: Vec<bool> = view.rows.iter().map(|row| row.is_striped).collect();
        assert_eq!(striped, [false, true, false]);
        assert_eq!(view.rows[0].detail, "Ines Valcourt · Salt");
        assert_eq!(view.rows[0].length, "3:05");
    }

    #[test]
    fn escape_closes_the_details_before_the_menu() {
        let mut state = State::default();
        state.open_song_menu("1".into());
        state.open_details();
        assert!(state.details_are_open());
        assert!(state.close_overlay());
        assert!(!state.details_are_open());
        assert!(!state.close_overlay());
    }

    #[test]
    fn the_details_name_the_song_and_link_to_its_album_and_artist() {
        let mut state = State::default();
        state.open_song_menu("2".into());
        state.open_details();
        let details = build(&library(), &state).details.unwrap();
        assert_eq!(details.title, "Aurora");
        let album = details
            .details
            .iter()
            .find(|field| field.name == "Album")
            .unwrap();
        assert_eq!(album.style, FieldStyle::Link);
        assert_eq!(album.place, Some(Place::about(Route::Album, "album-1")));
        assert!(
            details
                .facts
                .iter()
                .all(|field| field.style == FieldStyle::Fact)
        );
        assert!(details.details.iter().all(|field| !field.value.is_empty()));
    }

    #[test]
    fn a_menu_for_a_song_that_is_gone_shows_no_row() {
        let mut state = State::default();
        state.open_song_menu("missing".into());
        assert!(build(&library(), &state).menu_row.is_none());
    }
}
