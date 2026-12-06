//! Clients for the external music databases (MusicBrainz, Discogs, …).
//!
//! One module per source behind the common [`Source`] trait, each turning that API's responses
//! into `ubn_core` types. No matching or verdict rules here (ADR-2). Tests use recorded fixtures
//! served by `wiremock`, never the real APIs (ADR-8).

pub mod discogs;
pub mod musicbrainz;
mod source;
mod throttle;

pub use discogs::{Discogs, DiscogsConfig};
pub use musicbrainz::{MusicBrainz, MusicBrainzConfig};
pub use source::Source;
pub use throttle::Throttle;
