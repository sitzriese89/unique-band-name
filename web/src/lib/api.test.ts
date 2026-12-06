import { describe, expect, it, vi } from 'vitest';
import { getHealth } from './api';

describe('getHealth', () => {
  it('fetches /api/health and returns its body', async () => {
    const fetchFn = vi.fn(async () => Response.json({ status: 'ok', version: '1.2.3' }));
    await expect(getHealth(fetchFn)).resolves.toEqual({ status: 'ok', version: '1.2.3' });
    expect(fetchFn).toHaveBeenCalledWith('/api/health');
  });

  it('throws on an error status', async () => {
    const fetchFn = vi.fn(async () => new Response('', { status: 502 }));
    await expect(getHealth(fetchFn)).rejects.toThrow('502');
  });
});
