// Words for the facts of a check result. Display only: no matching or verdict rules here.
import type { Match, SourceId, UnavailableReason, Verdict } from './api';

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
