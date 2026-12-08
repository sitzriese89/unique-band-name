// ---- GET /api/compare (SPEC §7.2, ADR-11) -----------------------------------------------
// The stream of per-name results, read with `fetch` (`./sse`, ADR-13): a `400` before the stream
// keeps its JSON message, and a stream that breaks is not reconnected (which would check every
// name again).
import type { CheckResult } from './api';
import { openEventStream } from './sse';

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
  return openEventStream(
    compareApiPath(names),
    {
      onevent({ event, data }) {
        if (event === 'result') handlers.onresult(JSON.parse(data) as CompareEvent);
        if (event !== 'done') return false;
        handlers.ondone((JSON.parse(data) as { count: number }).count);
        return true;
      },
      onerror: handlers.onerror,
    },
    fetchFn,
  );
}
