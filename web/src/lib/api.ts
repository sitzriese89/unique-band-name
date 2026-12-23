import type { VerdictLevel } from './verdict';

/** Body of `GET /api/health`. */
export interface Health {
  status: 'ok';
  version: string;
}

/** Asks the server whether it is up, and for its version. */
export async function getHealth(fetchFn: typeof fetch = fetch): Promise<Health> {
  const response = await fetchFn('/api/health');
  if (!response.ok) {
    throw new Error(`GET /api/health failed with status ${response.status}`);
  }
  return (await response.json()) as Health;
}

// ---- GET /api/check (SPEC §7) -----------------------------------------------------------
// These types mirror the server's JSON exactly (`crates/core` and `crates/server/src/check.rs`).
// Unknown facts are `null`, never missing.

/** A music database the server asks. */
export type SourceId = 'musicbrainz' | 'discogs' | 'spotify' | 'lastfm' | 'deezer';

/** Group, person or other, as a source reports it. */
export type ArtistKind = 'person' | 'group' | 'other';

/** Why a source couldn't answer. */
export type UnavailableReason = 'error' | 'timeout' | 'rate_limited' | 'not_configured';

/** A link from a candidate to the same artist in another source. */
export interface SourceLink {
  source: SourceId;
  source_id: string;
}

/** One artist as one source returned it (SPEC §3.4). */
export interface Candidate {
  source: SourceId;
  source_id: string;
  name: string;
  /** The artist's page on the source. */
  url: string;
  kind: ArtistKind | null;
  country: string | null;
  begin_year: number | null;
  end_year: number | null;
  release_count: number | null;
  has_wiki: boolean | null;
  /** Followers or fans (Spotify followers, Deezer fans). */
  followers: number | null;
  /** The source's popularity score, 0 to 100 (Spotify). */
  popularity: number | null;
  /** Listeners: Last.fm's on a Last.fm candidate, ListenBrainz's on a MusicBrainz one. */
  listeners: number | null;
  links: SourceLink[];
}

/** How close a match's name is to the query (SPEC §4.2). */
export type MatchClass = 'exact' | 'near';

/** A number of exact and of near matches. */
export interface MatchCounts {
  exact: number;
  near: number;
}

/** One artist that matches, merged across the sources that know it (SPEC §4.3). */
export interface Match {
  class: MatchClass;
  name: string;
  sources: SourceId[];
  kind: ArtistKind | null;
  country: string | null;
  begin_year: number | null;
  end_year: number | null;
  release_count: number | null;
  has_wiki: boolean | null;
  /** The highest followers or fans of any candidate (Spotify, Deezer); `null` if unknown. */
  followers: number | null;
  /** The highest listeners of any candidate (ListenBrainz, Last.fm); `null` if unknown. */
  listeners: number | null;
  /** The highest popularity score (0–100) of any candidate (Spotify); `null` if unknown. */
  popularity: number | null;
  candidates: Candidate[];
}

/** What one source contributed: its own counts, or why it couldn't answer. */
export type SourceSummary =
  | ({ source: SourceId; status: 'available' } & MatchCounts)
  | { source: SourceId; status: 'unavailable'; reason: UnavailableReason; message: string };

/** Per-source status, overall counts (each artist once) and the matches, exact first. */
export interface MatchSummary {
  sources: SourceSummary[];
  counts: MatchCounts;
  matches: Match[];
}

/** Which rule decided the verdict (SPEC §5.1). The UI never parses the reason. */
export type VerdictRule =
  'releases' | 'wiki' | 'popularity' | 'exact' | 'near' | 'none' | 'no_sources';

/**
 * How many sources the verdict rests on (SPEC §5.2). With `none`, no source answered: the
 * level is `green` but the name couldn't be checked, so don't show "Likely free".
 */
export type Confidence = 'full' | 'partial' | 'none';

