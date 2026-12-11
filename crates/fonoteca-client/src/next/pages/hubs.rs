//! Browse and Library, the phone's pages of places: what each holds, and going there.

use slint::ComponentHandle;

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::counts::count_library;
use crate::next::route::{Place, sidebar_destination};
use crate::next::source::SourceError;
use crate::next::ui::{AppWindow, BrowseCounts, HubsPage, LibraryCounts, Route};
use crate::next::view::home::grouped;

pub struct Hubs;

impl Feature for Hubs {
    fn routes(&self) -> &'static [Route] {
        &[Route::Browse, Route::Library]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let ctx = ctx.clone();
        ui.global::<HubsPage>().on_place_clicked(move |page| {
            if let Some(route) = sidebar_destination(page) {
                ctx.nav.open(&ctx, Place::of(route));
            }
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            if let Err(error) = show_counts(&ctx).await {
                ctx.show_error(&error.to_string());
            }
        })
        .expect("the event loop is running when a route is entered");
    }
}

async fn show_counts(ctx: &Ctx) -> Result<(), SourceError> {
    let library = count_library(ctx).await?;
    let playlists = ctx.source.playlist_organization().await?.playlists.len();
    let stations = ctx.source.saved_stations().await?.len();
    let Some(ui) = ctx.ui() else { return Ok(()) };
    let page = ui.global::<HubsPage>();
    page.set_library_counts(LibraryCounts {
        playlists: grouped(playlists).into(),
        albums: grouped(library.albums.len()).into(),
        artists: grouped(library.artists.len()).into(),
        tracks: grouped(library.tracks).into(),
        composers: grouped(library.composers).into(),
        compositions: grouped(library.compositions).into(),
        ..LibraryCounts::default()
    });
    page.set_browse_counts(BrowseCounts {
        radio: grouped(stations).into(),
        ..BrowseCounts::default()
    });
    Ok(())
}
