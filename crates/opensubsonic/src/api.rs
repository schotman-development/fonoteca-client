//! One method per OpenSubsonic call, grouped as on
//! <https://opensubsonic.netlify.app/docs/opensubsonic-api/>.

use std::sync::atomic::Ordering::Relaxed;

use serde_json::Value;

#[cfg(not(target_family = "wasm"))]
use crate::Stream;
use crate::model::*;
use crate::{Client, Error, Params, Result, ServerInfo};

/// The extension with `getSonicSimilarTracks` and `findSonicPath`.
pub const SONIC_SIMILARITY: &str = "sonicSimilarity";

/// Fonoteca's extension with `getAlbumBooklets`, `getBookletFile` and
/// `getBookletPage`.
pub const FONOTECA_BOOKLETS: &str = "fonotecaBooklets";

/// Fonoteca's extension with `getArtistRelations` and `getArtistCovers`.
pub const FONOTECA_ARTIST_RELATIONS: &str = "fonotecaArtistRelations";

/// Which albums `getAlbumList` and `getAlbumList2` return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlbumListType {
    Random,
    Newest,
    Highest,
    Frequent,
    Recent,
    AlphabeticalByName,
    AlphabeticalByArtist,
    Starred,
    /// Albums from `from` to `to`, inclusive. With `from` later than `to` the
    /// list runs newest first.
    ByYear {
        from: i32,
        to: i32,
    },
    ByGenre(String),
}

impl AlbumListType {
    fn params(&self, params: Params) -> Params {
        let name = match self {
            AlbumListType::Random => "random",
            AlbumListType::Newest => "newest",
            AlbumListType::Highest => "highest",
            AlbumListType::Frequent => "frequent",
            AlbumListType::Recent => "recent",
            AlbumListType::AlphabeticalByName => "alphabeticalByName",
            AlbumListType::AlphabeticalByArtist => "alphabeticalByArtist",
            AlbumListType::Starred => "starred",
            AlbumListType::ByYear { from, to } => {
                return params
                    .req("type", "byYear")
                    .req("fromYear", from)
                    .req("toYear", to);
            }
            AlbumListType::ByGenre(genre) => {
                return params.req("type", "byGenre").req("genre", genre);
            }
        };
        params.req("type", name)
    }
}

/// Paging and folder filter for album lists and `getSongsByGenre`. Left
/// `None`, the server's defaults apply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListOptions<'a> {
    /// How many to return: 10 by default, at most 500.
    pub size: Option<u32>,
    pub offset: Option<u32>,
    /// Only items in this music folder, see [`Client::get_music_folders`].
    pub music_folder_id: Option<&'a str>,
}

/// Filters for [`Client::get_random_songs`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RandomSongsOptions<'a> {
    /// How many to return: 10 by default, at most 500.
    pub size: Option<u32>,
    pub genre: Option<&'a str>,
    /// Songs from this year or later.
    pub from_year: Option<i32>,
    /// Songs from this year or earlier.
    pub to_year: Option<i32>,
    pub music_folder_id: Option<&'a str>,
}

/// Paging for `search2` and `search3`. Each count defaults to 20.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchOptions<'a> {
    pub artist_count: Option<u32>,
    pub artist_offset: Option<u32>,
    pub album_count: Option<u32>,
    pub album_offset: Option<u32>,
    pub song_count: Option<u32>,
    pub song_offset: Option<u32>,
    pub music_folder_id: Option<&'a str>,
}

impl SearchOptions<'_> {
    fn params(&self, params: Params) -> Params {
        params
            .opt("artistCount", self.artist_count)
            .opt("artistOffset", self.artist_offset)
            .opt("albumCount", self.album_count)
            .opt("albumOffset", self.album_offset)
            .opt("songCount", self.song_count)
            .opt("songOffset", self.song_offset)
            .opt("musicFolderId", self.music_folder_id)
    }
}

/// Changes for [`Client::update_playlist`]. Whatever is left `None` or empty
/// stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistUpdate<'a> {
    pub name: Option<&'a str>,
    pub comment: Option<&'a str>,
    /// Whether all users can see the playlist.
    pub public: Option<bool>,
    pub song_ids_to_add: &'a [&'a str],
    /// Positions in the playlist, starting at 0.
    pub song_indexes_to_remove: &'a [u32],
}

/// Changes for [`Client::update_playlist_folder`]. Whatever is left `None`
/// stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistFolderUpdate<'a> {
    pub name: Option<&'a str>,
    /// The new parent folder; `Some("")` moves the folder to the root.
    pub parent_id: Option<&'a str>,
    /// New position among siblings.
    pub sort_order: Option<i64>,
}

/// Changes for [`Client::update_tag`]. Whatever is left `None` or empty stays
/// as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagUpdate<'a> {
    pub name: Option<&'a str>,
    /// The tag to put it under; `Some("")` moves it to the root.
    pub parent_id: Option<&'a str>,
    pub song_ids_to_add: &'a [&'a str],
    /// Takes the tag off these songs, not the tags under it.
    pub song_ids_to_remove: &'a [&'a str],
}

