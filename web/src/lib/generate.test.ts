import { describe, expect, it, vi } from 'vitest';
import { ApiError, type GenerateAttempt } from './api';
import { fixtures } from './fixtures';
import { body } from './fixtures/stream';
import {
  generateOptions,
  generatePath,
  generateQuery,
  getNames,
  openGenerate,
  type GenerateHandlers,
  type GenerateOptions,
} from './generate';

const none: GenerateOptions = { idea: '', word: '', level: '' };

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
    expect(generateQuery({ idea: '', word: '   ', level: '' })).toBe('');
    expect(generateQuery({ idea: ' ', word: '', level: '' })).toBe('');
    expect(generateQuery({ idea: '', word: '  fox ', level: '' })).toBe('?word=fox');
    expect(generateQuery({ idea: '', word: 'a&b', level: '' })).toBe('?word=a%26b');
    expect(generateQuery({ idea: 'clash', word: '', level: '' })).toBe('?idea=clash');
    expect(generateQuery({ idea: '', word: '', level: ' short ' })).toBe('?level=short');
    expect(generateQuery({ idea: 'state-falling-apart', word: 'fox', level: '' })).toBe(
      '?idea=state-falling-apart&word=fox',
    );
  });

  it('makes the page URL and reads it back', () => {
    const options: GenerateOptions = { idea: 'state-falling-apart', word: 'fox', level: 'short' };
    expect(generatePath(options)).toBe('/generate?idea=state-falling-apart&word=fox&level=short');
    expect(generatePath(none)).toBe('/generate');
    const query = new URLSearchParams(generateQuery(options));
    expect(generateOptions(query)).toEqual(options);
    expect(generateOptions(new URLSearchParams(''))).toEqual(none);
  });

  it('ignores a mood in the page URL (ADR-27)', () => {
    expect(generateOptions(new URLSearchParams('mood=dark'))).toEqual(none);
    expect(generateOptions(new URLSearchParams('mood=dark&word=fox'))).toEqual({
      idea: '',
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
    openGenerate({ idea: '', word: 'fox', level: '' }, h, fetchFn);
    await finished;
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith('/api/generate?word=fox', expect.anything());
  });

  it('sends the idea, before the word', async () => {
    const fetchFn = vi.fn(async () => new Response(body(['event: done\ndata: {"name":null}\n\n'])));
    const { h, finished } = handlers();
    openGenerate({ idea: 'state-falling-apart', word: 'fox', level: '' }, h, fetchFn);
    await finished;
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(
      '/api/generate?idea=state-falling-apart&word=fox',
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

describe('getNames', () => {
  const names = [{ name: 'Pale Rust', words: [] }];
  const signal = new AbortController().signal;

  it('asks with the options and hands over the names', async () => {
    const fetchFn = vi.fn(async () => Response.json({ checked: false, names }));
    await expect(
      getNames({ idea: 'clash', word: ' rust ', level: '' }, signal, fetchFn),
    ).resolves.toEqual(names);
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith('/api/names?idea=clash&word=rust', { signal });
  });

  it('sends nothing blank, and no count', async () => {
    const fetchFn = vi.fn(async () => Response.json({ checked: false, names }));
    await getNames(none, signal, fetchFn);
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith('/api/names', { signal });
  });

  it('reports an error status as an ApiError', async () => {
    const fetchFn = vi.fn(async () =>
      Response.json({ error: 'unknown_idea', message: 'there is no idea "x"' }, { status: 400 }),
    );
    await expect(getNames(none, signal, fetchFn)).rejects.toMatchObject({
      status: 400,
      code: 'unknown_idea',
    });
  });
});
