//! Where the app can be, and how the sidebar and bottom bar choose it.

use crate::next::ui::{BottomBarPage, Route, SidebarPage};

#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub route: Route,
    /// What the route is about, such as the id of the album that was opened.
    pub subject: Option<String>,
}

impl Place {
    pub fn of(route: Route) -> Self {
        Self {
            route,
            subject: None,
        }
    }

    pub fn about(route: Route, subject: impl Into<String>) -> Self {
        Self {
            route,
            subject: Some(subject.into()),
        }
    }
}

pub fn sidebar_destination(page: SidebarPage) -> Option<Route> {
    Some(match page {
        SidebarPage::Home => Route::Home,
        SidebarPage::Genres => Route::Genres,
        SidebarPage::Tags => Route::Tags,
        SidebarPage::Radio => Route::Radio,
        SidebarPage::History => Route::History,
        SidebarPage::Downloads => Route::Downloads,
        SidebarPage::Albums => Route::Albums,
        SidebarPage::Artists => Route::Artists,
        SidebarPage::Tracks => Route::Tracks,
        SidebarPage::Composers => Route::Composers,
        SidebarPage::Compositions => Route::Compositions,
        SidebarPage::Folders => Route::Folders,
        SidebarPage::Playlists => Route::Playlists,
        SidebarPage::None => return None,
    })
}

pub fn bottom_bar_destination(page: BottomBarPage) -> Option<Route> {
    Some(match page {
        BottomBarPage::Home => Route::Home,
        BottomBarPage::Browse => Route::Browse,
        BottomBarPage::Library => Route::Library,
        BottomBarPage::Settings => Route::Settings,
        BottomBarPage::None => return None,
    })
}

/// The screen this one is reached from, which the trail shows before it.
fn parent(route: Route) -> Option<Route> {
    Some(match route {
        Route::Album | Route::ClassicalAlbum => Route::Albums,
        Route::Booklet => Route::Album,
        Route::Artist => Route::Artists,
        Route::Composer => Route::Composers,
        Route::Composition => Route::Compositions,
        Route::Genre => Route::Genres,
        Route::Tag => Route::Tags,
        Route::Playlist | Route::SmartPlaylist => Route::Playlists,
        Route::RadioGenre => Route::Radio,
        Route::SettingLibrary
        | Route::SettingListenbrainz
        | Route::SettingAppearance
        | Route::SettingPlayback
        | Route::SettingDownloads
        | Route::SettingSound
        | Route::SettingHeadphones
        | Route::SettingLyrics => Route::Settings,
        Route::Queue | Route::Lyrics | Route::OutputDevices | Route::SignalPath => {
            Route::NowPlaying
        }
        _ => return None,
    })
}

/// How the trail names a screen.
pub fn title(route: Route) -> &'static str {
    match route {
        Route::Home => "Home",
        Route::Browse => "Browse",
        Route::Library => "Library",
        Route::Search => "Search",
        Route::Albums => "Albums",
        Route::Album => "Album",
        Route::ClassicalAlbum => "Album",
        Route::Booklet => "Booklet",
        Route::Artists => "Artists",
        Route::Artist => "Artist",
        Route::Composers => "Composers",
        Route::Composer => "Composer",
        Route::Compositions => "Compositions",
        Route::Composition => "Composition",
        Route::Genres => "Genres",
        Route::Genre => "Genre",
        Route::Tags => "Tags",
        Route::Tag => "Tag",
        Route::Folders => "Folders",
        Route::Tracks => "Tracks",
        Route::Playlists => "Playlists",
        Route::Playlist => "Playlist",
        Route::CreatedForYou => "Created for you",
        Route::SmartPlaylist => "Smart playlist",
        Route::History => "History",
        Route::Radio => "Radio",
        Route::RadioGenre => "Radio genre",
        Route::Downloads => "Downloads",
        Route::Settings => "Settings",
        Route::SettingLibrary => "Library",
        Route::SettingListenbrainz => "ListenBrainz",
        Route::SettingAppearance => "Appearance",
        Route::SettingPlayback => "Playback",
        Route::SettingDownloads => "Downloads",
        Route::SettingSound => "Sound",
        Route::SettingHeadphones => "Headphones",
        Route::SettingLyrics => "Lyrics",
        Route::Account => "Account",
        Route::NowPlaying => "Now playing",
        Route::Queue => "Queue",
        Route::Lyrics => "Lyrics",
        Route::OutputDevices => "Output devices",
        Route::SignalPath => "Signal path",
    }
}

/// The screens of the trail, from the first to `route` itself.
pub fn trail(route: Route) -> Vec<Route> {
    let mut trail = vec![route];
    while let Some(parent) = parent(trail[trail.len() - 1]) {
        trail.push(parent);
    }
    trail.reverse();
    trail
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sidebar_and_bottom_bar_lead_to_screens() {
        assert_eq!(
            sidebar_destination(SidebarPage::Albums),
            Some(Route::Albums)
        );
        assert_eq!(
            bottom_bar_destination(BottomBarPage::Library),
            Some(Route::Library)
        );
    }

    #[test]
    fn an_entry_that_is_nothing_leads_nowhere() {
        assert_eq!(sidebar_destination(SidebarPage::None), None);
        assert_eq!(bottom_bar_destination(BottomBarPage::None), None);
    }

    #[test]
    fn the_trail_leads_from_the_first_screen_to_this_one() {
        assert_eq!(trail(Route::Albums), [Route::Albums]);
        assert_eq!(
            trail(Route::Booklet),
            [Route::Albums, Route::Album, Route::Booklet]
        );
        assert_eq!(trail(Route::Queue), [Route::NowPlaying, Route::Queue]);
    }
}
