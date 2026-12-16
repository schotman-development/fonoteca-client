//! Invented albums and playlists, so the app runs without a server.

mod album;
mod artist;
mod composer;
mod downloads;
mod folders;
mod genres;
mod history;
mod home;
mod lyrics;
mod onboarding;
mod playback;
mod playlists;
mod radio;
mod search;
mod settings;
mod tags;
mod tracks;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use opensubsonic::Child;

use crate::next::player::{Notice, Now, Player, QueuePlace};
use crate::next::source::{Album, Reply, Source};
use crate::next::transport::{Transport, length_of};
use crate::radio::Station;

const COVER_DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/samples");
const COVER_COUNT: usize = 4;

// Title, artist, year, genre, plays, favorite.
const ALBUMS: [(&str, &str, u16, &str, u32, bool); 31] = [
    ("Salt Meridian", "Ines Valcourt", 2019, "Jazz", 41, true),
    (
        "Paper Lanterns",
        "The Harbour Lights",
        2016,
        "Indie",
        12,
        false,
    ),
    (
        "Low Tide Hours",
        "Tomas Reyes Quartet",
        2021,
        "Jazz",
        66,
        true,
    ),
    ("Glass Orchard", "Mara Eklund", 2023, "Folk", 8, false),
    (
        "Night Train to Lisbon",
        "Ferro & Vale",
        2014,
        "Fado",
        23,
        false,
    ),
    (
        "The Quiet Engine",
        "Oskar Brandt",
        2020,
        "Electronic",
        57,
        true,
    ),
    ("Copper Rain", "Wren Callaway", 2018, "Folk", 3, false),
    ("Hollow Crown", "Lyra Voss", 2022, "Rock", 35, false),
    ("Slow Bloom", "Ines Valcourt", 2017, "Jazz", 29, false),
    ("Understory", "Mara Eklund", 2021, "Folk", 14, false),
    (
        "Parallel Lines of Light",
        "Oskar Brandt",
        2024,
        "Electronic",
        72,
        true,
    ),
    (
        "Tin Roof Sundays",
        "The Harbour Lights",
        2013,
        "Indie",
        5,
        false,
    ),
    ("Cartographers", "Wren Callaway", 2020, "Folk", 18, false),
    ("Velvet Static", "Lyra Voss", 2015, "Rock", 44, false),
    (
        "Blue Hour Sessions",
        "Tomas Reyes Quartet",
        2018,
        "Jazz",
        31,
        true,
    ),
    ("Wintering", "Mara Eklund", 2019, "Folk", 9, false),
    ("Marble and Moss", "Ferro & Vale", 2022, "Fado", 16, false),
    ("Afterimage", "Oskar Brandt", 2016, "Electronic", 27, false),
    ("Small Hours", "Ines Valcourt", 2024, "Jazz", 11, false),
    (
        "The Long Way Round",
        "The Harbour Lights",
        2019,
        "Indie",
        38,
        true,
    ),
    ("Ember Season", "Lyra Voss", 2023, "Rock", 21, false),
    ("Lanternfish", "Wren Callaway", 2022, "Folk", 6, false),
    ("Dust Motes", "Tomas Reyes Quartet", 2015, "Jazz", 13, false),
    (
        "Orbit of Small Things",
        "Oskar Brandt",
        2018,
        "Electronic",
        48,
        false,
    ),
    ("Harvest Moon Waltz", "Mara Eklund", 2016, "Folk", 2, false),
    ("Saltwater Letters", "Ferro & Vale", 2018, "Fado", 19, true),
    (
        "Kite Weather",
        "The Harbour Lights",
        2021,
        "Indie",
        25,
        false,
    ),
    ("Iron Lace", "Lyra Voss", 2017, "Rock", 33, false),
    (
        "Rooms Without Doors",
        "Ines Valcourt",
        2020,
        "Jazz",
        52,
        false,
    ),
    ("Evergreen Static", "Wren Callaway", 2024, "Folk", 1, false),
    // The last one holds works, which the album page draws as the classical album.
    (
        "Overture and Two Symphonies",
        "Northern Chamber Orchestra",
        2022,
        "Classical",
        17,
        false,
    ),
];

const PLAYLISTS: [&str; 5] = [
    "Morning coffee",
    "Road trip",
    "Rainy Sunday",
    "Focus",
    "Late night",
];

#[derive(Default)]
pub struct Sample {
    radio: radio::SavedStations,
    downloads: downloads::Kept,
    settings: settings::Kept,
    tracks: tracks::Loved,
    album: album::Rated,
    artist: artist::Rated,
    composer: composer::Loved,
    tags: tags::Tagged,
    playlists: playlists::Playlists,
    onboarding: onboarding::Session,
    /// The motion cover every album has, where a test gave one.
    motion: Option<Vec<u8>>,
}

impl Sample {
    /// Signed in to a server that does not answer while the switch handed back is on.
    #[cfg(test)]
    pub fn unreachable() -> (Self, std::rc::Rc<std::cell::Cell<bool>>) {
        let sample = Self::default();
        let switch = sample.onboarding.is_unreachable.clone();
        switch.set(true);
        (sample, switch)
    }

    /// A library whose albums all move.
    #[cfg(test)]
    pub fn with_motion(motion: &[u8]) -> Self {
        Self {
            motion: Some(motion.to_vec()),
            ..Self::default()
        }
    }

    /// Signed out, with nothing connected.
    pub fn first_run() -> Self {
        Self {
            onboarding: onboarding::Session::signed_out(),
            settings: settings::Kept::unconnected(),
            ..Self::default()
        }
    }
}

impl Source for Sample {
    fn albums(&self) -> Reply<'_, Vec<Album>> {
        Box::pin(async { Ok(sample_albums()) })
    }
}

