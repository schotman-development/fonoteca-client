//! Keeping the server's hearts and ListenBrainz's loves in step, by the old app's rules in
//! `loves`: once after signing in and after each heart.

use std::cell::RefCell;
use std::rc::Rc;

use crate::browse::matching::Found;
use crate::next::server::session::Session;
use crate::{Login, answers, loves};

#[derive(Default)]
pub struct Loves {
    state: RefCell<loves::State>,
    /// The songs ListenBrainz named, looked up in the library once.
    found: Found,
    /// The hearts a sync set or took, for the player to show: song id and whether loved.
    pub changed: RefCell<Vec<(String, bool)>>,
}

/// Syncs, or does nothing without a ListenBrainz token or a server that answers.
pub fn sync(session: Rc<Session>) {
    if session.problem.is_some() || !session.loves.state.borrow_mut().begin() {
        return;
    }
    slint::spawn_local(async move {
        // Empty for an API key, whose user the server names.
        let name = match &session.login {
            Login::Password { username, .. } => username.clone(),
            Login::ApiKey(_) => String::new(),
        };
        let listenbrainz = answers::loaded(session.listenbrainz.clone()).await;
        let found = &session.loves.found;
        if let Some(outcome) = loves::run(&session.client, name, found, &listenbrainz).await {
            loves::report(&outcome);
            let starred = outcome.starred.into_iter().map(|id| (id, true));
            let unstarred = outcome.unstarred.into_iter().map(|id| (id, false));
            session
                .loves
                .changed
                .borrow_mut()
                .extend(starred.chain(unstarred));
        }
        // A heart set while this ran may have come after the stars were fetched.
        let is_wanted_again = session.loves.state.borrow_mut().end();
        if is_wanted_again {
            sync(session);
        }
    })
    .expect("the event loop is running while someone is signed in");
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::loves::tests::{library, listenbrainz_with, server_with};

    #[test]
    #[ignore = "sets the ListenBrainz token of the whole process"]
    fn signing_in_stars_what_listenbrainz_loves_and_sends_what_is_starred() {
        let (listenbrainz, sent) =
            listenbrainz_with(vec![("r1", "Familiar", "Nils Frahm")], 200, &[]);
        let (server, asked) = server_with(library(), vec!["s3"]);
        crate::browse::created_for::testing::serve_from(&format!("{listenbrainz}/1/"));
        crate::store::keep_listenbrainz_for_the_session(crate::ListenBrainz {
            token: "t".into(),
            user: "joe".into(),
        });
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _runtime = runtime.enter();
        let _window = crate::next::ui::AppWindow::new().unwrap();
        let changed = Rc::new(RefCell::new(Vec::new()));
        let seen = changed.clone();
        slint::spawn_local(async move {
            let login = Login::Password {
                username: "joe".into(),
                password: "p".into(),
            };
            let session = Rc::new(Session::open(&server, login).await.expect("it answers"));
            sync(session.clone());
            tokio::time::sleep(Duration::from_secs(1)).await;
            seen.borrow_mut()
                .clone_from(&session.loves.changed.borrow());
            slint::quit_event_loop().unwrap();
        })
        .unwrap();
        slint::run_event_loop_until_quit().unwrap();
        assert_eq!(*changed.borrow(), [("s1".to_owned(), true)]);
        let called = |log: &std::sync::Mutex<Vec<String>>, what: &str| {
            let log = log.lock().unwrap();
            log.iter().filter(|call| call.contains(what)).count()
        };
        assert_eq!(called(&asked, "/rest/star"), 1, "Familiar is starred");
        assert_eq!(called(&sent, "recording-feedback"), 1, "Ritual is loved");
    }
}
