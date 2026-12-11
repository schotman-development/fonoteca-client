//! The Folders page without a window: the folders the filter leaves.

use crate::browse::filtered;
use crate::next::source::folders::MusicFolder;

/// The folders whose name has a word that starts with each word of `filter`.
pub fn passing(folders: &[MusicFolder], filter: &str) -> Vec<MusicFolder> {
    filtered(folders, filter, |folder| folder.name.clone())
        .into_iter()
        .map(|at| folders[at].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_matches_the_start_of_each_word() {
        let folders: Vec<_> = ["Mara Eklund", "Oskar Brandt"]
            .map(|name| MusicFolder {
                id: name.into(),
                name: name.into(),
            })
            .into();
        assert_eq!(passing(&folders, "ek ma"), folders[..1]);
        assert_eq!(passing(&folders, ""), folders);
    }
}
