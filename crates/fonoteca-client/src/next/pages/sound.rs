//! Sound processing with its parametric EQ and presets, and OPRA's headphone presets.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::headphones::{MAX_ROWS, kind, note, preset_text};
use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::settings::{list_choices, row_of};
use crate::next::route::Place;
use crate::next::ui::{
    AppWindow, Chrome, EqBandEntry, EqPoint, Form, HeadphoneEntry, MenuAction, MenuEntryKind,
    PresetEntry, Route, SoundPage,
};
use crate::next::view::sound::{self, BandNumber, LineKind, MenuLine, PresetAction, Select};
use crate::opra::{self, Catalog, ProductId};
use crate::prefs::{Equalizer, Prefs};
use crate::sound::{NEW_BAND, band_line, decimal, number, parametric};
use crate::sound_presets;

const LOADING_NOTE: &str = "Loading the headphone presets…";

pub struct Sound {
    page: Rc<Page>,
}

impl Sound {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

/// What floats over the sound processing page.
#[derive(Clone, PartialEq, Default)]
enum Overlay {
    #[default]
    Closed,
    Headroom,
    /// The preset menu, with the devices of one of its lines when that was opened.
    Menu(Option<PresetAction>),
    Select(Select),
    SavePreset,
    RenamePreset,
    PasteAutoEq,
}

#[derive(Default)]
struct Page {
    overlay: RefCell<Overlay>,
    picked_band: Cell<Option<usize>>,
    /// What the menu's lines do, in the order shown.
    menu: RefCell<Vec<PresetAction>>,
    device_menu: RefCell<Vec<PresetAction>>,
    points: Rc<VecModel<EqPoint>>,
    catalog: Arc<OnceLock<Result<Catalog, String>>>,
    is_loading_catalog: Cell<bool>,
    listed: RefCell<Vec<ProductId>>,
    picked_headphone: Cell<Option<ProductId>>,
}

impl Feature for Sound {
    fn routes(&self) -> &'static [Route] {
        &[Route::SettingSound, Route::SettingHeadphones]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let sound = ui.global::<SoundPage>();
        sound.set_eq_points(ModelRc::from(self.page.points.clone()));
        self.page.wire_selects(ctx, &sound);
        self.page.wire_presets(ctx, &sound);
        self.page.wire_equalizer(ctx, &sound);
        self.page.wire_headphones(ctx, &sound);
        self.page.show(ctx);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        if place.route == Route::SettingHeadphones {
            self.page.load_catalog(ctx);
        } else {
            self.page.show(ctx);
        }
    }

    fn leave(&self, ctx: &Ctx, route: Route) {
        if route == Route::SettingHeadphones {
            self.page.picked_headphone.set(None);
            if let Some(ui) = ctx.ui() {
                let sound = ui.global::<SoundPage>();
                sound.set_search("".into());
                self.page.search(&sound, "");
            }
        } else {
            self.page.open(ctx, Overlay::Closed);
            self.page.picked_band.set(None);
        }
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let open = self.page.overlay.borrow().clone();
        let beneath = match open {
            Overlay::Closed => return false,
            // The list of devices closes before the menu it hangs from.
            Overlay::Menu(Some(_)) => Overlay::Menu(None),
            _ => Overlay::Closed,
        };
        self.page.open(ctx, beneath);
        true
    }
}

impl Page {
    /// Puts the saved processing on the page.
    fn show(&self, ctx: &Ctx) {
        self.show_summary(ctx);
        self.show_fields(ctx);
    }

    /// Everything but the boxes numbers are typed in, which showing again would take the
    /// keyboard from.
    fn show_summary(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SoundPage>();
        let saved = ctx.source.preferences();
        page.set_preset(sound::preset_name(&saved).into());
        let [first, second] = sound::preset_notes(&saved);
        page.set_preset_first_note(first.into());
        page.set_preset_second_note(second.into());
        page.set_headroom_value(sound::headroom_label(&saved).into());
        page.set_crossfeed_value(sound::crossfeed_label(&saved).into());
        page.set_upsampling_value(sound::upsampling_label(&saved).into());
        page.set_eq_on(saved.sound.eq_on);
        self.show_graph(&page, &saved);
    }