/** The traffic-light verdict (SPEC §5). */
export interface Verdict {
  level: VerdictLevel;
  rule: VerdictRule;
  /** One line of English, e.g. `Blackbird (GB, 1998–) has 12 releases`. */
  reason: string;
  confidence: Confidence;
  based_on: SourceId[];
  unavailable: SourceId[];
  /** Index into `summary.matches` of the match that made it red. */
  deciding_match: number | null;
  /** With rule `popularity`, which number of the deciding match made it red; else `null`. */
  deciding_metric: PopularityMetric | null;
}

/**
 * A popularity number of one source (SPEC §5.1), each judged against its own threshold:
 * ListenBrainz listeners (on a MusicBrainz candidate), Spotify followers, Deezer fans, Last.fm
 * listeners, Spotify's 0–100 popularity score.
 */
export type PopularityMetric =
  | 'listenbrainz_listeners'
  | 'spotify_followers'
  | 'deezer_fans'
  | 'lastfm_listeners'
  | 'spotify_popularity';

/** Body of a successful `GET /api/check?name=…`. */
export interface CheckResult {
  /** The name as typed, trimmed. */
  query: string;
  /** Its normalized key, e.g. `blackbird` for `The Blackbird`. */
  key: string;
  verdict: Verdict;
  summary: MatchSummary;
  /** RFC 3339 (UTC): when the oldest source answer used was fetched. Cached data can be up to 7 days old. */
  checked_at: string;
  /** Every available source's answer came from the cache. */
  cached: boolean;
  /**
   * Whether the name is free online, in display order; `[]` when it has no usable handle.
   * Absent on `GET /api/generate` results.
   */
  availability?: Availability[];
}

/** Where a name can be free or taken online (SPEC §3.9). */
export type AvailabilityPlatform = 'domain' | 'bandcamp' | 'instagram' | 'tiktok' | 'youtube';

/** Why an availability check couldn't say; `not_checked`: nothing was asked, look it up by hand. */
export type AvailabilityReason = 'timeout' | 'rate_limited' | 'error' | 'not_checked';

/**
 * One handle or domain looked up (SPEC §7.1), flat as the server sends it. `reason` is there
 * only when `status` is `unknown`. Never part of the verdict.
 */
export type Availability = {
  platform: AvailabilityPlatform;
  /** `blackbird.com` for a domain, the bare handle (`blackbird`) for an account. */
  handle: string;
  /** Where it lives; for a free one, where it would be. */
  url: string;
} & (
  | { status: 'free'; reason?: undefined }
  | { status: 'taken'; reason?: undefined }
  | { status: 'unknown'; reason: AvailabilityReason }
);

/** Body of an API error response. */
export interface ApiErrorBody {
  /** Machine-readable, e.g. `empty_name`, `name_too_long`, `nothing_to_compare`. */
  error: string;
  /** English, for the user. */
  message: string;
}

/** An API call that answered with an error status (400, 429, 5xx, …). */
export class ApiError extends Error {
  readonly status: number;
  /** The body's `error` code, if the server sent one. */
  readonly code: string | null;
  /** Seconds to wait, from a `Retry-After` header (with 429). */
  readonly retryAfter: number | null;

  constructor(status: number, code: string | null, message: string, retryAfter: number | null) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.retryAfter = retryAfter;
  }
}

/** Checks a band name. Throws an {@link ApiError} for an error status. */
export async function getCheck(name: string, fetchFn: typeof fetch = fetch): Promise<CheckResult> {
  const response = await fetchFn(`/api/check?name=${encodeURIComponent(name)}`);
  if (!response.ok) {
    throw await apiError(response, 'GET /api/check');
  }
  return (await response.json()) as CheckResult;
}

