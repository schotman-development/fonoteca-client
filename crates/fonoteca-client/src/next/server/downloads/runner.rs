//! Fetches what was asked to be kept, one file at a time, as the old app's downloads do, with the
//! old app's own fetching and retrying.

use std::sync::Arc;

use opensubsonic::Client;
use slint::Timer;

use crate::downloads::{
    CONNECTION_CHECK_EVERY, fetch, may_download_now, report_progress, settle_in,
};
use crate::offline::Downloads;
use crate::{download_job, prefs};

/// Starts fetching the next file missing, if none is on its way; when it ends, goes on to the one
/// after it.
pub fn pump(downloads: Downloads, client: Arc<Client>) {
    let next = match downloads.start_next(may_download_now()) {
        Ok(Some(next)) => next,
        Ok(None) => return stand_by(downloads, client),
        // The summary says why it stopped.
        Err(_) => return download_job::finish(),
    };
    let unmetered = !prefs::load().download_on_mobile_data;
    download_job::start(downloads.remaining_estimate(), unmetered);
    let work = next.work.clone();
    let job = tokio::spawn(fetch(client.clone(), next));
    slint::spawn_local(async move {
        let result = job.await.expect("the download task doesn't panic");
        let settled = settle_in(&downloads, &work, result);
        report_progress(&downloads);
        if let Some(notice) = settled.notice {
            eprintln!("{notice}");
        }
        match settled.delay {
            None => pump(downloads, client),
            Some(delay) => Timer::single_shot(delay, move || pump(downloads, client)),
        }
    })
    .expect("the event loop is running while downloads are asked for");
}

/// Nothing starts while a file is on its way, or waits for wifi or a new try; the job that keeps
/// the app alive for downloads is for then.
fn stand_by(downloads: Downloads, client: Arc<Client>) {
    if !downloads.is_working() {
        download_job::finish();
    }
    if downloads.is_waiting_for_wifi() {
        Timer::single_shot(CONNECTION_CHECK_EVERY, move || pump(downloads, client));
    }
}
