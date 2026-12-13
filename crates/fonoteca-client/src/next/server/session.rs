//! What is open while someone is signed in: the client, the kept answers and the covers.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::sync::Arc;

use opensubsonic::{Answers, Client};

use crate::next::server::covers::Covers;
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
}

pub fn failed(error: opensubsonic::Error) -> SourceError {
    SourceError(error.to_string())
}

impl Session {
    pub async fn open(address: &str, login: Login) -> Result<Self, SourceError> {
        let (server_name, client) = crate::sign_in(address, &login).await.map_err(SourceError)?;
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
        })
    }

    /// Reads what a page shows: a kept answer at once, even one aged past its hour, which is then
    /// asked of the server again so that the next look shows it fresh. Nothing is left blank.
    pub async fn read<Answer>(
        &self,
        ask: impl AsyncFn(&Client) -> opensubsonic::Result<Answer> + 'static,
    ) -> Result<Answer, SourceError> {
        answers::loaded(self.answers.clone()).await;
        let reader = self.client.reader(true);
        let answer = ask(&reader).await.map_err(failed)?;
        if reader.gave_aged() {
            self.ask_again(ask);
        }
        answers::save(&self.account, &self.answers);
        Ok(answer)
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
        // What ListenBrainz answered is kept in a file of its own for the same account.
        let listenbrainz = Answers::new(answers::now);
        answers::forget(
            &crate::browse::listenbrainz_account(&self.account),
            &listenbrainz,
        )?;
        self.covers.forget()
    }
}
