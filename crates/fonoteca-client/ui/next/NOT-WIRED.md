# What does nothing real yet

Controls and callbacks of the screens. Everything they do is on sample data.

## Does nothing

- `SharedChrome.more-clicked`, the player bar's "...": the design draws no menu for it.
- `NowPlayingScreen.more-clicked`, the phone's now playing "...": the design draws no menu for it.
- Album tiles' "..." and long press on Albums (`TileGrid.menu-clicked`): the tile menu (play now, play next, add to queue, start radio) is not built.
- `AlbumsPage.saved-filters-clicked`, `saved-filter-saved`, `saved-filter-picked`: saved filters are not built.
- `AlbumsPage.preset-picked`: no value presets are offered yet.
- `AlbumsPage.scope-cleared`: nothing limits the list to a scope yet.
- Onboarding's "Where do I find my address?" (`ServerScreen.address-help-clicked`) and "Find your token on listenbrainz.org" (`ListenBrainzScreen.token-help-clicked`): the design draws no help for the first, and nothing opens a link.
- Long press on a station tile on a phone (`station-menu-clicked`): the design draws no phone station menu.
- `TracksPage.sort-clicked`, the phone's sort button: the design draws no sort menu for tracks, and the phone has no column headings to sort by.
- `TracksPage.play-more-clicked`, the arrow of the Play button: the design draws no menu for it.
- `TracksPage.filters-clicked`, `filter-removed`, `filters-cleared`, `smart-playlist-offered`: the design draws no filters editor for tracks, so no chip ever shows and no smart playlist is saved.
- The track menu's Start radio, Rate, Add to playlist, Tags, Download and Select (`TracksPage.start-radio-clicked`, `rate-clicked`, `add-to-playlist-clicked`, `tags-clicked`, `download-clicked`, `select-clicked`): the sample has no radio from a song, ratings, tags, or selection, and Rate and Add to playlist are submenus the design does not draw.
- The tracks table does not mark the song that plays: the player reports no song id.
- `ArtistsPage.sort-clicked`, `filters-clicked`, `filter-removed`, `filters-cleared`: the design draws no sort menu and no filters editor for artists, so the list stays by name and no filter chip ever shows.
- `ArtistPage.play-options-clicked`, the arrow of the Play button, and `track-menu-clicked`, a top song's "...": the design draws no menu for them.
- `ArtistPage.radio-clicked`, Start radio: the sample has no radio from an artist.
- `ArtistPage.source-clicked`, the biography's source link: nothing opens it.
- `ArtistPage.about-see-all-clicked`, `release-see-all-clicked`: no shelf shows "See all" there, so they are never pressed. Only the Albums shelf of the Overview does, and it opens the Releases tab.
- `ComposersPage.filters-clicked`, `sort-clicked`, `CompositionsPage.filters-clicked`, `sort-clicked`: the design draws no filters editor and no sort menu for composers and compositions, so the composers stay in the server's order (by sort name), no filter chip shows, and the compositions are sorted by their column headings only (the phone has none, so its list stays by name).
- `CompositionsPage.columns-clicked`, the Columns button: the design draws no Columns menu for compositions, so the table shows its default columns (Composer, Date, Period, Form, Performances) and no other.
- `CompositionsPage.menu-clicked`, a composition's "...": the design draws no menu for it.
- `SearchPage.track-menu-clicked`, `composition-menu-clicked`, the "..." of a found song or composition: the design draws no menu for them on Search.
- The "..." of an album, artist or station tile on Home and Search (`TileShelf.menu-clicked`): `HomeScreen` and `SearchScreen` do not forward it, and the tile menu is not built.
- Web build only: the Sound processing and Headphone presets screens, whose logic is native only.

## Does nothing on Genres, Tags and Folders