fn sample_albums() -> Vec<Album> {
    ALBUMS
        .iter()
        .enumerate()
        .map(
            |(index, &(title, artist, year, genre, plays, favorite))| Album {
                id: format!("sample-{index}"),
                title: title.to_string(),
                artist: artist.to_string(),
                year,
                genre: genre.to_string(),
                plays,
                added: index as u32,
                favorite,
                cover: cover_of(index),
                facts: None,
            },
        )
        .collect()
}

/// Every song of the library, album after album.
fn sample_songs() -> Vec<Child> {
    sample_albums()
        .iter()
        .enumerate()
        .flat_map(|(index, album)| tracks::songs_of(album, index))
        .collect()
}

const PEAK_COUNT: usize = 120;
/// Where the sample queue holds a work, close enough to the start to be in sight.
const WORK_PLACE: usize = 3;
const STATION_ARTIST: &str = "Radio";
const NOTHING_TO_COMPARE: &str = "Nothing to compare yet.";

/// Plays the sample albums in order without a sound: time passes as the clock says it does.
pub struct SamplePlayer {
    transport: RefCell<Transport>,
    last_heard_from: Cell<Instant>,
    sound: Cell<playback::Sound>,
    notice: Cell<Option<&'static str>>,
}

impl SamplePlayer {
    pub fn new() -> Self {
        let mut songs: Vec<Child> = ALBUMS
            .iter()
            .enumerate()
            .map(|(index, &(title, artist, ..))| Child {
                id: format!("sample-{index}"),
                title: title.to_string(),
                artist: Some(artist.to_string()),
                album: Some(title.to_string()),
                album_id: Some(format!("sample-{index}")),
                duration: Some(150 + 17 * index as i64 % 120),
                track: Some(index as i64),
                cover_art: Some(cover_of(index).display().to_string()),
                ..Child::default()
            })
            .collect();
        songs.splice(WORK_PLACE..WORK_PLACE, playback::work(cover_of(WORK_PLACE)));
        Self {
            transport: RefCell::new(Transport::new(songs)),
            last_heard_from: Cell::new(Instant::now()),
            notice: Cell::new(None),
            sound: Cell::default(),
        }
    }

    fn catch_up(&self) -> std::cell::RefMut<'_, Transport> {
        let mut transport = self.transport.borrow_mut();
        let now = Instant::now();
        transport.advance(now - self.last_heard_from.replace(now));
        transport
    }
}

impl Player for SamplePlayer {
    fn clear(&self) {
        *self.catch_up() = Transport::new(Vec::new());
    }

    fn play_songs(&self, songs: Vec<Child>, from: usize) {
        *self.catch_up() = Transport::playing_from(songs, from);
    }

    fn add_songs(&self, songs: Vec<Child>, place: QueuePlace) {
        self.catch_up().add(songs, place);
    }

    fn start_radio(&self, _link: String) {
        // The sample has no server to compare songs.
        self.notice.set(Some(NOTHING_TO_COMPARE));
    }

    fn take_notice(&self) -> Option<Notice> {
        self.notice.take().map(|text| Notice {
            is_error: false,
            text: text.into(),
        })
    }

    fn play_station(&self, station: &Station) {
        let mut transport = Transport::new(vec![Child {
            id: station.stream.clone(),
            title: station.name.clone(),
            artist: Some(STATION_ARTIST.into()),
            ..Child::default()
        }]);
        transport.play_pause();
        *self.catch_up() = transport;
    }

    fn now(&self) -> Option<Now> {
        let transport = self.catch_up();
        let song = transport.current()?;
        Some(Now {
            title: song.title.clone(),
            artist: song.artist.clone().unwrap_or_default(),
            cover: song.cover_art.as_deref().unwrap_or_default().into(),
            is_playing: transport.is_playing(),
            elapsed: transport.position(),
            length: length_of(song),
            // A live station has no length, so there is no wave to draw.
            peaks: song
                .duration
                .map(|_| peaks_of(song.track.unwrap_or(0) as usize))
                .unwrap_or_default(),
            is_shuffled: transport.is_shuffled(),
            repeat: transport.repeat(),
            output_icon: self.sound.get().output().icon,
            output_label: self.sound.get().output().name,
            volume_label: self.sound.get().volume_label(),
            volume_percent: self.sound.get().volume_percent(),
            is_muted: self.sound.get().is_muted(),
            is_remote_output: false,
            quality: self.sound.get().quality(),
        })
    }

    fn play_pause(&self) {
        self.catch_up().play_pause();
    }

    fn previous(&self) {
        self.catch_up().previous();
    }

    fn next(&self) {
        self.catch_up().next();
    }

    fn seek(&self, fraction: f32) {
        self.catch_up().seek(fraction);
    }

    fn toggle_shuffle(&self) {
        let mut transport = self.catch_up();
        let shuffled = !transport.is_shuffled();
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64);
        transport.set_shuffled(shuffled, seed);
    }

    fn cycle_repeat(&self) {
        self.catch_up().cycle_repeat();
    }
}

fn cover_of(index: usize) -> PathBuf {
    PathBuf::from(format!(
        "{COVER_DIRECTORY}/cover-{}.svg",
        index % COVER_COUNT + 1
    ))
}

/// A made-up waveform that differs from song to song.
fn peaks_of(index: usize) -> Vec<f32> {
    (0..PEAK_COUNT)
        .map(|step| {
            let slow = (step as f32 * 0.11 + index as f32).sin();
            let fast = (step as f32 * 0.9 + index as f32 * 2.0).sin();
            0.55 + 0.3 * slow * 0.5 + 0.15 * fast
        })
        .collect()
}
