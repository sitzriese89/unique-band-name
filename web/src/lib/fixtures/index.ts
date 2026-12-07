// `GET /api/check` responses for component tests. `green-partial`, `red-partial-long` and `none`
// were recorded from the running server (Discogs without a token; for `none`, MusicBrainz was
// rate limiting too). The `*-full` files are written by hand in the same shape, with both
// sources answering.
import type { CheckResult } from '../api';
import amberFull from './amber-full.json';
import greenFull from './green-full.json';
import greenPartial from './green-partial.json';
import none from './none.json';
import redFull from './red-full.json';
import redPartialLong from './red-partial-long.json';

export const fixtures = {
  /** No match, both sources answered. */
  greenFull: greenFull as CheckResult,
  /** No match on MusicBrainz; Discogs not configured. */
  greenPartial: greenPartial as CheckResult,
  /** One exact match (merged from both sources) and one near match. */
  amberFull: amberFull as CheckResult,
  /** Red; the deciding match is the second one (index 1). */
  redFull: redFull as CheckResult,
  /** Metallica: red, partial, 14 matches (1 exact, 13 near). */
  redPartialLong: redPartialLong as CheckResult,
  /** No source answered: `confidence: "none"`. */
  none: none as CheckResult,
};
