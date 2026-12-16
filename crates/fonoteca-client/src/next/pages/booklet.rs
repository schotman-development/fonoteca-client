//! The booklet of an album, one page at a time.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::ComponentHandle;

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::source::SourceError;
use crate::next::ui::{AppWindow, BookletPage, Route};
use crate::next::view::booklet;

pub struct Booklet {
    page: Rc<Page>,
}

impl Booklet {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    album_id: RefCell<String>,
    entry: Cell<usize>,
    title: RefCell<String>,
    count: Cell<usize>,
    number: Cell<usize>,
    pictures: Covers,
    /// Counts arrivals, departures and turns, so a late answer is dropped.
    generation: Cell<u64>,
}

impl Feature for Booklet {
    fn routes(&self) -> &'static [Route] {
        &[Route::Booklet]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<BookletPage>();
        global.on_closed({
            let ctx = ctx.clone();
            move || ctx.nav.back(&ctx)
        });
        let turns = |step: isize| {
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.turn(&ctx, step)
        };
        global.on_previous_clicked(turns(-1));
        global.on_next_clicked(turns(1));
        global.on_try_again_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.draw(&ctx)
        });
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        let Some(id) = place.subject.clone() else {
            ctx.show_error("No album was chosen.");
            return;
        };
        let (entry, album) = booklet::parts(&id);
        self.page.entry.set(entry);
        self.page.load(ctx, album.to_owned());
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.album_id.take();
        self.page.title.take();
        self.page.count.set(0);
        self.page.number.set(0);
        self.page.show(ctx);
    }
}

impl Page {
    fn load(self: &Rc<Self>, ctx: &Ctx, id: String) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        let entry = page.entry.get();
        slint::spawn_local(async move {
            let answer = async {
                let album = ctx.source.album(&id).await?;
                let count = ctx.source.booklet_pages(&id, entry).await?;
                Ok::<_, SourceError>((album.album.name, count))
            }
            .await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok((title, count)) => {
                    page.album_id.replace(id);
                    page.title.replace(title);
                    page.count.set(count);
                    page.draw(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn turn(self: &Rc<Self>, ctx: &Ctx, step: isize) {
        let number = booklet::turned(self.number.get(), step, self.count.get());
        if number != self.number.get() {
            self.number.set(number);
            self.draw(ctx);
        }
    }

    /// Shows the page the person is at, or that it cannot be drawn.
    fn draw(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        self.show(ctx);
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        let (id, number) = (page.album_id.borrow().clone(), page.number.get());
        let entry = page.entry.get();
        slint::spawn_local(async move {
            let answer = ctx.source.booklet_page(&id, entry, number).await;
            if page.generation.get() != generation {
                return;
            }
            let Some(ui) = ctx.ui() else { return };
            let global = ui.global::<BookletPage>();
            match answer {
                Ok(path) => global.set_page(page.pictures.image(&path)),
                // The screen says it itself, with a button to try again.
                Err(_) => global.set_page_not_drawn(true),
            }
        })
        .expect("the event loop is running when a page is asked for");
    }

    /// Shows where the person is, with no picture until it is in.
    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let (number, count) = (self.number.get(), self.count.get());
        let global = ui.global::<BookletPage>();
        global.set_title(self.title.borrow().as_str().into());
        global.set_position(booklet::position(number, count).into());
        global.set_has_previous(booklet::turned(number, -1, count) != number);
        global.set_has_next(booklet::turned(number, 1, count) != number);
        global.set_page(Default::default());
        global.set_page_not_drawn(false);
    }
}
