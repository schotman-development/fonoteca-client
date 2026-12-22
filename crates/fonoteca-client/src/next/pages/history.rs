//! History: what was played, the latest first, a page at a time.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use opensubsonic::Child;
use slint::ComponentHandle;

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::songs::toggle_loved;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::song_menu::{self, About};
use crate::next::source::history::Listen;
use crate::next::ui::{AppWindow, HistoryEntry, HistoryPage, PickList, Route};
use crate::next::view::history;

pub struct History {
    page: Rc<Page>,
}

impl History {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    listens: RefCell<Vec<Listen>>,
    /// Which page of them is shown, counted from 0.
    number: Cell<usize>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for History {
    fn routes(&self) -> &'static [Route] {
        &[Route::History]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<HistoryPage>();
        global.on_entry_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| page.play_from(&ctx, usize::try_from(row).unwrap_or(usize::MAX))
        });
        global.on_entry_heart_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let listen = usize::try_from(row)
                    .ok()
                    .and_then(|row| page.shown().into_iter().nth(row))
                    .filter(|listen| listen.in_library);
                if let Some(listen) = listen {
                    let page = page.clone();
                    toggle_loved(&ctx, listen.song, move |ctx| page.load(ctx));
                }
            }
        });
        global.on_entry_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let listen = usize::try_from(row)
                    .ok()
                    .and_then(|row| page.shown().into_iter().nth(row))
                    .filter(|listen| listen.in_library);
                if let Some(listen) = listen {
                    let page = page.clone();
                    song_menu::open(
                        &ctx,
                        About {
                            songs: vec![listen.song],
                            changed: Some(Rc::new(move |ctx| page.load(ctx))),
                            ..About::default()
                        },
                    );
                }
            }
        });
        let turns = |step: isize| {
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                let number = page.number.get().saturating_add_signed(step);
                page.number.set(number);
                page.show(&ctx);
            }
        };
        global.on_previous_page_clicked(turns(-1));
        global.on_next_page_clicked(turns(1));
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.load(ctx);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
    }

    fn leave(&self, _ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.number.set(0);
    }
}

impl Page {
    /// The listens of the page shown.
    fn shown(&self) -> Vec<Listen> {
        let listens = self.listens.borrow();
        let range = history::range(listens.len(), self.number.get());
        listens[range].to_vec()
    }

    /// Plays the songs of the page that the library holds, starting with the one at `row`.
    fn play_from(&self, ctx: &Ctx, row: usize) {
        let listens = self.shown();
        if !listens.get(row).is_some_and(|listen| listen.in_library) {
            return;
        }
        let from = listens[..row].iter().filter(|l| l.in_library).count();
        let songs: Vec<Child> = listens
            .into_iter()
            .filter(|listen| listen.in_library)
            .map(|listen| listen.song)
            .collect();
        ctx.player.play_songs(songs, from);
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = ctx.source.history().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(listens) => {
                    *page.listens.borrow_mut() = listens;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when history is asked for");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<HistoryPage>();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        let shown = history::build(&self.listens.borrow(), self.number.get(), now);
        // A listen from elsewhere of a song the library does not hold cannot be picked.
        let picks = self
            .shown()
            .iter()
            .map(|listen| match listen.in_library {
                true => vec![Pick::song(&listen.song)],
                false => Vec::new(),
            })
            .collect();
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::History, 0, picks);
        let marks = marks.into_iter().chain(std::iter::repeat(false));
        global.set_entries(model_of(shown.entries.iter().zip(marks).map(
            |(entry, selected)| HistoryEntry {
                selected,
                title: entry.title.as_str().into(),
                artist: entry.artist.as_str().into(),
                album: entry.album.as_str().into(),
                when: entry.when.as_str().into(),
                cover: self.covers.image(Path::new(&entry.cover)),
                in_library: entry.in_library,
                loved: entry.is_loved,
            },
        )));
        global.set_has_previous_page(shown.has_previous);
        global.set_has_next_page(shown.has_next);
    }
}
