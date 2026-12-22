//! The features of the app. Each owns its routes and its page global.

mod account;
mod album;
#[cfg(test)]
mod album_tests;
mod albums;
mod artist;
mod artists;
#[cfg(test)]
mod artists_tests;
mod booklet;
#[cfg(test)]
mod collections_tests;
mod composer;
mod composers;
#[cfg(test)]
mod composers_tests;
mod composition;
mod compositions;
mod downloads;
mod folders;
mod genres;
#[cfg(test)]
mod gesture_tests;
mod history;
mod home;
#[cfg(test)]
mod home_tests;
mod hubs;
#[cfg(test)]
mod leftover_tests;
#[cfg(test)]
mod menu_tests;
mod onboarding;
#[cfg(test)]
mod onboarding_tests;
#[cfg(test)]
mod parity_tests;
mod player;
#[cfg(test)]
mod player_tests;
mod playlist;
mod playlists;
mod radio;
#[cfg(test)]
mod scroll_tests;
mod search;
#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod selection_tests;
#[cfg(test)]
mod server_state_tests;
mod settings;
#[cfg(test)]
mod settings_tests;
pub mod shared;
mod smart_playlist;
#[cfg(test)]
mod smart_playlist_tests;
#[cfg(test)]
mod sweep_tests;
// The browser has no sound processing of its own: the EQ, its presets and OPRA are native only.
#[cfg(not(target_family = "wasm"))]
mod sound;
mod tags;
mod tracks;
#[cfg(test)]
mod tracks_tests;

use std::rc::Rc;

use crate::next::feature::Features;
use crate::next::pages::shared::sidebar::Sidebar;
use crate::next::pages::shared::smart_start::SmartStart;
use crate::next::player_bar::PlayerBar;

pub fn all() -> Features {
    let sidebar = Rc::new(Sidebar::default());
    let smart_start = SmartStart::default();
    vec![
        Rc::new(home::Home::new()),
        Rc::new(hubs::Hubs),
        Rc::new(search::Search::new()),
        Rc::new(albums::Albums::new()),
        Rc::new(album::AlbumDetail::new()),
        Rc::new(booklet::Booklet::new()),
        Rc::new(artists::Artists::new()),
        Rc::new(artist::ArtistDetail::new()),
        Rc::new(composers::Composers::new()),
        Rc::new(composer::ComposerDetail::new()),
        Rc::new(compositions::Compositions::new()),
        Rc::new(composition::CompositionDetail::new()),
        Rc::new(genres::Genres::new()),
        Rc::new(tags::Tags::new()),
        Rc::new(folders::Folders::new()),
        Rc::new(tracks::Tracks::new(smart_start.clone())),
        Rc::new(playlists::Playlists::new(sidebar.clone())),
        Rc::new(playlist::PlaylistDetail::new(sidebar.clone())),
        Rc::new(smart_playlist::SmartPlaylist::new(
            sidebar.clone(),
            smart_start,
        )),
        Rc::new(history::History::new()),
        Rc::new(radio::Radio::new()),
        Rc::new(downloads::Downloads::new()),
        Rc::new(settings::Settings::new()),
        #[cfg(not(target_family = "wasm"))]
        Rc::new(sound::Sound::new()),
        Rc::new(account::Account::new()),
        Rc::new(onboarding::Onboarding::new(sidebar.clone())),
        Rc::new(player::Player::new()),
        Rc::new(PlayerBar::new()),
    ]
}
