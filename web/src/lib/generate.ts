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

/** The moods the API takes (SPEC §6.5), in the order the picker shows them. */
export const MOODS = ['any', 'dark', 'dreamy', 'raw', 'folk', 'cosmic'] as const;
export type Mood = (typeof MOODS)[number];

/** What the visitor asked for. */
export interface GenerateOptions {
  mood: Mood;
  /** As typed; blank means no word. */
  word: string;
}

/** Starts generating and returns a function that stops it. */
export type OpenGenerate = (options: GenerateOptions, handlers: GenerateHandlers) => () => void;

/**
 * The query string for a mood and a word: `?mood=dark&word=fox`, with what is the default left
 * out (`any`, a blank word), since the API refuses an empty value (SPEC §7.3). Empty when
 * nothing is asked for. Used for the API request and for the page's own URL.
 */
export function generateQuery({ mood, word }: GenerateOptions): string {
  const params: string[] = [];
  if (mood !== 'any') params.push(`mood=${mood}`);
  if (word.trim() !== '') params.push(`word=${encodeURIComponent(word.trim())}`);
  return params.length > 0 ? `?${params.join('&')}` : '';
}

/** The shareable URL of a setup: `/generate?mood=dark&word=fox`. */
export function generatePath(options: GenerateOptions): string {
  return `/generate${generateQuery(options)}`;
}

/**
 * The options of a page URL's query. An unknown mood is `any`; the word is passed on as it is,
 * for the server to judge when the visitor generates.
 */
export function generateOptions(params: Pick<URLSearchParams, 'get'>): GenerateOptions {
  const mood = params.get('mood')?.trim().toLowerCase() ?? 'any';
  return {
    mood: (MOODS as readonly string[]).includes(mood) ? (mood as Mood) : 'any',
    word: params.get('word') ?? '',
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