    /// Points already there are changed where they are, as a drag holds one of them.
    fn show_graph(&self, page: &SoundPage<'_>, saved: &Prefs) {
        let picked = self.picked_band.get();
        let points: Vec<_> = sound::points(saved)
            .into_iter()
            .enumerate()
            .map(|(row, point)| EqPoint {
                number: row as i32 + 1,
                hertz: point.hertz,
                gain: point.gain,
                picked: picked == Some(row),
            })
            .collect();
        if self.points.row_count() == points.len() {
            for (row, point) in points.into_iter().enumerate() {
                self.points.set_row_data(row, point);
            }
        } else {
            self.points.set_vec(points);
        }
        page.set_eq_curve(ModelRc::new(VecModel::from(sound::curve(saved))));
        page.set_picked_band(
            picked
                .map_or_else(String::new, |row| sound::band_words(row, saved))
                .into(),
        );
    }

    fn show_fields(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SoundPage>();
        let saved = ctx.source.preferences();
        page.set_preamp(decimal(saved.sound.eq.preamp).into());
        let bands: Vec<_> = saved
            .sound
            .eq
            .bands
            .iter()
            .enumerate()
            .map(|(row, band)| {
                let text = band_line(band);
                EqBandEntry {
                    number: row as i32 + 1,
                    picked: self.picked_band.get() == Some(row),
                    filter: sound::filter_label(band).into(),
                    hertz: text.frequency.into(),
                    gain: text.gain.into(),
                    quality_factor: text.q.into(),
                }
            })
            .collect();
        // A new model, so that boxes typed in take the saved numbers again.
        page.set_bands(ModelRc::new(VecModel::from(bands)));
    }

    fn save(&self, ctx: &Ctx, change: impl FnOnce(&mut Prefs)) {
        let mut saved = ctx.source.preferences();
        change(&mut saved);
        ctx.source.keep_preferences(&saved);
        ctx.player.settings_changed();
    }

    fn change(&self, ctx: &Ctx, change: impl FnOnce(&mut Prefs)) {
        self.save(ctx, change);
        self.show(ctx);
    }

    /// Makes `eq` the EQ, and turns the EQ on to hear it.
    fn load_equalizer(&self, ctx: &Ctx, eq: Equalizer) {
        self.picked_band.set(None);
        self.change(ctx, |saved| {
            saved.sound.eq = eq;
            saved.sound.eq_on = true;
        });
    }

