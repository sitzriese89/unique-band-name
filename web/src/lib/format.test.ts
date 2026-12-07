import { describe, expect, it } from 'vitest';
import { fixtures } from './fixtures';
import type { Candidate, SourceId } from './api';
import {
  checkedWhen,
  decidingNumber,
  joinWords,
  notUsed,
  partialNote,
  popularityNumbers,
  releases,
  years,
} from './format';

describe('popularityNumbers', () => {
  const candidate = (source: SourceId, numbers: Partial<Candidate>): Candidate => ({
    ...fixtures.amberFull.summary.matches[0].candidates[0],
    source,
    followers: null,
    popularity: null,
    listeners: null,
    ...numbers,
  });
  const labels = (c: Candidate) => popularityNumbers(c).map((n) => n.label);

  it('labels each number with the source it comes from', () => {
    expect(labels(candidate('musicbrainz', { listeners: 185_037 }))).toEqual([
      '185,037 listeners on ListenBrainz',
    ]);
    expect(labels(candidate('lastfm', { listeners: 1_873_420 }))).toEqual([
      '1,873,420 listeners on Last.fm',
    ]);
    expect(labels(candidate('deezer', { followers: 1_124_498 }))).toEqual([
      '1,124,498 fans on Deezer',
    ]);
    expect(labels(candidate('spotify', { followers: 30_000, popularity: 62 }))).toEqual([
      '30,000 followers on Spotify',
      'Spotify popularity 62 of 100',
    ]);
  });

  it('says one listener, fan or follower', () => {
    expect(labels(candidate('musicbrainz', { listeners: 1 }))).toEqual([
      '1 listener on ListenBrainz',
    ]);
    expect(labels(candidate('deezer', { followers: 1 }))).toEqual(['1 fan on Deezer']);
    expect(labels(candidate('spotify', { followers: 0 }))).toEqual(['0 followers on Spotify']);
  });

  it('shows nothing unknown, and no number in a field the source does not fill', () => {
    expect(labels(candidate('musicbrainz', {}))).toEqual([]);
    expect(labels(candidate('musicbrainz', { followers: 500 }))).toEqual([]);
    expect(labels(candidate('deezer', { listeners: 500 }))).toEqual([]);
    expect(labels(candidate('discogs', { followers: 5, listeners: 5, popularity: 5 }))).toEqual([]);
  });
});

describe('decidingNumber', () => {
  const { redPopularity, redFull } = fixtures;
  const match = (r: typeof redFull) => r.summary.matches[r.verdict.deciding_match!];
  const base = match(redPopularity).candidates[0];

  it("is the deciding match's number of the verdict's metric", () => {
    const found = decidingNumber(redPopularity.verdict, match(redPopularity));
    expect(found?.candidate).toBe(0);
    expect(found?.number.label).toBe('1,124,499 fans on Deezer');
  });

  it('finds the metric among several numbers, the highest of its kind', () => {
    const m = {
      ...match(redPopularity),
      candidates: [
        { ...base, source: 'spotify', followers: 900, popularity: 55 },
        { ...base, source: 'spotify', followers: 30_000, popularity: 62 },
        { ...base, source: 'deezer', followers: 2_000_000 },
      ] as Candidate[],
    };
    const verdict = { ...redPopularity.verdict, deciding_metric: 'spotify_popularity' as const };
    const found = decidingNumber(verdict, m);
    expect(found?.candidate).toBe(1);
    expect(found?.number.label).toBe('Spotify popularity 62 of 100');
  });

  it('never reads the reason', () => {
    const verdict = { ...redPopularity.verdict, reason: 'anything at all' };
    expect(decidingNumber(verdict, match(redPopularity))?.number.label).toBe(
      '1,124,499 fans on Deezer',
    );
  });

  it('is none without a deciding metric, even with numbers', () => {
    expect(decidingNumber(redFull.verdict, match(redFull))).toBeNull();
    expect(decidingNumber(redPopularity.verdict, null)).toBeNull();
  });
});

describe('notUsed', () => {
  it('is an optional source that is not configured and not counted as missing', () => {
    const { verdict, summary } = fixtures.redFull;
    expect(summary.sources.filter((s) => notUsed(s, verdict)).map((s) => s.source)).toEqual([
      'spotify',
      'lastfm',
    ]);
  });

  it('is not a source without configuration the verdict counts as missing (Discogs)', () => {
    const { verdict, summary } = fixtures.greenPartial;
    expect(summary.sources.some((s) => notUsed(s, verdict))).toBe(false);
  });
});

describe('years', () => {
  it.each([
    [1979, null, '1979–'],
    [1975, 2015, '1975–2015'],
    [null, 2001, '–2001'],
    [1990, 1990, '1990'],
    [null, null, null],
  ])('%s to %s is %j', (begin_year, end_year, expected) => {
    expect(years({ begin_year, end_year })).toBe(expected);
  });
});

describe('releases', () => {
  it.each([
    [1, '1 release'],
    [12, '12 releases'],
    [0, '0 releases'],
    [null, null],
  ])('%s is %j', (count, expected) => {
    expect(releases(count)).toBe(expected);
  });
});

describe('joinWords', () => {
  it.each([
    [[], ''],
    [['A'], 'A'],
    [['A', 'B'], 'A and B'],
    [['A', 'B', 'C'], 'A, B and C'],
  ])('%j is %j', (words, expected) => {
    expect(joinWords(words)).toBe(expected);
  });
});

describe('partialNote', () => {
  it('names the sources the verdict rests on and the missing ones', () => {
    expect(partialNote(fixtures.greenPartial.verdict)).toBe(
      'Based on MusicBrainz only — Discogs could not be checked',
    );
  });

  it('is null with full or no confidence', () => {
    expect(partialNote(fixtures.redFull.verdict)).toBeNull();
    expect(partialNote(fixtures.none.verdict)).toBeNull();
  });
});

describe('checkedWhen', () => {
  const now = new Date('2026-12-06T12:00:00Z');
  const ago = (seconds: number) => new Date(now.getTime() - seconds * 1000);

  it.each([
    [10, 'just now'],
    [5 * 60, '5 minutes ago'],
    [3600, '1 hour ago'],
    [3 * 86_400, '3 days ago'],
    [86_400, 'yesterday'],
  ])('%s s ago is %j', (seconds, expected) => {
    expect(checkedWhen(ago(seconds), now)).toBe(expected);
  });

  it('gives a date when it is more than 30 days old', () => {
    expect(checkedWhen(new Date('2026-01-01T12:00:00Z'), now)).toBe('on 1 Jan 2026');
  });
});
