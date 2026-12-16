//! The booklets of an album, on servers with Fonoteca's booklets, shelved as the old app does: each
//! document on its own and all the scanned pictures as one.

use std::path::PathBuf;

use opensubsonic::FONOTECA_BOOKLETS;

use crate::browse::booklets::entry::{self, Entry};
use crate::next::server::covers;
use crate::next::server::session::{Session, failed};
use crate::next::source::SourceError;

/// Wide enough for a page to fill a large window; the server draws it at this size.
const PAGE_PIXELS: u32 = 1600;

pub async fn entries(session: &Session, album: &str) -> Result<Vec<Entry>, SourceError> {
    if !session.client.supports(FONOTECA_BOOKLETS) {
        return Ok(Vec::new());
    }
    let album = album.to_owned();
    let booklets = session
        .read(async move |client| client.get_album_booklets(&album).await)
        .await?;
    Ok(entry::shelf(booklets.item))
}

/// What the menu of the booklets calls one of them.
pub fn label(entry: &Entry) -> String {
    match entry.caption().as_str() {
        "" => entry.title().to_owned(),
        caption => format!("{} · {caption}", entry.title()),
    }
}

async fn entry_of(session: &Session, album: &str, at: usize) -> Result<Entry, SourceError> {
    entries(session, album)
        .await?
        .into_iter()
        .nth(at)
        .ok_or_else(|| SourceError(format!("The album {album} has no booklet.")))
}

pub async fn page_count(session: &Session, album: &str, at: usize) -> Result<usize, SourceError> {
    let entry = entry_of(session, album, at).await?;
    Ok(entry.page_count().unwrap_or(1) as usize)
}

/// The picture of page `number`, counted from 0, kept as a file beside the covers.
pub async fn page(
    session: &Session,
    album: &str,
    at: usize,
    number: usize,
) -> Result<PathBuf, SourceError> {
    let entry = entry_of(session, album, at).await?;
    let page = u32::try_from(number + 1).map_err(|error| SourceError(error.to_string()))?;
    if entry.page_count().is_some_and(|count| page > count) {
        return Err(SourceError(format!("The booklet has no page {page}.")));
    }
    let (booklet, page) = entry.source(page);
    let path = session
        .covers
        .path_of(&format!("booklet:{booklet}:{page}:{PAGE_PIXELS}"));
    if path.exists() {
        return Ok(path);
    }
    let bytes = session
        .client
        .get_booklet_page(booklet, page, Some(PAGE_PIXELS))
        .await
        .map_err(failed)?;
    let kept = path.clone();
    tokio::task::spawn_blocking(move || covers::write(&kept, &bytes))
        .await
        .expect("keeping a booklet page does not panic")
        .map_err(|error| SourceError(format!("The booklet page couldn't be kept: {error}")))?;
    Ok(path)
}
