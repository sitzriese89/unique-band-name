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

const none: GenerateOptions = { pattern: '', word: '', level: '' };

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
    expect(generateQuery(none)).toBe('');
    expect(generateQuery({ pattern: '', word: '   ', level: '' })).toBe('');
    expect(generateQuery({ pattern: ' ', word: '', level: '' })).toBe('');
    expect(generateQuery({ pattern: '', word: '  fox ', level: '' })).toBe('?word=fox');
    expect(generateQuery({ pattern: '', word: 'a&b', level: '' })).toBe('?word=a%26b');
    expect(generateQuery({ pattern: 'compound', word: '', level: '' })).toBe('?pattern=compound');
    expect(generateQuery({ pattern: '', word: '', level: ' short ' })).toBe('?level=short');
    expect(generateQuery({ pattern: 'nouns-of-mass', word: 'fox', level: '' })).toBe(
      '?pattern=nouns-of-mass&word=fox',
    );
  });

  it('makes the page URL and reads it back', () => {
    const options: GenerateOptions = { pattern: 'nouns-of-mass', word: 'fox', level: 'short' };
    expect(generatePath(options)).toBe('/generate?pattern=nouns-of-mass&word=fox&level=short');
    expect(generatePath(none)).toBe('/generate');
    const query = new URLSearchParams(generateQuery(options));
    expect(generateOptions(query)).toEqual(options);
    expect(generateOptions(new URLSearchParams(''))).toEqual(none);
  });

  it('ignores a mood in the page URL (ADR-27)', () => {
    expect(generateOptions(new URLSearchParams('mood=dark'))).toEqual(none);
    expect(generateOptions(new URLSearchParams('mood=dark&word=fox'))).toEqual({
      pattern: '',
      word: 'fox',
      level: '',
    });
    expect(generateOptions(new URLSearchParams('word=%20x')).word).toBe(' x');
  });
});

describe('openGenerate', () => {
  it('sends the word', async () => {
    const fetchFn = vi.fn(async () => new Response(body(['event: done\ndata: {"name":null}\n\n'])));
    const { h, finished } = handlers();
    openGenerate({ pattern: '', word: 'fox', level: '' }, h, fetchFn);
    await finished;
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith('/api/generate?word=fox', expect.anything());
  });

  it('sends the pattern, before the word', async () => {
    const fetchFn = vi.fn(async () => new Response(body(['event: done\ndata: {"name":null}\n\n'])));
    const { h, finished } = handlers();
    openGenerate({ pattern: 'nouns-of-mass', word: 'fox', level: '' }, h, fetchFn);
    await finished;
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(
      '/api/generate?pattern=nouns-of-mass&word=fox',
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
    openGenerate(none, h, fetchFn);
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
    openGenerate(none, h, fetchFn);
    await finished;
    expect(h.ondone).toHaveBeenCalledExactlyOnceWith({ name: null });
  });

  it('reports a stream that ends before done', async () => {
    const fetchFn = vi.fn(
      async () => new Response(body([`event: attempt\ndata: ${JSON.stringify(red)}\n\n`])),
    );
    const { h, finished } = handlers();
    openGenerate(none, h, fetchFn);
    await finished;
    expect(h.onattempt).toHaveBeenCalledOnce();
    expect(h.onerror).toHaveBeenCalledOnce();
    expect(h.ondone).not.toHaveBeenCalled();
  });

  it('reports an error status as an ApiError', async () => {
    const fetchFn = vi.fn(async () => new Response('Bad Gateway', { status: 502 }));
    const { h, finished } = handlers();
    openGenerate(none, h, fetchFn);
    await finished;
    const error = h.onerror.mock.calls[0][0];
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 502 });
  });
});
