//! The library's albums as the Albums page lists them.

use std::path::PathBuf;

use opensubsonic::{AlbumID3, AlbumListType, Client, ListOptions};

use crate::browse::{LIBRARY_AT_MOST, LIBRARY_AT_ONCE};
use crate::next::server::covers::Covers;
use crate::next::server::session::Session;
use crate::next::source::{Album, SourceError};

pub async fn all(session: &Session) -> Result<Vec<Album>, SourceError> {
    all_where(session, |_| true).await
}

/// The albums `wanted` says yes to. Their order of being added is among all albums, so it does not
/// depend on which are asked for.
pub async fn all_where(
    session: &Session,
    wanted: impl Fn(&AlbumID3) -> bool,
) -> Result<Vec<Album>, SourceError> {
    let entries = session.read(every_album).await?;
    let albums = albums_of(&entries, &session.covers);
    let (entries, albums): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .zip(albums)
        .filter(|(entry, _)| wanted(entry))
        .unzip();
    let covers = entries.iter().filter_map(|entry| entry.cover_art.clone());
    session.covers.keep(covers).await;
    Ok(albums)
}

/// Every album as the server lists it, which is what the genres' pictures are picked from.
pub async fn entries(session: &Session) -> Result<Vec<AlbumID3>, SourceError> {
    session.read(every_album).await
}

/// A page at a time, as servers cap what one answer holds.
async fn every_album(client: &Client) -> opensubsonic::Result<Vec<AlbumID3>> {
    let mut all = Vec::new();
    loop {
        let options = ListOptions {
            size: Some(LIBRARY_AT_ONCE),
            offset: Some(all.len() as u32),
            ..ListOptions::default()
        };
        let list = client
            .get_album_list2(&AlbumListType::AlphabeticalByName, &options)
            .await?;
        let is_last = (list.album.len() as u32) < LIBRARY_AT_ONCE;
        all.extend(list.album);
        if is_last || all.len() >= LIBRARY_AT_MOST {
            return Ok(all);
        }
    }
}

fn albums_of(entries: &[AlbumID3], covers: &Covers) -> Vec<Album> {
    let added = added_ranks(entries);
    entries
        .iter()
        .zip(added)
        .map(|(entry, added)| album_of(entry, added, covers))
        .collect()
}

pub(super) fn album_of(entry: &AlbumID3, added: u32, covers: &Covers) -> Album {
    Album {
        id: entry.id.clone(),
        title: entry.name.clone(),
        artist: entry
            .display_artist
            .clone()
            .or_else(|| entry.artist.clone())
            .unwrap_or_default(),
        year: entry
            .year
            .and_then(|year| u16::try_from(year).ok())
            .unwrap_or_default(),
        genre: entry.genre.clone().unwrap_or_default(),
        plays: entry
            .play_count
            .and_then(|plays| u32::try_from(plays).ok())
            .unwrap_or_default(),
        added,
        favorite: entry.starred.is_some(),
        cover: entry
            .cover_art
            .as_deref()
            .map_or_else(PathBuf::new, |id| covers.path_of(id)),
        facts: Some(Box::new(entry.clone())),
    }
}

/// Where each album stands in the order they were added, the latest highest. The server's dates
/// are ISO 8601 in one form, so they sort as text; equal ones keep the server's order.
fn added_ranks(entries: &[AlbumID3]) -> Vec<u32> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&first, &second| entries[first].created.cmp(&entries[second].created));
    let mut ranks = vec![0; entries.len()];
    for (rank, index) in order.into_iter().enumerate() {
        ranks[index] = rank as u32;
    }
    ranks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::{covers, fixture};
    use opensubsonic::AlbumList2;

    fn recorded_entries() -> Vec<AlbumID3> {
        let list: AlbumList2 = fixture("getAlbumList2.json", "albumList2");
        list.album
    }

    #[test]
    fn an_album_takes_what_the_page_sorts_and_filters_by() {
        let entries = recorded_entries();
        let albums = albums_of(&entries, &covers());
        let granite = albums
            .iter()
            .find(|album| album.title == "Granite")
            .unwrap();
        assert_eq!(granite.artist, "Ove Strand");
        assert_eq!(granite.year, 2015);
        assert_eq!(granite.genre, "Jazz");
        assert_eq!(granite.plays, 1);
        assert!(granite.favorite);
        let kitchen = albums
            .iter()
            .find(|album| album.title.starts_with("Kitchen"))
            .unwrap();
        assert_eq!(kitchen.plays, 0);
        assert!(!kitchen.favorite);
    }

    #[test]
    fn an_album_without_a_cover_has_no_path() {
        let mut entry = recorded_entries().remove(0);
        entry.cover_art = None;
        assert_eq!(album_of(&entry, 0, &covers()).cover, PathBuf::new());
    }

    #[test]
    fn a_cover_is_where_the_cache_keeps_it() {
        let entries = recorded_entries();
        let album = album_of(&entries[0], 0, &covers());
        assert_eq!(
            album.cover,
            covers().path_of(entries[0].cover_art.as_deref().unwrap())
        );
    }

    #[test]
    fn the_latest_added_album_ranks_highest() {
        let entries = recorded_entries();
        let ranks = added_ranks(&entries);
        let latest = (0..entries.len())
            .max_by_key(|&index| entries[index].created.clone())
            .unwrap();
        assert_eq!(ranks[latest], entries.len() as u32 - 1);
        let mut sorted = ranks.clone();
        sorted.sort();
        assert_eq!(sorted, (0..entries.len() as u32).collect::<Vec<_>>());
    }
}
