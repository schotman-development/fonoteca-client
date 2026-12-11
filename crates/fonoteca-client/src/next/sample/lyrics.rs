//! Invented lyrics. Which kind a sample song has depends on its place, so that every state of the
//! lyrics page can be seen by skipping through the queue.

use opensubsonic::{Child, Line, LyricsList, StructuredLyrics};

use crate::next::sample::Sample;
use crate::next::source::lyrics::LyricsSource;
use crate::next::source::{Reply, SourceError};

const WORDS: [&str; 8] = [
    "The harbour keeps its lights on low",
    "and every rope is wet with salt",
    "I counted boats until the dawn",
    "and none of them was calling home",
    "So draw the line across the water",
    "meridian of silver, thin and cold",
    "whatever side of it you wake on",
    "the other one is where you go",
];
const MILLISECONDS_BETWEEN_LINES: f64 = 12_000.0;

impl LyricsSource for Sample {
    fn lyrics<'a>(&'a self, song: &'a Child) -> Reply<'a, LyricsList> {
        let kind = song.track.unwrap_or_default() % 4;
        Box::pin(async move {
            match kind {
                0 => Ok(sample_lyrics(true)),
                1 => Ok(sample_lyrics(false)),
                2 => Ok(LyricsList {
                    structured_lyrics: Vec::new(),
                }),
                _ => Err(SourceError("The sample server has no answer.".into())),
            }
        })
    }
}

fn sample_lyrics(synced: bool) -> LyricsList {
    let line = (0..)
        .zip(WORDS)
        .map(|(place, words): (u32, _)| Line {
            start: synced.then_some(f64::from(place) * MILLISECONDS_BETWEEN_LINES),
            value: words.into(),
        })
        .collect();
    LyricsList {
        structured_lyrics: vec![StructuredLyrics {
            lang: "en".into(),
            synced,
            line,
            display_artist: None,
            display_title: None,
            offset: None,
            kind: None,
            agents: Vec::new(),
            cue_line: Vec::new(),
        }],
    }
}