- `GenresPage.more-clicked` and `source-clicked` of a genre's about text: nothing is drawn for More, and nothing opens the source.
- `GenresPage.albums-see-all-clicked`, `artists-see-all-clicked`, `stations-see-all-clicked`: no "See all" page of a genre is drawn.
- The "..." of an album, artist or station tile on a genre's page: `GenreScreen` does not forward it.
- `TagsPage.rename-clicked`: the design draws no rename dialog for a tag or tag folder.
- `TagsPage.tag-menu-clicked`, the "..." of a tag's page: the design draws no menu for it, so the Delete question of that page is never asked. A tag is deleted from its tile on Tags.
- `TagsPage.columns-clicked`, `FoldersPage.columns-clicked`: the design draws no Columns menu there, so the tables show Title, Artists, Album and Duration.
- `TagsPage.play-more-clicked`, `FoldersPage.play-more-clicked`, the arrow of the Play button: no menu is drawn.
- `TagsPage.track-menu-clicked`, `FoldersPage.track-menu-clicked`, `folder-menu-clicked`: the design draws no menu for a song or folder there.

## Does nothing on Playlists

- `PlaylistsPage.filters-clicked`: the design draws no filters editor for playlists.
- `PlaylistsPage.new-folder-clicked`: the design draws no dialog that names a new folder.
- Rename in a folder's menu (`PlaylistsPage.rename-clicked`): the only rename dialog drawn is titled "Rename playlist".
- Selecting playlists: no line of any drawn menu starts it, so the playlists' selection bar and its menu never show.
- `PlaylistPage.columns-clicked`, the Columns button: the design draws no Columns menu there.
- `PlaylistPage.download-clicked`, `download-song-clicked`: the sample downloads nothing from a playlist.
- The song menu's Start radio, Rate, Details and Tags, and the selection menu's Tags (`start-radio-clicked`, `details-clicked`, `tags-clicked`): the sample has no radio from a song or ratings, the design draws no details or tags dialog on this screen, and no choices for Rate.
- A playlist made for the listener: its song "..." (`song-menu-clicked`) and the arrow of its Play button open nothing, as `CreatedForYouScreen` draws neither menu.
- Works are not grouped in a playlist: its songs are listed one by one.

## Does nothing on History

- `HistoryPage.entry-menu-clicked`, a play's "...": the design draws no menu for it.

## Shows the choice and changes nothing else

- `SettingsPage.accent-picked`: the theme has one accent, so only the tick moves.
- `SettingsPage.keep-playing-toggled`, `exclusive-mode-toggled`: no audio engine behind the sample player.
- `SettingsPage.lookup-toggled`: sample lyrics are not looked up anywhere.

## Works until the app closes

- The tracks table's sort and the columns it shows (`TracksPage.column-sorted`, `column-toggled`): not saved with the preferences, which the old table did.
- `SettingsPage.scheme-picked`, `seek-look-picked`: not saved with the preferences.
- Downloads' heart (`DownloadsPage.song-heart-clicked`): kept in the sample source only.

## Other limits of the shared chrome

- Design: only the wide player bar is drawn. Narrower, its 288 px side blocks shrink, and below about 1017 px of window the cover gets smaller, the transport closes up, and Speakers and volume are icons alone, so the volume's percentage is not shown (`player.slint`).

## Between the phone and the wide desktop

The design draws only those two. These are choices to confirm:

- Below 1100 px the page margins are narrow (`margins.slint`), and Filters, Columns, Play, Booklet, Download and Start radio are icons alone.
- A title's controls go under it where they do not fit beside it.
- Below about 820 px a smart playlist's rules stand as on a phone, and Home's figures are two by two.
- A record's picture shrinks to leave its words and actions room.

## Other limits of the tracks screen

- The desktop track menu and Columns menu open at a fixed place under the title, at the right edge: `menu-clicked` carries no position and the page's scroll is not known.
- Every row is built at once. The old table added a page of rows at a time; the sample has 248 songs, a real library would need that paging.
- The tracks table leaves out the last chosen columns that do not fit the page, as the compositions table does, so a column ticked in a narrow window may not show.

## Other limits of the composers and compositions screens

- The composers list has no loading or offline state in the design: it shows "No composers match." until the answer comes, and a failing source shows a toast.
- The compositions table leaves out the last columns that do not fit the page (`columns_that_fit` in `src/next/view/table.rs`) instead of cutting every text to a few letters, so a tablet shows Composition, Composer and Date. Nothing scrolls sideways.
- The table's sort and the width fitting are not saved with the preferences, which the old table did.
- Every row is built at once; the sample has 15 compositions.
- The sample's performances point at albums of the sample library that are not recordings of the work: pressing one opens that album's own page. Only the symphonies and the overture are on the classical album.

