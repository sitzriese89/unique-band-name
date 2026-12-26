// A stand-in for the engine in tests. Its "SVG" says what was asked for.
import type { DrawRequest, Drawing, InkFiles, LogoEngine, LogoFiles, LogoStyle } from './engine';

export const GROOVE: LogoStyle = { id: 'groove', name: 'Groove' };

function drawn({ name, style, seed, slider }: DrawRequest): Drawing {
  if (name.includes('Я')) return { kind: 'missing-letter', letter: 'Я' };
  if (name.length > 100) return { kind: 'too-long' };
  if (name.includes('Refused')) return { kind: 'refused', part: 'Refused' };
  if (name.includes('88') && style === 'sharp') return { kind: 'refused-number', number: '88' };
  const svg = `<svg fill="currentColor">${[name, style, seed, slider].join('|')}</svg>`;
  return { kind: 'logo', svg, width: 300, height: 100 };
}

const inked = (what: string): InkFiles => ({
  black: `<svg fill="black">${what}</svg>`,
  white: `<svg fill="white">${what}</svg>`,
  colour: `<svg fill="colour">${what}</svg>`,
});

/** The files of a logo. A slider at the extreme end gives thin lines. */
function files({ name, style, seed, slider }: DrawRequest): LogoFiles {
  const logo = [name, style, seed, slider].join('|');
  const mark = [name[0], style, seed, 'mark'].join('|');
  return { logo: inked(logo), width: 300, height: 100, mark: inked(mark), thin: slider === 1 };
}

/** With `held`, a call to draw or for files has no answer until the test gives it one with `answer`. */
export function fakeEngine({ styles = [GROOVE], held = false, broken = false } = {}) {
  const requests: DrawRequest[] = [];
  const taken: DrawRequest[] = [];
  const waiting: (() => void)[] = [];
  let closed = false;
  function answered<T>(answer: T): Promise<T> {
    if (!held) return Promise.resolve(answer);
    return new Promise((resolve) => waiting.push(() => resolve(answer)));
  }
  const engine: LogoEngine = {
    styles: () => (broken ? Promise.reject(new Error('no engine')) : Promise.resolve(styles)),
    draw(request) {
      requests.push(request);
      return answered(drawn(request));
    },
    files(request) {
      taken.push(request);
      return answered(files(request));
    },
    close() {
      closed = true;
    },
  };
  return {
    create: () => engine,
    /** What was drawn, and what files were asked for. */
    requests,
    taken,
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
