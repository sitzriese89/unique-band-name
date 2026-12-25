// The calls into `crates/logo-wasm`, whose comment describes them. Run by the worker, and by a
// test that loads the built file.
import type { DrawRequest, Drawing, LogoStyle } from './engine';

interface Exports {
  memory: WebAssembly.Memory;
  ubn_input: (length: number) => number;
  ubn_styles: () => void;
  ubn_draw: (seed: number, slider: number) => number;
  ubn_output: () => number;
  ubn_output_len: () => number;
  ubn_width: () => number;
  ubn_height: () => number;
}

export async function instantiate(bytes: BufferSource) {
  const { instance } = await WebAssembly.instantiate(bytes);
  const wasm = instance.exports as unknown as Exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  // A call may grow the memory, so every view of it is taken after the call.
  function output(): string {
    const start = wasm.ubn_output() >>> 0;
    return decoder.decode(new Uint8Array(wasm.memory.buffer, start, wasm.ubn_output_len() >>> 0));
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

  function draw({ style, name, seed, slider }: DrawRequest): Drawing {
    const input = encoder.encode(`${style}\n${name}`);
    const start = wasm.ubn_input(input.length) >>> 0;
    new Uint8Array(wasm.memory.buffer, start, input.length).set(input);
    // The statuses of the crate.
    switch (wasm.ubn_draw(seed, slider)) {
      case 0:
        return { kind: 'logo', svg: output(), width: wasm.ubn_width(), height: wasm.ubn_height() };
      case 1:
        return { kind: 'empty' };
      case 2:
        return { kind: 'too-long' };
      case 3:
        return { kind: 'missing-letter', letter: output() };
      default:
        throw new Error(`the engine has no style "${style}"`);
    }
  }

  return { styles, draw };
}
