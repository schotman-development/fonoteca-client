//! Invented listens, spread back from now.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::next::sample::{Sample, sample_songs};
use crate::next::source::Reply;
use crate::next::source::history::{HistorySource, Listen};

const LISTENS: usize = 60;
const SECONDS_APART: i64 = 3 * 60 * 60 + 17 * 60;
/// Every such listen is of a song the library does not hold.
const ELSEWHERE_EVERY: usize = 9;

impl HistorySource for Sample {
    fn history(&self) -> Reply<'_, Vec<Listen>> {
        Box::pin(async {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_secs() as i64);
            let mut songs = sample_songs();
            self.tracks.mark(&mut songs);
            Ok((0..LISTENS)
                .map(|at| Listen {
                    song: songs[(at * 37 + 5) % songs.len()].clone(),
                    listened_at: now - 120 - at as i64 * SECONDS_APART,
                    in_library: at % ELSEWHERE_EVERY != ELSEWHERE_EVERY - 1,
                })
                .collect())
        })
    }
}
