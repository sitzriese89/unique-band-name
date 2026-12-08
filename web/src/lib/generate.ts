// ---- GET /api/generate (SPEC §7.3, ADR-19) ----------------------------------------------
// The stream of tries, read with `fetch` like compare's (`./sse`, ADR-13): a stream that breaks
// is not reconnected, since a new request generates and checks new names.
import type { GenerateAttempt, GenerateDone } from './api';
import { openEventStream } from './sse';

/** What the stream reports, in the order it happens. */
export interface GenerateHandlers {
  /** One try's result or error, one at a time. */
  onattempt: (attempt: GenerateAttempt) => void;
  /** The last event: the name to offer, or `null`. */
  ondone: (done: GenerateDone) => void;
  /** The server couldn't be reached, answered with an error status, or the stream broke off. */
  onerror: (error: unknown) => void;
}

/** Starts generating and returns a function that stops it. */
export type OpenGenerate = (handlers: GenerateHandlers) => () => void;

/** Streams `GET /api/generate` to `handlers`. Call the returned function to stop. */
export function openGenerate(
  handlers: GenerateHandlers,
  fetchFn: typeof fetch = fetch,
): () => void {
  return openEventStream(
    '/api/generate',
    {
      onevent({ event, data }) {
        if (event === 'attempt') handlers.onattempt(JSON.parse(data) as GenerateAttempt);
        if (event !== 'done') return false;
        handlers.ondone(JSON.parse(data) as GenerateDone);
        return true;
      },
      onerror: handlers.onerror,
    },
    fetchFn,
  );
}
