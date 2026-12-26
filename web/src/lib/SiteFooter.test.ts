import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import SiteFooter from './SiteFooter.svelte';

describe('SiteFooter', () => {
  it('carries the disclaimer and the server version', async () => {
    render(SiteFooter, { loadHealth: async () => ({ status: 'ok', version: '1.2.3' }) });
    expect(screen.getByRole('contentinfo')).toHaveTextContent(
      'This is not legal advice. A free name here can still be a registered trademark.',
    );
    expect(await screen.findByText('Server version 1.2.3')).toBeInTheDocument();
  });

  it('links to the licences of the fonts', () => {
    render(SiteFooter, { loadHealth: async () => ({ status: 'ok', version: '1.2.3' }) });
    expect(screen.getByRole('link', { name: 'Fonts and licences' })).toHaveAttribute(
      'href',
      '/licences',
    );
  });
});
