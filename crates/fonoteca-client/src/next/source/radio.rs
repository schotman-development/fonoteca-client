//! Where radio stations come from: the server's own and curated ones, and the radio directory.

use opensubsonic::{CatalogueStation, Genre, InternetRadioStation, RadioStation};
use radiobrowser::{Country, Station};

use crate::next::source::Reply;

pub trait RadioSource {
    fn saved_stations(&self) -> Reply<'_, Vec<InternetRadioStation>>;
    fn create_station<'a>(&'a self, station: RadioStation<'a>) -> Reply<'a, ()>;
    fn update_station<'a>(&'a self, id: &'a str, station: RadioStation<'a>) -> Reply<'a, ()>;
    fn delete_station<'a>(&'a self, id: &'a str) -> Reply<'a, ()>;
    fn station_catalogue(&self) -> Reply<'_, Vec<CatalogueStation>>;
    /// The library's genres, which only decide the order of the shelves.
    fn library_genres(&self) -> Reply<'_, Vec<Genre>>;
    fn directory_countries(&self) -> Reply<'_, Vec<Country>>;
    /// The languages stations name, in lower case and in order.
    fn directory_languages(&self) -> Reply<'_, Vec<String>>;
    /// Up to `limit` stations of a shelf's id: "" for the most voted of all, "@" and a country
    /// code for a country's, else a genre's tag, with those in `languages` first.
    fn directory_stations<'a>(
        &'a self,
        id: &'a str,
        languages: &'a [String],
        limit: u32,
    ) -> Reply<'a, Vec<Station>>;
}
