import { describe, expect, it, vi } from 'vitest';
import { ApiError, getCheck, getHealth, getPatterns, type CheckResult } from './api';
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

describe('getPatterns', () => {
  it('fetches /api/patterns and returns the list in order', async () => {
    const patterns = [
      { id: 'adjective-noun', label: 'Adjective Noun', example: 'Scarlet Town' },
      { id: 'compound', label: 'Compound', example: 'Moonlight' },
    ];
    const fetchFn = vi.fn(async () => Response.json({ patterns }));
    await expect(getPatterns(fetchFn)).resolves.toEqual(patterns);
    expect(fetchFn).toHaveBeenCalledWith('/api/patterns');
  });

  it('throws an ApiError on an error status', async () => {
    const fetchFn = vi.fn(async () => new Response('', { status: 500 }));
    await expect(getPatterns(fetchFn)).rejects.toMatchObject({ status: 500 });
  });
});
