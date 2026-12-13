//! The sidebar's playlists: their names, which one is shown and what a press on one opens.

use std::cell::RefCell;

use slint::{ComponentHandle, SharedString};

use crate::next::ctx::Ctx;
use crate::next::pages::shared::model_of;
use crate::next::route::Place;
use crate::next::ui::{AppWindow, Chrome, Route, SharedChrome};

#[derive(Default)]
pub struct Sidebar {
    ids: RefCell<Vec<String>>,
    shown: RefCell<Option<String>>,
}

impl Sidebar {
    pub fn wire(self: &std::rc::Rc<Self>, ctx: &Ctx, ui: &AppWindow) {
        let (sidebar, ctx) = (self.clone(), ctx.clone());
        ui.global::<SharedChrome>()
            .on_playlist_selected(move |index| {
                let id = usize::try_from(index)
                    .ok()
                    .and_then(|row| sidebar.ids.borrow().get(row).cloned());
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Playlist, id));
                }
            });
    }

    /// Asks for the names again, which a new, renamed or deleted playlist changes.
    pub fn refresh(self: &std::rc::Rc<Self>, ctx: &Ctx) {
        let (sidebar, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            // Quiet on failure: before anyone is signed in there is nothing to name, and the pages
            // that list playlists say what went wrong with the same server.
            if let Ok(organization) = ctx.source.playlist_organization().await {
                let (ids, names): (Vec<_>, Vec<SharedString>) = organization
                    .playlists
                    .into_iter()
                    .map(|playlist| (playlist.id, playlist.name.into()))
                    .unzip();
                *sidebar.ids.borrow_mut() = ids;
                if let Some(ui) = ctx.ui() {
                    ui.global::<Chrome>()
                        .set_playlists(model_of(names.into_iter()));
                }
                sidebar.light(&ctx);
            }
        })
        .expect("the event loop is running when the sidebar is filled");
    }

    /// Marks the playlist that is the page shown, if any.
    pub fn show(&self, ctx: &Ctx, playlist: Option<String>) {
        *self.shown.borrow_mut() = playlist;
        self.light(ctx);
    }

    fn light(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let shown = self.shown.borrow();
        let row = shown
            .as_ref()
            .and_then(|shown| self.ids.borrow().iter().position(|id| id == shown));
        ui.global::<SharedChrome>()
            .set_current_playlist(row.map_or(-1, |row| row as i32));
    }
}