/// What a user may do, for [`Client::create_user`] and [`Client::update_user`].
/// `None` leaves a role at the server's default for a new user (admin, jukebox,
/// download, upload, cover art, comment, podcast, share and video conversion
/// off; settings and stream on), or as it is. The playlist role is left out:
/// "Since 1.8.0, changing this role has no effect."
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roles {
    /// Whether the user is administrator.
    pub admin: Option<bool>,
    /// Whether the user is allowed to change personal settings and password.
    pub settings: Option<bool>,
    /// Whether the user is allowed to play files.
    pub stream: Option<bool>,
    /// Whether the user is allowed to play files in jukebox mode.
    pub jukebox: Option<bool>,
    /// Whether the user is allowed to download files.
    pub download: Option<bool>,
    /// Whether the user is allowed to upload files.
    pub upload: Option<bool>,
    /// Whether the user is allowed to change cover art and tags.
    pub cover_art: Option<bool>,
    /// Whether the user is allowed to create and edit comments and ratings.
    pub comment: Option<bool>,
    /// Whether the user is allowed to administrate Podcasts.
    pub podcast: Option<bool>,
    /// Whether the user is allowed to share files with anyone.
    pub share: Option<bool>,
    /// Whether the user is allowed to start video conversions.
    pub video_conversion: Option<bool>,
}

impl Roles {
    fn params(&self, params: Params) -> Params {
        params
            .opt("adminRole", self.admin)
            .opt("settingsRole", self.settings)
            .opt("streamRole", self.stream)
            .opt("jukeboxRole", self.jukebox)
            .opt("downloadRole", self.download)
            .opt("uploadRole", self.upload)
            .opt("coverArtRole", self.cover_art)
            .opt("commentRole", self.comment)
            .opt("podcastRole", self.podcast)
            .opt("shareRole", self.share)
            .opt("videoConversionRole", self.video_conversion)
    }
}

/// Changes to a user for [`Client::update_user`]; `None` and empty leave a
/// field as it is.
#[derive(Debug, Clone, Default)]
pub struct UserUpdate<'a> {
    pub password: Option<&'a str>,
    pub email: Option<&'a str>,
    pub roles: Roles,
    /// IDs of the music folders the user is allowed access to.
    pub music_folder_ids: &'a [i64],
    /// The maximum bit rate (in Kbps) for the user: 0 (no limit), 32, 40, 48,
    /// 56, 64, 80, 96, 112, 128, 160, 192, 224, 256 or 320.
    pub max_bit_rate: Option<u32>,
}

/// An internet radio station to add or change.
#[derive(Debug, Clone)]
pub struct RadioStation<'a> {
    pub name: &'a str,
    pub stream_url: &'a str,
    pub homepage_url: Option<&'a str>,
}

impl Client {
    // System

    /// Checks that the server answers and the credentials work, and returns
    /// what the server says about itself.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/ping/>
    pub async fn ping(&self) -> Result<ServerInfo> {
        let response = self.json("ping", &Params::new()).await?;
        Ok(serde_json::from_value(Value::Object(response))?)
    }

    /// Details about the server's software license.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getlicense/>
    pub async fn get_license(&self) -> Result<License> {
        self.call("getLicense", Params::new(), "license").await
    }

    /// The OpenSubsonic extensions the server supports. Sent without
    /// credentials, which servers must accept. Call it first: when `formPost`
    /// is among them, every later call from this client is sent as a form
    /// POST, which keeps credentials out of URLs.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getopensubsonicextensions/>
    pub async fn get_open_subsonic_extensions(&self) -> Result<Vec<OpenSubsonicExtension>> {
        let extensions: Vec<OpenSubsonicExtension> = self
            .call(
                "getOpenSubsonicExtensions",
                Params::new(),
                "openSubsonicExtensions",
            )
            .await?;
        self.form_post
            .store(extensions.iter().any(|e| e.name == "formPost"), Relaxed);
        if let Ok(mut listed) = self.extensions.lock() {
            *listed = extensions.clone();
        }
        Ok(extensions)
    }

    /// The user an API key belongs to. Needs `apiKeyAuthentication`.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/tokeninfo/>
    pub async fn token_info(&self) -> Result<TokenInfo> {
        self.call("tokenInfo", Params::new(), "tokenInfo").await
    }

    // Browsing

    /// The top-level music folders.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getmusicfolders/>
    pub async fn get_music_folders(&self) -> Result<MusicFolders> {
        self.call("getMusicFolders", Params::new(), "musicFolders")
            .await
    }

    /// All artists by file structure, indexed by letter. With
    /// `if_modified_since` (milliseconds since 1970), `None` means nothing
    /// changed since then.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getindexes/>
    pub async fn get_indexes(
        &self,
        music_folder_id: Option<&str>,
        if_modified_since: Option<i64>,
    ) -> Result<Option<Indexes>> {
        let params = Params::new()
            .opt("musicFolderId", music_folder_id)
            .opt("ifModifiedSince", if_modified_since);
        self.call("getIndexes", params, "indexes").await
    }

    /// The files and folders in a music directory, by file structure.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getmusicdirectory/>
    pub async fn get_music_directory(&self, id: &str) -> Result<Directory> {
        self.call(
            "getMusicDirectory",
            Params::new().req("id", id),
            "directory",
        )
        .await
    }

    /// All genres, with song and album counts.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getgenres/>
    pub async fn get_genres(&self) -> Result<Genres> {
        self.call("getGenres", Params::new(), "genres").await
    }

    /// All artists by ID3 tags, indexed by letter.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getartists/>
    pub async fn get_artists(&self, music_folder_id: Option<&str>) -> Result<ArtistsID3> {
        self.call(
            "getArtists",
            Params::new().opt("musicFolderId", music_folder_id),
            "artists",
        )
        .await
    }

    /// An artist with their albums, by ID3 tags.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getartist/>
    pub async fn get_artist(&self, id: &str) -> Result<ArtistWithAlbumsID3> {
        self.call("getArtist", Params::new().req("id", id), "artist")
            .await
    }

