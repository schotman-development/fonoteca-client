//! The logos of directory stations kept as files, because the pages draw pictures from paths.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use radiobrowser::Station;

use crate::next::server::covers::{self, Covers};

/// A station's host can hang; its tile then stays without a logo until the next look.
const LOGO_WAIT: Duration = Duration::from_secs(3);
/// Keeps a logo's file apart from the server's covers, whose ids it could equal.
const KEY_PREFIX: &str = "radio-logo:";

/// Points each station's `favicon` at the file its logo is kept in, and says which logos are not
/// kept yet, by their address.
pub fn localize(covers: &Covers, stations: &mut [Station]) -> Vec<(String, PathBuf)> {
    let mut missing = Vec::new();
    for station in stations
        .iter_mut()
        .filter(|station| !station.favicon.is_empty())
    {
        let path = covers.path_of(&format!("{KEY_PREFIX}{}", station.favicon));
        if !path.exists() {
            missing.push((station.favicon.clone(), path.clone()));
        }
        station.favicon = path.display().to_string();
    }
    missing
}

pub async fn keep(directory: &Arc<radiobrowser::Client>, missing: Vec<(String, PathBuf)>) {
    let jobs: Vec<_> = missing
        .into_iter()
        .map(|(address, path)| tokio::spawn(fetch(directory.clone(), address, path)))
        .collect();
    for job in jobs {
        job.await.expect("fetching a logo does not panic");
    }
}

/// A logo that fails stays missing and is asked for again at the next look.
async fn fetch(directory: Arc<radiobrowser::Client>, address: String, path: PathBuf) {
    let logo = tokio::time::timeout(LOGO_WAIT, directory.logo(&address)).await;
    let Ok(Ok(Some(bytes))) = logo else { return };
    let written = tokio::task::spawn_blocking(move || covers::write(&path, &bytes))
        .await
        .expect("writing a logo does not panic");
    if let Err(error) = written {
        eprintln!("The logo {address} wasn't kept: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::covers;

    fn station(favicon: &str) -> Station {
        Station {
            favicon: favicon.into(),
            ..Station::default()
        }
    }

    #[test]
    fn a_logo_is_looked_for_in_its_file_and_one_without_an_address_is_left_alone() {
        let covers = covers();
        let mut stations = [station("https://radio.example/logo.png"), station("")];
        let missing = localize(&covers, &mut stations);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].0, "https://radio.example/logo.png");
        assert_eq!(stations[0].favicon, missing[0].1.display().to_string());
        assert!(stations[0].favicon.ends_with(".png"));
        assert_eq!(stations[1].favicon, "");
    }
}
