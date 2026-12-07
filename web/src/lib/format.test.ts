import { describe, expect, it } from 'vitest';
import { fixtures } from './fixtures';
import { checkedWhen, joinWords, partialNote, releases, years } from './format';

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
