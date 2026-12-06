import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import ServerVersion from './ServerVersion.svelte';

describe('ServerVersion', () => {
  it('shows the version from /api/health', async () => {
    render(ServerVersion, { load: async () => ({ status: 'ok', version: '1.2.3' }) });
    expect(await screen.findByText('Server version 1.2.3')).toBeInTheDocument();
  });

  it('says so when the server is not reachable', async () => {
    render(ServerVersion, { load: () => Promise.reject(new Error('offline')) });
    expect(await screen.findByRole('alert')).toHaveTextContent('The server is not reachable.');
  });
});
