// Words for the facts of a check result. Display only: no matching or verdict rules here.
import type {
  Candidate,
  Match,
  MatchSummary,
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

/** `185037` → `185,037`, as the verdict reason writes it. */
export function thousands(n: number): string {
  return n.toLocaleString('en-US');
}

function counted(n: number, one: string, many: string): string {
  return `${thousands(n)} ${n === 1 ? one : many}`;
}

/** One popularity number of a candidate, in words, with the source it comes from. */
export interface PopularityNumber {
  /** For the page: `185,037 listeners on ListenBrainz`, `Spotify popularity 62 of 100`. */
  label: string;
  /** As the verdict reason words it after "has": `185,037 listeners on ListenBrainz`. */
  fact: string;
}

/**
 * The popularity numbers of one candidate, each with the source it comes from (SPEC §3.4,
 * §5.3): ListenBrainz listeners on a MusicBrainz candidate, Last.fm listeners, Deezer fans,
 * Spotify followers and popularity. Numbers are never combined or compared across sources.
 */
export function popularityNumbers(candidate: Candidate): PopularityNumber[] {
  const numbers: PopularityNumber[] = [];
  const add = (label: string, fact = label) => numbers.push({ label, fact });
  const { followers, listeners, popularity } = candidate;
  switch (candidate.source) {
    case 'musicbrainz':
      if (listeners !== null) add(`${counted(listeners, 'listener', 'listeners')} on ListenBrainz`);
      break;
    case 'lastfm':
      if (listeners !== null) add(`${counted(listeners, 'listener', 'listeners')} on Last.fm`);
      break;
    case 'deezer':
      if (followers !== null) add(`${counted(followers, 'fan', 'fans')} on Deezer`);
      break;
    case 'spotify':
      if (followers !== null) add(`${counted(followers, 'follower', 'followers')} on Spotify`);
      if (popularity !== null) {
        add(`Spotify popularity ${popularity} of 100`, `a Spotify popularity of ${popularity}`);
      }
      break;
    case 'discogs':
      break;
  }
  return numbers;
}

/**
 * Whether `number` is the one a `popularity` verdict names. The server says which match decided
 * (`deciding_match`) but not which of its numbers, so this looks for the number's own words at
 * the end of the reason (`… has 185,037 listeners on ListenBrainz`). Display only: it judges
 * nothing.
 */
export function decidesVerdict(number: PopularityNumber, verdict: Verdict): boolean {
  return verdict.rule === 'popularity' && verdict.reason.endsWith(` has ${number.fact}`);
}

/**
 * The number a `popularity` verdict names, from its deciding match; `null` for any other rule,
 * or if none of the match's numbers is the one in the reason.
 */
export function decidingNumber(verdict: Verdict, match: Match | null): PopularityNumber | null {
  if (verdict.rule !== 'popularity' || match === null) return null;
  for (const candidate of match.candidates) {
    const found = popularityNumbers(candidate).find((n) => decidesVerdict(n, verdict));
    if (found) return found;
  }
  return null;
}

/** The sources that found at least one match, in the server's order. */
export function contributingSources(summary: MatchSummary): SourceId[] {
  return summary.sources
    .filter((s) => s.status === 'available' && s.exact + s.near > 0)
    .map((s) => s.source);
}

/**
 * An optional source the server runs without (Spotify or Last.fm without credentials): not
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
