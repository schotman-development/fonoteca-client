//! One composer: their picture and name, and the compositions the library holds of them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::row_state;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::source::SourceError;
use crate::next::ui::{AppWindow, ComposerPage, ComposerWork, PickList, Route};
use crate::next::view::composer::{self, Shown};

pub struct ComposerDetail {
    page: Rc<Page>,
}

impl ComposerDetail {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    shown: RefCell<Option<Shown>>,
    works: Rc<VecModel<ComposerWork>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for ComposerDetail {
    fn routes(&self) -> &'static [Route] {
        &[Route::Composer]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<ComposerPage>();
        global.set_works(ModelRc::from(self.page.works.clone()));
        global.on_work_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row).ok().and_then(|row| page.work_id(row));
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Composition, id));
                }
            }
        });
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        let Some(id) = place.subject.clone() else {
            ctx.show_error("No composer was chosen.");
            return;
        };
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
    fn work_id(&self, row: usize) -> Option<String> {
        let shown = self.shown.borrow();
        Some(shown.as_ref()?.works.get(row)?.id.clone())
    }

    fn load(self: &Rc<Self>, ctx: &Ctx, id: String) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = async {
                let composers = ctx.source.composers().await?;
                let pieces = ctx.source.compositions(Some(&id)).await?;
                composer::build(&id, &composers, &pieces)
                    .ok_or_else(|| SourceError(format!("No composer {id}.")))
            }
            .await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(shown) => {
                    *page.shown.borrow_mut() = Some(shown);
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<ComposerPage>();
        let shown = self.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            self.works.set_vec(Vec::new());
            global.set_name("".into());
            global.set_facts("".into());
            global.set_picture(Default::default());
            return;
        };
        let picks = shown
            .works
            .iter()
            .map(|work| vec![Pick::Work(work.id.clone())])
            .collect();
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::ComposerWorks, 0, picks);
        self.works.set_vec(
            shown
                .works
                .iter()
                .zip(marks)
                .map(|(work, selected)| ComposerWork {
                    title: work.title.as_str().into(),
                    years: work.years.as_str().into(),
                    albums: work.albums.as_str().into(),
                    detail: work.detail.as_str().into(),
                    cover: self.covers.image(&work.cover),
                    state: row_state(selected),
                    striped: work.is_striped,
                })
                .collect::<Vec<_>>(),
        );
        global.set_name(shown.name.as_str().into());
        global.set_facts(shown.facts.as_str().into());
        global.set_picture(self.covers.image(&shown.picture));
    }
}
