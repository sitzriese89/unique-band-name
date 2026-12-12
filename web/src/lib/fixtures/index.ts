// `GET /api/check` responses for component tests. `green-partial`, `red-partial-long` and `none`
// were recorded from the running server (Discogs without a token; for `none`, MusicBrainz was
// rate limiting too), before Spotify, Last.fm and Deezer were sources. `red-popularity` was
// recorded with all five sources (Last.fm without a key) while MusicBrainz was rate limiting and
// Discogs failed. The `*-full` files are written by hand in the same shape: `red-full` as the
// maintainer runs the server (Spotify and Last.fm not configured), `amber-full` with every source
// configured; their numbers are in the range of the recorded ones.
import type { Availability, CheckResult } from '../api';
import amberFull from './amber-full.json';
import availabilityJson from './availability.json';
import greenFull from './green-full.json';
import greenPartial from './green-partial.json';
import none from './none.json';
import redFull from './red-full.json';
import redPartialLong from './red-partial-long.json';
import redPopularity from './red-popularity.json';

/**
 * An `availability` array in the server's shape (SPEC §7.1), written by hand: every status and
 * reason once, for the name "The Velvet Lantern".
 */
export const availability = availabilityJson as Availability[];

export const fixtures = {
  /** No match, both sources answered. */
  greenFull: greenFull as CheckResult,
  /** No match on MusicBrainz; Discogs not configured. */
  greenPartial: greenPartial as CheckResult,
  /**
   * Every source answered. One exact match (MusicBrainz with 27 ListenBrainz listeners, Discogs,
   * Last.fm with 312 listeners) and one near match (Spotify: 1,250 followers, popularity 9).
   */
  amberFull: amberFull as CheckResult,
  /**
   * Red by releases; the deciding match is the second one (index 1), with 183 ListenBrainz
   * listeners. Deezer has a third (1,181 fans); Spotify and Last.fm are not configured.
   */
  redFull: redFull as CheckResult,
  /** Metallica: red, partial, 14 matches (1 exact, 13 near). */
  redPartialLong: redPartialLong as CheckResult,
  /**
   * Motörhead: red by `popularity`, "1,124,499 fans on Deezer" (deciding match 3). Partial:
   * MusicBrainz rate limited, Discogs failed; Last.fm not configured.
   */
  redPopularity: redPopularity as CheckResult,
  /** No source answered: `confidence: "none"`. */
  none: none as CheckResult,
};
