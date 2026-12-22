//! A feature is one area of the app: the routes it owns and what it does when the person arrives,
//! when they leave and when they press Escape. A feature keeps its own state, so adding one means
//! adding a file and a line in `pages::all`, and nothing else.

use std::rc::Rc;

use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::ui::{AppWindow, Route};

pub trait Feature {
    fn routes(&self) -> &'static [Route];

    /// Connects the callbacks of the feature's page global. Called once, before the first route.
    fn wire(&self, _ctx: &Ctx, _ui: &AppWindow) {}

    fn enter(&self, _ctx: &Ctx, _place: &Place) {}

    /// Puts the page global back as a first visit finds it, because a global outlives the screen.
    fn leave(&self, _ctx: &Ctx, _route: Route) {}

    /// Draws the page again from what it holds, as after the selection changed.
    fn redraw(&self, _ctx: &Ctx) {}

    /// Where the trail's step at `index` leads, for a route whose trail names what is inside it.
    fn crumb_place(&self, _index: usize) -> Option<Place> {
        None
    }

    /// Closes the topmost popup or sheet of the route. Returns false when none is open.
    fn close_overlay(&self, _ctx: &Ctx, _route: Route) -> bool {
        false
    }
}

pub type Features = Vec<Rc<dyn Feature>>;
