import { render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

const snapshot = vi.hoisted(() => vi.fn());
vi.mock('$app/navigation', () => ({ goto: vi.fn(), snapshot }));

import { shortlist } from '#lib/shortlist.svelte.ts';
import Page from './+page.svelte';

describe('/shortlist', () => {
  it('shows the saved names and hands its state to the snapshot', () => {
    shortlist.save('Pale Rust');
    render(Page);
    expect(screen.getByRole('heading', { name: 'Pale Rust' })).toBeInTheDocument();
    expect(snapshot).toHaveBeenCalledOnce();
    expect(snapshot.mock.calls[0][0].capture()).toMatchObject({ picked: ['Pale Rust'] });
  });
});
