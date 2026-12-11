//! What the sample listener played, rated and had made for them.

use std::cmp::Reverse;

use crate::next::sample::tracks::artist_id;
use crate::next::sample::{Sample, cover_of, sample_albums};
use crate::next::source::home::{CreatedPlaylist, HomeSource, Kind, Listening, Period, Ranked};
use crate::next::source::{Album, Reply};

const RANKING_LENGTH: usize = 10;
const SHELF_LENGTH: usize = 12;
/// A period holds this fraction of all the plays there ever were, as one part in so many.
const fn share_of(period: Period) -> u32 {
    match period {
        Period::Week => 20,
        Period::Month => 8,
        Period::Year => 2,
        Period::AllTime => 1,
    }
}

const CREATED: [(Kind, &str, &str); 3] = [
    (Kind::WeeklyJams, "Weekly Jams", "Week of 30 November"),
    (
        Kind::WeeklyExploration,
        "Weekly Exploration",
        "Week of 30 November",
    ),
    (Kind::DailyJams, "Daily Jams", "30 November"),
];

/// A made-up order of listening that differs from the order the albums were added in.
fn played_albums() -> Vec<Album> {
    let mut albums = sample_albums();
    albums.sort_by_key(|album| (album.added * 13 + 5) % 31);
    albums.truncate(SHELF_LENGTH);
    albums
}

/// The `RANKING_LENGTH` names with the most plays among `plays`, which may name one many times.
fn ranked(plays: impl Iterator<Item = Ranked>) -> Vec<Ranked> {
    let mut ranked: Vec<Ranked> = Vec::new();
    for play in plays {
        match ranked.iter_mut().find(|kept| kept.id == play.id) {
            Some(kept) => kept.plays += play.plays,
            None => ranked.push(play),
        }
    }
    ranked.sort_by_key(|entry| Reverse(entry.plays));
    ranked.truncate(RANKING_LENGTH);
    ranked
}

fn listening(period: Period) -> Listening {
    let albums = sample_albums();
    let plays = |album: &Album| album.plays.div_ceil(share_of(period));
    Listening {
        albums: ranked(albums.iter().map(|album| Ranked {
            id: album.id.clone(),
            title: album.title.clone(),
            detail: album.artist.clone(),
            plays: plays(album),
            cover: album.cover.clone(),
        })),
        artists: ranked(albums.iter().map(|album| Ranked {
            id: artist_id(&album.artist),
            title: album.artist.clone(),
            detail: String::new(),
            plays: plays(album),
            cover: album.cover.clone(),
        })),
        genres: ranked(albums.iter().map(|album| Ranked {
            id: album.genre.clone(),
            title: album.genre.clone(),
            detail: String::new(),
            plays: plays(album),
            cover: Default::default(),
        })),
    }
}

impl HomeSource for Sample {
    fn played_albums(&self) -> Reply<'_, Vec<Album>> {
        Box::pin(async { Ok(played_albums()) })
    }

    fn top_rated_albums(&self) -> Reply<'_, Vec<Album>> {
        Box::pin(async {
            let mut albums = sample_albums();
            albums.retain(|album| album.favorite);
            albums.truncate(SHELF_LENGTH);
            Ok(albums)
        })
    }

    fn listening(&self, period: Period) -> Reply<'_, Listening> {
        Box::pin(async move { Ok(listening(period)) })
    }

    fn created_for_you(&self) -> Reply<'_, Vec<CreatedPlaylist>> {
        Box::pin(async {
            Ok(CREATED
                .iter()
                .enumerate()
                .map(|(index, &(kind, title, detail))| CreatedPlaylist {
                    kind,
                    title: title.into(),
                    detail: detail.into(),
                    cover: cover_of(index),
                })
                .collect())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ranking_adds_up_each_artist_and_puts_the_most_played_first() {
        let artists = listening(Period::AllTime).artists;
        assert!(
            artists
                .windows(2)
                .all(|pair| pair[0].plays >= pair[1].plays)
        );
        let mut ids: Vec<_> = artists.iter().map(|artist| &artist.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), artists.len());
    }

    #[test]
    fn a_shorter_period_holds_fewer_plays() {
        let week = listening(Period::Week).albums[0].plays;
        assert!(week < listening(Period::AllTime).albums[0].plays);
    }
}
