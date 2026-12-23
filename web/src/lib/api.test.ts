import { describe, expect, it, vi } from 'vitest';
import { ApiError, getCheck, getHealth, getIdeas, type CheckResult } from './api';
import { availability } from './fixtures';

describe('getHealth', () => {
  it('fetches /api/health and returns its body', async () => {
    const fetchFn = vi.fn(async () => Response.json({ status: 'ok', version: '1.2.3' }));
    await expect(getHealth(fetchFn)).resolves.toEqual({ status: 'ok', version: '1.2.3' });
    expect(fetchFn).toHaveBeenCalledWith('/api/health');
  });

  it('throws on an error status', async () => {
    const fetchFn = vi.fn(async () => new Response('', { status: 502 }));
    await expect(getHealth(fetchFn)).rejects.toThrow('502');
  });
});

const result: CheckResult = {
  query: 'AC/DC & Me?',
  key: 'acdc and me',
  verdict: {
    level: 'green',
    rule: 'none',
    reason: 'No match on MusicBrainz; Discogs could not be checked',
    confidence: 'partial',
    based_on: ['musicbrainz'],
    unavailable: ['discogs'],
    deciding_match: null,
    deciding_metric: null,
  },
  summary: {
    sources: [
      { source: 'musicbrainz', status: 'available', exact: 0, near: 0 },
      {
        source: 'discogs',
        status: 'unavailable',
        reason: 'not_configured',
        message: 'DISCOGS_TOKEN is not set',
      },
    ],
    counts: { exact: 0, near: 0 },
    matches: [],
  },
  checked_at: '2026-01-01T00:00:00Z',
  cached: false,
};

describe('getCheck', () => {
  it('encodes the name and returns the body', async () => {
    const fetchFn = vi.fn(async () => Response.json(result));
    await expect(getCheck('AC/DC & Me?', fetchFn)).resolves.toEqual(result);
    expect(fetchFn).toHaveBeenCalledWith('/api/check?name=AC%2FDC%20%26%20Me%3F');
  });

  it('returns the availability of the name as the server sent it', async () => {
    const withAvailability: CheckResult = { ...result, availability };
    const fetchFn = vi.fn(async () => Response.json(withAvailability));
    const got = await getCheck('The Velvet Lantern', fetchFn);
    expect(got.availability).toEqual(availability);
    expect(got.availability?.[0]).toMatchObject({ platform: 'domain', status: 'taken' });
    expect(got.availability?.[4]).toMatchObject({ status: 'unknown', reason: 'not_checked' });
  });

  it('throws an ApiError with the status, code and message for a 400', async () => {
    const fetchFn = vi.fn(async () =>
      Response.json(
        { error: 'nothing_to_compare', message: 'the name has no letters or digits to compare' },
        { status: 400 },
      ),
    );
    const error = await getCheck('!!!', fetchFn).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({
      status: 400,
      code: 'nothing_to_compare',
      message: 'the name has no letters or digits to compare',
      retryAfter: null,
    });
  });

  it('reads Retry-After from a 429', async () => {
    const fetchFn = vi.fn(async () =>
      Response.json(
        { error: 'rate_limited', message: 'too many checks' },
        { status: 429, headers: { 'Retry-After': '30' } },
      ),
    );
    await expect(getCheck('Blackbird', fetchFn)).rejects.toMatchObject({
      status: 429,
      code: 'rate_limited',
      retryAfter: 30,
    });
  });

  it('throws an ApiError for a 5xx without a JSON body', async () => {
    const fetchFn = vi.fn(async () => new Response('Bad Gateway', { status: 502 }));
    const error = await getCheck('Blackbird', fetchFn).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 502, code: null });
    expect((error as ApiError).message).toContain('502');
  });
});

describe('getIdeas', () => {
  it('fetches /api/ideas and returns the list in order', async () => {
    const ideas = [
      { id: 'invented-word', label: 'Invented word', example: 'Moitu' },
      { id: 'clash', label: 'Clash', example: 'Pale Rust' },
    ];
    const fetchFn = vi.fn(async () => Response.json({ ideas }));
    await expect(getIdeas(fetchFn)).resolves.toEqual(ideas);
    expect(fetchFn).toHaveBeenCalledWith('/api/ideas');
  });

  it('throws an ApiError on an error status', async () => {
    const fetchFn = vi.fn(async () => new Response('', { status: 500 }));
    await expect(getIdeas(fetchFn)).rejects.toMatchObject({ status: 500 });
  });
});
