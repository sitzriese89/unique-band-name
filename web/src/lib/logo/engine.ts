// The logo engine as the page sees it (ADR-58): `crates/logo` as WebAssembly in a worker, so
// that drawing never holds up the page. Only the logo page imports this.

export interface LogoStyle {
  /** Stable: URLs name a style by it. */
  id: string;
  name: string;
}

export interface DrawRequest {
  style: string;
  name: string;
  /** A whole number from 0 that fits 32 bits. */
  seed: number;
  /** From readable (0) to extreme (1). */
  slider: number;
}

/** A logo, or why the name can't be drawn. */
export type Drawing =
  | { kind: 'logo'; svg: string; width: number; height: number }
  | { kind: 'empty' }
  | { kind: 'too-long' }
  | { kind: 'missing-letter'; letter: string }
  /** No style draws it. `part` is what is refused in the name, as it was typed. */
  | { kind: 'refused'; part: string }
  /** This style doesn't draw the name because of a number in it; others do. */
  | { kind: 'refused-number'; number: string };

/** What a file is drawn in: black, white or the colours of the style. */
export type Ink = 'black' | 'white' | 'colour';

/** One drawing as SVG files that differ in their colours only. */
export type InkFiles = Record<Ink, string>;

/** Everything a visitor can take of one logo. */
export interface LogoFiles {
  logo: InkFiles;
  /** The size of the logo in units of the SVG. */
  width: number;
  height: number;
  /** The first letter alone, as high as wide. */
  mark: InkFiles;
  /** Whether a line is too thin for a print 30 cm wide. */
  thin: boolean;
}

/** The calls reject when the engine doesn't load or has stopped working. */
export interface LogoEngine {
  styles: () => Promise<LogoStyle[]>;
  draw: (request: DrawRequest) => Promise<Drawing>;
  /** The files of a logo that `draw` gives. Slower than drawing it. */
  files: (request: DrawRequest) => Promise<LogoFiles>;
  /** Stops the worker; calls that have no answer yet reject. */
  close: () => void;
}

/** What the page asks the worker. */
export type EngineQuestion = { call: 'styles' } | { call: 'draw' | 'files'; request: DrawRequest };
export type EngineCall = { id: number } & EngineQuestion;

export type EngineReply = { id: number } & ({ value: unknown } | { failed: string });

const startWorker = () => new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });

export function startEngine(createWorker: () => Worker = startWorker): LogoEngine {
  const waiting = new Map<
    number,
    { resolve: (value: unknown) => void; reject: (error: Error) => void }
  >();
  let calls = 0;
  let stopped: Error | null = null;
  let worker: Worker | null = null;

  function stop(why: string) {
    stopped ??= new Error(why);
    worker?.terminate();
    for (const call of waiting.values()) call.reject(stopped);
    waiting.clear();
  }

  try {
    worker = createWorker();
    worker.onmessage = ({ data }: MessageEvent<EngineReply>) => {
      const call = waiting.get(data.id);
      waiting.delete(data.id);
      if ('failed' in data) call?.reject(new Error(data.failed));
      else call?.resolve(data.value);
    };
    // The worker's script didn't load, or it broke.
    worker.onerror = () => stop('the logo engine stopped');
  } catch {
    stop('no worker');
  }

  function ask<T>(question: EngineQuestion): Promise<T> {
    if (stopped) return Promise.reject(stopped);
    const id = ++calls;
    return new Promise<T>((resolve, reject) => {
      waiting.set(id, { resolve: resolve as (value: unknown) => void, reject });
      worker?.postMessage({ id, ...question } satisfies EngineCall);
    });
  }

  return {
    styles: () => ask<LogoStyle[]>({ call: 'styles' }),
    draw: (request) => ask<Drawing>({ call: 'draw', request }),
    files: (request) => ask<LogoFiles>({ call: 'files', request }),
    close: () => stop('the logo engine was closed'),
  };
}
