// ---- GET /api/generate (SPEC §7.3, ADR-19) ----------------------------------------------
// The stream of tries, read with `fetch` like compare's (`./sse`, ADR-13): a stream that breaks
// is not reconnected, since a new request generates and checks new names.
import {
  apiError,
  type GenerateAttempt,
  type GenerateDone,
  type Idea,
  type Level,
  type ListedName,
} from './api';
import type { NameBox } from './nameBox';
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
  /** An idea id from `GET /api/ideas`; blank means Any (no `idea` parameter). */
  idea: string;
  /** As typed; blank means no word. */
  word: string;
  /** A level id from `GET /api/levels` (`one`, `short`, `phrase`, `sentence`); blank means Any. */
  level: string;
}

/** Starts generating and returns a function that stops it. */
export type OpenGenerate = (options: GenerateOptions, handlers: GenerateHandlers) => () => void;

/**
 * The query string of a setup: `?idea=state-falling-apart&word=fox&level=short`, with a blank idea
 * (Any), word or level (Any) left out, since the API refuses an empty value (SPEC §7.3). Empty when nothing is
 * asked for. Used for the API request and for the page's own URL.
 */
export function generateQuery({ idea, word, level }: GenerateOptions): string {
  const parts: string[] = [];
  if (idea.trim() !== '') parts.push(`idea=${encodeURIComponent(idea.trim())}`);
  if (word.trim() !== '') parts.push(`word=${encodeURIComponent(word.trim())}`);
  if (level.trim() !== '') parts.push(`level=${encodeURIComponent(level.trim())}`);
  return parts.length > 0 ? `?${parts.join('&')}` : '';
}

/** The shareable URL of a setup: `/generate?idea=state-falling-apart&word=fox&level=short`. */
export function generatePath(options: GenerateOptions): string {
  return `/generate${generateQuery(options)}`;
}

/**
 * The options of a page URL's query. The idea, the word and the level are passed on as they
 * are: the page checks the idea and the level against the loaded lists, and the server judges the word when the
 * visitor generates. Anything else, such as the `mood` of an old link, is ignored
 * (ADR-27).
 */
export function generateOptions(params: Pick<URLSearchParams, 'get'>): GenerateOptions {
  return {
    idea: params.get('idea') ?? '',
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

/** Asks for a list of names; `signal` stops the request. */
export type LoadNames = (options: GenerateOptions, signal: AbortSignal) => Promise<ListedName[]>;

/**
 * The names of `GET /api/names` (SPEC §7.6): generated, not checked, and as many as the server
 * gives without `count`. Throws an `ApiError` for an error status.
 */
export async function getNames(
  options: GenerateOptions,
  signal: AbortSignal,
  fetchFn: typeof fetch = fetch,
): Promise<ListedName[]> {
  const response = await fetchFn(`/api/names${generateQuery(options)}`, { signal });
  if (!response.ok) {
    throw await apiError(response, 'GET /api/names');
  }
  return ((await response.json()) as { names: ListedName[] }).names;
}

/** What the generator page brings back on Back: its controls, the list it showed and the place. */
export interface PageSnapshot {
  idea: string;
  level: string;
  word: string;
  names: ListedName[] | null;
  /** The changed names and answers of the list, missing in an older snapshot. */
  boxes?: NameBox[];
  /** The loaded choices of the controls, empty while loading. */
  ideas: Idea[];
  levels: Level[];
  scrollY: number;
}