    /// An album with its songs, by ID3 tags.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getalbum/>
    pub async fn get_album(&self, id: &str) -> Result<AlbumID3WithSongs> {
        self.call("getAlbum", Params::new().req("id", id), "album")
            .await
    }

    /// One song.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getsong/>
    pub async fn get_song(&self, id: &str) -> Result<Child> {
        self.call("getSong", Params::new().req("id", id), "song")
            .await
    }

    /// Biography, images and similar artists, by file structure. `id` is an
    /// artist, album or song; `count` caps similar artists (default 20);
    /// `include_not_present` adds similar artists missing from the library.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getartistinfo/>
    pub async fn get_artist_info(
        &self,
        id: &str,
        count: Option<u32>,
        include_not_present: Option<bool>,
    ) -> Result<ArtistInfo> {
        let params = Params::new()
            .req("id", id)
            .opt("count", count)
            .opt("includeNotPresent", include_not_present);
        self.call("getArtistInfo", params, "artistInfo").await
    }

    /// Like [`Client::get_artist_info`], by ID3 tags.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getartistinfo2/>
    pub async fn get_artist_info2(
        &self,
        id: &str,
        count: Option<u32>,
        include_not_present: Option<bool>,
    ) -> Result<ArtistInfo2> {
        let params = Params::new()
            .req("id", id)
            .opt("count", count)
            .opt("includeNotPresent", include_not_present);
        self.call("getArtistInfo2", params, "artistInfo2").await
    }

    /// Album notes and images. `id` is an album or song.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getalbuminfo/>
    pub async fn get_album_info(&self, id: &str) -> Result<AlbumInfo> {
        self.call("getAlbumInfo", Params::new().req("id", id), "albumInfo")
            .await
    }

    /// Like [`Client::get_album_info`], by ID3 tags.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getalbuminfo2/>
    pub async fn get_album_info2(&self, id: &str) -> Result<AlbumInfo> {
        self.call("getAlbumInfo2", Params::new().req("id", id), "albumInfo")
            .await
    }

    /// Random songs by the artist and similar artists. `id` is an artist,
    /// album or song; `count` defaults to 50.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getsimilarsongs/>
    pub async fn get_similar_songs(&self, id: &str, count: Option<u32>) -> Result<SimilarSongs> {
        let songs: Option<SimilarSongs> = self
            .call(
                "getSimilarSongs",
                Params::new().req("id", id).opt("count", count),
                "similarSongs",
            )
            .await?;
        Ok(songs.unwrap_or_default())
    }

    /// Like [`Client::get_similar_songs`], by ID3 tags. `id` is an artist.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getsimilarsongs2/>
    pub async fn get_similar_songs2(&self, id: &str, count: Option<u32>) -> Result<SimilarSongs2> {
        let songs: Option<SimilarSongs2> = self
            .call(
                "getSimilarSongs2",
                Params::new().req("id", id).opt("count", count),
                "similarSongs2",
            )
            .await?;
        Ok(songs.unwrap_or_default())
    }

    /// Top songs of the artist with this name. `count` defaults to 50.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/gettopsongs/>
    pub async fn get_top_songs(&self, artist: &str, count: Option<u32>) -> Result<TopSongs> {
        self.call(
            "getTopSongs",
            Params::new().req("artist", artist).opt("count", count),
            "topSongs",
        )
        .await
    }

    /// Top songs of the artist with this ID. Needs `topSongsByArtistId`.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/gettopsongs/>
    pub async fn get_top_songs_by_artist_id(
        &self,
        id: &str,
        count: Option<u32>,
    ) -> Result<TopSongs> {
        self.call(
            "getTopSongs",
            Params::new().req("id", id).opt("count", count),
            "topSongs",
        )
        .await
    }

    // Album and song lists

    /// A list of albums, by file structure.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getalbumlist/>
    pub async fn get_album_list(
        &self,
        list: &AlbumListType,
        options: &ListOptions<'_>,
    ) -> Result<AlbumList> {
        self.call(
            "getAlbumList",
            album_list_params(list, options),
            "albumList",
        )
        .await
    }

    /// A list of albums, by ID3 tags.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getalbumlist2/>
    pub async fn get_album_list2(
        &self,
        list: &AlbumListType,
        options: &ListOptions<'_>,
    ) -> Result<AlbumList2> {
        self.call(
            "getAlbumList2",
            album_list_params(list, options),
            "albumList2",
        )
        .await
    }

    /// Random songs.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getrandomsongs/>
    pub async fn get_random_songs(&self, options: &RandomSongsOptions<'_>) -> Result<Songs> {
        let params = Params::new()
            .opt("size", options.size)
            .opt("genre", options.genre)
            .opt("fromYear", options.from_year)
            .opt("toYear", options.to_year)
            .opt("musicFolderId", options.music_folder_id);
        self.call("getRandomSongs", params, "randomSongs").await
    }

    /// Songs in a genre, as named by [`Client::get_genres`].
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getsongsbygenre/>
    pub async fn get_songs_by_genre(
        &self,
        genre: &str,
        options: &ListOptions<'_>,
    ) -> Result<Songs> {
        let params = Params::new()
            .req("genre", genre)
            .opt("count", options.size)
            .opt("offset", options.offset)
            .opt("musicFolderId", options.music_folder_id);
        self.call("getSongsByGenre", params, "songsByGenre").await
    }

