import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const page = vi.hoisted(() => ({ url: new URL('http://localhost/generate') }));
const goto = vi.hoisted(() => vi.fn());
vi.mock('$app/state', () => ({ page }));
vi.mock('$app/navigation', () => ({ goto }));

import Page from './+page.svelte';

describe('/generate', () => {
  const fetchFn = vi.fn(() => new Promise<Response>(() => {}));

  beforeEach(() => {
    vi.stubGlobal('fetch', fetchFn);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    fetchFn.mockClear();
    goto.mockClear();
  });

  it('fills the controls from the URL and waits for the button', async () => {
    page.url = new URL('http://localhost/generate?mood=dark&word=fox');
    render(Page);
    expect(screen.getByLabelText('Mood')).toHaveValue('dark');
    expect(screen.getByLabelText(/Include a word/)).toHaveValue('fox');
    expect(fetchFn).not.toHaveBeenCalled();

    await fireEvent.click(screen.getByRole('button', { name: 'Generate a name' }));
    expect(fetchFn).toHaveBeenCalledExactlyOnceWith(
      '/api/generate?mood=dark&word=fox',
      expect.anything(),
    );
    expect(goto).toHaveBeenCalledWith('/generate?mood=dark&word=fox', {
      replace: true,
      reset: false,
    });
  });

  it('starts with Any and no word when the URL has none', () => {
    page.url = new URL('http://localhost/generate');
    render(Page);
    expect(screen.getByLabelText('Mood')).toHaveValue('any');
    expect(screen.getByLabelText(/Include a word/)).toHaveValue('');
  });
});