## Other limits of the artist screens

- The artist's page has no forward button: `ArtistScreen` declares no `can-go-forward`, so the page frame always draws it off.
- A band's Overview, which the design draws with its members as a shelf and no biography or top songs, is not built: the library has no members of a band.
- Born and Country come from the sample only. Plays and Genres come from the artist's albums.
- The offline notice of the list shows when asking for the artists fails, and Try again asks again. The sample never fails, so it is not driven.
- The picture and the banner are cover files of the sample. A server gives ids that need a picture cache.

## Other limits of Home, Browse and Library

- Home shows every shelf, also an empty one: the design draws no empty state.
- Home shows nothing until every answer is in, and one failing answer leaves it empty with a toast.
- Both Refresh buttons of Home ask for the whole page again; the sample answers the same.
- The design draws no tablet: below 1350 px the figure cards are set three and two (`Theme.home-cards-breakpoint`), below 1100 px one ranking shows at a time with arrows and dots, as on a phone (`Theme.home-rankings-breakpoint`).
- Browse and Library are phone screens: a window widened while on one keeps the phone layout.

## Other limits of Genres, Tags, Folders, Playlists and History

- History's Previous and Next leave the scroll where it was, at the buttons, not at the top of the new page.
- The menus of a playlist, of a song and of the selection hang under the title at the right edge: their buttons do not say where they are.
- A desktop menu closes on Escape or by choosing a line, not by a press outside it.
- A phone's "Move to" sheet does not scroll, so a long list of folders or tags runs past the window.
- Every row and tile is built at once.
- History never says that it is looking songs up: the sample answers at once.

## Other limits of the smart playlist editor

- The design draws no list for a rule's field and comparison or for the order: they float at the right edge on a desktop and are a sheet on a phone.
- A rule holds one value, typed: no value chips ("is any of"), so the screen's `rule-value-removed` is not connected.
- Fewer fields, comparisons and orders than the old app's smart playlists, and "in the last" counts days only. This branch lacks the old app's `smart.rs`, so `src/next/smart.rs` stands in for it.
- A group of rules can't be made or changed, only kept; the sample's Focus has one.
- The sample picks a smart playlist's songs when it is saved, not again as the library changes.

## Other limits of Search

- On a desktop, typing words that name no command opens Search. Words that name one ("radio", "home") show the command list, and Enter searches for them.
- Nothing typed opens no command list, which the design's "Search · Start · Desktop" shows over Home.
- Every letter asks the source at once. A server needs the old app's typing pause.
- There is no loading state: until the first answers for new words are in, "Nothing matches." shows.
- A phone's search field does not take the keyboard as the page opens.
- Words left in the box when a phone-wide window is widened open Search, if they name no command.

## Other limits of the booklet

- The sample's pages are the sample covers, six to a booklet, and the fourth is never drawn.
- Pages turn with the two arrows only: no arrow keys, swipe or zoom.
- The design draws the lightbox with the Dark tokens in both schemes. Nothing can set that for one screen, so in Light the title, the arrows and the close button are dim on the black, and an arrow that is off is brighter than one that is on.

## Onboarding

- **Keeping the sign-in is not wired** (`OnboardingSource::keep_sign_in`, `kept_sign_in`, `forget_sign_in`): nothing is stored, in plaintext or otherwise. The sample remembers the address while the app runs and drops the secret, so every start is a first run. A real source must keep the secret in the platform's secret store, as `src/store.rs` does for the old app.
- The sample knows one account at `https://music.example.org` (or `http://`): `sample` with `sample-password`, or the API key `sample-api-key`. Finding servers on the network always finds that one, so "No servers found" is not reached.
- Every server is offered both ways to sign in: `offers-method-choice` is never turned off.
- Signing out stops the player and forgets the sign-in. It removes no downloads, whatever the button says it frees, sends no waiting plays, and pages keep what they showed.
- The design draws no tablet: where the brand panel does not fit beside the column, the brand is over it, as on a phone.
- A step does not scroll, so a very low window, such as a phone on its side or one with its keyboard up, cuts off the foot of it.