    /// What all users are playing now.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getnowplaying/>
    pub async fn get_now_playing(&self) -> Result<NowPlaying> {
        self.call("getNowPlaying", Params::new(), "nowPlaying")
            .await
    }

    /// Starred songs, albums and artists, by file structure.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getstarred/>
    pub async fn get_starred(&self, music_folder_id: Option<&str>) -> Result<Starred> {
        self.call(
            "getStarred",
            Params::new().opt("musicFolderId", music_folder_id),
            "starred",
        )
        .await
    }

    /// Starred songs, albums and artists, by ID3 tags.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getstarred2/>
    pub async fn get_starred2(&self, music_folder_id: Option<&str>) -> Result<Starred2> {
        self.call(
            "getStarred2",
            Params::new().opt("musicFolderId", music_folder_id),
            "starred2",
        )
        .await
    }

    // Searching

    /// Artists, albums and songs matching `query`, by file structure.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/search2/>
    pub async fn search2(&self, query: &str, options: &SearchOptions<'_>) -> Result<SearchResult2> {
        self.call(
            "search2",
            options.params(Params::new().req("query", query)),
            "searchResult2",
        )
        .await
    }

    /// Artists, albums and songs matching `query`, by ID3 tags. An empty
    /// query returns everything, page by page.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/search3/>
    pub async fn search3(&self, query: &str, options: &SearchOptions<'_>) -> Result<SearchResult3> {
        self.call(
            "search3",
            options.params(Params::new().req("query", query)),
            "searchResult3",
        )
        .await
    }

    // Playlists

    /// The playlists the user may play. `username` (admins only) lists
    /// another user's playlists.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getplaylists/>
    pub async fn get_playlists(&self, username: Option<&str>) -> Result<Playlists> {
        self.call(
            "getPlaylists",
            Params::new().opt("username", username),
            "playlists",
        )
        .await
    }

    /// A playlist with its songs.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getplaylist/>
    pub async fn get_playlist(&self, id: &str) -> Result<PlaylistWithSongs> {
        self.call("getPlaylist", Params::new().req("id", id), "playlist")
            .await
    }

    /// Creates a playlist with these songs. Servers older than API 1.14.0
    /// return `None`.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/createplaylist/>
    pub async fn create_playlist(
        &self,
        name: &str,
        song_ids: &[&str],
    ) -> Result<Option<PlaylistWithSongs>> {
        self.call(
            "createPlaylist",
            Params::new().req("name", name).list("songId", song_ids),
            "playlist",
        )
        .await
    }

    /// Replaces all songs of a playlist (`createPlaylist` with a
    /// `playlistId`). Servers older than API 1.14.0 return `None`.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/createplaylist/>
    pub async fn replace_playlist(
        &self,
        playlist_id: &str,
        song_ids: &[&str],
    ) -> Result<Option<PlaylistWithSongs>> {
        let params = Params::new()
            .req("playlistId", playlist_id)
            .list("songId", song_ids);
        self.call("createPlaylist", params, "playlist").await
    }

    /// Renames, describes, shares or edits the songs of a playlist. Only its
    /// owner may.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/updateplaylist/>
    pub async fn update_playlist(
        &self,
        playlist_id: &str,
        update: &PlaylistUpdate<'_>,
    ) -> Result<()> {
        let params = Params::new()
            .req("playlistId", playlist_id)
            .opt("name", update.name)
            .opt("comment", update.comment)
            .opt("public", update.public)
            .list("songIdToAdd", update.song_ids_to_add)
            .list("songIndexToRemove", update.song_indexes_to_remove);
        self.call_unit("updatePlaylist", params).await
    }

    /// Makes a smart playlist: one whose songs the server picks by `rules`,
    /// the JSON of the extension's version 1. Not in the spec: Fonoteca's
    /// call, offered where the client [`supports`](Client::supports)
    /// `fonotecaSmartPlaylists`, as is the call below.
    pub async fn create_smart_playlist(
        &self,
        name: &str,
        rules: &str,
    ) -> Result<PlaylistWithSongs> {
        let params = Params::new().req("name", name).req("rules", rules);
        self.call("createSmartPlaylist", params, "playlist").await
    }

    /// Renames a smart playlist or gives it other `rules`, which replace all
    /// its rules, its sort and its limit.
    pub async fn update_smart_playlist(
        &self,
        playlist_id: &str,
        name: Option<&str>,
        rules: Option<&str>,
    ) -> Result<()> {
        let params = Params::new()
            .req("playlistId", playlist_id)
            .opt("name", name)
            .opt("rules", rules);
        self.call_unit("updateSmartPlaylist", params).await
    }

    /// Deletes a playlist.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/deleteplaylist/>
    pub async fn delete_playlist(&self, id: &str) -> Result<()> {
        self.call_unit("deletePlaylist", Params::new().req("id", id))
            .await
    }

    /// The user's playlist folders as a flat list; `username` (admins only)
    /// another user's. Needs `playlistFolders`.
    ///
    /// <https://github.com/opensubsonic/open-subsonic-api/pull/255>
    pub async fn get_playlist_folders(&self, username: Option<&str>) -> Result<PlaylistFolders> {
        self.call(
            "getPlaylistFolders",
            Params::new().opt("username", username),
            "playlistFolders",
        )
        .await
    }

    /// Creates a playlist folder in `parent_id`, or at the root; without a
    /// `sort_order`, after its siblings. Needs `playlistFolders`.
    pub async fn create_playlist_folder(
        &self,
        name: &str,
        parent_id: Option<&str>,
        sort_order: Option<i64>,
    ) -> Result<PlaylistFolder> {
        let params = Params::new()
            .req("name", name)
            .opt("parentId", parent_id)
            .opt("sortOrder", sort_order);
        self.call("createPlaylistFolder", params, "playlistFolder")
            .await
    }

