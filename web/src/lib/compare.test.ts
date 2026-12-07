import { describe, expect, it, vi } from 'vitest';
import { ApiError } from './api';
import {
  compareApiPath,
  openCompare,
  serverSentEvents,
  type CompareEvent,
  type CompareHandlers,
} from './compare';
import { fixtures } from './fixtures';

/** A body that sends `chunks` one after another, then ends (or stays open). */
function body(chunks: string[], { end = true } = {}): ReadableStream<Uint8Array> {
  const encoder = new TextEncoder();
  return new ReadableStream({
    start(controller) {
      for (const chunk of chunks) controller.enqueue(encoder.encode(chunk));
      if (end) controller.close();
    },
  });
}

async function collect(stream: ReadableStream<Uint8Array>) {
  const events = [];
  for await (const event of serverSentEvents(stream)) events.push(event);
  return events;
}

function handlers() {
  let settle: () => void;
  const finished = new Promise<void>((resolve) => (settle = resolve));
  const h = {
    onresult: vi.fn<CompareHandlers['onresult']>(),
    ondone: vi.fn<CompareHandlers['ondone']>(() => settle()),
    onerror: vi.fn<CompareHandlers['onerror']>(() => settle()),
  };
  return { h, finished };
}

const weezer: CompareEvent = {
  index: 1,
  query: 'Weezer',
  key: 'weezer',
  result: fixtures.redFull,
};
const limited: CompareEvent = {
  index: 0,
  query: 'Some New Name',
  key: 'some new name',
  error: 'rate_limited',
  message: 'Too many new checks from your address.',
  retry_after: 42,
};

describe('serverSentEvents', () => {
  it('reads named events, skipping comments, ids and unnamed fields', async () => {
    const events = await collect(
      body([': keep-alive\n\nevent: result\nid: 7\ndata: {"a":1}\n\n', 'data: plain\n\n']),
    );
    expect(events).toEqual([
      { event: 'result', data: '{"a":1}' },
      { event: 'message', data: 'plain' },
    ]);
  });

  it('joins events split across chunks, in any line ending', async () => {
    const events = await collect(
      body(['event: res', 'ult\r', '\ndata: one\r\ndata:two\r\r', 'event: done\rdata: x\n', '\n']),
    );
    expect(events).toEqual([
      { event: 'result', data: 'one\ntwo' },
      { event: 'done', data: 'x' },
    ]);
  });

  it('decodes characters split across chunks', async () => {
    const bytes = new TextEncoder().encode('data: Motörhead\n\n');
    const split = bytes.indexOf(0xc3) + 1;
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        controller.enqueue(bytes.slice(0, split));
        controller.enqueue(bytes.slice(split));
        controller.close();
      },
    });
    expect(await collect(stream)).toEqual([{ event: 'message', data: 'Motörhead' }]);
  });
});

describe('openCompare', () => {
  it('asks for the names, each URL-encoded, separated by commas', () => {
    expect(compareApiPath(['AC/DC', 'Black Bird', '100%'])).toBe(
      '/api/compare?names=AC%2FDC,Black%20Bird,100%25',
    );
  });

  it('hands over each result event, then done', async () => {
    const fetchFn = vi.fn(
      async () =>
        new Response(
          body([
            `event: result\ndata: ${JSON.stringify(weezer)}\n\n`,
            ': ping\n\n',
            `event: result\ndata: ${JSON.stringify(limited)}\n\n`,
            'event: done\ndata: {"count":2}\n\n',
          ]),
          { headers: { 'Content-Type': 'text/event-stream' } },
        ),
    );
    const { h, finished } = handlers();
    openCompare(['Some New Name', 'Weezer'], h, fetchFn);
    await finished;
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(
      '/api/compare?names=Some%20New%20Name,Weezer',
      expect.objectContaining({ headers: { Accept: 'text/event-stream' } }),
    );
    expect(h.onresult.mock.calls).toEqual([[weezer], [limited]]);
    expect(h.ondone).toHaveBeenCalledExactlyOnceWith(2);
    expect(h.onerror).not.toHaveBeenCalled();
  });

  it('reports a 400 before the stream as an ApiError with its message', async () => {
    const fetchFn = vi.fn(
      async () =>
        new Response(
          JSON.stringify({ error: 'too_many_names', message: 'at most 5 names, got 6' }),
          { status: 400, headers: { 'Content-Type': 'application/json' } },
        ),
    );
    const { h, finished } = handlers();
    openCompare(['a', 'b', 'c', 'd', 'e', 'f'], h, fetchFn);
    await finished;
    const error = h.onerror.mock.calls[0][0];
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 400, code: 'too_many_names' });
    expect((error as ApiError).message).toBe('at most 5 names, got 6');
    expect(h.onresult).not.toHaveBeenCalled();
  });

  it('reports a stream that ends before done', async () => {
    const fetchFn = vi.fn(
      async () => new Response(body([`event: result\ndata: ${JSON.stringify(weezer)}\n\n`])),
    );
    const { h, finished } = handlers();
    openCompare(['Weezer', 'Other'], h, fetchFn);
    await finished;
    expect(h.onresult).toHaveBeenCalledOnce();
    expect(h.onerror).toHaveBeenCalledOnce();
    expect(h.ondone).not.toHaveBeenCalled();
  });

  it('reports a server that cannot be reached', async () => {
    const fetchFn = vi.fn(async () => {
      throw new TypeError('Failed to fetch');
    });
    const { h, finished } = handlers();
    openCompare(['Weezer'], h, fetchFn);
    await finished;
    expect(h.onerror).toHaveBeenCalledExactlyOnceWith(new TypeError('Failed to fetch'));
  });

  it('stops quietly when closed', async () => {
    let signal: AbortSignal | undefined;
    const fetchFn = vi.fn(async (_: RequestInfo | URL, init?: RequestInit) => {
      signal = init?.signal ?? undefined;
      return new Response(body([], { end: false }));
    });
    const { h } = handlers();
    const close = openCompare(['Weezer'], h, fetchFn);
    await vi.waitFor(() => expect(signal).toBeDefined());
    close();
    expect(signal?.aborted).toBe(true);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(h.onerror).not.toHaveBeenCalled();
    expect(h.ondone).not.toHaveBeenCalled();
  });
});
