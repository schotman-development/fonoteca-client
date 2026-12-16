//! The playlists songs can be put in, for the "Add to playlist" line of a menu.

use opensubsonic::Playlist;

use crate::next::ctx::Ctx;
use crate::next::source::SourceError;

const NO_PLAYLIST: &str = "Make a playlist first, on the Playlists page.";

fn takes_songs(playlist: &Playlist) -> bool {
    playlist.readonly != Some(true) && playlist.smart != Some(true)
}

/// Never empty: where there is no playlist to add to, the error says what to do.
pub async fn playlist_targets(ctx: &Ctx) -> Result<Vec<Playlist>, SourceError> {
    let mut playlists = ctx.source.playlist_organization().await?.playlists;
    playlists.retain(takes_songs);
    if playlists.is_empty() {
        return Err(SourceError(NO_PLAYLIST.into()));
    }
    Ok(playlists)
}
