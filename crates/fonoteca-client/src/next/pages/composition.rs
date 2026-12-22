//! One composition: who wrote it and when, and every performance of it the library holds.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::row_state;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::ui::{AppWindow, CompositionPage, PerformanceEntry, PickList, Route};
use crate::next::view::composition::{self, Shown};

pub struct CompositionDetail {
    page: Rc<Page>,
}

impl CompositionDetail {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    /// The work shown, whose recordings the performances are.
    work: RefCell<String>,
    shown: RefCell<Option<Shown>>,
    performances: Rc<VecModel<PerformanceEntry>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for CompositionDetail {
    fn routes(&self) -> &'static [Route] {
        &[Route::Composition]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<CompositionPage>();
        global.set_performances(ModelRc::from(self.page.performances.clone()));
        global.on_composer_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                let id = page
                    .shown
                    .borrow()
                    .as_ref()
                    .and_then(|shown| shown.composer_id.clone());
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Composer, id));
                }
            }
        });
        global.on_performance_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row).ok().and_then(|row| page.album_id(row));
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Album, id));
                }
            }
        });
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        let Some(id) = place.subject.clone() else {
            ctx.show_error("No composition was chosen.");
            return;
        };
        self.page.work.replace(id.clone());
        self.page.load(ctx, id);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        *self.page.shown.borrow_mut() = None;
        self.page.show(ctx);
    }
}

impl Page {
    fn album_id(&self, row: usize) -> Option<String> {
        let shown = self.shown.borrow();
        Some(shown.as_ref()?.performances.get(row)?.album_id.clone())
    }

    fn load(self: &Rc<Self>, ctx: &Ctx, id: String) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.composition(&id).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(piece) => {
                    *page.shown.borrow_mut() = Some(composition::build(&piece));
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<CompositionPage>();
        let shown = self.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            self.performances.set_vec(Vec::new());
            global.set_title("".into());
            global.set_composer("".into());
            global.set_facts("".into());
            global.set_cover(Default::default());
            return;
        };
        let work = self.work.borrow();
        let picks = shown
            .performances
            .iter()
            .map(|performance| {
                vec![Pick::Recording {
                    work: work.clone(),
                    album: performance.album_id.clone(),
                }]
            })
            .collect();
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::CompositionPerformances, 0, picks);
        self.performances.set_vec(
            shown
                .performances
                .iter()
                .zip(marks)
                .map(|(performance, selected)| PerformanceEntry {
                    album: performance.album.as_str().into(),
                    performers: performance.performers.as_str().into(),
                    performed: performance.performed.as_str().into(),
                    recording_known: performance.is_recording_known,
                    year: performance.year.as_str().into(),
                    length: performance.length.as_str().into(),
                    cover: self.covers.image(&performance.cover),
                    state: row_state(selected),
                    striped: performance.is_striped,
                })
                .collect::<Vec<_>>(),
        );
        global.set_title(shown.title.as_str().into());
        global.set_composer(shown.composers.as_str().into());
        global.set_facts(shown.facts.as_str().into());
        global.set_cover(self.covers.image(&shown.cover));
    }
}
