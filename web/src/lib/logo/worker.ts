// The worker of the logo engine: loads the WebAssembly at its first call and answers one call at
// a time.
import type { EngineCall, EngineReply } from './engine';
import wasmUrl from './engine.wasm?url';
import { instantiate } from './wasm';

async function load() {
  const response = await fetch(wasmUrl);
  if (!response.ok) throw new Error(`the engine didn't load (${response.status})`);
  return instantiate(await response.arrayBuffer());
}

let engine: ReturnType<typeof load> | undefined;

const reply = (message: EngineReply) => self.postMessage(message);

self.onmessage = async ({ data: { id, request } }: MessageEvent<EngineCall>) => {
  try {
    const { styles, draw } = await (engine ??= load());
    reply({ id, value: request ? draw(request) : styles() });
  } catch (error) {
    reply({ id, failed: String(error) });
  }
};
