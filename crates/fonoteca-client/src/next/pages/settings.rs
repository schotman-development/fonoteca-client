//! Settings: the list of its pages, and the library, ListenBrainz, appearance, playback,
//! downloads and lyrics pages.

use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use opensubsonic::ScanStatus;
use slint::language::ColorScheme;
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

use crate::browse::scan_text;
use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::settings::{list_choices, open_settings_page, row_of};
use crate::next::route::Place;
use crate::next::source::SourceError;
use crate::next::ui::{
    AccentColour, AppWindow, ColourScheme, Route, SeekLook, SettingsPage, SharedChrome,
};
use crate::next::view::settings::{self, Select};
use crate::prefs::Prefs;

const SCAN_POLL: Duration = Duration::from_secs(2);

pub struct Settings {
    page: Rc<Page>,
}

impl Settings {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

/// The design's choices, in the order the preferences number them.
const SCHEMES: [ColourScheme; 3] = [
    ColourScheme::FollowSystem,
    ColourScheme::Light,
    ColourScheme::Dark,
];
const ACCENTS: [AccentColour; 9] = [
    AccentColour::System,
    AccentColour::Blue,
    AccentColour::Purple,
    AccentColour::Pink,
    AccentColour::Red,
    AccentColour::Orange,
    AccentColour::Green,
    AccentColour::Teal,
    AccentColour::Graphite,
];

/// The choice a saved number stands for; the first where it stands for none.
fn chosen<Choice: Copy>(choices: &[Choice], saved: i32) -> Choice {
    let at = usize::try_from(saved).ok();
    at.and_then(|at| choices.get(at).copied())
        .unwrap_or(choices[0])
}

fn number_of<Choice: PartialEq>(choices: &[Choice], choice: Choice) -> i32 {
    let at = choices.iter().position(|known| *known == choice);
    at.map_or(0, |at| at as i32)
}

#[derive(Default)]
struct Page {
    open_select: Cell<Option<Select>>,
    is_asking_to_remove_all: Cell<bool>,
    scan_poll: Timer,
    /// The route shown, so a poll or a reload knows what to ask for.
    route: Cell<Option<Route>>,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Settings {
    fn routes(&self) -> &'static [Route] {
        &[
            Route::Settings,
            Route::SettingLibrary,
            Route::SettingListenbrainz,
            Route::SettingAppearance,
            Route::SettingPlayback,
            Route::SettingDownloads,
            Route::SettingLyrics,
        ]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let settings = ui.global::<SettingsPage>();
        let peaks = settings::sample_peaks();
        settings.set_sample_peaks(ModelRc::new(VecModel::from(peaks)));
        settings.set_sample_progress(settings::SAMPLE_PROGRESS);
        settings.set_has_exclusive_mode(cfg!(target_os = "macos"));
        for open in [
            SettingsPage::on_page_opened,
            SettingsPage::on_settings_page_selected,
        ] {
            let ctx = ctx.clone();
            open(&settings, move |index| open_settings_page(&ctx, index));
        }
        self.page.wire_library_and_listenbrainz(ctx, &settings);
        self.page.wire_appearance(ctx, &settings);
        self.page.wire_playback(ctx, &settings);
        self.page.wire_downloads(ctx, &settings);
        self.page.wire_selects(ctx, &settings);
        self.page.show(ctx);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.route.set(Some(place.route));
        self.page.show(ctx);
        match place.route {
            Route::SettingLibrary => self.page.load_library(ctx),
            Route::SettingListenbrainz => self.page.load_listenbrainz(ctx),
            Route::SettingDownloads => self.page.load_downloads(ctx),
            _ => {}
        }
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.scan_poll.stop();
        self.page.close_select(ctx);
        self.page.ask_to_remove_all(ctx, false);
        if let Some(ui) = ctx.ui() {
            let settings = ui.global::<SettingsPage>();
            settings.set_token("".into());
            settings.set_token_refused(false);
        }
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        if self.page.open_select.get().is_some() {
            self.page.close_select(ctx);
            return true;
        }
        if self.page.is_asking_to_remove_all.get() {
            self.page.ask_to_remove_all(ctx, false);
            return true;
        }
        false
    }
}

impl Page {
    /// Runs `ask`, and hands its answer to `answered` unless the person has left meanwhile.
    fn request<Answer: 'static>(
        self: &Rc<Self>,
        ctx: &Ctx,
        ask: impl Future<Output = Result<Answer, SourceError>> + 'static,
        answered: impl FnOnce(&Rc<Self>, &Ctx, Answer) + 'static,
    ) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ask.await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(answer) => answered(&page, &ctx, answer),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a page asks for something");
    }

    /// Puts everything that needs no asking on the pages.
    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SettingsPage>();
        let saved = ctx.source.preferences();
        let scheme = chosen(&SCHEMES, saved.color_scheme);
        let accent = chosen(&ACCENTS, saved.accent);
        let seek_look = if saved.simple_seek_bar {
            SeekLook::SimpleBar
        } else {
            SeekLook::Waveform
        };
        ui.set_color_scheme(color_scheme(scheme));
        ui.global::<SharedChrome>().set_seek_look(seek_look);
        page.set_scheme(scheme);
        page.set_accent(accent);
        page.set_accent_name(accent_name(accent).into());
        page.set_seek_look(seek_look);
        page.set_keep_playing(saved.auto_play());
        let device = saved.output_device.as_ref();
        page.set_exclusive_mode(device.is_some_and(|key| saved.exclusive_devices.contains(key)));
        page.set_lookup_on(saved.look_up_lyrics);
        page.set_exclusive_mode_device(device_in_use(ctx, &saved).into());
        page.set_leveling_value(settings::leveling_label(&saved).into());
        page.set_streaming_value(settings::quality_label(saved.wifi_quality).into());
        page.set_wifi_format(settings::format_label(saved.wifi_quality).into());
        page.set_wifi_bitrate(settings::bitrate_label(saved.wifi_quality).into());
        page.set_mobile_format(settings::format_label(saved.mobile_quality).into());
        page.set_mobile_bitrate(settings::bitrate_label(saved.mobile_quality).into());
        page.set_quality_value(settings::quality_label(saved.download_quality).into());
        page.set_size_limit_value(settings::size_limit_label(&saved).into());
        page.set_over_mobile_data(saved.download_on_mobile_data);
    }

    fn change(&self, ctx: &Ctx, change: impl FnOnce(&mut Prefs)) {
        let mut saved = ctx.source.preferences();
        change(&mut saved);
        ctx.source.keep_preferences(&saved);
        ctx.player.settings_changed();
        self.show(ctx);
    }

    fn wire_library_and_listenbrainz(self: &Rc<Self>, ctx: &Ctx, settings: &SettingsPage<'_>) {
        settings.on_scan_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let source = ctx.source.clone();
                page.request(
                    &ctx,
                    async move { source.start_scan().await },
                    Page::show_scan,
                );
            }
        });
        settings.on_token_saved({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.connect_listenbrainz(&ctx)
        });
        settings.on_token_removed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let source = ctx.source.clone();
                page.request(
                    &ctx,
                    async move { source.forget_listenbrainz().await },
                    |page, ctx, ()| page.load_listenbrainz(ctx),
                );
            }
        });
    }

    fn wire_appearance(self: &Rc<Self>, ctx: &Ctx, settings: &SettingsPage<'_>) {
        settings.on_scheme_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |scheme| {
                page.change(&ctx, |saved| {
                    saved.color_scheme = number_of(&SCHEMES, scheme);
                });
            }
        });
        // The theme has one accent so far, so only the choice itself is shown.
        settings.on_accent_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |accent| page.change(&ctx, |saved| saved.accent = number_of(&ACCENTS, accent))
        });
        settings.on_seek_look_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |look| {
                page.change(&ctx, |saved| {
                    saved.simple_seek_bar = look == SeekLook::SimpleBar;
                });
            }
        });
        settings.on_lookup_toggled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |on| page.change(&ctx, |saved| saved.look_up_lyrics = on)
        });
    }

    fn wire_playback(self: &Rc<Self>, ctx: &Ctx, settings: &SettingsPage<'_>) {
        settings.on_keep_playing_toggled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |on| page.change(&ctx, |saved| saved.auto_play = Some(on))
        });
        settings.on_exclusive_mode_toggled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |on| {
                page.change(&ctx, |saved| {
                    let Some(key) = saved.output_device.clone() else {
                        return;
                    };
                    if on {
                        saved.exclusive_devices.insert(key);
                    } else {
                        saved.exclusive_devices.remove(&key);
                    }
                });
            }
        });
    }

    fn wire_downloads(self: &Rc<Self>, ctx: &Ctx, settings: &SettingsPage<'_>) {
        settings.on_mobile_data_toggled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |on| page.change(&ctx, |saved| saved.download_on_mobile_data = on)
        });
        settings.on_remove_all_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.ask_to_remove_all(&ctx, true)
        });
        settings.on_remove_all_cancelled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.ask_to_remove_all(&ctx, false)
        });
        settings.on_remove_all_confirmed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.remove_all(&ctx)
        });
    }

    fn wire_selects(self: &Rc<Self>, ctx: &Ctx, settings: &SettingsPage<'_>) {
        let opens = |select: Select| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.open(&ctx, select)
        };
        settings.on_leveling_clicked(opens(Select::Leveling));
        settings.on_streaming_clicked(opens(Select::Streaming));
        settings.on_wifi_format_clicked(opens(Select::WifiFormat));
        settings.on_wifi_bitrate_clicked(opens(Select::WifiBitrate));
        settings.on_mobile_format_clicked(opens(Select::MobileFormat));
        settings.on_mobile_bitrate_clicked(opens(Select::MobileBitrate));
        settings.on_quality_clicked(opens(Select::DownloadQuality));
        settings.on_size_limit_clicked(opens(Select::SizeLimit));
        settings.on_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| {
                if let Some(select) = page.open_select.get() {
                    page.close_select(&ctx);
                    page.change(&ctx, |saved| settings::pick(select, row_of(row), saved));
                }
            }
        });
        settings.on_picker_dismissed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.close_select(&ctx)
        });
    }

    fn open(&self, ctx: &Ctx, select: Select) {
        let Some(ui) = ctx.ui() else { return };
        let offer = settings::offer(select, &ctx.source.preferences());
        let page = ui.global::<SettingsPage>();
        page.set_picker_title(offer.title.into());
        page.set_picker_choices(list_choices(offer));
        self.open_select.set(Some(select));
    }

    fn close_select(&self, ctx: &Ctx) {
        self.open_select.set(None);
        if let Some(ui) = ctx.ui() {
            ui.global::<SettingsPage>().set_picker_title("".into());
        }
    }

    fn load_library(self: &Rc<Self>, ctx: &Ctx) {
        let source = ctx.source.clone();
        self.request(
            ctx,
            async move { source.account().await },
            |_, ctx, account| {
                if let Some(ui) = ctx.ui() {
                    ui.global::<SettingsPage>()
                        .set_is_admin(account.user.admin_role);
                }
            },
        );
        self.look_at_scan(ctx);
    }

    fn look_at_scan(self: &Rc<Self>, ctx: &Ctx) {
        let source = ctx.source.clone();
        self.request(
            ctx,
            async move { source.scan_status().await },
            Page::show_scan,
        );
    }

    /// Shows how far the scan has come, and looks again while it runs.
    fn show_scan(self: &Rc<Self>, ctx: &Ctx, status: ScanStatus) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SettingsPage>();
        page.set_library_status(scan_text(&status).into());
        page.set_scanning(status.scanning);
        if status.scanning {
            let (weak, ctx) = (Rc::downgrade(self), ctx.clone());
            self.scan_poll
                .start(TimerMode::SingleShot, SCAN_POLL, move || {
                    if let Some(page) = weak.upgrade() {
                        page.look_at_scan(&ctx);
                    }
                });
        }
    }

    fn load_listenbrainz(self: &Rc<Self>, ctx: &Ctx) {
        let source = ctx.source.clone();
        self.request(
            ctx,
            async move { source.account().await },
            |_, ctx, account| {
                let Some(ui) = ctx.ui() else { return };
                let page = ui.global::<SettingsPage>();
                let user = account.listenbrainz_user.as_deref();
                page.set_listenbrainz_status(settings::listenbrainz_status(user).into());
                page.set_has_token(user.is_some());
            },
        );
    }

    fn connect_listenbrainz(self: &Rc<Self>, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SettingsPage>();
        let token = page.get_token().trim().to_owned();
        if token.is_empty() {
            return;
        }
        page.set_token_refused(false);
        let source = ctx.source.clone();
        self.request(
            ctx,
            async move { source.connect_listenbrainz(&token).await },
            |page, ctx, accepted| {
                let Some(ui) = ctx.ui() else { return };
                let settings = ui.global::<SettingsPage>();
                settings.set_token_refused(!accepted);
                if accepted {
                    settings.set_token("".into());
                    page.load_listenbrainz(ctx);
                }
            },
        );
    }

    fn load_downloads(self: &Rc<Self>, ctx: &Ctx) {
        let source = ctx.source.clone();
        self.request(
            ctx,
            async move { source.download_summary().await },
            |_, ctx, summary| {
                let Some(ui) = ctx.ui() else { return };
                let page = ui.global::<SettingsPage>();
                page.set_has_downloads(summary.songs > 0);
                page.set_used_label(summary.space().into());
                page.set_waiting_label(summary.status().into());
            },
        );
    }

    fn ask_to_remove_all(&self, ctx: &Ctx, is_asking: bool) {
        self.is_asking_to_remove_all.set(is_asking);
        if let Some(ui) = ctx.ui() {
            ui.global::<SettingsPage>().set_remove_all_open(is_asking);
        }
    }

    fn remove_all(self: &Rc<Self>, ctx: &Ctx) {
        if !self.is_asking_to_remove_all.get() {
            return;
        }
        self.ask_to_remove_all(ctx, false);
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let removed = async {
                for item in ctx.source.downloads().await? {
                    ctx.source.remove_download(&item.link()).await?;
                }
                Ok::<_, SourceError>(())
            };
            if let Err(error) = removed.await {
                ctx.show_error(&format!("Not all of it was removed: {error}"));
            }
            // A removal that failed may still have let go of a part.
            if page.route.get() == Some(Route::SettingDownloads) {
                page.load_downloads(&ctx);
            }
        })
        .expect("the event loop is running when a button is pressed");
    }
}

fn device_in_use(ctx: &Ctx, saved: &Prefs) -> String {
    let devices = ctx.source.sound_devices();
    devices
        .iter()
        .find(|device| Some(&device.key) == saved.output_device.as_ref())
        .or_else(|| devices.first())
        .map(|device| device.name.clone())
        .unwrap_or_default()
}

fn color_scheme(scheme: ColourScheme) -> ColorScheme {
    match scheme {
        ColourScheme::FollowSystem => ColorScheme::Unknown,
        ColourScheme::Light => ColorScheme::Light,
        ColourScheme::Dark => ColorScheme::Dark,
    }
}

fn accent_name(accent: AccentColour) -> &'static str {
    match accent {
        AccentColour::System => "System",
        AccentColour::Blue => "Blue",
        AccentColour::Purple => "Purple",
        AccentColour::Pink => "Pink",
        AccentColour::Red => "Red",
        AccentColour::Orange => "Orange",
        AccentColour::Green => "Green",
        AccentColour::Teal => "Teal",
        AccentColour::Graphite => "Graphite",
    }
}
