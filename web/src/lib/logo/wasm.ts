// The calls into `crates/logo-wasm`, whose comment describes them. Run by the worker, and by a
// test that loads the built file.
import type { DrawRequest, Drawing, LogoFiles, LogoStyle } from './engine';

interface Exports {
  memory: WebAssembly.Memory;
  ubn_input: (length: number) => number;
  ubn_styles: () => void;
  ubn_draw: (seed: number, slider: number) => number;
  ubn_take: (seed: number, slider: number) => number;
  ubn_font: () => number;
  ubn_output: () => number;
  ubn_output_len: () => number;
  ubn_width: () => number;
  ubn_height: () => number;
}

/** Gives the file of a font of `crates/logo/fonts`, by the name of its folder. */
export type LoadFont = (id: string) => Promise<Uint8Array>;

/** `loadFont` is called for a font when the first logo needs it, and not again. */
export async function instantiate(bytes: BufferSource, loadFont: LoadFont) {
  const { instance } = await WebAssembly.instantiate(bytes);
  const wasm = instance.exports as unknown as Exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  // A call may grow the memory, so every view of it is taken after the call.
  function output(): string {
    const start = wasm.ubn_output() >>> 0;
    return decoder.decode(new Uint8Array(wasm.memory.buffer, start, wasm.ubn_output_len() >>> 0));
  }

  function input(bytes: Uint8Array) {
    const start = wasm.ubn_input(bytes.length) >>> 0;
    new Uint8Array(wasm.memory.buffer, start, bytes.length).set(bytes);
  }

  async function addFont(id: string) {
    const file = await loadFont(id);
    const head = encoder.encode(`${id}\n`);
    const message = new Uint8Array(head.length + file.length);
    message.set(head);
    message.set(file, head.length);
    input(message);
    if (!wasm.ubn_font()) throw new Error(`the font "${id}" can't be read`);
  }

  function styles(): LogoStyle[] {
    wasm.ubn_styles();
    return output()
      .split('\n')
      .filter((line) => line !== '')
      .map((line) => {
        const [id, name] = line.split('\t');
        return { id, name };
      });
  }

  /** Runs a call that draws, and gives its output as the `svg`. */
  async function run(call: 'ubn_draw' | 'ubn_take', request: DrawRequest): Promise<Drawing> {
    const { style, name, seed, slider } = request;
    input(encoder.encode(`${style}\n${name}`));
    // The statuses of the crate.
    switch (wasm[call](seed, slider)) {
      case 0:
        return { kind: 'logo', svg: output(), width: wasm.ubn_width(), height: wasm.ubn_height() };
      case 1:
        return { kind: 'empty' };
      case 2:
        return { kind: 'too-long' };
      case 3:
        return { kind: 'missing-letter', letter: output() };
      case 5:
        await addFont(output());
        return run(call, request);
      case 6:
        return { kind: 'refused', part: output() };
      case 7:
        return { kind: 'refused-number', number: output() };
      default:
        throw new Error(`the engine has no style "${style}"`);
    }
  }

  const draw = (request: DrawRequest) => run('ubn_draw', request);

  async function files(request: DrawRequest): Promise<LogoFiles> {
    const taken = await run('ubn_take', request);
    if (taken.kind !== 'logo') throw new Error(`no files of a name that can't be drawn`);
    const [thin, ...svgs] = taken.svg.split('\n');
    const [black, white, colour, ...mark] = svgs;
    return {
      logo: { black, white, colour },
      width: taken.width,
      height: taken.height,
      mark: { black: mark[0], white: mark[1], colour: mark[2] },
      thin: thin === 'thin',
    };
  }

  return { styles, draw, files };
}
