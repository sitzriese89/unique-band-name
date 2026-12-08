import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

afterEach(() => {
  vi.unstubAllGlobals();
});

import Layout from './+layout.svelte';
import Home from './+page.svelte';

describe('/', () => {
  it('links to compare and the generator', () => {
    render(Home);
    expect(screen.getByRole('link', { name: 'Compare names' })).toHaveAttribute('href', '/compare');
    expect(screen.getByRole('link', { name: 'Generate a name' })).toHaveAttribute(
      'href',
      '/generate',
    );
  });
});

describe('the header', () => {
  it('links to compare and the generator', () => {
    // The footer asks for the server version.
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise<Response>(() => {})),
    );
    render(Layout, { children: createRawSnippet(() => ({ render: () => '<p>Page</p>' })) });
    const nav = screen.getByRole('navigation', { name: 'Main' });
    expect(nav.querySelector('a[href="/compare"]')).toHaveTextContent('Compare');
    expect(nav.querySelector('a[href="/generate"]')).toHaveTextContent('Generate a name');
  });
});