    /// Renames, moves or reorders a playlist folder. Needs `playlistFolders`.
    pub async fn update_playlist_folder(
        &self,
        id: &str,
        update: &PlaylistFolderUpdate<'_>,
    ) -> Result<()> {
        let params = Params::new()
            .req("playlistFolderId", id)
            .opt("name", update.name)
            .opt("parentId", update.parent_id)
            .opt("sortOrder", update.sort_order);
        self.call_unit("updatePlaylistFolder", params).await
    }

    /// Deletes an empty playlist folder; the server refuses one with folders
    /// or playlists in it. Needs `playlistFolders`.
    pub async fn delete_playlist_folder(&self, id: &str) -> Result<()> {
        let params = Params::new().req("playlistFolderId", id);
        self.call_unit("deletePlaylistFolder", params).await
    }

    /// Places playlists, in this order, in the folder `folder_id`, at the
    /// root for `Some("")`, or where they are for `None`. `sort_orders`, none
    /// or one per playlist, are their positions among their siblings; without
    /// them they go after what is there. Needs `playlistFolders`.
    pub async fn move_playlists(
        &self,
        playlist_ids: &[&str],
        folder_id: Option<&str>,
        sort_orders: &[i64],
    ) -> Result<()> {
        let params = Params::new()
            .list("playlistId", playlist_ids)
            .opt("playlistFolderId", folder_id)
            .list("sortOrder", sort_orders);
        self.call_unit("movePlaylist", params).await
    }

    // Media retrieval

    /// A song's audio to read as it arrives: as the server keeps it for
    /// `format` "raw", else converted to `format` at no more than
    /// `max_bit_rate` kbit/s (none for zero), if the server converts. A
    /// server that doesn't sends the file as it keeps it. `time_offset`
    /// starts a converted song that many seconds in, where the client
    /// [`supports`](Client::supports) `transcodeOffset`. Not in the browser
    /// build, whose fetch can't hand a body over in pieces here.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/stream/>
    #[cfg(not(target_family = "wasm"))]
    pub async fn stream(
        &self,
        id: &str,
        format: &str,
        max_bit_rate: u32,
        time_offset: Option<f64>,
    ) -> Result<Stream> {
        let params = Params::new()
            .req("id", id)
            .req("format", format)
            .opt("maxBitRate", (max_bit_rate > 0).then_some(max_bit_rate))
            .opt("timeOffset", time_offset);
        self.data("stream", params).await.map(Stream)
    }

    /// The server's decision on whether `song_id` plays as it is, or is
    /// converted, for a client that plays what `client` says. Where the
    /// client [`supports`](Client::supports) `transcoding`. Posted as JSON
    /// with the login in the URL.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/gettranscodedecision/>
    pub async fn get_transcode_decision(
        &self,
        song_id: &str,
        client: &ClientInfo,
    ) -> Result<TranscodeDecision> {
        let params = Params::new()
            .req("mediaId", song_id)
            .req("mediaType", "song");
        self.post_json("getTranscodeDecision", params, client, "transcodeDecision")
            .await
    }

    /// The conversion a [`TranscodeDecision`] offered for `song_id`, from
    /// `offset` seconds in when given. `transcode_params` are the decision's,
    /// as they came.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/gettranscodestream/>
    #[cfg(not(target_family = "wasm"))]
    pub async fn get_transcode_stream(
        &self,
        song_id: &str,
        transcode_params: &str,
        offset: Option<f64>,
    ) -> Result<Stream> {
        let params = Params::new()
            .req("mediaId", song_id)
            .req("mediaType", "song")
            .escaped("transcodeParams", transcode_params)
            .opt("offset", offset);
        self.data("getTranscodeStream", params).await.map(Stream)
    }

    /// A song's original file, never transcoded, to read as it arrives.
    /// Servers refuse it to users without the download role. Not in the
    /// browser build, for the reason `stream` isn't.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/download/>
    #[cfg(not(target_family = "wasm"))]
    pub async fn download(&self, id: &str) -> Result<Stream> {
        self.data("download", Params::new().req("id", id))
            .await
            .map(Stream)
    }

    /// A cover art image, scaled to `size` pixels when given. `id` is the
    /// `coverArt` field of a song, album, artist or playlist.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getcoverart/>
    pub async fn get_cover_art(&self, id: &str, size: Option<u32>) -> Result<Vec<u8>> {
        self.bytes("getCoverArt", Params::new().req("id", id).opt("size", size))
            .await
    }

    /// A user's avatar image.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getavatar/>
    pub async fn get_avatar(&self, username: &str) -> Result<Vec<u8>> {
        self.bytes("getAvatar", Params::new().req("username", username))
            .await
    }

    /// An album's motion cover, the looping video a shop shows in place of
    /// its sleeve, as an animated WebP scaled to `size` pixels when given.
    /// Not in the spec: Fonoteca's own call, offered where the client
    /// [`supports`](Client::supports) `fonotecaAlbumMotion`. `id` is the
    /// album's id.
    pub async fn get_album_motion(&self, id: &str, size: Option<u32>) -> Result<Vec<u8>> {
        self.bytes(
            "getAlbumMotion",
            Params::new().req("id", id).opt("size", size),
        )
        .await
    }

