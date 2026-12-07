// ---- GET /api/compare (SPEC §7.2, ADR-11) -----------------------------------------------
// The stream of per-name results, read with `fetch` rather than `EventSource` (ADR-13): a `400`
// before the stream keeps its JSON message, and a stream that breaks is not reconnected (which
// would check every name again).
import { apiError, type CheckResult } from './api';

/** The most names one compare takes (SPEC §6.3). */
export const MAX_COMPARE_NAMES = 5;

/** Data of a `result` event whose check finished. */
export interface CompareChecked {
  /** The name's position in the request, from 0, after blanks and duplicates are removed. */
  index: number;
  /** The name as typed, trimmed. */
  query: string;
  /** Its normalized key. */
  key: string;
  result: CheckResult;
}

/** Data of a `result` event whose check didn't finish. */
export interface CompareFailed {
  index: number;
  query: string;
  key: string;
  /** `rate_limited` or `internal`. */
  error: string;
  /** English, for the user. */
  message: string;
  /** Seconds to wait, with `rate_limited`. */
  retry_after?: number;
}

/** Data of a `result` event: one name's result or error. */
export type CompareEvent = CompareChecked | CompareFailed;

/** What the stream reports, in the order it happens. */
export interface CompareHandlers {
  /** One name's result or error, in completion order. */
  onresult: (event: CompareEvent) => void;
  /** The last event: `count` names were answered. */
  ondone: (count: number) => void;
  /**
   * The compare failed as a whole: an {@link ApiError} for a `400` before the stream, any other
   * error when the server couldn't be reached or the stream broke off before `done`.
   */
  onerror: (error: unknown) => void;
}

/** Starts a compare and returns a function that stops it. */
export type OpenCompare = (names: string[], handlers: CompareHandlers) => () => void;

/** The request path: `/api/compare?names=a,b,c`, each name URL-encoded. */
export function compareApiPath(names: string[]): string {
  return `/api/compare?names=${names.map((name) => encodeURIComponent(name)).join(',')}`;
}

/** Streams `GET /api/compare` for `names` to `handlers`. Call the returned function to stop. */
export function openCompare(
  names: string[],
  handlers: CompareHandlers,
  fetchFn: typeof fetch = fetch,
): () => void {
  const controller = new AbortController();
  run(names, handlers, fetchFn, controller.signal).catch((error: unknown) => {
    if (!controller.signal.aborted) handlers.onerror(error);
  });
  return () => controller.abort();
}

async function run(
  names: string[],
  handlers: CompareHandlers,
  fetchFn: typeof fetch,
  signal: AbortSignal,
): Promise<void> {
  const response = await fetchFn(compareApiPath(names), {
    headers: { Accept: 'text/event-stream' },
    signal,
  });
  if (!response.ok) throw await apiError(response, 'GET /api/compare');
  if (!response.body) throw new Error('GET /api/compare sent no body');

  let done = false;
  for await (const { event, data } of serverSentEvents(response.body)) {
    if (signal.aborted) return;
    if (event === 'result') {
      handlers.onresult(JSON.parse(data) as CompareEvent);
    } else if (event === 'done') {
      done = true;
      handlers.ondone((JSON.parse(data) as { count: number }).count);
      break;
    }
  }
  if (!done && !signal.aborted) throw new Error('The compare stream ended before it was done');
}

/** One Server-Sent Event: its type (`message` if unnamed) and its data lines joined. */
export interface ServerSentEvent {
  event: string;
  data: string;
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
