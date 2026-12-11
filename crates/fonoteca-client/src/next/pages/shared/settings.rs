//! What the settings pages share: moving between them and showing what a select offers.

use slint::{ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::ui::{ListChoice, Route};
use crate::next::view::settings::Offer;

/// In the order of the design's `SettingsPages`.
const PAGES: [Route; 7] = [
    Route::SettingLibrary,
    Route::SettingListenbrainz,
    Route::SettingAppearance,
    Route::SettingPlayback,
    Route::SettingDownloads,
    Route::SettingSound,
    Route::SettingLyrics,
];

pub fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

pub fn open_settings_page(ctx: &Ctx, index: i32) {
    if let Some(&route) = PAGES.get(row_of(index)) {
        ctx.nav.open(ctx, Place::of(route));
    }
}

pub fn list_choices(offer: Offer) -> ModelRc<ListChoice> {
    let choices: Vec<_> = offer
        .labels
        .into_iter()
        .enumerate()
        .map(|(row, label)| ListChoice {
            label: label.into(),
            heading: false,
            checked: offer.checked == Some(row),
        })
        .collect();
    ModelRc::new(VecModel::from(choices))
}
