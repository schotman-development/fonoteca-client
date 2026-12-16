//! Radio: the listener's own, curated and directory stations on shelves, and one genre's or
//! country's stations on a page of their own.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::browse::{GENRE_STATIONS, SHELF_STATIONS, station as station_form, streams_one};
use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::song_menu;
use crate::next::source::SourceError;
use crate::next::ui::{
    AppWindow, Chrome, Form, LanguageChoice, RadioPage, Route, Station, StationShelfData,
};
use crate::next::view::radio::{self, Overlay, Shelf, ShownStation, Stations};
use crate::{radio::Station as Tuned, zone};

pub struct Radio {
    page: Rc<Page>,
}

impl Radio {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    stations: RefCell<Stations>,
    picked_languages: RefCell<Vec<String>>,
    shelves: RefCell<Vec<Shelf>>,
    /// The id of the genre or country page, while one is shown.
    genre: RefCell<Option<String>>,
    genre_found: RefCell<Vec<radiobrowser::Station>>,
    genre_shown: RefCell<Vec<ShownStation>>,
    overlay: RefCell<Overlay>,
    covers: Covers,
    /// Counts arrivals, departures and reloads, so an answer that comes too late is dropped.
    generation: Cell<u64>,
}

impl Feature for Radio {
    fn routes(&self) -> &'static [Route] {
        &[Route::Radio, Route::RadioGenre]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let radio = ui.global::<RadioPage>();
        self.page.wire_overlays(ctx, &radio);
        self.page.wire_stations(ctx, &radio);
        self.page.wire_genre_page(ctx, &radio);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        let genre =
            (place.route == Route::RadioGenre).then(|| place.subject.clone().unwrap_or_default());
        *self.page.genre.borrow_mut() = genre;
        self.page.genre_found.borrow_mut().clear();
        self.page.refresh_stations(ctx);
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.show(ctx, Overlay::Nothing);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let is_open = *self.page.overlay.borrow() != Overlay::Nothing;
        if is_open {
            self.page.show(ctx, Overlay::Nothing);
        }
        is_open
    }
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Page {
    fn wire_overlays(self: &Rc<Self>, ctx: &Ctx, radio: &RadioPage<'_>) {
        radio.on_languages_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let next = match *page.overlay.borrow() {
                    Overlay::Languages => Overlay::Nothing,
                    _ => Overlay::Languages,
                };
                page.show(&ctx, next);
            }
        });
        let closes = || {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.show(&ctx, Overlay::Nothing)
        };
        radio.on_languages_dismissed(closes());
        radio.on_station_cancelled(closes());
        radio.on_add_station_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.open_dialog(&ctx, Overlay::NewStation, None)
        });
        radio.on_station_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |shelf, index, x, y| {
                page.toggle_station_menu(&ctx, row_of(shelf), row_of(index), x, y);
            }
        });
    }

    fn wire_stations(self: &Rc<Self>, ctx: &Ctx, radio: &RadioPage<'_>) {
        radio.on_language_toggled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index, chosen| page.toggle_language(&ctx, row_of(index), chosen)
        });
        radio.on_station_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |shelf, index| {
                if let Some(station) = page.station_at(row_of(shelf), row_of(index)) {
                    page.play(&ctx, station);
                }
            }
        });
        radio.on_see_all_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |shelf| {
                let id = page
                    .shelves
                    .borrow()
                    .get(row_of(shelf))
                    .and_then(|shelf| shelf.see_all.clone());
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::RadioGenre, id));
                }
            }
        });
        radio.on_station_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Some(station) = page.station_of_menu()
                    && let Some(id) = station.saved_id.clone()
                {
                    page.open_dialog(&ctx, Overlay::EditStation { id }, Some(&station));
                }
            }
        });
        radio.on_station_deleted({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let station = page.station_of_menu();
                page.show(&ctx, Overlay::Nothing);
                if let Some(station) = station {
                    page.delete(&ctx, station);
                }
            }
        });
        radio.on_station_created({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.submit_dialog(&ctx)
        });
    }

    fn wire_genre_page(self: &Rc<Self>, ctx: &Ctx, radio: &RadioPage<'_>) {
        radio.on_genre_station_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index| {
                let station = page.genre_shown.borrow().get(row_of(index)).cloned();
                if let Some(station) = station {
                    page.play(&ctx, station);
                }
            }
        });
        radio.on_genre_station_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index, x, y| page.toggle_station_menu(&ctx, 0, row_of(index), x, y)
        });
        radio.on_station_saved({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let station = page.station_of_menu();
                page.show(&ctx, Overlay::Nothing);
                if let Some(station) = station {
                    page.save(&ctx, station);
                }
            }
        });
    }

    fn station_at(&self, shelf: usize, index: usize) -> Option<ShownStation> {
        self.shelves
            .borrow()
            .get(shelf)?
            .stations
            .get(index)
            .cloned()
    }

    fn station_of_menu(&self) -> Option<ShownStation> {
        let Overlay::StationMenu { shelf, index, .. } = *self.overlay.borrow() else {
            return None;
        };
        if self.genre.borrow().is_some() {
            self.genre_shown.borrow().get(index).cloned()
        } else {
            self.station_at(shelf, index)
        }
    }

    fn toggle_station_menu(&self, ctx: &Ctx, shelf: usize, index: usize, x: f32, y: f32) {
        let Some(ui) = ctx.ui() else { return };
        // The design draws no station menu on a phone, so a long press opens the shared action
        // menu, a sheet there.
        if ui.global::<Chrome>().get_form() == Form::Phone {
            if let Some(station) = self.station_at(shelf, index) {
                let is_own = station.saved_id.is_some();
                song_menu::station_tile(
                    ctx,
                    Tuned {
                        name: station.name,
                        stream: station.stream,
                    },
                    !is_own,
                );
            }
            return;
        }
        let asked = Overlay::StationMenu { shelf, index, x, y };
        let is_open = matches!(
            *self.overlay.borrow(),
            Overlay::StationMenu { shelf: open_shelf, index: open_index, .. }
                if (open_shelf, open_index) == (shelf, index)
        );
        self.show(ctx, if is_open { Overlay::Nothing } else { asked });
    }

    fn open_dialog(&self, ctx: &Ctx, dialog: Overlay, station: Option<&ShownStation>) {
        let Some(ui) = ctx.ui() else { return };
        let radio = ui.global::<RadioPage>();
        let field =
            |value: fn(&ShownStation) -> &str| station.map(value).unwrap_or_default().into();
        radio.set_new_station_name(field(|station| &station.name));
        radio.set_new_station_address(field(|station| &station.stream));
        radio.set_new_station_home_page(field(|station| &station.home_page));
        self.show(ctx, dialog);
    }

    fn show(&self, ctx: &Ctx, overlay: Overlay) {
        *self.overlay.borrow_mut() = overlay;
        let Some(ui) = ctx.ui() else { return };
        let radio = ui.global::<RadioPage>();
        let overlay = self.overlay.borrow();
        radio.set_languages_open(*overlay == Overlay::Languages);
        radio.set_station_menu_open(matches!(*overlay, Overlay::StationMenu { .. }));
        if let Overlay::StationMenu { x, y, .. } = *overlay {
            // Only the listener's own stations can be edited or deleted.
            let is_own = self
                .station_of_menu()
                .is_some_and(|station| station.saved_id.is_some());
            radio.set_station_menu_saves(!is_own);
            radio.set_station_menu_x(x);
            radio.set_station_menu_y(y);
        }
        radio.set_editing_station(matches!(*overlay, Overlay::EditStation { .. }));
        radio.set_adding_station(matches!(
            *overlay,
            Overlay::NewStation | Overlay::EditStation { .. }
        ));
    }

    fn toggle_language(self: &Rc<Self>, ctx: &Ctx, index: usize, chosen: bool) {
        let name = self.stations.borrow().language_names.get(index).cloned();
        let Some(name) = name else { return };
        radio::toggle_language(&mut self.picked_languages.borrow_mut(), &name, chosen);
        self.refresh_languages(ctx);
        self.load(ctx);
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let genre = page.genre.borrow().clone();
            let answer = match &genre {
                Some(id) => page.load_genre(&ctx, id, generation).await,
                None => page.load_shelves(&ctx, generation).await,
            };
            if let Err(error) = answer
                && page.generation.get() == generation
            {
                ctx.show_error(&error.to_string());
            }
        })
        .expect("the event loop is running when stations are asked for");
    }

    async fn fetch_names(&self, ctx: &Ctx) -> Result<Stations, SourceError> {
        let countries = ctx.source.directory_countries().await?;
        Ok(Stations {
            saved: ctx.source.saved_stations().await?,
            countries: countries
                .into_iter()
                .map(|country| (country.iso_3166_1, country.name))
                .collect(),
            language_names: ctx.source.directory_languages().await?,
            ..Stations::default()
        })
    }

    /// Shows each shelf as the directory answers for it: all of them take long the first time.
    /// The shelves of the last visit stay until their answers come.
    async fn load_shelves(&self, ctx: &Ctx, generation: u64) -> Result<(), SourceError> {
        let mut stations = self.fetch_names(ctx).await?;
        stations.catalogue = ctx.source.station_catalogue().await?;
        stations.genres = ctx.source.library_genres().await?;
        if self.generation.get() != generation {
            return Ok(());
        }
        stations.directory = std::mem::take(&mut self.stations.borrow_mut().directory);
        *self.stations.borrow_mut() = stations;
        self.show_stations(ctx);
        let languages = self.picked_languages.borrow().clone();
        for (number, id) in radio::shelf_ids(zone::country()) {
            let found = ctx
                .source
                .directory_stations(&id, &languages, SHELF_STATIONS)
                .await?;
            if self.generation.get() != generation {
                return Ok(());
            }
            {
                let directory = &mut self.stations.borrow_mut().directory;
                directory.retain(|(kept, _)| *kept != number);
                directory.push((number, found));
            }
            self.show_stations(ctx);
        }
        Ok(())
    }

    /// A genre page asks for no shelves, so those the radio page has stay.
    async fn load_genre(&self, ctx: &Ctx, id: &str, generation: u64) -> Result<(), SourceError> {
        let answered = self.fetch_names(ctx).await?;
        let languages = self.picked_languages.borrow().clone();
        let genre_found = ctx
            .source
            .directory_stations(id, &languages, GENRE_STATIONS)
            .await?;
        if self.generation.get() != generation {
            return Ok(());
        }
        {
            let mut stations = self.stations.borrow_mut();
            stations.saved = answered.saved;
            stations.countries = answered.countries;
            stations.language_names = answered.language_names;
        }
        *self.genre_found.borrow_mut() = genre_found;
        self.show_stations(ctx);
        Ok(())
    }

    fn show_stations(&self, ctx: &Ctx) {
        self.refresh_stations(ctx);
        self.refresh_languages(ctx);
    }

    fn play(&self, ctx: &Ctx, station: ShownStation) {
        self.show(ctx, Overlay::Nothing);
        ctx.player.play_station(&Tuned {
            name: station.name,
            stream: station.stream,
        });
    }

    fn submit_dialog(self: &Rc<Self>, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let radio = ui.global::<RadioPage>();
        let name = radio.get_new_station_name().trim().to_owned();
        let stream = radio.get_new_station_address().trim().to_owned();
        let home_page = radio.get_new_station_home_page().trim().to_owned();
        if name.is_empty() || stream.is_empty() {
            return;
        }
        let edited = match &*self.overlay.borrow() {
            Overlay::EditStation { id } => Some(id.clone()),
            _ => None,
        };
        self.show(ctx, Overlay::Nothing);
        let done = format!("Saved {name}.");
        self.change(ctx, done, async move |ctx| {
            let station = station_form(&name, &stream, &home_page);
            match &edited {
                Some(id) => ctx.source.update_station(id, station).await,
                None => ctx.source.create_station(station).await,
            }
        });
    }

    /// Keeps a directory station, unless the server has one of its addresses already.
    fn save(self: &Rc<Self>, ctx: &Ctx, station: ShownStation) {
        if streams_one(&self.stations.borrow().saved, &station.streams) {
            ctx.show_done(&format!("{} is saved already.", station.name));
            return;
        }
        let done = format!("Saved {}.", station.name);
        self.change(ctx, done, async move |ctx| {
            let form = station_form(&station.name, &station.stream, &station.home_page);
            ctx.source.create_station(form).await
        });
    }

    fn delete(self: &Rc<Self>, ctx: &Ctx, station: ShownStation) {
        let Some(id) = station.saved_id else { return };
        let done = format!("Deleted {}.", station.name);
        self.change(ctx, done, async move |ctx| {
            ctx.source.delete_station(&id).await
        });
    }

    /// Has the source change the listener's stations, says so, and asks for them again.
    fn change(
        self: &Rc<Self>,
        ctx: &Ctx,
        done: String,
        task: impl AsyncFnOnce(&Ctx) -> Result<(), SourceError> + 'static,
    ) {
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            match task(&ctx).await {
                Ok(()) => {
                    ctx.show_done(&done);
                    page.load(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a station is changed");
    }

    fn refresh_stations(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let radio = ui.global::<RadioPage>();
        let stations = self.stations.borrow();
        match &*self.genre.borrow() {
            Some(id) => {
                let shown = radio::page_stations(&stations, &self.genre_found.borrow());
                radio.set_genre_name(radio::page_title(&stations, id).into());
                radio.set_genre_stations(self.tiles(&shown));
                *self.genre_shown.borrow_mut() = shown;
            }
            None => {
                let picked = self.picked_languages.borrow();
                let shelves = radio::shelves(&stations, &picked, zone::country());
                radio.set_shelves(model_of(shelves.iter().map(|shelf| StationShelfData {
                    title: shelf.title.as_str().into(),
                    stations: self.tiles(&shelf.stations),
                    has_see_all: shelf.see_all.is_some(),
                    has_arrows: shelf.has_arrows,
                })));
                *self.shelves.borrow_mut() = shelves;
            }
        }
    }

    fn refresh_languages(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let choices = radio::language_choices(
            &self.stations.borrow().language_names,
            &self.picked_languages.borrow(),
        );
        let radio = ui.global::<RadioPage>();
        let shown = radio.get_languages();
        // Changed in place where possible, so the open list keeps its ticks' focus.
        let choices: Vec<_> = choices
            .into_iter()
            .map(|(name, chosen)| LanguageChoice {
                name: name.into(),
                chosen,
            })
            .collect();
        if shown.row_count() == choices.len() {
            for (row, choice) in choices.into_iter().enumerate() {
                shown.set_row_data(row, choice);
            }
        } else {
            radio.set_languages(model_of(choices.into_iter()));
        }
    }

    fn tiles(&self, stations: &[ShownStation]) -> ModelRc<Station> {
        model_of(stations.iter().map(|station| Station {
            name: station.name.as_str().into(),
            detail: station.detail.as_str().into(),
            // ponytail: a path on this device, as sample data has; a server source needs its
            // logos fetched before they get here.
            cover: if station.cover.is_empty() {
                Default::default()
            } else {
                self.covers.image(Path::new(&station.cover))
            },
            is_saved: station.is_saved,
        }))
    }
}

fn model_of<Row: Clone + 'static>(rows: impl Iterator<Item = Row>) -> ModelRc<Row> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use slint::{PhysicalSize, Timer};

    use super::*;
    use crate::next::ui::{SharedChrome, SidebarPage};

    const DESKTOP: (u32, u32) = (1440, 1187);
    const PHONE: (u32, u32) = (412, 915);

    fn let_the_window_settle() {
        Timer::single_shot(Duration::from_millis(300), || {
            slint::quit_event_loop().expect("the event loop is running");
        });
        slint::run_event_loop_until_quit().expect("the event loop runs");
    }

    fn photograph(ui: &AppWindow, name: &str) {
        let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
        for (form, (width, height)) in [("desktop", DESKTOP), ("phone", PHONE)] {
            ui.window().set_size(PhysicalSize::new(width, height));
            let_the_window_settle();
            let pixels = ui.window().take_snapshot().unwrap();
            image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec())
                .unwrap()
                .save(directory.join(format!("{name}-{form}.png")))
                .unwrap();
        }
        ui.window()
            .set_size(PhysicalSize::new(DESKTOP.0, DESKTOP.1));
        let_the_window_settle();
    }

    fn titles(radio: &RadioPage<'_>) -> Vec<String> {
        radio
            .get_shelves()
            .iter()
            .map(|shelf| shelf.title.to_string())
            .collect()
    }

    fn own_names(radio: &RadioPage<'_>) -> Vec<String> {
        let own = radio.get_shelves().row_data(0).unwrap();
        own.stations
            .iter()
            .map(|station| station.name.to_string())
            .collect()
    }

    /// Drives both radio screens through their global and writes them as PNGs to $SNAPSHOT_DIR.
    #[test]
    #[ignore = "needs a display"]
    fn radio_screens_play_save_edit_and_delete_stations() {
        *zone::TESTS.lock().unwrap() = "Europe/Amsterdam".into();
        let ui = AppWindow::new().unwrap();
        crate::next::start(&ui);
        ui.show().unwrap();
        let chrome = ui.global::<Chrome>();
        let radio = ui.global::<RadioPage>();
        ui.window()
            .set_size(PhysicalSize::new(DESKTOP.0, DESKTOP.1));
        ui.global::<SharedChrome>()
            .invoke_page_selected(SidebarPage::Radio);
        let_the_window_settle();
        assert_eq!(titles(&radio)[0], "Your stations");
        assert!(titles(&radio).contains(&"Top in the Netherlands".to_owned()));
        assert_eq!(own_names(&radio), ["Radio Meridian", "Attic Tapes"]);
        photograph(&ui, "radio");

        // The top of a page this long is only reachable if it scrolls from its first row.
        let languages_button =
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(&ui, "Languages")
                .next()
                .expect("the Languages button is drawn");
        assert!(languages_button.absolute_position().y > 0.0);

        radio.invoke_languages_clicked();
        radio.invoke_language_toggled(0, true);
        let_the_window_settle();
        assert!(radio.get_languages().row_data(0).unwrap().chosen);
        assert!(titles(&radio).contains(&"Curated · Dutch".to_owned()));
        photograph(&ui, "radio-languages");
        chrome.invoke_escape();
        assert!(!radio.get_languages_open());
        assert_eq!(chrome.get_route(), Route::Radio);

        radio.invoke_station_clicked(0, 1);
        ui.global::<SharedChrome>().invoke_seeked(0.5);
        let_the_window_settle();
        let playing = chrome.get_playing_track();
        assert_eq!(playing.title.as_str(), "Attic Tapes");
        assert!(playing.is_playing);

        radio.invoke_station_menu_clicked(1, 0, 400.0, 300.0);
        assert!(
            radio.get_station_menu_open() && radio.get_station_menu_saves(),
            "a station that is not the listener's own is offered to be saved"
        );
        radio.invoke_station_menu_clicked(1, 0, 400.0, 300.0);
        assert!(!radio.get_station_menu_open());
        radio.invoke_station_menu_clicked(0, 1, 420.0, 330.0);
        assert!(radio.get_station_menu_open() && !radio.get_station_menu_saves());
        photograph(&ui, "radio-menu");
        radio.invoke_station_edited();
        assert!(radio.get_adding_station() && radio.get_editing_station());
        assert_eq!(radio.get_new_station_name().as_str(), "Attic Tapes");
        radio.set_new_station_name("Cellar Tapes".into());
        photograph(&ui, "radio-edit");
        radio.invoke_station_created();
        let_the_window_settle();
        assert_eq!(own_names(&radio), ["Radio Meridian", "Cellar Tapes"]);

        radio.invoke_add_station_clicked();
        assert!(radio.get_adding_station() && !radio.get_editing_station());
        assert_eq!(radio.get_new_station_name().as_str(), "");
        radio.set_new_station_name("Kitchen".into());
        radio.invoke_station_created();
        assert!(
            radio.get_adding_station(),
            "a station without an address is not made"
        );
        radio.set_new_station_address("https://kitchen.example/live".into());
        radio.invoke_station_created();
        let_the_window_settle();
        assert_eq!(own_names(&radio).len(), 3);
        radio.invoke_add_station_clicked();
        radio.invoke_station_cancelled();
        assert!(!radio.get_adding_station());

        radio.invoke_station_menu_clicked(0, 2, 420.0, 330.0);
        radio.invoke_station_deleted();
        let_the_window_settle();
        assert_eq!(own_names(&radio).len(), 2);
        assert_eq!(chrome.get_toast_message().as_str(), "Deleted Kitchen.");

        let jazz = titles(&radio)
            .iter()
            .position(|title| title == "Jazz")
            .unwrap();
        radio.invoke_see_all_clicked(jazz as i32);
        let_the_window_settle();
        assert_eq!(chrome.get_route(), Route::RadioGenre);
        assert_eq!(radio.get_genre_name().as_str(), "Jazz");
        assert_eq!(radio.get_genre_stations().row_count(), 7);
        photograph(&ui, "radio-genre");

        radio.invoke_genre_station_clicked(0);
        let_the_window_settle();
        assert_eq!(
            chrome.get_playing_track().title.as_str(),
            "Jazz aan de Maas"
        );
        radio.invoke_genre_station_menu_clicked(0, 420.0, 330.0);
        photograph(&ui, "radio-genre-menu");
        radio.invoke_station_saved();
        let_the_window_settle();
        assert!(radio.get_genre_stations().row_data(0).unwrap().is_saved);
        radio.invoke_genre_station_menu_clicked(0, 420.0, 330.0);
        radio.invoke_station_saved();
        assert_eq!(
            chrome.get_toast_message().as_str(),
            "Jazz aan de Maas is saved already."
        );

        ui.global::<SharedChrome>().invoke_back();
        let_the_window_settle();
        assert_eq!(chrome.get_route(), Route::Radio);
        assert_eq!(own_names(&radio).len(), 3);
    }
}
