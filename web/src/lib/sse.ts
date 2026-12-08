// ---- Server-Sent Events over fetch (ADR-13) ----------------------------------------------
// The streams of `GET /api/compare` and `GET /api/generate` are read with `fetch` rather than
// `EventSource`: an error status before the stream keeps its JSON message, and a stream that
// breaks is not reconnected (which would check every name again).
import { apiError } from './api';

/** One Server-Sent Event: its type (`message` if unnamed) and its data lines joined. */
export interface ServerSentEvent {
  event: string;
  data: string;
}

/** What an event stream reports. */
export interface EventStreamHandlers {
  /** One event, in the order they come. Return `true` for the last one (`done`). */
  onevent: (event: ServerSentEvent) => boolean;
  /**
   * The stream failed: an {@link ApiError} for an error status before the stream, any other
   * error when the server couldn't be reached or the stream broke off before its last event.
   */
  onerror: (error: unknown) => void;
}

/**
 * Streams `GET path` to `handlers` until `onevent` says an event was the last. Never
 * reconnects. Call the returned function to stop; a stopped stream reports nothing more.
 */
export function openEventStream(
  path: string,
  handlers: EventStreamHandlers,
  fetchFn: typeof fetch = fetch,
): () => void {
  const controller = new AbortController();
  run(path, handlers, fetchFn, controller.signal).catch((error: unknown) => {
    if (!controller.signal.aborted) handlers.onerror(error);
  });
  return () => controller.abort();
}

async function run(
  path: string,
  handlers: EventStreamHandlers,
  fetchFn: typeof fetch,
  signal: AbortSignal,
): Promise<void> {
  const what = `GET ${path.split('?')[0]}`;
  const response = await fetchFn(path, { headers: { Accept: 'text/event-stream' }, signal });
  if (!response.ok) throw await apiError(response, what);
  if (!response.body) throw new Error(`${what} sent no body`);

  for await (const event of serverSentEvents(response.body)) {
    if (signal.aborted) return;
    if (handlers.onevent(event)) return;
  }
  if (!signal.aborted) throw new Error(`The ${what} stream ended before it was done`);
}

/**
 * Parses a `text/event-stream` body into events, as the HTML standard describes: lines end in
 * LF, CR LF or CR; a blank line ends an event; `:` lines are comments; `id` and `retry` are
 * ignored. An event without data is skipped.
 */
export async function* serverSentEvents(
  body: ReadableStream<Uint8Array>,
): AsyncGenerator<ServerSentEvent> {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  let buffer = '';
  let event = '';
  let data: string[] = [];
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return;
      buffer += decoder.decode(value, { stream: true });
      // A CR at the very end may be the first half of CR LF: wait for the next chunk.
      const lines = buffer.split(/\r\n|\r(?!$)|\n/);
      buffer = lines.pop() ?? '';
      for (const line of lines) {
        if (line === '') {
          if (data.length > 0) yield { event: event || 'message', data: data.join('\n') };
          event = '';
          data = [];
          continue;
        }
        if (line.startsWith(':')) continue;
        const colon = line.indexOf(':');
        const field = colon === -1 ? line : line.slice(0, colon);
        let value = colon === -1 ? '' : line.slice(colon + 1);
        if (value.startsWith(' ')) value = value.slice(1);
        if (field === 'event') event = value;
        else if (field === 'data') data.push(value);
      }
    }
  } finally {
    // Stops reading when the consumer leaves early (after `done`, or when stopped).
    await reader.cancel().catch(() => {});
  }
}
