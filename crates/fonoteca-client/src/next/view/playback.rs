//! What the playback screens say: the lines of the queue and what can be done with one, where a
//! dragged row lands, the lyrics and the line sung now, and what now playing names.

use std::ops::Range;
use std::time::Duration;

use opensubsonic::{Child, LyricsList};

use crate::play::{PREVIOUS_SHOWN, QUEUE_SHOWN, queue_entry, seconds_after};
use crate::queue::{Queue, Row, Shape};
use crate::{browse, lyrics, queue_drag};

/// Songs of the queue picked by the person, remembered with their ids so that a queue that changed
/// under them is noticed.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Picked {
    pub songs: Range<usize>,
    ids: Vec<String>,
}

impl Picked {
    fn at(queue: &Queue, songs: Range<usize>) -> Self {
        let ids = Self::ids_at(queue, &songs);
        Self { songs, ids }
    }

    fn ids_at(queue: &Queue, songs: &Range<usize>) -> Vec<String> {
        songs
            .clone()
            .filter_map(|at| queue.get(at))
            .map(|song| song.id.clone())
            .collect()
    }

    /// Whether every song picked is still where it was: a work's row loses its pick when one of
    /// its movements goes, not only its first.
    pub fn is_still_in(&self, queue: &Queue) -> bool {
        self.songs.end <= queue.len() && Self::ids_at(queue, &self.songs) == self.ids
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LineKind {
    Heading,
    Song,
    Work,
    Movement,
    More,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LineState {
    Default,
    Playing,
    Selectable,
    Selected,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub kind: LineKind,
    pub title: String,
    pub details: String,
    pub cover: Option<String>,
    pub state: LineState,
    pub is_open: bool,
    /// None for headings and the note at the end.
    pub picked: Option<Picked>,
    /// The place in `QueueLines::listed`, for the rows from the current one on.
    pub listed: Option<usize>,
}

impl Line {
    fn note(kind: LineKind, title: &str, details: String) -> Self {
        Self {
            kind,
            title: title.into(),
            details,
            cover: None,
            state: LineState::Default,
            is_open: false,
            picked: None,
            listed: None,
        }
    }
}

#[derive(Default)]
pub struct QueueLines {
    pub lines: Vec<Line>,
    /// The rows from the current one on, which are the ones that can be dragged.
    pub listed: Vec<Row>,
}

impl QueueLines {
    /// How many of `listed` the current song or work takes.
    pub fn playing_rows(&self) -> usize {
        queue_drag::playing_rows(&self.parts())
    }

    /// The gap, counted in rows of `listed`, where the row `from` lands after being dragged
    /// `rows_down` rows, up when negative. None when that moves nothing.
    pub fn drop_slot(&self, from: usize, rows_down: f32) -> Option<usize> {
        let parts = self.parts();
        // An open work takes its movements along, so under them is where it already is.
        let end = from + queue_drag::playing_rows(&parts[from..]);
        // The edge that leads says where the row is headed, so half a row already moves it.
        let leading_edge = if rows_down > 0.0 { end } else { from };
        queue_drag::drop_slot(&parts, from, leading_edge as f32 + rows_down)
            .filter(|&slot| slot != end)
    }

    /// The line the insertion line is drawn above for a gap of `listed`.
    pub fn line_of_slot(&self, slot: usize) -> usize {
        self.lines
            .iter()
            .position(|line| line.listed == Some(slot))
            .unwrap_or(self.lines.len())
    }

    /// The line of the Now playing heading, right above the current row; the lines over it have
    /// played.
    pub fn now_playing_line(&self) -> Option<usize> {
        self.lines
            .iter()
            .position(|line| line.listed == Some(0))?
            .checked_sub(1)
    }

    /// The songs to move and the ones to move them onto, for the row `from` dropped in `slot`.
    pub fn drop_move(&self, from: usize, slot: usize) -> Option<(Range<usize>, Range<usize>)> {
        let onto = queue_drag::onto_row(from as i32, slot as i32);
        let onto = self.listed.get(usize::try_from(onto).ok()?)?;
        Some((self.listed.get(from)?.songs.clone(), onto.songs.clone()))
    }

    fn parts(&self) -> Vec<bool> {
        self.listed
            .iter()
            .map(|row| row.shape == Shape::Movement)
            .collect()
    }
}

/// The queue as the page lists it: what has played, what plays and what is next.
/// `selection` is empty unless the person is selecting. `playing_left` is what is left of the song
/// playing, None when it repeats, which gives the queue no end to count to.
pub fn queue_lines(
    queue: &Queue,
    current: Option<usize>,
    selection: &[Picked],
    playing_left: Option<Duration>,
) -> QueueLines {
    let listed = queue.rows(current, QUEUE_SHOWN);
    let (previous, earlier) = queue.previous_rows(current, PREVIOUS_SHOWN);
    let playing_rows = queue_drag::playing_rows(
        &listed
            .iter()
            .map(|row| row.shape == Shape::Movement)
            .collect::<Vec<_>>(),
    );
    let line = |row: &Row, at: Option<usize>| song_line(queue, current, selection, row, at);
    let mut lines = Vec::new();
    if !previous.is_empty() {
        let note = if earlier > 0 {
            format!("{} earlier", songs(earlier))
        } else {
            String::new()
        };
        lines.push(Line::note(LineKind::Heading, "Played", note));
        lines.extend(previous.iter().map(|row| line(row, None)));
    }
    if playing_rows > 0 {
        lines.push(Line::note(LineKind::Heading, "Now playing", String::new()));
        lines.extend((0..playing_rows).map(|at| line(&listed[at], Some(at))));
    }
    if listed.len() > playing_rows {
        let note = current
            .zip(playing_left)
            .and_then(|(playing, left)| time_left(queue, playing, left))
            .unwrap_or_default();
        lines.push(Line::note(LineKind::Heading, "Up next", note));
        lines.extend((playing_rows..listed.len()).map(|at| line(&listed[at], Some(at))));
    }
    let left_out = queue.len() - listed.last().map_or(queue.len(), |row| row.songs.end);
    if left_out > 0 {
        let more = format!("{} more", songs(left_out));
        lines.push(Line::note(LineKind::More, &more, String::new()));
    }
    QueueLines { lines, listed }
}

/// "2:10:50 left": the rest of the song playing and every song after it, with a "+" when some of
/// them have no length. None with nothing after it, where the seek bar's countdown says it all; a
/// station plays alone, so it never counts down.
fn time_left(queue: &Queue, playing: usize, playing_left: Duration) -> Option<String> {
    let (after, is_least) = seconds_after(queue, playing);
    if after == 0 && !is_least {
        return None;
    }
    let seconds = playing_left.as_secs_f64().ceil() as i64 + i64::from(after);
    let least = if is_least { "+" } else { "" };
    Some(format!("{}{least} left", browse::duration(seconds)))
}

fn song_line(
    queue: &Queue,
    current: Option<usize>,
    selection: &[Picked],
    row: &Row,
    listed: Option<usize>,
) -> Line {
    let entry = queue_entry(queue, current, row);
    let picked = Picked::at(queue, row.songs.clone());
    let (kind, details) = match row.shape {
        Shape::Song => (LineKind::Song, entry.details),
        Shape::Work { .. } => (LineKind::Work, entry.details),
        Shape::Movement => (
            LineKind::Movement,
            queue
                .get(row.songs.start)
                .and_then(|song| song.duration)
                .map_or_else(String::new, browse::duration),
        ),
    };
    let state = if entry.current {
        LineState::Playing
    } else if selection.is_empty() {
        LineState::Default
    } else if selection.contains(&picked) {
        LineState::Selected
    } else {
        LineState::Selectable
    };
    Line {
        kind,
        title: entry.title,
        details,
        cover: entry.cover_art,
        state,
        is_open: entry.expanded,
        picked: Some(picked),
        listed,
    }
}

fn songs(count: usize) -> String {
    if count == 1 {
        "1 song".into()
    } else {
        format!("{count} songs")
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    PlayNow,
    PlayNext,
    GoToAlbum,
    Select,
    Remove,
    MoveToEnd,
    AddToPlaylist,
    Tags,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::PlayNow => "Play now",
            Action::PlayNext => "Play next",
            Action::GoToAlbum => "Go to album",
            Action::Select => "Select",
            Action::Remove => "Remove from queue",
            Action::MoveToEnd => "Move to the end",
            Action::AddToPlaylist => "Add to playlist",
            Action::Tags => "Tags",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Action::PlayNow => "play",
            Action::PlayNext => "next",
            Action::GoToAlbum => "album",
            Action::Select => "check",
            Action::Remove => "trash",
            Action::MoveToEnd => "queue",
            Action::AddToPlaylist => "playlist",
            Action::Tags => "tag",
        }
    }
}

/// What the menu of a row offers. `is_already_next` is true for the row right after what plays.
pub fn row_actions(state: LineState, is_already_next: bool, has_album: bool) -> Vec<Action> {
    let is_playing = state == LineState::Playing;
    [
        (Action::PlayNow, !is_playing),
        (Action::PlayNext, !is_playing && !is_already_next),
        (Action::GoToAlbum, has_album),
        (Action::Select, !is_playing),
        (Action::Remove, true),
    ]
    .into_iter()
    .filter_map(|(action, is_offered)| is_offered.then_some(action))
    .collect()
}

/// "Tags" is last, so that a server without them offers the rest.
pub const SELECTION_ACTIONS: [Action; 5] = [
    Action::PlayNext,
    Action::MoveToEnd,
    Action::Remove,
    Action::AddToPlaylist,
    Action::Tags,
];

#[derive(Clone, PartialEq, Debug)]
pub enum Words {
    Looking,
    Failed,
    None,
    Plain(String),
    /// Each line with when it is sung.
    Synced(Vec<(Duration, String)>),
}

pub fn words(list: &LyricsList) -> Words {
    let Some(found) = lyrics::first_with_lines(list) else {
        return Words::None;
    };
    // A positive offset makes the lines appear sooner.
    let offset = found.offset.unwrap_or_default();
    let timed: Option<Vec<_>> = found
        .line
        .iter()
        .map(|line| {
            let milliseconds = (line.start? - offset).max(0.0);
            Some((
                Duration::from_secs_f64(milliseconds / 1000.0),
                line.value.clone(),
            ))
        })
        .collect();
    match timed.filter(|_| found.synced) {
        Some(lines) => Words::Synced(lines),
        None => {
            let lines: Vec<&str> = found.line.iter().map(|line| line.value.as_str()).collect();
            Words::Plain(lines.join("\n"))
        }
    }
}

/// The line sung at `position`, none before the first.
pub fn line_at(lines: &[(Duration, String)], position: Duration) -> Option<usize> {
    lines.iter().rposition(|&(start, _)| start <= position)
}

/// What now playing says of the current song.
#[derive(PartialEq, Debug)]
pub struct Heading {
    /// The work's name where the song is a movement of one.
    pub title: String,
    pub names: String,
    pub album: String,
    /// "Presto · 3 of 3", empty outside a work.
    pub part: String,
    pub is_work: bool,
    /// A radio station: it has no length.
    pub is_live: bool,
    pub is_loved: bool,
}

pub fn heading(queue: &Queue, current: usize) -> Option<Heading> {
    let song: &Child = queue.get(current)?;
    let work = browse::work_line(|at| queue.get(at), current);
    let names: Vec<String> = browse::song_credits(song)
        .into_iter()
        .map(|credit| credit.label)
        .collect();
    let part = work.as_ref().map_or_else(String::new, |line| {
        [line.movement.as_str(), line.place.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    });
    Some(Heading {
        is_work: work.is_some(),
        title: work.map_or_else(|| song.title.clone(), |line| line.work),
        names: names.join(", "),
        album: song.album.clone().unwrap_or_default(),
        part,
        is_live: song.duration.is_none(),
        is_loved: song.starred.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use opensubsonic::{Movement, Work};

    use super::*;

    fn song(id: &str) -> Child {
        Child {
            id: id.into(),
            title: id.into(),
            artist: Some("Someone".into()),
            duration: Some(60),
            ..Child::default()
        }
    }

    fn movement(number: i64) -> Child {
        Child {
            works: vec![Work {
                name: "Sonata".into(),
                music_brainz_id: None,
                composed: None,
            }],
            movements: vec![Movement {
                name: format!("Part {number}"),
                number: Some(number),
                count: Some(2),
            }],
            ..song(&format!("m{number}"))
        }
    }

    const AT_SONG_END: Option<Duration> = Some(Duration::ZERO);

    fn titles(shown: &QueueLines) -> Vec<&str> {
        shown.lines.iter().map(|line| line.title.as_str()).collect()
    }

    fn plain_queue() -> Queue {
        Queue::new(["a", "b", "c", "d"].map(song).to_vec())
    }

    #[test]
    fn the_queue_is_listed_as_played_playing_and_next() {
        let left = Some(Duration::from_millis(24_100));
        let shown = queue_lines(&plain_queue(), Some(1), &[], left);
        assert_eq!(
            titles(&shown),
            ["Played", "a", "Now playing", "b", "Up next", "c", "d"]
        );
        assert_eq!(shown.lines[3].state, LineState::Playing);
        assert_eq!(
            shown.lines[4].details, "2:25 left",
            "25s of b, then c and d"
        );
    }

    fn up_next_note(queue: &Queue, current: usize, playing_left: Option<Duration>) -> String {
        let shown = queue_lines(queue, Some(current), &[], playing_left);
        shown
            .lines
            .iter()
            .find(|line| line.title == "Up next")
            .map_or_else(|| "no heading".into(), |line| line.details.clone())
    }

    #[test]
    fn the_time_left_counts_hours_and_is_a_least_when_lengths_are_missing() {
        let long = |id: &str, seconds| Child {
            duration: seconds,
            ..song(id)
        };
        let queue = Queue::new(vec![long("a", Some(600)), long("b", Some(7250))]);
        let left = Some(Duration::from_secs(600));
        assert_eq!(up_next_note(&queue, 0, left), "2:10:50 left");
        let queue = Queue::new(vec![song("a"), long("b", None), song("c")]);
        assert_eq!(up_next_note(&queue, 0, AT_SONG_END), "1:00+ left");
    }

    #[test]
    fn the_time_left_is_not_shown_where_the_queue_has_no_end_to_count_to() {
        let queue = plain_queue();
        assert_eq!(up_next_note(&queue, 1, None), "", "repeat one");
        assert_eq!(
            up_next_note(&queue, 3, AT_SONG_END),
            "no heading",
            "nothing follows"
        );
        let station = Child {
            duration: None,
            ..song("station")
        };
        let shown = queue_lines(&Queue::new(vec![station]), Some(0), &[], AT_SONG_END);
        assert_eq!(
            titles(&shown),
            ["Now playing", "station"],
            "a station plays alone"
        );
    }

    #[test]
    fn the_now_playing_heading_comes_after_the_songs_played() {
        let line =
            |current| queue_lines(&plain_queue(), current, &[], AT_SONG_END).now_playing_line();
        assert_eq!(line(Some(2)), Some(3));
        assert_eq!(line(Some(0)), Some(0));
        assert_eq!(
            queue_lines(&Queue::default(), None, &[], AT_SONG_END).now_playing_line(),
            None
        );
    }

    #[test]
    fn a_long_queue_says_how_much_it_leaves_out() {
        let songs = (0..QUEUE_SHOWN + 3).map(|at| song(&at.to_string()));
        let shown = queue_lines(&Queue::new(songs.collect()), Some(0), &[], AT_SONG_END);
        assert_eq!(shown.lines.last().unwrap().title, "3 songs more");
    }

    #[test]
    fn an_empty_queue_lists_nothing() {
        assert!(
            queue_lines(&Queue::default(), None, &[], AT_SONG_END)
                .lines
                .is_empty()
        );
    }

    #[test]
    fn an_open_work_lists_its_movements_with_their_lengths() {
        let mut queue = Queue::new(vec![song("a"), movement(1), movement(2)]);
        let Shape::Work { key, .. } = queue.rows(None, 5)[1].shape else {
            panic!("the movements are one row");
        };
        queue.toggle_work(key);
        let shown = queue_lines(&queue, Some(0), &[], AT_SONG_END);
        let kinds: Vec<_> = shown.lines.iter().map(|line| line.kind).collect();
        assert_eq!(
            kinds[2..],
            [
                LineKind::Heading,
                LineKind::Work,
                LineKind::Movement,
                LineKind::Movement
            ]
        );
        assert_eq!(shown.lines[4].details, "1:00");
        assert_eq!(shown.drop_slot(1, 3.0), None, "nothing to drop behind");
        assert_eq!(shown.drop_slot(1, -1.0), None, "never above what plays");
    }

    #[test]
    fn an_open_work_moves_past_the_row_under_its_movements() {
        let mut queue = Queue::new(vec![song("a"), movement(1), movement(2), song("b")]);
        let Shape::Work { key, .. } = queue.rows(None, 5)[1].shape else {
            panic!("the movements are one row");
        };
        queue.toggle_work(key);
        let shown = queue_lines(&queue, Some(0), &[], AT_SONG_END);
        assert_eq!(shown.drop_slot(1, 0.3), None);
        assert_eq!(shown.drop_slot(1, 1.0), Some(5));
        assert_eq!(shown.drop_move(1, 5), Some((1..3, 3..4)));
    }

    #[test]
    fn selecting_marks_every_row_but_the_current_one() {
        let queue = plain_queue();
        let picked = Picked::at(&queue, 2..3);
        let shown = queue_lines(&queue, Some(1), std::slice::from_ref(&picked), AT_SONG_END);
        let states: Vec<_> = [1, 3, 5, 6].map(|at: usize| shown.lines[at].state).to_vec();
        assert_eq!(
            states,
            [
                LineState::Selectable,
                LineState::Playing,
                LineState::Selected,
                LineState::Selectable
            ]
        );
        assert!(picked.is_still_in(&queue));
        assert!(!picked.is_still_in(&Queue::new(["a", "b", "x"].map(song).to_vec())));
    }

    #[test]
    fn a_picked_row_is_gone_once_any_of_its_songs_is() {
        let queue = Queue::new(["a", "b", "c", "d"].map(song).to_vec());
        let picked = Picked::at(&queue, 0..3);
        assert!(picked.is_still_in(&queue));
        assert!(!picked.is_still_in(&Queue::new(["a", "c", "d"].map(song).to_vec())));
    }

    #[test]
    fn a_dragged_row_lands_in_the_gap_it_was_carried_to() {
        let shown = queue_lines(&plain_queue(), Some(0), &[], AT_SONG_END);
        assert_eq!(shown.drop_slot(1, 0.2), None);
        assert_eq!(shown.drop_slot(1, 1.0), Some(3), "one row down swaps");
        assert_eq!(shown.drop_slot(2, -1.0), Some(1), "one row up swaps");
        assert_eq!(shown.drop_slot(1, 2.0), Some(4));
        assert_eq!(shown.line_of_slot(4), shown.lines.len());
        assert_eq!(shown.line_of_slot(2), 4);
        assert_eq!(shown.drop_move(1, 4), Some((1..2, 3..4)));
        assert_eq!(shown.drop_slot(3, -9.0), Some(1), "never above what plays");
    }

    #[test]
    fn a_menu_offers_only_what_makes_sense_for_the_row() {
        assert_eq!(
            row_actions(LineState::Playing, false, true),
            [Action::GoToAlbum, Action::Remove]
        );
        assert_eq!(
            row_actions(LineState::Default, true, false),
            [Action::PlayNow, Action::Select, Action::Remove]
        );
    }

    fn lyrics_list(json: &str) -> LyricsList {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn synced_lyrics_keep_their_times_moved_by_the_offset() {
        let list = lyrics_list(
            r#"{"structuredLyrics":[{"lang":"en","synced":true,"offset":500,"line":[{"start":0,"value":"one"},{"start":2000,"value":"two"}]}]}"#,
        );
        let Words::Synced(lines) = words(&list) else {
            panic!("they are synced");
        };
        assert_eq!(lines[0].0, Duration::ZERO);
        assert_eq!(lines[1].0, Duration::from_millis(1500));
        assert_eq!(line_at(&lines, Duration::from_millis(1499)), Some(0));
        assert_eq!(line_at(&lines, Duration::from_secs(9)), Some(1));
    }

    #[test]
    fn lyrics_without_times_are_plain_text_and_none_are_none() {
        let list = lyrics_list(
            r#"{"structuredLyrics":[{"lang":"en","synced":false,"line":[{"value":"one"},{"value":"two"}]}]}"#,
        );
        assert_eq!(words(&list), Words::Plain("one\ntwo".into()));
        assert_eq!(words(&lyrics_list("{}")), Words::None);
        assert_eq!(
            line_at(&[(Duration::from_secs(1), "x".into())], Duration::ZERO),
            None
        );
    }

    #[test]
    fn a_movement_is_headed_by_its_work() {
        let queue = Queue::new(vec![movement(1), movement(2)]);
        let heading = heading(&queue, 1).unwrap();
        assert_eq!(heading.title, "Sonata");
        assert_eq!(heading.part, "Part 2 · 2 of 2");
        assert!(heading.is_work && !heading.is_live && !heading.is_loved);
    }
}
