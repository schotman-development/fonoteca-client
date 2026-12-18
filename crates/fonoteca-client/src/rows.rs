//! What the rows of a list say, in plain data, for a UI to turn into its own types.

/// A name a row shows and the page it opens; the link is empty where there is none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Credit {
    pub label: String,
    pub link: String,
}

impl Credit {
    pub fn unlinked(label: String) -> Self {
        Credit {
            label,
            link: String::new(),
        }
    }
}

/// The labels of `credits` in one line: "Anna Bach, Carl Dohl".
#[cfg(all(feature = "next", not(target_family = "wasm")))]
pub fn labels(credits: &[Credit]) -> String {
    let labels: Vec<&str> = credits.iter().map(|credit| credit.label.as_str()).collect();
    labels.join(", ")
}

/// A row of a list of tracks, works or performances. A field a kind of row
/// has no use for is empty.
#[derive(Debug, Default, PartialEq)]
pub struct TrackRow {
    pub title: String,
    /// The first `split` of them lead: a track's composers, or on a playlist
    /// its artists.
    pub names: Vec<Credit>,
    pub split: usize,
    pub duration: String,
    pub loved: bool,
    pub rating: i32,
    pub years: String,
    pub performed: String,
    /// Set on the movement that heads a work of several, as are the other
    /// `work_` fields.
    pub work: String,
    pub work_names: Vec<Credit>,
    pub work_split: usize,
    pub work_duration: String,
    pub work_years: String,
    pub work_performed: String,
    pub work_tracks: usize,
    pub part: bool,
    pub alone: bool,
    pub link: String,
    pub unavailable: bool,
}

/// What a tile says and the page it opens; the link is empty where whoever
/// shows the tile gives it one.
#[derive(Debug, Default, PartialEq)]
pub struct Tile {
    pub title: String,
    pub names: Vec<Credit>,
    pub link: String,
    pub folder: bool,
}

/// What a line of the queue's list says.
#[derive(Debug, Default, PartialEq)]
pub struct QueueEntry {
    pub title: String,
    pub details: String,
    pub cover_art: Option<String>,
    pub album: String,
    pub current: bool,
    pub work: bool,
    pub expanded: bool,
    pub part: bool,
}
