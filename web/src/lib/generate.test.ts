import { describe, expect, it, vi } from 'vitest';
import { ApiError, type GenerateAttempt } from './api';
import { fixtures } from './fixtures';
import { body } from './fixtures/stream';
import {
  generateOptions,
  generatePath,
  generateQuery,
  openGenerate,
  type GenerateHandlers,
  type GenerateOptions,
} from './generate';

const any: GenerateOptions = { mood: 'any', word: '' };

function handlers() {
  let settle: () => void;
  const finished = new Promise<void>((resolve) => (settle = resolve));
  const h = {
    onattempt: vi.fn<GenerateHandlers['onattempt']>(),
    ondone: vi.fn<GenerateHandlers['ondone']>(() => settle()),
    onerror: vi.fn<GenerateHandlers['onerror']>(() => settle()),
  };
  return { h, finished };
}

const words = (...texts: string[]) =>
  texts.map((text) => ({ text, keepable: true, included: false }));

const red: GenerateAttempt = {
  index: 0,
  words: words('The', 'Blackbird'),
  query: fixtures.redFull.query,
  key: fixtures.redFull.key,
  result: fixtures.redFull,
};
const failed: GenerateAttempt = {
  index: 1,
  words: words('Lanterns', 'Ash'),
  query: 'Lanterns of Ash',
  key: 'lanterns of ash',
  error: 'internal',
  message: 'the check failed',
};
const green: GenerateAttempt = {
  index: 2,
  words: words('Quiet', 'Wolf'),
  query: fixtures.greenFull.query,
  key: fixtures.greenFull.key,
  result: fixtures.greenFull,
};

describe('generateQuery', () => {
  it('leaves out the defaults, since the API refuses an empty value', () => {
    expect(generateQuery(any)).toBe('');
    expect(generateQuery({ mood: 'dark', word: '' })).toBe('?mood=dark');
    expect(generateQuery({ mood: 'any', word: '  fox ' })).toBe('?word=fox');
    expect(generateQuery({ mood: 'folk', word: 'Fox' })).toBe('?mood=folk&word=Fox');
    expect(generateQuery({ mood: 'any', word: 'a&b' })).toBe('?word=a%26b');
  });

  it('makes the page URL and reads it back', () => {
    const options: GenerateOptions = { mood: 'cosmic', word: 'fox' };
    expect(generatePath(options)).toBe('/generate?mood=cosmic&word=fox');
    expect(generatePath(any)).toBe('/generate');
    const query = new URLSearchParams(generateQuery(options));
    expect(generateOptions(query)).toEqual(options);
    expect(generateOptions(new URLSearchParams(''))).toEqual(any);
  });

  it('reads the mood in any case and falls back to any for an unknown one', () => {
    expect(generateOptions(new URLSearchParams('mood=DARK')).mood).toBe('dark');
    expect(generateOptions(new URLSearchParams('mood=loud&word=x')).mood).toBe('any');
    expect(generateOptions(new URLSearchParams('word=%20x')).word).toBe(' x');
  });
});

describe('openGenerate', () => {
  it('sends the mood and the word', async () => {
    const fetchFn = vi.fn(async () => new Response(body(['event: done\ndata: {"name":null}\n\n'])));
    const { h, finished } = handlers();
    openGenerate({ mood: 'dark', word: 'fox' }, h, fetchFn);
    await finished;
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(
      '/api/generate?mood=dark&word=fox',
      expect.anything(),
    );
  });

  it('hands over each attempt, then done with the name', async () => {
    const fetchFn = vi.fn(
      async () =>
        new Response(
          body([
            `event: attempt\ndata: ${JSON.stringify(red)}\n\n`,
            ': ping\n\n',
            `event: attempt\ndata: ${JSON.stringify(failed)}\n\n`,
            `event: attempt\ndata: ${JSON.stringify(green)}\n\n`,
            `event: done\ndata: {"name":"${green.query}"}\n\n`,
          ]),
          { headers: { 'Content-Type': 'text/event-stream' } },
        ),
    );
    const { h, finished } = handlers();
    openGenerate(any, h, fetchFn);
    await finished;
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(
      '/api/generate',
      expect.objectContaining({ headers: { Accept: 'text/event-stream' } }),
    );
    expect(h.onattempt.mock.calls).toEqual([[red], [failed], [green]]);
    expect(h.ondone).toHaveBeenCalledExactlyOnceWith({ name: green.query });
    expect(h.onerror).not.toHaveBeenCalled();
  });

  it('hands over done without a name', async () => {
    const fetchFn = vi.fn(async () => new Response(body(['event: done\ndata: {"name":null}\n\n'])));
    const { h, finished } = handlers();
    openGenerate(any, h, fetchFn);
    await finished;
    expect(h.ondone).toHaveBeenCalledExactlyOnceWith({ name: null });
  });

  it('reports a stream that ends before done', async () => {
    const fetchFn = vi.fn(
      async () => new Response(body([`event: attempt\ndata: ${JSON.stringify(red)}\n\n`])),
    );
    const { h, finished } = handlers();
    openGenerate(any, h, fetchFn);
    await finished;
    expect(h.onattempt).toHaveBeenCalledOnce();
    expect(h.onerror).toHaveBeenCalledOnce();
    expect(h.ondone).not.toHaveBeenCalled();
  });

  it('reports an error status as an ApiError', async () => {
    const fetchFn = vi.fn(async () => new Response('Bad Gateway', { status: 502 }));
    const { h, finished } = handlers();
    openGenerate(any, h, fetchFn);
    await finished;
    const error = h.onerror.mock.calls[0][0];
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 502 });
  });
});
