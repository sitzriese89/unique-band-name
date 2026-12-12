// Words for the facts of a check result. Display only: no matching or verdict rules here.
import type {
  Availability,
  AvailabilityPlatform,
  Candidate,
  Match,
  MatchSummary,
  PopularityMetric,
  SourceId,
  SourceSummary,
  UnavailableReason,
  Verdict,
} from './api';

/** The name of a source, as people know it. */
export const SOURCE_NAMES: Record<SourceId, string> = {
  musicbrainz: 'MusicBrainz',
  discogs: 'Discogs',
  spotify: 'Spotify',
  lastfm: 'Last.fm',
  deezer: 'Deezer',
};

/** Why a source couldn't answer, in words. */
export const UNAVAILABLE_REASONS: Record<UnavailableReason, string> = {
  not_configured: 'not configured',
  timeout: 'timed out',
  rate_limited: 'rate limited',
  error: 'error',
};

/** "A", "A and B", "A, B and C". */
export function joinWords(words: string[]): string {
  if (words.length <= 1) return words.join('');
  return `${words.slice(0, -1).join(', ')} and ${words[words.length - 1]}`;
}

/** The active years: `1979–`, `1975–2015`, `–2001`; `null` if neither is known. */
export function years(match: Pick<Match, 'begin_year' | 'end_year'>): string | null {
  const { begin_year: begin, end_year: end } = match;
  if (begin === null && end === null) return null;
  if (begin !== null && begin === end) return String(begin);
  return `${begin ?? ''}–${end ?? ''}`;
}

/** `1 release`, `12 releases`; `null` if unknown. */
export function releases(count: number | null): string | null {
  if (count === null) return null;
  return `${count} ${count === 1 ? 'release' : 'releases'}`;
}

/**
 * For a partial verdict, which sources it rests on and which couldn't be checked:
 * "Based on MusicBrainz only — Discogs could not be checked". `null` unless partial.
 */
export function partialNote(verdict: Verdict): string | null {
  if (verdict.confidence !== 'partial') return null;
  const basedOn = joinWords(verdict.based_on.map((s) => SOURCE_NAMES[s]));
  const missing = joinWords(verdict.unavailable.map((s) => SOURCE_NAMES[s]));
  return `Based on ${basedOn} only — ${missing} could not be checked`;
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ['day', 86_400],
  ['hour', 3_600],
  ['minute', 60],
];

/**
 * When a result was checked, relative to `now`: "just now", "5 minutes ago", "3 days ago".
 * Older than 30 days (or in the future by more than a minute), a date: "on 1 Jan 2026".
 */
export function checkedWhen(checkedAt: Date, now: Date): string {
  const seconds = Math.round((now.getTime() - checkedAt.getTime()) / 1000);
  if (seconds < -60 || seconds > 30 * 86_400) {
    return `on ${checkedAt.toLocaleDateString('en-GB', { dateStyle: 'medium' })}`;
  }
  const rtf = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });
  for (const [unit, size] of UNITS) {
    if (seconds >= size) return rtf.format(-Math.floor(seconds / size), unit);
  }
  return 'just now';
}

/** An API message as a sentence: capital first letter, full stop at the end. */
export function sentence(text: string): string {
  const trimmed = text.trim();
  const capital = trimmed.charAt(0).toUpperCase() + trimmed.slice(1);
  return /[.!?]$/.test(capital) ? capital : `${capital}.`;
}

/** A rate-limited check, with the seconds left to wait (`null` if the server didn't say). */
export function rateLimitMessage(waitLeft: number | null): string {
  if (waitLeft === null) return 'Too many new checks — try again in a minute.';
  if (waitLeft === 0) return 'Too many new checks — you can try again now.';
  return `Too many new checks — try again in ${waitLeft} s.`;
}

/** `185037` → `185,037`. */
export function thousands(n: number): string {
  return n.toLocaleString('en-US');
}

function counted(n: number, one: string, many: string): string {
  return `${thousands(n)} ${n === 1 ? one : many}`;
}

/** One popularity number of a candidate, in words, with the source it comes from. */
export interface PopularityNumber {
  metric: PopularityMetric;
  value: number;
  /** `185,037 listeners on ListenBrainz`, `Spotify popularity 62 of 100`. */
  label: string;
}

/**
 * The popularity numbers of one candidate, each with the source it comes from (SPEC §3.4,
 * §5.3): ListenBrainz listeners on a MusicBrainz candidate, Last.fm listeners, Deezer fans,
 * Spotify followers and popularity. Numbers are never combined or compared across sources.
 */
