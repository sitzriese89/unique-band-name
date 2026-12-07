import { render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const page = vi.hoisted(() => ({ url: new URL('http://localhost/compare') }));
vi.mock('$app/state', () => ({ page }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

import Page from './+page.svelte';

describe('/compare', () => {
  const fetchFn = vi.fn(() => new Promise<Response>(() => {}));

  beforeEach(() => {
    vi.stubGlobal('fetch', fetchFn);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    fetchFn.mockClear();
  });

  it('compares the names of the URL in one request', () => {
    page.url = new URL('http://localhost/compare?names=AC%2FDC,%20Black%20Bird%20,,Weezer');
    render(Page);
    expect(screen.getAllByRole('article')).toHaveLength(3);
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(
      '/api/compare?names=AC%2FDC,Black%20Bird,Weezer',
      expect.anything(),
    );
  });

  it('asks for names when the URL has none', () => {
    page.url = new URL('http://localhost/compare');
    render(Page);
    expect(fetchFn).not.toHaveBeenCalled();
    expect(screen.getByLabelText('Band name 1')).toHaveValue('');
  });
});
