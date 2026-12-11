//! How much the library holds, which Home and the phone's hub pages say.

use crate::next::ctx::Ctx;
use crate::next::source::{Album, SourceError};

pub struct Counted {
    pub albums: Vec<Album>,
    pub artists: Vec<opensubsonic::ArtistID3>,
    pub tracks: usize,
    pub composers: usize,
    pub compositions: usize,
}

pub async fn count_library(ctx: &Ctx) -> Result<Counted, SourceError> {
    Ok(Counted {
        albums: ctx.source.albums().await?,
        artists: ctx.source.artists().await?,
        tracks: ctx.source.tracks().await?.len(),
        composers: ctx.source.composers().await?.len(),
        compositions: ctx.source.compositions(None).await?.len(),
    })
}
