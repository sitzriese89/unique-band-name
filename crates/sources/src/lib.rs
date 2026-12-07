//! Clients for the external music databases (MusicBrainz, Discogs, …).
//!
//! One module per source behind the common [`Source`] trait, each turning that API's responses
//! into `ubn_core` types. No matching or verdict rules here (ADR-2). Tests use recorded fixtures
//! served by `wiremock`, never the real APIs (ADR-8).

pub mod deezer;
pub mod discogs;
pub mod lastfm;
pub mod listenbrainz;
pub mod musicbrainz;
mod source;
pub mod spotify;
mod throttle;

pub use deezer::{Deezer, DeezerConfig};
pub use discogs::{Discogs, DiscogsConfig};
pub use lastfm::{LastFm, LastFmConfig};
pub use listenbrainz::{ListenBrainz, ListenBrainzConfig, ListenerCounts};
pub use musicbrainz::{MusicBrainz, MusicBrainzConfig};
pub use source::Source;
pub use spotify::{Spotify, SpotifyConfig};
pub use throttle::Throttle;
