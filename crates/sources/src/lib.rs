//! Clients for the external music databases (MusicBrainz, Discogs, …).
//!
//! One module per source behind the common [`Source`] trait, each turning that API's responses
//! into `ubn_core` types. No matching or verdict rules here (ADR-2). Tests use recorded fixtures
//! served by `wiremock`, never the real APIs (ADR-8).

mod availability;
pub mod bandcamp;
pub mod deezer;
pub mod discogs;
pub mod lastfm;
pub mod listenbrainz;
pub mod musicbrainz;
pub mod rdap;
pub mod social;
mod source;
pub mod spotify;
mod throttle;

pub use availability::AvailabilityCheck;
pub use bandcamp::{Bandcamp, BandcampConfig};
pub use deezer::{Deezer, DeezerConfig};
pub use discogs::{Discogs, DiscogsConfig};
pub use lastfm::{LastFm, LastFmConfig};
pub use listenbrainz::{ListenBrainz, ListenBrainzConfig, ListenerCounts};
pub use musicbrainz::{MusicBrainz, MusicBrainzConfig};
pub use rdap::{Rdap, RdapConfig};
pub use social::{SocialConfig, SocialHandles};
pub use source::Source;
pub use spotify::{Spotify, SpotifyConfig};
pub use throttle::Throttle;