    /// The booklets, librettos and scans that come with an album, in the
    /// order of their paths; none gives an empty list. Not in the spec:
    /// Fonoteca's own call, offered where the client
    /// [`supports`](Client::supports) [`FONOTECA_BOOKLETS`].
    pub async fn get_album_booklets(&self, id: &str) -> Result<Booklets> {
        self.call(
            "getAlbumBooklets",
            Params::new().req("id", id),
            "albumBooklets",
        )
        .await
    }

    /// The members of a group, or the groups a person was in, with the years
    /// and roles, as the server's enrichment stage stored them. Until it has
    /// described the artist the lists are empty, as for one with no relations,
    /// so an empty answer is not kept. Not in the spec: Fonoteca's own call,
    /// offered where the client
    /// [`supports`](Client::supports) [`FONOTECA_ARTIST_RELATIONS`].
    pub async fn get_artist_relations(&self, id: &str) -> Result<ArtistRelations> {
        self.call(
            "getArtistRelations",
            Params::new().req("id", id),
            "artistRelations",
        )
        .await
    }

    /// The albums of other artists that hold a song the artist composed, most
    /// songs first; the server gives 50 where `count` is none. Not in the
    /// spec: see [`get_artist_relations`](Self::get_artist_relations).
    pub async fn get_artist_covers(&self, id: &str, count: Option<u32>) -> Result<ArtistCovers> {
        self.call(
            "getArtistCovers",
            Params::new().req("id", id).opt("count", count),
            "artistCovers",
        )
        .await
    }

    /// A booklet's file as it is. Needs the download role. Not in the spec:
    /// see [`get_album_booklets`](Self::get_album_booklets).
    pub async fn get_booklet_file(&self, id: &str) -> Result<Vec<u8>> {
        self.bytes("getBookletFile", Params::new().req("id", id))
            .await
    }

    /// One page of a booklet as a JPEG whose longest side is `size` pixels
    /// (1200 by default, at most 4000). `page` counts from 1 and is ignored
    /// for a picture, which is scaled to `size`. An unknown booklet or page
    /// answers error 70; error 0 says the server could not draw the page.
    /// Not in the spec: see
    /// [`get_album_booklets`](Self::get_album_booklets).
    pub async fn get_booklet_page(
        &self,
        id: &str,
        page: u32,
        size: Option<u32>,
    ) -> Result<Vec<u8>> {
        let params = Params::new()
            .req("id", id)
            .req("page", page)
            .opt("size", size);
        self.bytes("getBookletPage", params).await
    }

    /// A song's level over its length, to draw as its waveform. Not in the
    /// spec: Fonoteca's own call, offered where the client
    /// [`supports`](Client::supports) `fonotecaWaveform`. A song without one
    /// answers error 70.
    pub async fn get_waveform(&self, id: &str) -> Result<Waveform> {
        self.call("getWaveform", Params::new().req("id", id), "waveform")
            .await
    }

    /// Everyone credited as composer of a classical piece the server holds,
    /// indexed by letter. Not in the spec: Fonoteca's own call, offered where
    /// the client [`supports`](Client::supports) `fonotecaCompositions`.
    pub async fn get_composers(&self) -> Result<Composers> {
        self.call("getComposers", Params::new(), "composers").await
    }

    /// The classical pieces the server holds, or only those `composer_id`
    /// wrote, sorted by name. Not in the spec: Fonoteca's own call, offered
    /// where the client [`supports`](Client::supports) `fonotecaCompositions`.
    pub async fn get_compositions(&self, composer_id: Option<&str>) -> Result<Compositions> {
        self.call(
            "getCompositions",
            Params::new().opt("composerId", composer_id),
            "compositions",
        )
        .await
    }

    /// One classical piece with its movements and every recording of it.
    /// Not in the spec: Fonoteca's `getCompositions` with an `id`, offered
    /// where the client [`supports`](Client::supports) `fonotecaCompositions`.
    pub async fn get_composition(&self, id: &str) -> Result<Composition> {
        let list: Compositions = self
            .call(
                "getCompositions",
                Params::new().req("id", id),
                "compositions",
            )
            .await?;
        list.composition
            .into_iter()
            .next()
            .ok_or_else(|| Error::Unexpected(format!("no composition {id}")))
    }

    /// Every tag of the user, a flat list. Not in the spec: Fonoteca's own
    /// call, offered where the client [`supports`](Client::supports)
    /// `fonotecaTags`, as are the tag calls below.
    pub async fn get_tags(&self) -> Result<Tags> {
        self.call("getTags", Params::new(), "tags").await
    }

    /// A tag with its songs and those of the tags under it.
    pub async fn get_tag(&self, id: &str) -> Result<TagWithSongs> {
        self.call("getTag", Params::new().req("id", id), "tag")
            .await
    }

    /// Makes a tag under `parent_id`, or at the root.
    pub async fn create_tag(&self, name: &str, parent_id: Option<&str>) -> Result<Tag> {
        let params = Params::new().req("name", name).opt("parentId", parent_id);
        self.call("createTag", params, "tag").await
    }

    /// Renames or moves a tag, or puts it on songs or takes it off.
    pub async fn update_tag(&self, id: &str, update: &TagUpdate<'_>) -> Result<()> {
        let params = Params::new()
            .req("tagId", id)
            .opt("name", update.name)
            .opt("parentId", update.parent_id)
            .list("songIdToAdd", update.song_ids_to_add)
            .list("songIdToRemove", update.song_ids_to_remove);
        self.call_unit("updateTag", params).await
    }