    /// Shows `overlay` and nothing else that floats.
    fn open(&self, ctx: &Ctx, overlay: Overlay) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SoundPage>();
        let saved = ctx.source.preferences();
        page.set_headroom_open(overlay == Overlay::Headroom);
        page.set_headroom_choices(list_choices(sound::headroom_offer(&saved)));
        page.set_save_preset_open(overlay == Overlay::SavePreset);
        page.set_rename_open(overlay == Overlay::RenamePreset);
        if overlay == Overlay::PasteAutoEq {
            page.set_autoeq_text("".into());
        }
        page.set_paste_open(overlay == Overlay::PasteAutoEq);
        match &overlay {
            Overlay::Select(select) => {
                let offer = sound::offer(*select, &saved);
                page.set_picker_title(offer.title.into());
                page.set_picker_choices(list_choices(offer));
            }
            _ => page.set_picker_title("".into()),
        }
        self.show_menu(ctx, &ui, &overlay, &saved);
        *self.overlay.borrow_mut() = overlay;
    }

    /// The desktop shows a line's devices beside the menu; the phone's sheet shows them in the
    /// menu's place.
    fn show_menu(&self, ctx: &Ctx, ui: &AppWindow, overlay: &Overlay, saved: &Prefs) {
        let page = ui.global::<SoundPage>();
        let Overlay::Menu(chooser) = overlay else {
            page.set_preset_menu_open(false);
            page.set_device_list_line(-1);
            return;
        };
        let devices = ctx.source.sound_devices();
        let mut lines = sound::preset_menu(saved, &devices);
        let mut beside = Vec::new();
        let mut line_beside = -1;
        if let Some(chooser) = chooser {
            let chosen = sound::device_menu(chooser, saved, &devices);
            if ui.global::<Chrome>().get_form() == Form::Phone {
                lines = chosen;
            } else {
                line_beside = lines
                    .iter()
                    .position(|line| line.action == *chooser)
                    .map_or(-1, |row| row as i32);
                beside = chosen;
            }
        }
        *self.menu.borrow_mut() = lines.iter().map(|line| line.action.clone()).collect();
        *self.device_menu.borrow_mut() = beside.iter().map(|line| line.action.clone()).collect();
        page.set_preset_actions(menu_actions(lines));
        page.set_device_actions(menu_actions(beside));
        page.set_device_list_line(line_beside);
        page.set_preset_menu_open(true);
    }

    fn act(&self, ctx: &Ctx, action: PresetAction) {
        match action {
            PresetAction::ChooseLink | PresetAction::ChooseUnlink => {
                self.open(ctx, Overlay::Menu(Some(action)));
                return;
            }
            PresetAction::SaveAs => return self.ask_for_name(ctx, Overlay::SavePreset),
            PresetAction::Rename => return self.ask_for_name(ctx, Overlay::RenamePreset),
            PresetAction::Save => self.change(ctx, |saved| {
                if let Some(name) = saved.sound_preset.clone() {
                    sound_presets::save_as(saved, &name);
                }
            }),
            PresetAction::Link(device) => self.change(ctx, |saved| {
                sound_presets::link(saved, &device.key, &device.name);
            }),
            PresetAction::Unlink(key) => {
                self.change(ctx, |saved| sound_presets::unlink(saved, &key));
            }
            PresetAction::Delete => self.change(ctx, sound_presets::delete),
        }
        self.open(ctx, Overlay::Closed);
    }

    fn ask_for_name(&self, ctx: &Ctx, dialog: Overlay) {
        if let Some(ui) = ctx.ui() {
            let name = match dialog {
                Overlay::RenamePreset => ctx.source.preferences().sound_preset.unwrap_or_default(),
                _ => String::new(),
            };
            ui.global::<SoundPage>().set_preset_name(name.into());
        }
        self.open(ctx, dialog);
    }

    fn wire_selects(self: &Rc<Self>, ctx: &Ctx, page: &SoundPage<'_>) {
        let opens = |overlay: Overlay| {
            let (state, ctx) = (self.clone(), ctx.clone());
            move || state.open(&ctx, overlay.clone())
        };
        page.on_preset_clicked(opens(Overlay::Select(Select::Preset)));
        page.on_crossfeed_clicked(opens(Overlay::Select(Select::Crossfeed)));
        page.on_upsampling_clicked(opens(Overlay::Select(Select::Upsampling)));
        page.on_paste_autoeq_clicked(opens(Overlay::PasteAutoEq));
        page.on_picker_dismissed(opens(Overlay::Closed));
        page.on_preset_save_cancelled(opens(Overlay::Closed));
        page.on_paste_cancelled(opens(Overlay::Closed));
        // The headroom's and the menu's buttons close what they opened.
        let toggles = |overlay: Overlay| {
            let (state, ctx) = (self.clone(), ctx.clone());
            move || {
                let is_open = *state.overlay.borrow() == overlay;
                let next = if is_open {
                    Overlay::Closed
                } else {
                    overlay.clone()
                };
                state.open(&ctx, next);
            }
        };
        page.on_headroom_clicked(toggles(Overlay::Headroom));
        page.on_preset_menu_clicked(toggles(Overlay::Menu(None)));
        page.on_band_filter_clicked({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| state.open(&ctx, Overlay::Select(Select::Filter(row_of(row))))
        });
        page.on_picked({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| {
                let Overlay::Select(select) = state.overlay.borrow().clone() else {
                    return;
                };
                if select == Select::Preset {
                    state.picked_band.set(None);
                }
                state.change(&ctx, |saved| sound::pick(select, row_of(row), saved));
                state.open(&ctx, Overlay::Closed);
            }
        });
        page.on_headroom_picked({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| {
                state.change(&ctx, |saved| sound::pick_headroom(row_of(row), saved));
                state.open(&ctx, Overlay::Closed);
            }
        });
    }

    fn wire_presets(self: &Rc<Self>, ctx: &Ctx, page: &SoundPage<'_>) {
        page.on_preset_action_picked({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| {
                let action = state.menu.borrow().get(row_of(row)).cloned();
                if let Some(action) = action {
                    state.act(&ctx, action);
                }
            }
        });
        page.on_device_picked({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| {
                let action = state.device_menu.borrow().get(row_of(row)).cloned();
                if let Some(action) = action {
                    state.act(&ctx, action);
                }
            }
        });
        page.on_preset_saved({
            let (state, ctx) = (self.clone(), ctx.clone());
            move || {
                let Some(ui) = ctx.ui() else { return };
                let name = ui.global::<SoundPage>().get_preset_name();
                state.change(&ctx, |saved| sound_presets::save_as(saved, &name));
                state.open(&ctx, Overlay::Closed);
            }
        });
        page.on_preset_renamed({
            let (state, ctx) = (self.clone(), ctx.clone());
            move || {
                let Some(ui) = ctx.ui() else { return };
                let name = ui.global::<SoundPage>().get_preset_name();
                let mut saved = ctx.source.preferences();
                // A name already taken keeps the dialog open for another.
                if let Err(problem) = sound_presets::rename(&mut saved, &name) {
                    return ctx.show_error(&problem);
                }
                ctx.source.keep_preferences(&saved);
                state.show(&ctx);
                state.open(&ctx, Overlay::Closed);
            }
        });
        page.on_autoeq_used({
            let (state, ctx) = (self.clone(), ctx.clone());
            move || {
                let Some(ui) = ctx.ui() else { return };
                let page = ui.global::<SoundPage>();
                match parametric(&page.get_autoeq_text()) {
                    Ok(eq) => {
                        state.load_equalizer(&ctx, eq);
                        state.open(&ctx, Overlay::Closed);
                    }
                    Err(problem) => ctx.show_error(&problem),
                }
            }
        });
    }

    fn wire_equalizer(self: &Rc<Self>, ctx: &Ctx, page: &SoundPage<'_>) {
        page.on_eq_toggled({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |on| state.change(&ctx, |saved| saved.sound.eq_on = on)
        });
        page.on_headphone_presets_clicked({
            let ctx = ctx.clone();
            move || ctx.nav.open(&ctx, Place::of(Route::SettingHeadphones))
        });
        page.on_preamp_edited({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |typed| {
                if let Some(preamp) = number(&typed) {
                    state.save(&ctx, |saved| saved.sound.eq.preamp = preamp);
                    state.show_summary(&ctx);
                }
            }
        });
        let typed = |which: BandNumber| {
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row: i32, text: slint::SharedString| {
                state.save(&ctx, |saved| {
                    sound::type_band_number(row_of(row), which, &text, saved);
                });
                state.show_summary(&ctx);
            }
        };
        page.on_band_hertz_edited(typed(BandNumber::Hertz));
        page.on_band_gain_edited(typed(BandNumber::Gain));
        page.on_band_quality_factor_edited(typed(BandNumber::Q));
        page.on_point_picked({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |number| {
                state.picked_band.set(row_of(number).checked_sub(1));
                state.show(&ctx);
            }
        });
        // The design says nothing of a drag's end, so each move is saved.
        page.on_point_moved({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |number, hertz, gain| {
                let Some(row) = row_of(number).checked_sub(1) else {
                    return;
                };
                state.change(&ctx, |saved| {
                    sound::move_point(row, hertz.into(), gain.into(), saved);
                });
            }
        });
        page.on_band_added({
            let (state, ctx) = (self.clone(), ctx.clone());
            move || state.change(&ctx, |saved| saved.sound.eq.bands.push(NEW_BAND))
        });
        let remove = |state: &Page, ctx: &Ctx, row: usize| {
            if row >= ctx.source.preferences().sound.eq.bands.len() {
                return;
            }
            state
                .picked_band
                .set(sound::picked_after_removal(state.picked_band.get(), row));
            state.change(ctx, |saved| {
                saved.sound.eq.bands.remove(row);
            });
        };
        page.on_band_removed({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| remove(&state, &ctx, row_of(row))
        });
        page.on_picked_band_removed({
            let (state, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Some(row) = state.picked_band.get() {
                    remove(&state, &ctx, row);
                }
            }
        });
    }

    fn wire_headphones(self: &Rc<Self>, ctx: &Ctx, page: &SoundPage<'_>) {
        page.on_search_edited({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |query| {
                let Some(ui) = ctx.ui() else { return };
                state.picked_headphone.set(None);
                state.search(&ui.global::<SoundPage>(), &query);
            }
        });
        page.on_catalogue_loaded({
            let (state, ctx) = (self.clone(), ctx.clone());
            move || {
                let Some(ui) = ctx.ui() else { return };
                let page = ui.global::<SoundPage>();
                state.search(&page, &page.get_search());
            }
        });
        page.on_headphone_clicked({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| {
                let Some(ui) = ctx.ui() else { return };
                let picked = state.listed.borrow().get(row_of(row)).copied();
                state.picked_headphone.set(picked);
                state.show_picked(&ui.global::<SoundPage>());
            }
        });
        page.on_preset_loaded({
            let (state, ctx) = (self.clone(), ctx.clone());
            move |row| {
                let (Some(Ok(catalog)), Some(id)) =
                    (state.catalog.get(), state.picked_headphone.get())
                else {
                    return;
                };
                let Some(preset) = catalog.product(id).presets.get(row_of(row)) else {
                    return;
                };
                match preset.equalizer() {
                    Ok(eq) => {
                        state.load_equalizer(&ctx, eq);
                        // Back to the EQ, where the preset shows on the graph.
                        ctx.nav.back(&ctx);
                    }
                    Err(problem) => ctx.show_error(&problem),
                }
            }
        });
    }

    /// Reads the bundled catalogue once, off the interface's thread: it takes a moment.
    fn load_catalog(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SoundPage>();
        if self.catalog.get().is_some() {
            return self.search(&page, &page.get_search());
        }
        page.set_directory_note(LOADING_NOTE.into());
        if self.is_loading_catalog.replace(true) {
            return;
        }
        let (catalog, ui) = (self.catalog.clone(), ui.as_weak());
        std::thread::spawn(move || {
            // Only this thread sets it, and only once, so it cannot be taken already.
            let _ = catalog.set(opra::bundled());
            // An error means the app is closing, with nobody left to tell.
            let _ =
                ui.upgrade_in_event_loop(|ui| ui.global::<SoundPage>().invoke_catalogue_loaded());
        });
    }

    /// Lists the headphones that match `query`; nothing until the catalogue is there.
    fn search(&self, page: &SoundPage<'_>, query: &str) {
        let catalog = match self.catalog.get() {
            Some(Ok(catalog)) => catalog,
            Some(Err(problem)) => {
                let note = format!("The headphone presets couldn't be read: {problem}");
                return page.set_directory_note(note.into());
            }
            None => return,
        };
        let found = catalog.search(query);
        page.set_directory_note(note("", 0, catalog).into());
        page.set_found_label(note(query, found.len(), catalog).into());
        let entries: Vec<_> = found
            .iter()
            .take(MAX_ROWS)
            .map(|&id| HeadphoneEntry {
                name: headphone_name(catalog, id).into(),
                kind: kind(&catalog.product(id).subtype).into(),
            })
            .collect();
        page.set_headphones(ModelRc::new(VecModel::from(entries)));
        *self.listed.borrow_mut() = found.into_iter().take(MAX_ROWS).collect();
        self.show_picked(page);
    }

    fn show_picked(&self, page: &SoundPage<'_>) {
        let picked = self.picked_headphone.get();
        let row = picked.and_then(|id| self.listed.borrow().iter().position(|&at| at == id));
        let texts: Vec<_> = match (self.catalog.get(), picked) {
            (Some(Ok(catalog)), Some(id)) => catalog
                .product(id)
                .presets
                .iter()
                .map(preset_text)
                .collect(),
            _ => Vec::new(),
        };
        let links: Vec<slint::SharedString> =
            texts.iter().map(|text| text.link.as_str().into()).collect();
        let presets: Vec<_> = texts
            .into_iter()
            .map(|text| PresetEntry {
                author: text.author.into(),
                details: text.details.into(),
                summary: text.summary.into(),
                has_source: !text.link.is_empty(),
            })
            .collect();
        page.set_preset_links(ModelRc::new(VecModel::from(links)));
        page.set_presets(ModelRc::new(VecModel::from(presets)));
        page.set_picked_headphone(row.map_or(-1, |row| row as i32));
    }
}

fn headphone_name(catalog: &Catalog, id: ProductId) -> String {
    format!("{} {}", catalog.vendor(id).name, catalog.product(id).name)
}

fn menu_actions(lines: Vec<MenuLine>) -> ModelRc<MenuAction> {
    let actions: Vec<_> = lines
        .into_iter()
        .map(|line| MenuAction {
            label: line.label.into(),
            icon: line.icon.into(),
            kind: match line.kind {
                LineKind::Plain => MenuEntryKind::Plain,
                LineKind::Submenu => MenuEntryKind::Submenu,
                LineKind::Danger => MenuEntryKind::Danger,
            },
        })
        .collect();
    ModelRc::new(VecModel::from(actions))
}
