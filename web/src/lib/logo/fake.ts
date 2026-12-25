// A stand-in for the engine in tests. Its "SVG" says what was asked for.
import type { DrawRequest, Drawing, LogoEngine, LogoStyle } from './engine';

export const GROOVE: LogoStyle = { id: 'groove', name: 'Groove' };

function drawn({ name, style, seed, slider }: DrawRequest): Drawing {
  if (name.includes('Я')) return { kind: 'missing-letter', letter: 'Я' };
  if (name.length > 100) return { kind: 'too-long' };
  const svg = `<svg fill="currentColor">${[name, style, seed, slider].join('|')}</svg>`;
  return { kind: 'logo', svg, width: 300, height: 100 };
}

/** With `held`, a call to draw has no answer until the test gives it one with `answer`. */
export function fakeEngine({ styles = [GROOVE], held = false, broken = false } = {}) {
  const requests: DrawRequest[] = [];
  const waiting: (() => void)[] = [];
  let closed = false;
  const engine: LogoEngine = {
    styles: () => (broken ? Promise.reject(new Error('no engine')) : Promise.resolve(styles)),
    draw(request) {
      requests.push(request);
      if (!held) return Promise.resolve(drawn(request));
      return new Promise((resolve) => waiting.push(() => resolve(drawn(request))));
    },
    close() {
      closed = true;
    },
  };
  return {
    create: () => engine,
    requests,
    /** How many calls wait for an answer. */
    get pending() {
      return waiting.length;
    },
    get closed() {
      return closed;
    },
    /** Answers the oldest waiting call. */
    answer: () => waiting.shift()!(),
  };
}

/** What a picture of the fake engine shows: `name|style|seed|slider`, and its colour. */
export function picture(image: Element) {
  const svg = decodeURIComponent(image.getAttribute('src')!.split(',')[1]);
  const [, ink, what] = /<svg fill="(\w+)">(.*)<\/svg>/.exec(svg)!;
  return { ink, what };
}
