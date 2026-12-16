# What does nothing real yet

Controls and callbacks of the screens, on a server unless the line says sample (`fonoteca-client --sample`).

`fonoteca-client` starts this UI on Linux, macOS and Android; `--classic` (read first, desktop only) starts the old one for one release. The browser build (Trunk, :8090) still runs the old UI: this one is not built for wasm, so its sample data is not served there. The cargo feature `next` is a default one; the separate `next` binary is gone.

## Does nothing

- `AlbumsPage.scope-cleared`: nothing limits the list to a scope yet.
- Onboarding's "Where do I find my address?" (`ServerScreen.address-help-clicked`): the design draws no help for it, and the old app has none.
- `ArtistPage.about-see-all-clicked`, `release-see-all-clicked`: no shelf shows "See all" there, so they are never pressed. Only the Albums shelf of the Overview does, and it opens the Releases tab.
- Web build only: the Sound processing and Headphone presets screens, whose logic is native only.

## Does nothing on Genres, Playlists and artists


## Menus and selections

- Tags show only where the server has Fonoteca's tags, and playlist folders only where it has those.

## Saved, and not fully honoured

- Accent colour: the theme has one accent, so only the tick moves.
- Downloads' heart (`DownloadsPage.song-heart-clicked`) on the sample is kept in the sample only.

## Keys, media keys and finding servers

- The sidebar's playlists follow what the Playlists page shows once it is opened; a playlist made elsewhere is not in the sidebar before that.
- F5 shows what was kept and asks the server again only in the five seconds after it; a list the page does not ask for then is renewed at the visit after next.

- Escape, Back and F5 / Ctrl+R work. The old app's scroll keys (arrows, Page Up and Down, Space, Home, End) scroll every page that scrolls as a whole (`ui/design/scroll.slint`); Lyrics, the queue, Output devices and the horizontal strips take no scroll keys.
- macOS media keys and Control Center are wired through the old app's `now_playing` and `desktop_media`, but have never been compiled or run: there is no macOS target here. A cover that is not fetched yet when a song starts is not sent later. A station announces nothing.
- Android: `android_main` starts this UI. The notification and lock screen controls (play, pause, next, previous, seek), the back button and the downloads job's stop go through the player (`server/player/media_keys.rs`), `next/android.rs` and `KeptMusic`, over the old app's `media`, `back` and `download_job`. None of it has been compiled or run: the capped container has no Android NDK. A press is never told apart as a finger's, as this UI has no `Input.finger`. The job's stop halts the fetch but a page open at the time shows it only at its next visit.
- Neither app searches the network for servers; only the one signed in to before is offered.

## Without the server, and what follows the server

- A server that does not answer at start opens Downloads where something is downloaded, else Home, with a line that says so and Try again. Only with downloads is it asked again by itself.
- Downloaded albums, playlists and folders open and play. Other pages show only what the response cache holds. There is no song page in `next`, so no link to a single song is opened offline; downloaded songs play from their rows on Downloads.
- ListenBrainz loves sync at sign-in, on connecting and after a heart. A heart the sync changes shows on the player bar at once, on an open page at its next visit. Only tested against a stand-in, never a real ListenBrainz account.
- As in the old app, each start gives the sound output its linked preset, or no processing: changes not saved as a preset are dropped.

## Slow on a big library

- Search asks after a pause in typing, as the old app does, and shows nothing until composers, compositions, playlists and stations have answered too.
- The phone's Library and Browse show no counts until the songs are in.

## Other limits of the shared chrome

- Design: only the wide player bar is drawn. Narrower, its 288 px side blocks shrink, and below about 1017 px of window the cover gets smaller, the transport closes up, and Speakers and volume are icons alone, so the volume's percentage is not shown (`player.slint`).

## Between the phone and the wide desktop

The design draws only those two. These are choices to confirm:

- Below 1100 px the page margins are narrow (`margins.slint`), and Filters, Columns, Play, Booklet, Download and Start radio are icons alone.
- A title's controls go under it where they do not fit beside it.
- Below about 820 px a smart playlist's rules stand as on a phone, and Home's figures are two by two.
- A record's picture shrinks to leave its words and actions room.

## Other limits of the tracks screen

