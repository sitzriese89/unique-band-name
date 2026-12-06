/** Body of `GET /api/health`. */
export interface Health {
  status: 'ok';
  version: string;
}

/** Asks the server whether it is up, and for its version. */
export async function getHealth(fetchFn: typeof fetch = fetch): Promise<Health> {
  const response = await fetchFn('/api/health');
  if (!response.ok) {
    throw new Error(`GET /api/health failed with status ${response.status}`);
  }
  return (await response.json()) as Health;
}