/** The {@link ApiError} for a response with an error status, from its JSON body if it has one. */
export async function apiError(response: Response, what: string): Promise<ApiError> {
  let body: Partial<ApiErrorBody> = {};
  try {
    body = (await response.json()) as Partial<ApiErrorBody>;
  } catch {
    // Not JSON (e.g. a proxy's error page): fall back to the status.
  }
  const retryAfter = Number.parseInt(response.headers.get('Retry-After') ?? '', 10);
  return new ApiError(
    response.status,
    typeof body.error === 'string' ? body.error : null,
    typeof body.message === 'string'
      ? body.message
      : `${what} failed with status ${response.status}`,
    Number.isNaN(retryAfter) ? null : retryAfter,
  );
}

// ---- GET /api/generate (SPEC §7.3) ------------------------------------------------------
// A stream of tries: random names, each checked like `GET /api/check`, until one is green.

/** One word of a generated name (core's `NameWord`). */
export interface GenerateWord {
  text: string;
  /** Whether the page may offer "Keep" on the word. Core decides. */
  keepable: boolean;
  /** Whether it is the word asked for in `word`, in the form shown. */
  included: boolean;
}

/** Data of an `attempt` event whose check finished. */
export interface GenerateChecked {
  /** The try, from 0. */
  index: number;
  /** The generated name. */
  query: string;
  /** Its normalized key. */
  key: string;
  result: CheckResult;
  /** The name's words, in order. */
  words: GenerateWord[];
}

/** Data of an `attempt` event whose check didn't finish. */
export interface GenerateFailed {
  index: number;
  query: string;
  key: string;
  /** `rate_limited` (ends the stream) or `internal` (the next try follows). */
  error: string;
  /** English, for the user. */
  message: string;
  /** Seconds to wait, with `rate_limited`. */
  retry_after?: number;
  /** The name's words, in order. */
  words: GenerateWord[];
}

/** Data of an `attempt` event: one try's result or error. */
export type GenerateAttempt = GenerateChecked | GenerateFailed;

/** Data of the `done` event, always the last. */
export interface GenerateDone {
  /** The green try's `query`, or `null` when no try was green. */
  name: string | null;
}

// ---- GET /api/names (SPEC §7.6, ADR-50) -----------------------------------------------

/** One name of a list. No source was asked about it, so it has no verdict. */
export interface ListedName {
  name: string;
  /** The name's words, in order. */
  words: GenerateWord[];
}

// ---- GET /api/ideas (SPEC §7.4) ------------------------------------------------------
// The ideas a generated name can come from, for the generator page's picker. The list lives in
// core; the page keeps no copy (ADR-27, ADR-47).

/** One idea: the `id` is the value of `idea` in `GET /api/generate`. */
export interface Idea {
  id: string;
  /** Short English UI text. */
  label: string;
  /** A name of this idea. */
  example: string;
}

/** The ideas in the order of the server's list. Throws an {@link ApiError} for an error status. */
export async function getIdeas(fetchFn: typeof fetch = fetch): Promise<Idea[]> {
  const response = await fetchFn('/api/ideas');
  if (!response.ok) {
    throw await apiError(response, 'GET /api/ideas');
  }
  return ((await response.json()) as { ideas: Idea[] }).ideas;
}

// ---- GET /api/levels (SPEC §7.4, ADR-44) ------------------------------------------------
// How long a generated name is, for the complexity setting of the generator page. The list lives
// in core; the page keeps no copy.

/** One level: the `id` is the value of `level` in `GET /api/generate` (`one`, `short`, `phrase`, `sentence`). */
export interface Level {
  id: string;
  /** Short English UI text. */
  label: string;
  /** A name of this level. */
  example: string;
  /** The words of a name of this level, as text: `1`, `2`, `3 to 5`, `3 or more`. */
  words: string;
}

/** The levels, shortest first. Throws an {@link ApiError} for an error status. */
export async function getLevels(fetchFn: typeof fetch = fetch): Promise<Level[]> {
  const response = await fetchFn('/api/levels');
  if (!response.ok) {
    throw await apiError(response, 'GET /api/levels');
  }
  return ((await response.json()) as { levels: Level[] }).levels;
}
