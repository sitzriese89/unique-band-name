import { render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// SvelteKit decodes route params before handing them over: `/check/AC%2FDC` gives `AC/DC`.
const params = vi.hoisted(() => ({ slug: '' }));
vi.mock('$app/state', () => ({ page: { params } }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

import Page from './+page.svelte';

describe('/check/[slug]', () => {
  const fetchFn = vi.fn(() => new Promise<Response>(() => {}));

  beforeEach(() => {
    vi.stubGlobal('fetch', fetchFn);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    fetchFn.mockClear();
  });

  it.each([
    ['AC/DC', '/api/check?name=AC%2FDC'],
    ['Black Bird', '/api/check?name=Black%20Bird'],
    ['100% Fun & Games?', '/api/check?name=100%25%20Fun%20%26%20Games%3F'],
  ])('checks the decoded slug %j as one name', (slug, request) => {
    params.slug = slug;
    render(Page);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent(slug);
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(request);
  });
});
