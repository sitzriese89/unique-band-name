import { describe, expect, it, vi } from 'vitest';
import { ApiError, type GenerateAttempt } from './api';
import { fixtures } from './fixtures';
import { body } from './fixtures/stream';
import { openGenerate, type GenerateHandlers } from './generate';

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

const red: GenerateAttempt = {
  index: 0,
  query: fixtures.redFull.query,
  key: fixtures.redFull.key,
  result: fixtures.redFull,
};
const failed: GenerateAttempt = {
  index: 1,
  query: 'Lanterns of Ash',
  key: 'lanterns of ash',
  error: 'internal',
  message: 'the check failed',
};
const green: GenerateAttempt = {
  index: 2,
  query: fixtures.greenFull.query,
  key: fixtures.greenFull.key,
  result: fixtures.greenFull,
};

describe('openGenerate', () => {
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
    openGenerate(h, fetchFn);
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
    openGenerate(h, fetchFn);
    await finished;
    expect(h.ondone).toHaveBeenCalledExactlyOnceWith({ name: null });
  });

  it('reports a stream that ends before done', async () => {
    const fetchFn = vi.fn(
      async () => new Response(body([`event: attempt\ndata: ${JSON.stringify(red)}\n\n`])),
    );
    const { h, finished } = handlers();
    openGenerate(h, fetchFn);
    await finished;
    expect(h.onattempt).toHaveBeenCalledOnce();
    expect(h.onerror).toHaveBeenCalledOnce();
    expect(h.ondone).not.toHaveBeenCalled();
  });

  it('reports an error status as an ApiError', async () => {
    const fetchFn = vi.fn(async () => new Response('Bad Gateway', { status: 502 }));
    const { h, finished } = handlers();
    openGenerate(h, fetchFn);
    await finished;
    const error = h.onerror.mock.calls[0][0];
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 502 });
  });
});