    /// Deletes a tag and every tag under it; the songs stay.
    pub async fn delete_tag(&self, id: &str) -> Result<()> {
        self.call_unit("deleteTag", Params::new().req("tagId", id))
            .await
    }

    /// Lyrics found by artist name and song title.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getlyrics/>
    pub async fn get_lyrics(&self, artist: Option<&str>, title: Option<&str>) -> Result<Lyrics> {
        self.call(
            "getLyrics",
            Params::new().opt("artist", artist).opt("title", title),
            "lyrics",
        )
        .await
    }

    /// All lyrics of a song, synced where available. Needs `songLyrics`;
    /// `enhanced` (version 2) adds word timing, translations and
    /// pronunciations.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getlyricsbysongid/>
    pub async fn get_lyrics_by_song_id(&self, id: &str, enhanced: bool) -> Result<LyricsList> {
        let params = Params::new()
            .req("id", id)
            .opt("enhanced", enhanced.then_some(true));
        self.call("getLyricsBySongId", params, "lyricsList").await
    }

    // Media annotation

    /// Stars songs or folders (`ids`), albums and artists. By ID3 tags, use
    /// `album_ids` and `artist_ids` for albums and artists.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/star/>
    pub async fn star(&self, ids: &[&str], album_ids: &[&str], artist_ids: &[&str]) -> Result<()> {
        self.call_unit("star", star_params(ids, album_ids, artist_ids))
            .await
    }

    /// Removes stars, the same way [`Client::star`] sets them.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/unstar/>
    pub async fn unstar(
        &self,
        ids: &[&str],
        album_ids: &[&str],
        artist_ids: &[&str],
    ) -> Result<()> {
        self.call_unit("unstar", star_params(ids, album_ids, artist_ids))
            .await
    }

    /// Rates a song, album or artist from 1 to 5; 0 removes the rating.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/setrating/>
    pub async fn set_rating(&self, id: &str, rating: u8) -> Result<()> {
        self.call_unit(
            "setRating",
            Params::new().req("id", id).req("rating", rating),
        )
        .await
    }

    /// Tells the server a song was played, from `time` in milliseconds since
    /// 1970, or else now, for its play counts and the albums it lists as
    /// played most recently. When it is not a `submission`, it only says
    /// the song plays now.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/scrobble/>
    pub async fn scrobble(&self, id: &str, time: Option<i64>, submission: bool) -> Result<()> {
        let params = Params::new()
            .req("id", id)
            .opt("time", time)
            .req("submission", submission);
        self.call_unit("scrobble", params).await
    }

    // Sonic similarity

    /// Songs that sound like this one, by audio analysis, most alike first;
    /// none until the server has analysed its library. Needs
    /// [`SONIC_SIMILARITY`]; `count` defaults to 10.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getsonicsimilartracks/>
    pub async fn get_sonic_similar_tracks(
        &self,
        id: &str,
        count: Option<u32>,
    ) -> Result<Vec<SonicMatch>> {
        let matches: Option<Vec<SonicMatch>> = self
            .call(
                "getSonicSimilarTracks",
                Params::new().req("id", id).opt("count", count),
                "sonicMatch",
            )
            .await?;
        Ok(matches.unwrap_or_default())
    }

    /// A path of songs from one song to another through similar sound,
    /// starting and ending with those two, though it may be shorter than
    /// `count`, which defaults to 25 and is at most 25. Needs
    /// [`SONIC_SIMILARITY`].
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/findsonicpath/>
    pub async fn find_sonic_path(
        &self,
        start_song_id: &str,
        end_song_id: &str,
        count: Option<u32>,
    ) -> Result<Vec<SonicMatch>> {
        let params = Params::new()
            .req("startSongId", start_song_id)
            .req("endSongId", end_song_id)
            .opt("count", count);
        let path: Option<Vec<SonicMatch>> =
            self.call("findSonicPath", params, "sonicMatch").await?;
        Ok(path.unwrap_or_default())
    }

    /// Songs that sound like this one, from the audio analysis where the
    /// server has [`SONIC_SIMILARITY`] and from `getSimilarSongs` where not.
    pub async fn similar_songs(&self, id: &str, count: u32) -> Result<Vec<Child>> {
        if !self.supports(SONIC_SIMILARITY) {
            return Ok(self.get_similar_songs(id, Some(count)).await?.song);
        }
        let matches = self.get_sonic_similar_tracks(id, Some(count)).await?;
        Ok(matches.into_iter().map(|found| found.entry).collect())
    }

    // Bookmarks

    /// The play queue saved for this user, if any.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getplayqueue/>
    pub async fn get_play_queue(&self) -> Result<Option<PlayQueue>> {
        self.call("getPlayQueue", Params::new(), "playQueue").await
    }

    /// Saves this user's play queue: its songs, the one playing and how many
    /// milliseconds into it. With no songs, clears it.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/saveplayqueue/>
    pub async fn save_play_queue(
        &self,
        ids: &[&str],
        current: Option<&str>,
        position: Option<i64>,
    ) -> Result<()> {
        let params = Params::new()
            .list("id", ids)
            .opt("current", current)
            .opt("position", position);
        self.call_unit("savePlayQueue", params).await
    }

    /// The play queue saved for this user, if any, with the playing song
    /// given by its index. Needs the `indexBasedQueue` extension.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getplayqueuebyindex/>
    pub async fn get_play_queue_by_index(&self) -> Result<Option<PlayQueueByIndex>> {
        self.call("getPlayQueueByIndex", Params::new(), "playQueueByIndex")
            .await
    }

