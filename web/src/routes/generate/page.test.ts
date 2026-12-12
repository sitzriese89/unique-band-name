import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const page = vi.hoisted(() => ({ url: new URL('http://localhost/generate') }));
const goto = vi.hoisted(() => vi.fn());
vi.mock('$app/state', () => ({ page }));
vi.mock('$app/navigation', () => ({ goto }));

import Page from './+page.svelte';

describe('/generate', () => {
  const patterns = [
    { id: 'adjective-noun', label: 'Adjective Noun', example: 'Scarlet Town' },
    { id: 'nouns-of-mass', label: 'Nouns of Mass', example: 'Oars of Eventide' },
  ];
  // The patterns answer; the generate stream never does.
  const fetchFn = vi.fn((url: string) =>
    url === '/api/patterns'
      ? Promise.resolve(Response.json({ patterns }))
      : new Promise<Response>(() => {}),
  );
  const generateCalls = () => fetchFn.mock.calls.filter(([url]) => url.startsWith('/api/generate'));

  beforeEach(() => {
    vi.stubGlobal('fetch', fetchFn);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    fetchFn.mockClear();
    goto.mockClear();
  });

  it('fills the controls from the URL and waits for the button', async () => {
    page.url = new URL('http://localhost/generate?pattern=nouns-of-mass&word=fox');
    render(Page);
    expect(screen.queryByLabelText('Mood')).not.toBeInTheDocument();
    expect(screen.getByLabelText(/Include a word/)).toHaveValue('fox');
    await waitFor(() => expect(screen.getByLabelText('Pattern')).toHaveValue('nouns-of-mass'));
    expect(generateCalls()).toHaveLength(0);

    await fireEvent.click(screen.getByRole('button', { name: 'Generate a name' }));
    expect(generateCalls()).toEqual([
      ['/api/generate?pattern=nouns-of-mass&word=fox', expect.anything()],
    ]);
    expect(goto).toHaveBeenCalledWith('/generate?pattern=nouns-of-mass&word=fox', {
      replace: true,
      reset: false,
    });
  });

  it('treats an unknown pattern in the URL as Any', async () => {
    page.url = new URL('http://localhost/generate?pattern=nope&word=fox');
    render(Page);
    await waitFor(() => expect(screen.getByLabelText('Pattern')).toBeEnabled());
    expect(screen.getByLabelText('Pattern')).toHaveValue('');

    await fireEvent.click(screen.getByRole('button', { name: 'Generate a name' }));
    expect(generateCalls()).toEqual([['/api/generate?word=fox', expect.anything()]]);
    expect(goto).toHaveBeenCalledWith('/generate?word=fox', { replace: true, reset: false });
  });

  it('ignores a mood in the URL, and the URL it writes has none', async () => {
    page.url = new URL('http://localhost/generate?mood=dark&word=fox');
    render(Page);
    expect(screen.queryByLabelText('Mood')).not.toBeInTheDocument();
    expect(screen.getByLabelText(/Include a word/)).toHaveValue('fox');

    await fireEvent.click(screen.getByRole('button', { name: 'Generate a name' }));
    expect(generateCalls()).toEqual([['/api/generate?word=fox', expect.anything()]]);
    expect(goto).toHaveBeenCalledWith('/generate?word=fox', { replace: true, reset: false });
  });

  it('starts with no word when the URL has none', () => {
    page.url = new URL('http://localhost/generate');
    render(Page);
    expect(screen.getByLabelText(/Include a word/)).toHaveValue('');
  });
});
