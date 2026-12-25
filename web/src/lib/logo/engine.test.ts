import { describe, expect, it, vi } from 'vitest';
import { startEngine, type EngineCall, type EngineReply } from './engine';

function fakeWorker() {
  const worker = {
    onmessage: null as ((event: { data: EngineReply }) => void) | null,
    onerror: null as (() => void) | null,
    postMessage: vi.fn<(call: EngineCall) => void>(),
    terminate: vi.fn(),
  };
  return { worker, create: () => worker as unknown as Worker };
}

describe('startEngine', () => {
  it('gives each call its own answer', async () => {
    const { worker, create } = fakeWorker();
    const engine = startEngine(create);
    const styles = engine.styles();
    const drawing = engine.draw({ name: 'Morra', style: 'groove', seed: 1, slider: 0.5 });
    const [first, second] = worker.postMessage.mock.calls.map(([call]) => call.id);

    worker.onmessage!({ data: { id: second, value: { kind: 'empty' } } });
    worker.onmessage!({ data: { id: first, value: [] } });

    await expect(drawing).resolves.toEqual({ kind: 'empty' });
    await expect(styles).resolves.toEqual([]);
  });

  it('rejects what the worker says it could not do', async () => {
    const { worker, create } = fakeWorker();
    const styles = startEngine(create).styles();
    worker.onmessage!({ data: { id: 1, failed: 'no WebAssembly' } });
    await expect(styles).rejects.toThrow('no WebAssembly');
  });

  it('rejects every call once the worker breaks or is closed', async () => {
    for (const end of ['break', 'close']) {
      const { worker, create } = fakeWorker();
      const engine = startEngine(create);
      const waiting = engine.styles();
      if (end === 'break') worker.onerror!();
      else engine.close();

      await expect(waiting).rejects.toThrow();
      await expect(engine.styles()).rejects.toThrow();
      expect(worker.terminate).toHaveBeenCalled();
    }
  });

  it('rejects when a browser has no worker', async () => {
    const engine = startEngine(() => {
      throw new Error('no Worker');
    });
    await expect(engine.styles()).rejects.toThrow();
  });
});
