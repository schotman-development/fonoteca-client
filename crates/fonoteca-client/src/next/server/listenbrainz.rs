//! The ListenBrainz account of the person signed in, which Home and the history ask about what
//! they listened to. Without a saved token there is none, and what ListenBrainz tells is absent.

use std::sync::Arc;

use listenbrainz as lb;
use opensubsonic::Answers;

use crate::next::server::session::Session;
use crate::{answers, browse};

pub struct Listener {
    pub client: lb::Client,
    pub user: String,
    /// What it answered before, which shows at once and spares it the questions asked twice.
    pub answers: Arc<Answers>,
    stored_as: String,
}

impl Listener {
    pub async fn of(session: &Session) -> Option<Self> {
        let (client, user) = browse::created_for::account().await?;
        let answers = answers::loaded(session.listenbrainz.clone()).await;
        Some(Self {
            client,
            user,
            answers,
            stored_as: browse::listenbrainz_account(&session.account),
        })
    }

    /// Writes what it answered to this device.
    pub fn keep(&self) {
        answers::save(&self.stored_as, &self.answers);
    }
}
