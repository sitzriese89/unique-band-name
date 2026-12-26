// The worker of the logo engine: loads the WebAssembly at its first call and answers one call at
// a time. The fonts of some styles are files of their own, each loaded when a logo needs it.
import type { EngineCall, EngineReply } from './engine';
import wasmUrl from './engine.wasm?url';
import { instantiate } from './wasm';

const fontUrls = import.meta.glob<string>('../../../../crates/logo/fonts/*/*.ttf', {
  query: '?url&no-inline',
  import: 'default',
  eager: true,
});

async function fetched(what: string, url: string | undefined) {
  const response = url ? await fetch(url) : undefined;
  if (!response?.ok) throw new Error(`${what} didn't load (${response?.status})`);
  return new Uint8Array(await response.arrayBuffer());
}

function loadFont(id: string) {
  const path = Object.keys(fontUrls).find((file) => file.includes(`/fonts/${id}/`));
  return fetched(`the font ${id}`, path && fontUrls[path]);
}

const load = async () => instantiate(await fetched('the engine', wasmUrl), loadFont);

let engine: ReturnType<typeof load> | undefined;

const reply = (message: EngineReply) => self.postMessage(message);

self.onmessage = async ({ data }: MessageEvent<EngineCall>) => {
  const { id } = data;
  try {
    const { styles, ...calls } = await (engine ??= load());
    reply({ id, value: data.call === 'styles' ? styles() : await calls[data.call](data.request) });
  } catch (error) {
    reply({ id, failed: String(error) });
  }
};
