import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

const page = vi.hoisted(() => ({ url: new URL('http://localhost/logo') }));
const goto = vi.hoisted(() => vi.fn());
vi.mock('$app/state', () => ({ page }));
vi.mock('$app/navigation', () => ({ goto }));
vi.mock('#lib/logo/engine.ts', async () => {
  const { fakeEngine } = await import('#lib/logo/fake.ts');
  return { startEngine: () => fakeEngine().create() };
});

import Page from './+page.svelte';

describe('/logo', () => {
  afterEach(() => goto.mockClear());

  it('fills the page from the URL and writes what changes back', async () => {
    page.url = new URL('http://localhost/logo?name=Morra+Two&style=groove&seed=7&slider=30');
    render(Page);
    expect(
      await screen.findByRole('img', { name: 'Morra Two, Groove, on black' }),
    ).toBeInTheDocument();
    expect(screen.getByLabelText('From readable to extreme')).toHaveValue('30');

    await fireEvent.click(screen.getByRole('button', { name: 'Six more' }));
    expect(goto).toHaveBeenCalledWith('/logo?name=Morra%20Two&style=groove&seed=12&slider=30', {
      replace: false,
      reset: false,
    });
  });

  it('takes the defaults for values that do not fit', async () => {
    page.url = new URL('http://localhost/logo?name=Morra&seed=-1&slider=101');
    render(Page);
    expect(await screen.findByText('Groove, logo 1 of 6')).toBeInTheDocument();
    expect(screen.getByLabelText('From readable to extreme')).toHaveValue('50');
  });
});