    /// Saves this user's play queue as [`Client::save_play_queue`] does, with
    /// the playing song's index in `ids`, which the server answers with error
    /// 10 when it is out of them. With no songs, clears it. Needs the
    /// `indexBasedQueue` extension.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/saveplayqueuebyindex/>
    pub async fn save_play_queue_by_index(
        &self,
        ids: &[&str],
        current_index: Option<usize>,
        position: Option<i64>,
    ) -> Result<()> {
        let params = Params::new()
            .list("id", ids)
            .opt("currentIndex", current_index)
            .opt("position", position);
        self.call_unit("savePlayQueueByIndex", params).await
    }

    // Media library scanning

    /// Whether the server is scanning its libraries, and how many items it
    /// has scanned.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getscanstatus/>
    pub async fn get_scan_status(&self) -> Result<ScanStatus> {
        self.call("getScanStatus", Params::new(), "scanStatus")
            .await
    }

    /// Starts a rescan of the server's libraries.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/startscan/>
    pub async fn start_scan(&self) -> Result<ScanStatus> {
        self.call("startScan", Params::new(), "scanStatus").await
    }

    // Internet radio

    /// All internet radio stations.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getinternetradiostations/>
    pub async fn get_internet_radio_stations(&self) -> Result<InternetRadioStations> {
        self.call(
            "getInternetRadioStations",
            Params::new(),
            "internetRadioStations",
        )
        .await
    }

    /// The stations the server offers to save from. Not in the spec:
    /// Fonoteca's own call, offered where the client
    /// [`supports`](Client::supports) `fonotecaRadioCatalogue`.
    pub async fn get_radio_catalogue(&self) -> Result<RadioCatalogue> {
        self.call("getRadioCatalogue", Params::new(), "radioCatalogue")
            .await
    }

    /// Adds an internet radio station. Admins only.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/createinternetradiostation/>
    pub async fn create_internet_radio_station(&self, station: &RadioStation<'_>) -> Result<()> {
        self.call_unit("createInternetRadioStation", station.params(Params::new()))
            .await
    }

    /// Changes an internet radio station. Admins only.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/updateinternetradiostation/>
    pub async fn update_internet_radio_station(
        &self,
        id: &str,
        station: &RadioStation<'_>,
    ) -> Result<()> {
        self.call_unit(
            "updateInternetRadioStation",
            station.params(Params::new().req("id", id)),
        )
        .await
    }

    /// Deletes an internet radio station. Admins only.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/deleteinternetradiostation/>
    pub async fn delete_internet_radio_station(&self, id: &str) -> Result<()> {
        self.call_unit("deleteInternetRadioStation", Params::new().req("id", id))
            .await
    }

    // User management

    /// A user with its roles and folders. Only admins may ask for anyone but
    /// themselves.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getuser/>
    pub async fn get_user(&self, username: &str) -> Result<User> {
        self.call("getUser", Params::new().req("username", username), "user")
            .await
    }

    /// All users. Admins only.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/getusers/>
    pub async fn get_users(&self) -> Result<Users> {
        self.call("getUsers", Params::new(), "users").await
    }

    /// Creates a user. Like every call that carries a password, only to an
    /// https server or one on this machine.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/createuser/>
    pub async fn create_user(
        &self,
        username: &str,
        password: &str,
        email: &str,
        roles: &Roles,
        music_folder_ids: &[i64],
    ) -> Result<()> {
        self.may_send_password()?;
        let params = Params::new()
            .req("username", username)
            .req("password", password)
            .req("email", email)
            .list("musicFolderId", music_folder_ids);
        self.call_unit("createUser", roles.params(params)).await
    }

    /// Changes a user. With a password, only to an https server or one on
    /// this machine.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/updateuser/>
    pub async fn update_user(&self, username: &str, update: &UserUpdate<'_>) -> Result<()> {
        if update.password.is_some() {
            self.may_send_password()?;
        }
        let params = Params::new()
            .req("username", username)
            .opt("password", update.password)
            .opt("email", update.email)
            .list("musicFolderId", update.music_folder_ids)
            .opt("maxBitRate", update.max_bit_rate);
        self.call_unit("updateUser", update.roles.params(params))
            .await
    }

    /// Deletes a user.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/deleteuser/>
    pub async fn delete_user(&self, username: &str) -> Result<()> {
        self.call_unit("deleteUser", Params::new().req("username", username))
            .await
    }

    /// Sets a user's password. Only admins may for anyone but themselves.
    /// Only to an https server or one on this machine.
    ///
    /// <https://opensubsonic.netlify.app/docs/endpoints/changepassword/>
    pub async fn change_password(&self, username: &str, password: &str) -> Result<()> {
        self.may_send_password()?;
        let params = Params::new()
            .req("username", username)
            .req("password", password);
        self.call_unit("changePassword", params).await
    }
}

impl RadioStation<'_> {
    fn params(&self, params: Params) -> Params {
        params
            .req("name", self.name)
            .req("streamUrl", self.stream_url)
            .opt("homepageUrl", self.homepage_url)
    }
}

fn album_list_params(list: &AlbumListType, options: &ListOptions<'_>) -> Params {
    list.params(Params::new())
        .opt("size", options.size)
        .opt("offset", options.offset)
        .opt("musicFolderId", options.music_folder_id)
}

fn star_params(ids: &[&str], album_ids: &[&str], artist_ids: &[&str]) -> Params {
    Params::new()
        .list("id", ids)
        .list("albumId", album_ids)
        .list("artistId", artist_ids)
}
