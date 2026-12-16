//! What is open while someone is signed in: the client, the kept answers and the covers.

use std::cell::{Cell, RefCell};
use std::io;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use opensubsonic::{Answers, Client, SignIn};

use crate::next::server::covers::Covers;
use crate::next::server::loves::Loves;
use crate::next::source::SourceError;
use crate::{Login, answers, prefs};

/// Who is signed in, shared by the source and the player.
pub type Slot = Rc<RefCell<Option<Rc<Session>>>>;

pub struct Session {
    pub client: Arc<Client>,
    pub address: String,
    pub server_name: String,
    pub login: Login,
    pub covers: Covers,
    /// What names the account on this device.
    pub account: String,
    answers: Arc<Answers>,
    /// What ListenBrainz answered, kept apart from the library's answers.
    pub listenbrainz: Arc<Answers>,
    /// Why the server didn't answer the sign-in. Then `client` sends nothing, and only what this
    /// device kept is shown.
    pub problem: Option<String>,
    pub loves: Loves,
    /// When the person last asked for the page anew.
    refreshed: Cell<Option<Instant>>,
}

/// How long after asking for a page anew its reads go to the server first.
const FRESH_FOR: Duration = Duration::from_secs(5);

pub fn failed(error: opensubsonic::Error) -> SourceError {
    SourceError(error.to_string())
}

impl Session {
    pub async fn open(address: &str, login: Login) -> Result<Self, SourceError> {
        let (server_name, client) = crate::sign_in(address, &login).await.map_err(SourceError)?;
        Self::of(client, address, server_name, login, None)
    }

    /// The account of a server that didn't answer the sign-in.
    pub fn unreached(address: &str, login: Login, problem: String) -> Result<Self, SourceError> {
        let client = Client::new(address, login.auth()).map_err(failed)?;
        // Ended without a client: before the server has said how it takes a sign-in, a request
        // would put the credentials in its address.
        let sign_in = Arc::new(SignIn::default());
        sign_in.end(None);
        let client = client.waiting_for(sign_in);
        Self::of(client, address, String::new(), login, Some(problem))
    }

    fn of(
        client: Client,
        address: &str,
        server_name: String,
        login: Login,
        problem: Option<String>,
    ) -> Result<Self, SourceError> {
        let account = client.account(&prefs::answers_salt());
        let answers = answers::load(&account);
        let listenbrainz = answers::load(&crate::browse::listenbrainz_account(&account));
        let client = Arc::new(client.keeping_answers_in(answers.clone()));
        Ok(Self {
            covers: Covers::new(&account, client.clone())?,
            client,
            address: address.to_owned(),
            server_name,
            login,
            account,
            answers,
            listenbrainz,
            problem,
            loves: Loves::default(),
            refreshed: Cell::default(),
        })
    }

    /// Reads what a page shows: a kept answer at once, even one aged past its hour, which is then
    /// asked of the server again so that the next look shows it fresh. Nothing is left blank.
    pub async fn read<Answer>(
        &self,
        ask: impl AsyncFn(&Client) -> opensubsonic::Result<Answer> + 'static,
    ) -> Result<Answer, SourceError> {
        answers::loaded(self.answers.clone()).await;
        let was_asked_anew = self
            .refreshed
            .get()
            .is_some_and(|at| at.elapsed() < FRESH_FOR);
        // A server that doesn't answer leaves what was kept, below.
        if was_asked_anew && let Ok(answer) = ask(&self.client.reader(false)).await {
            answers::save(&self.account, &self.answers);
            return Ok(answer);
        }
        let reader = self.client.reader(true);
        let answer = ask(&reader).await.map_err(failed)?;
        if reader.gave_aged() {
            self.ask_again(ask);
        }
        answers::save(&self.account, &self.answers);
        Ok(answer)
    }

    pub fn expect_fresh(&self) {
        self.answers.age_all();
        self.listenbrainz.age_all();
        self.refreshed.set(Some(Instant::now()));
    }

    fn ask_again<Answer>(
        &self,
        ask: impl AsyncFn(&Client) -> opensubsonic::Result<Answer> + 'static,
    ) {
        let fresh = self.client.asking_the_server();
        let (account, kept) = (self.account.clone(), self.answers.clone());
        slint::spawn_local(async move {
            if let Err(error) = ask(&fresh).await {
                eprintln!("The kept answer wasn't renewed: {error}");
            }
            answers::save(&account, &kept);
        })
        .expect("the event loop is running while pages are read");
    }

    /// Removes what this device kept of the account.
    pub fn forget(&self) -> io::Result<()> {
        answers::forget(&self.account, &self.answers)?;
        crate::plays::forget(&self.account)?;
        // What ListenBrainz answered is kept in a file of its own for the same account.
        let listenbrainz = Answers::new(answers::now);
        answers::forget(
            &crate::browse::listenbrainz_account(&self.account),
            &listenbrainz,
        )?;
        self.covers.forget()
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn signing_out_takes_the_accounts_log_of_plays_with_it() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _runtime = runtime.enter();
        let session = Session::unreached(
            "http://127.0.0.1:1",
            Login::ApiKey("plays".into()),
            "refused".into(),
        )
        .unwrap();
        let play = crate::plays::Play::of(&opensubsonic::Child::default(), 1);
        crate::plays::append(&session.account, &play).unwrap();
        let log = crate::plays::file(&session.account).unwrap();
        assert!(log.exists());
        session.forget().unwrap();
        assert!(!log.exists());
    }

    #[test]
    fn a_server_that_did_not_answer_is_sent_nothing_until_it_signs_in() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let login = Login::ApiKey("secret".into());
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _runtime = runtime.enter();
        let session = Session::unreached(&address, login, "refused".into()).unwrap();
        assert!(session.client.sign_in_failed());
        assert!(runtime.block_on(session.client.ping()).is_err());
        assert!(listener.accept().is_err(), "no request carried the key");
    }
}
