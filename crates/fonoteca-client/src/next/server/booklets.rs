//! The booklet of an album, on servers with Fonoteca's booklets. The pages show the album's first
//! one, as the pages of a PDF or the one picture of an artwork.

use std::path::PathBuf;

use opensubsonic::{Booklet, FONOTECA_BOOKLETS};

use crate::next::server::covers;
use crate::next::server::session::{Session, failed};
use crate::next::source::SourceError;

/// Wide enough for a page to fill a large window; the server draws it at this size.
const PAGE_PIXELS: u32 = 1600;

pub async fn first_of(session: &Session, album: &str) -> Result<Option<Booklet>, SourceError> {
    if !session.client.supports(FONOTECA_BOOKLETS) {
        return Ok(None);
    }
    let album = album.to_owned();
    let booklets = session
        .read(async move |client| client.get_album_booklets(&album).await)
        .await?;
    Ok(booklets.item.into_iter().next())
}

async fn booklet_of(session: &Session, album: &str) -> Result<Booklet, SourceError> {
    first_of(session, album)
        .await?
        .ok_or_else(|| SourceError(format!("The album {album} has no booklet.")))
}

pub async fn page_count(session: &Session, album: &str) -> Result<usize, SourceError> {
    let booklet = booklet_of(session, album).await?;
    Ok(booklet.pages.unwrap_or(1) as usize)
}

/// The picture of page `number`, counted from 0, kept as a file beside the covers.
pub async fn page(session: &Session, album: &str, number: usize) -> Result<PathBuf, SourceError> {
    let path = session
        .covers
        .path_of(&format!("booklet:{album}:{number}:{PAGE_PIXELS}"));
    if path.exists() {
        return Ok(path);
    }
    let booklet = booklet_of(session, album).await?;
    let page = u32::try_from(number + 1).map_err(|error| SourceError(error.to_string()))?;
    let bytes = session
        .client
        .get_booklet_page(&booklet.id, page, Some(PAGE_PIXELS))
        .await
        .map_err(failed)?;
    let kept = path.clone();
    tokio::task::spawn_blocking(move || covers::write(&kept, &bytes))
        .await
        .expect("keeping a booklet page does not panic")
        .map_err(|error| SourceError(format!("The booklet page couldn't be kept: {error}")))?;
    Ok(path)
}
