// A response body for stream tests (`sse`, `compare`, `generate`).

/** A body that sends `chunks` one after another, then ends (or stays open). */
export function body(chunks: string[], { end = true } = {}): ReadableStream<Uint8Array> {
  const encoder = new TextEncoder();
  return new ReadableStream({
    start(controller) {
      for (const chunk of chunks) controller.enqueue(encoder.encode(chunk));
      if (end) controller.close();
    },
  });
}