- The rows come 200 at a time as the page is scrolled; every song is still asked for, 500 at a time, and a first visit shows each part as it comes. Home's track count and the smart playlist's preview still wait for the whole list. A later visit keeps the last list until the new one is whole.
- Sort menus (artists, composers, the phone's tracks and compositions) and the compositions Columns menu use the shared action menu, not a drawn design of their own.

- The desktop track menu and Columns menu open at a fixed place under the title, at the right edge: `menu-clicked` carries no position and the page's scroll is not known.
- The tracks table leaves out the last chosen columns that do not fit the page, as the compositions table does, so a column ticked in a narrow window may not show.

## Other limits of the composers and compositions screens

- The composers list has no loading or offline state in the design: it shows "No composers match." until the answer comes, and a failing source shows a toast.
- The compositions table leaves out the last columns that do not fit the page (`columns_that_fit` in `src/next/view/table.rs`) instead of cutting every text to a few letters, so a tablet shows Composition, Composer and Date. Nothing scrolls sideways.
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
- Home fills in parts, quick ones first; a failing answer leaves the later parts empty with a toast.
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

## Filters

- One editor (`FilterEditor`, `view/filters.rs`, `pages/shared/filters.rs`) serves Albums, Tracks, Artists, Composers, Compositions and Playlists on the old app's field tables and rules (`browse::fields`, `focus`). Saved filters share the old app's preferences; presets reuse `apply_preset`.
- The rules in force are not kept between runs, only filters saved by name are.
- Groups inside a saved filter apply but cannot be edited; "Clear all" removes the rules.
- Artists' filters need the albums, which load after the page opens. Playlists' filters never hide folders.
- Chips show on Tracks and Artists only, where the design draws them.
- Albums' sort is kept as the old app keeps it (`album_sort`, `album_descending`).

## Other limits of the smart playlist editor

- The design draws no list for a rule's field and comparison or for the order: they float at the right edge on a desktop and are a sheet on a phone.
- A rule holds one value, typed: no value chips ("is any of"), so the screen's `rule-value-removed` is not connected.
- The editor is the old app's: it edits `crate::smart::draft::Draft` (19 fields, 19 orders, every comparison of a field's kind, a limit) and reads and writes `SmartRules` as the old app does. A rule holds one value: the old smart model has no "is any of" list.
- "Open in Focus" from the editor is not built (the old app has `smart_open_in_focus`).
- Playlists can be dragged into a folder with a mouse. Not built: dropping onto the sidebar's "Playlists" heading to take one out of its folder, and any drag by touch (the "Move to" menu does both).
- "Save as smart playlist" is offered from Tracks' filters only (as in the old app). A filter with no smart rule (such as Explicit) is refused with its name.
- Not confirmed against a real Fonoteca, only a stand-in for its extension: that `fonotecaSmartPlaylists` version 2 takes groups and refuses them on version 1, the field names and rule shape `SmartRules::to_json` sends, the refusal texts, and that `getPlaylist` answers `smart` and `smartRules` as the old app reads them. The stand-in keeps rules but does not pick songs by them.
- A group of rules can't be made or changed, only kept and said ("1 group of rules kept as they are."), as in the old editor; the sample's Focus has one. A server with `fonotecaSmartPlaylists` below version 2 refuses to save them.
- The preview counts from the song list, so it is empty until that list is in.

## Other limits of Search

- On a desktop, typing words that name no command opens Search. Words that name one ("radio", "home") show the command list, and Enter searches for them.
- Nothing typed opens no command list, which the design's "Search · Start · Desktop" shows over Home.
- Every letter asks the source at once. A server needs the old app's typing pause.
- A phone's search field does not take the keyboard as the page opens.
- Words left in the box when a phone-wide window is widened open Search, if they name no command.

## Other limits of the booklet

- The sample's pages are the sample covers, six to a booklet, and the fourth is never drawn.
- Pages turn with the two arrows only: no arrow keys, swipe or zoom.
- The design draws the lightbox with the Dark tokens in both schemes. Nothing can set that for one screen, so in Light the title, the arrows and the close button are dim on the black, and an arrow that is off is brighter than one that is on.

## Onboarding

- Finding servers on the network is not built: the list offers only the server kept from before, else "No servers found".
- The design draws no tablet: where the brand panel does not fit beside the column, the brand is over it, as on a phone.
- A step does not scroll, so a very low window, such as a phone on its side or one with its keyboard up, cuts off the foot of it.

## Phone

