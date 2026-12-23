import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const page = vi.hoisted(() => ({ url: new URL('http://localhost/generate') }));
const goto = vi.hoisted(() => vi.fn());
const snapshot = vi.hoisted(() => vi.fn());
vi.mock('$app/state', () => ({ page }));
vi.mock('$app/navigation', () => ({ goto, snapshot }));

import Page from './+page.svelte';

describe('/generate', () => {
  const ideas = [
    { id: 'invented-word', label: 'Invented word', example: 'Moitu' },
    { id: 'state-falling-apart', label: 'State falling apart', example: 'Collapse of Mercy' },
  ];
  const levels = [
    { id: 'short', label: 'Short', example: 'Pale Rust', words: '2' },
    { id: 'phrase', label: 'Phrase', example: 'Collapse of Mercy', words: '3 to 5' },
  ];
  const names = [{ name: 'Pale Rust', words: [] }];
  const answers: Record<string, unknown> = {
    '/api/ideas': { ideas },
    '/api/levels': { levels },
    '/api/names': { checked: false, names },
  };
  // The lists answer; the generate stream never does.
  const fetchFn = vi.fn((url: string) => {
    const answer = answers[url.split('?')[0]];
    return answer ? Promise.resolve(Response.json(answer)) : new Promise<Response>(() => {});
  });
  const generateCalls = () => fetchFn.mock.calls.filter(([url]) => url.startsWith('/api/generate'));

  beforeEach(() => {
    vi.stubGlobal('fetch', fetchFn);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    fetchFn.mockClear();
    goto.mockClear();
    snapshot.mockClear();
  });

  it('fills the controls from the URL and waits for the button', async () => {
    page.url = new URL('http://localhost/generate?idea=state-falling-apart&word=fox');
    render(Page);
    expect(screen.queryByLabelText('Mood')).not.toBeInTheDocument();
    expect(screen.getByLabelText(/Include a word/)).toHaveValue('fox');
    await waitFor(() => expect(screen.getByLabelText('Idea')).toHaveValue('state-falling-apart'));
    expect(generateCalls()).toHaveLength(0);

    await fireEvent.click(screen.getByRole('button', { name: 'Generate a name' }));
    expect(generateCalls()).toEqual([
      ['/api/generate?idea=state-falling-apart&word=fox', expect.anything()],
    ]);
    expect(goto).toHaveBeenCalledWith('/generate?idea=state-falling-apart&word=fox', {
      replace: true,
      reset: false,
    });
  });

  it('fills the level from the URL without generating, then sends and writes it', async () => {
    page.url = new URL('http://localhost/generate?level=phrase&word=fox');
    render(Page);
    await waitFor(() => expect(screen.getByRole('radio', { name: 'Phrase' })).toBeChecked());
    expect(generateCalls()).toHaveLength(0);

    await fireEvent.click(screen.getByRole('button', { name: 'Generate a name' }));
    expect(generateCalls()).toEqual([['/api/generate?word=fox&level=phrase', expect.anything()]]);
    expect(goto).toHaveBeenCalledWith('/generate?word=fox&level=phrase', {
      replace: true,
      reset: false,
    });
  });

  it('still opens a link without a level, with Any chosen', async () => {
    page.url = new URL('http://localhost/generate?idea=state-falling-apart');
    render(Page);
    await waitFor(() => expect(screen.getByRole('radio', { name: 'Short' })).toBeEnabled());
    expect(screen.getByRole('radio', { name: 'Any' })).toBeChecked();
  });

  it('treats an unknown idea in the URL as Any', async () => {
    page.url = new URL('http://localhost/generate?idea=nope&word=fox');
    render(Page);
    await waitFor(() => expect(screen.getByLabelText('Idea')).toBeEnabled());
    expect(screen.getByLabelText('Idea')).toHaveValue('');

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

  it('hands its list and controls to the snapshot, which brings them back', async () => {
    page.url = new URL('http://localhost/generate?word=rust');
    const first = render(Page);
    await fireEvent.click(screen.getByRole('button', { name: 'Show many names' }));
    expect(await screen.findByRole('heading', { name: 'Pale Rust' })).toBeInTheDocument();
    expect(snapshot).toHaveBeenCalledOnce();
    const taken = snapshot.mock.calls[0][0].capture();
    first.unmount();
    snapshot.mockClear();
    fetchFn.mockClear();

    render(Page);
    snapshot.mock.calls[0][0].restore(taken);
    expect(await screen.findByRole('heading', { name: 'Pale Rust' })).toBeInTheDocument();
    expect(fetchFn.mock.calls.filter(([url]) => url.startsWith('/api/names'))).toHaveLength(0);
  });
});
