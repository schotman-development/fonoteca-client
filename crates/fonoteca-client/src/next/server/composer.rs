//! Composers and compositions, which only servers with Fonoteca's compositions have. Elsewhere
//! there are none, so the pages that look through them (search) have nothing to find.

use opensubsonic::{Composer, Composition};

use crate::browse::COMPOSITIONS;
use crate::next::server::ServerSource;
use crate::next::server::pictures::Pictures;
use crate::next::server::session::{Session, failed};
use crate::next::source::composer::ComposerSource;
use crate::next::source::{Reply, SourceError};

fn has_compositions(session: &Session) -> bool {
    session.client.supports(COMPOSITIONS)
}

async fn keep_pictures_of(session: &Session, compositions: &mut [Composition]) {
    let mut pictures = Pictures::new(&session.covers);
    for composition in compositions {
        pictures.cover(&mut composition.cover_art);
        composition
            .composers
            .iter_mut()
            .for_each(|composer| pictures.composer(composer));
        composition
            .song
            .iter_mut()
            .for_each(|song| pictures.song(song));
    }
    pictures.keep().await;
}

async fn every_composer(session: &Session) -> Result<Vec<Composer>, SourceError> {
    if !has_compositions(session) {
        return Ok(Vec::new());
    }
    let index = session
        .read(async |client| client.get_composers().await)
        .await?;
    let mut composers: Vec<Composer> = index
        .index
        .into_iter()
        .flat_map(|letter| letter.composer)
        .collect();
    let mut pictures = Pictures::new(&session.covers);
    composers
        .iter_mut()
        .for_each(|composer| pictures.composer(composer));
    pictures.keep().await;
    Ok(composers)
}

async fn compositions_of(
    session: &Session,
    composer: Option<&str>,
) -> Result<Vec<Composition>, SourceError> {
    if !has_compositions(session) {
        return Ok(Vec::new());
    }
    let composer = composer.map(str::to_owned);
    let mut compositions = session
        .read(async move |client| client.get_compositions(composer.as_deref()).await)
        .await?
        .composition;
    keep_pictures_of(session, &mut compositions).await;
    Ok(compositions)
}

async fn one_composition(session: &Session, id: &str) -> Result<Composition, SourceError> {
    let id = id.to_owned();
    let composition = session
        .read(async move |client| client.get_composition(&id).await)
        .await?;
    let mut held = [composition];
    keep_pictures_of(session, &mut held).await;
    let [composition] = held;
    Ok(composition)
}

impl ComposerSource for ServerSource {
    fn composers(&self) -> Reply<'_, Vec<Composer>> {
        Box::pin(async move {
            let session = self.session()?;
            every_composer(&session).await
        })
    }

    fn compositions<'a>(&'a self, composer: Option<&'a str>) -> Reply<'a, Vec<Composition>> {
        Box::pin(async move {
            let session = self.session()?;
            compositions_of(&session, composer).await
        })
    }

    fn composition<'a>(&'a self, id: &'a str) -> Reply<'a, Composition> {
        Box::pin(async move {
            let session = self.session()?;
            one_composition(&session, id).await
        })
    }

    fn set_composition_loved<'a>(&'a self, id: &'a str, loved: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = self.session()?;
            let client = &session.client;
            if loved {
                client.star(&[id], &[], &[]).await
            } else {
                client.unstar(&[id], &[], &[]).await
            }
            .map_err(failed)
        })
    }
}
