//! Cover pictures kept as files, because the pages draw pictures from paths. The source hands out
//! the path a cover will be at, and fetches the files it does not have yet.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use opensubsonic::{Child, Client};

use crate::next::source::SourceError;

/// Big enough for the widest tile on a sharp screen; the smaller pictures are scaled down from it.
const COVER_PIXELS: u32 = 512;
const COVERS_AT_ONCE: usize = 6;
/// Covers a call waits for, so the first screenful has its pictures. The rest come in the
/// background and show from the next look, as a picture that is not there yet is not kept blank.
const COVERS_AWAITED: usize = 60;

#[derive(Clone)]
pub struct Covers {
    folder: PathBuf,
    client: Arc<Client>,
}

impl Covers {
    /// Covers of one account are kept apart, as ids of two servers may be the same.
    pub fn new(account: &str, client: Arc<Client>) -> Result<Self, SourceError> {
        let folder = crate::offline::folder()
            .ok_or_else(|| SourceError("There is no place on this device to keep covers.".into()))?
            .with_file_name("covers")
            .join(account);
        Ok(Self { folder, client })
    }

    /// Where the picture with the cover id `id` is, once it is fetched.
    pub fn path_of(&self, id: &str) -> PathBuf {
        let name: String = id.bytes().map(|byte| format!("{byte:02x}")).collect();
        self.folder.join(format!("{name}-{COVER_PIXELS}.png"))
    }

    /// Turns a cover id into the path of its file, and says which id it was. Navidrome says
    /// "no cover" with an empty id, which is none here.
    pub fn localize(&self, cover_art: &mut Option<String>) -> Option<String> {
        let id = cover_art.take().filter(|id| !id.is_empty())?;
        *cover_art = Some(self.path_of(&id).display().to_string());
        Some(id)
    }

    /// The inverse of `localize`, for what is kept or sent back with its cover id. Anything that
    /// is not one of this account's cover files stays as it is.
    pub fn delocalize(&self, cover_art: &mut Option<String>) {
        if let Some(id) = cover_art.as_deref().and_then(|path| self.id_at(path)) {
            *cover_art = Some(id);
        }
    }

    fn id_at(&self, path: &str) -> Option<String> {
        let relative = Path::new(path).strip_prefix(&self.folder).ok()?.to_str()?;
        let name = relative.strip_suffix(&format!("-{COVER_PIXELS}.png"))?;
        let bytes = (0..name.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(name.get(at..at + 2)?, 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        String::from_utf8(bytes).ok()
    }

    /// Makes the covers of `songs` files, and fetches those not kept yet.
    pub async fn keep_songs(&self, songs: &mut [Child]) {
        let ids: Vec<String> = songs
            .iter_mut()
            .filter_map(|song| self.localize(&mut song.cover_art))
            .collect();
        self.keep(ids).await;
    }

    /// Fetches the pictures of `ids` that are not kept yet.
    pub async fn keep(&self, ids: impl IntoIterator<Item = String>) {
        let mut seen = HashSet::new();
        let mut missing: Vec<String> = ids
            .into_iter()
            .filter(|id| seen.insert(id.clone()) && !self.path_of(id).exists())
            .collect();
        let later = missing.split_off(missing.len().min(COVERS_AWAITED));
        self.clone().fetch(missing).await;
        if !later.is_empty() {
            tokio::spawn(self.clone().fetch(later));
        }
    }

    pub fn forget(&self) -> io::Result<()> {
        match std::fs::remove_dir_all(&self.folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    async fn fetch(self, ids: Vec<String>) {
        for batch in ids.chunks(COVERS_AT_ONCE) {
            let jobs: Vec<_> = batch
                .iter()
                .map(|id| tokio::spawn(self.clone().fetch_one(id.clone())))
                .collect();
            for job in jobs {
                job.await.expect("fetching a cover does not panic");
            }
        }
    }

    /// A cover that fails stays missing, and is asked for again at the next look.
    async fn fetch_one(self, id: String) {
        let bytes = match self.client.get_cover_art(&id, Some(COVER_PIXELS)).await {
            Ok(bytes) => bytes,
            Err(error) => return eprintln!("The cover {id} wasn't fetched: {error}"),
        };
        let path = self.path_of(&id);
        let written = tokio::task::spawn_blocking(move || write(&path, &bytes))
            .await
            .expect("writing a cover does not panic");
        if let Err(error) = written {
            eprintln!("The cover {id} wasn't kept: {error}");
        }
    }
}

/// Kept as PNG whatever the server sends, as Slint finds a file's format by its extension. Written
/// beside it and moved over it, so a picture is never read half written.
pub fn write(
    path: &std::path::Path,
    bytes: &[u8],
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // A cover asked for twice at once is written twice, so each writer has its own partial file.
    let partial = path.with_extension(format!("{:?}.partial", std::thread::current().id()));
    image::load_from_memory(bytes)?.save_with_format(&partial, image::ImageFormat::Png)?;
    std::fs::rename(&partial, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::next::server::tests::covers;

    #[test]
    fn a_cover_file_gives_back_the_id_it_was_made_from() {
        let covers = covers();
        let mut cover_art = Some("al-4f/ü".to_owned());
        covers.localize(&mut cover_art);
        covers.delocalize(&mut cover_art);
        assert_eq!(cover_art.as_deref(), Some("al-4f/ü"));
        let mut elsewhere = Some("/somewhere/else.png".to_owned());
        covers.delocalize(&mut elsewhere);
        assert_eq!(elsewhere.as_deref(), Some("/somewhere/else.png"));
    }
}
