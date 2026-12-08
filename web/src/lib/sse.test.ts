import { describe, expect, it } from 'vitest';
import { body } from './fixtures/stream';
import { serverSentEvents } from './sse';

async function collect(stream: ReadableStream<Uint8Array>) {
  const events = [];
  for await (const event of serverSentEvents(stream)) events.push(event);
  return events;
}

describe('serverSentEvents', () => {
  it('reads named events, skipping comments, ids and unnamed fields', async () => {
    const events = await collect(
      body([': keep-alive\n\nevent: result\nid: 7\ndata: {"a":1}\n\n', 'data: plain\n\n']),
    );
    expect(events).toEqual([
      { event: 'result', data: '{"a":1}' },
      { event: 'message', data: 'plain' },
    ]);
  });

  it('joins events split across chunks, in any line ending', async () => {
    const events = await collect(
      body(['event: res', 'ult\r', '\ndata: one\r\ndata:two\r\r', 'event: done\rdata: x\n', '\n']),
    );
    expect(events).toEqual([
      { event: 'result', data: 'one\ntwo' },
      { event: 'done', data: 'x' },
    ]);
  });

  it('decodes characters split across chunks', async () => {
    const bytes = new TextEncoder().encode('data: Motörhead\n\n');
    const split = bytes.indexOf(0xc3) + 1;
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        controller.enqueue(bytes.slice(0, split));
        controller.enqueue(bytes.slice(split));
        controller.close();
      },
    });
    expect(await collect(stream)).toEqual([{ event: 'message', data: 'Motörhead' }]);
  });
});
