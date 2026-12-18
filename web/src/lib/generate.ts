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

/** What the visitor asked for. */
export interface GenerateOptions {
  /** A pattern id from `GET /api/patterns`; blank means Any (no `pattern` parameter). */
  pattern: string;
  /** As typed; blank means no word. */
  word: string;
  /** A level id from `GET /api/levels` (`one`, `short`, `phrase`, `sentence`); blank means Any. */
  level: string;
}

/** Starts generating and returns a function that stops it. */
export type OpenGenerate = (options: GenerateOptions, handlers: GenerateHandlers) => () => void;

/**
 * The query string of a setup: `?pattern=nouns-of-mass&word=fox&level=short`, with a blank pattern
 * (Any), word or level (Any) left out, since the API refuses an empty value (SPEC §7.3). Empty when nothing is
 * asked for. Used for the API request and for the page's own URL.
 */
export function generateQuery({ pattern, word, level }: GenerateOptions): string {
  const parts: string[] = [];
  if (pattern.trim() !== '') parts.push(`pattern=${encodeURIComponent(pattern.trim())}`);
  if (word.trim() !== '') parts.push(`word=${encodeURIComponent(word.trim())}`);
  if (level.trim() !== '') parts.push(`level=${encodeURIComponent(level.trim())}`);
  return parts.length > 0 ? `?${parts.join('&')}` : '';
}

/** The shareable URL of a setup: `/generate?pattern=nouns-of-mass&word=fox&level=short`. */
export function generatePath(options: GenerateOptions): string {
  return `/generate${generateQuery(options)}`;
}

/**
 * The options of a page URL's query. The pattern, the word and the level are passed on as they
 * are: the page checks the pattern and the level against the loaded lists, and the server judges the word when the
 * visitor generates. Anything else, such as the `mood` of an old link, is ignored
 * (ADR-27).
 */
export function generateOptions(params: Pick<URLSearchParams, 'get'>): GenerateOptions {
  return {
    pattern: params.get('pattern') ?? '',
    word: params.get('word') ?? '',
    level: params.get('level') ?? '',
  };
}

/** Streams `GET /api/generate` to `handlers`. Call the returned function to stop. */
export function openGenerate(
  options: GenerateOptions,
  handlers: GenerateHandlers,
  fetchFn: typeof fetch = fetch,
): () => void {
  return openEventStream(
    `/api/generate${generateQuery(options)}`,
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