export function popularityNumbers(candidate: Candidate): PopularityNumber[] {
  const numbers: PopularityNumber[] = [];
  const add = (metric: PopularityMetric, value: number | null, label: (n: number) => string) => {
    if (value !== null) numbers.push({ metric, value, label: label(value) });
  };
  const { followers, listeners, popularity } = candidate;
  switch (candidate.source) {
    case 'musicbrainz':
      add('listenbrainz_listeners', listeners, (n) => `${listenersOf(n)} on ListenBrainz`);
      break;
    case 'lastfm':
      add('lastfm_listeners', listeners, (n) => `${listenersOf(n)} on Last.fm`);
      break;
    case 'deezer':
      add('deezer_fans', followers, (n) => `${counted(n, 'fan', 'fans')} on Deezer`);
      break;
    case 'spotify':
      add(
        'spotify_followers',
        followers,
        (n) => `${counted(n, 'follower', 'followers')} on Spotify`,
      );
      add('spotify_popularity', popularity, (n) => `Spotify popularity ${n} of 100`);
      break;
    case 'discogs':
      break;
  }
  return numbers;
}

function listenersOf(n: number): string {
  return counted(n, 'listener', 'listeners');
}

/** Where the number that decided a `popularity` verdict is: which candidate, and its number. */
export interface DecidingNumber {
  /** Index into the deciding match's `candidates`. */
  candidate: number;
  number: PopularityNumber;
}

/**
 * The number that made a `popularity` verdict red: in its deciding match, the candidate's number
 * of the verdict's `deciding_metric`, the highest if several candidates have one (as the server
 * picks it, SPEC §5.1). `null` for any other rule.
 */
export function decidingNumber(verdict: Verdict, match: Match | null): DecidingNumber | null {
  if (verdict.deciding_metric === null || match === null) return null;
  let found: DecidingNumber | null = null;
  for (const [i, candidate] of match.candidates.entries()) {
    for (const number of popularityNumbers(candidate)) {
      if (number.metric !== verdict.deciding_metric) continue;
      if (found === null || number.value > found.number.value) found = { candidate: i, number };
    }
  }
  return found;
}

/** The sources that found at least one match, in the server's order. */
export function contributingSources(summary: MatchSummary): SourceId[] {
  return summary.sources
    .filter((s) => s.status === 'available' && s.exact + s.near > 0)
    .map((s) => s.source);
}

/**
 * An optional source the server runs without (Spotify or Last.fm without credentials, Deezer
 * without `DEEZER_ENABLED`): not
 * configured, and not one the verdict counts as missing (SPEC §5.2). That isn't a failure, so
 * the page shows it quietly.
 */
export function notUsed(source: SourceSummary, verdict: Verdict): boolean {
  return (
    source.status === 'unavailable' &&
    source.reason === 'not_configured' &&
    !verdict.unavailable.includes(source.source)
  );
}

/** The name of an availability platform, as people know it. */
export const PLATFORM_NAMES: Record<AvailabilityPlatform, string> = {
  domain: 'Domain',
  bandcamp: 'Bandcamp',
  instagram: 'Instagram',
  tiktok: 'TikTok',
  youtube: 'YouTube',
};

/** What an entry is called: `blackbird.com`, `blackbird.bandcamp.com`, `@blackbird`. */
export function availabilityLabel(entry: Pick<Availability, 'platform' | 'handle'>): string {
  switch (entry.platform) {
    case 'domain':
      return entry.handle;
    case 'bandcamp':
      return `${entry.handle}.bandcamp.com`;
    default:
      return `@${entry.handle}`;
  }
}

/**
 * An entry's status in words. `lookup` is no failure: the platform isn't checked automatically
 * (`not_checked`), so the page offers the link. `failed` carries the reason, worded like an
 * unavailable source.
 */
export function availabilityStatus(entry: Availability): {
  kind: 'free' | 'taken' | 'lookup' | 'failed';
  text: string;
} {
  if (entry.status === 'free') return { kind: 'free', text: 'Free' };
  if (entry.status === 'taken') return { kind: 'taken', text: 'Taken' };
  if (entry.reason === 'not_checked') return { kind: 'lookup', text: 'Look it up' };
  return { kind: 'failed', text: `Could not be checked: ${UNAVAILABLE_REASONS[entry.reason]}` };
}
