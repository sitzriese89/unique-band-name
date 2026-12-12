import { render, screen, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { Availability, CheckResult } from './api';
import AvailabilityPanel from './AvailabilityPanel.svelte';
import AvailabilityRow from './AvailabilityRow.svelte';
import CheckPage from './CheckPage.svelte';
import { availability, fixtures } from './fixtures';

const item = (label: string) => screen.getByRole('link', { name: label }).closest('li')!;
const platform = (name: string) => screen.getByRole('heading', { name }).closest('li')!;

describe('AvailabilityPanel', () => {
  it('says free, taken, look it up and could not be checked in words, each with its link', () => {
    render(AvailabilityPanel, { availability });
    expect(screen.getByRole('heading', { level: 2, name: 'Online' })).toBeInTheDocument();

    const taken = item('velvetlantern.com');
    expect(taken).toHaveTextContent('Domain');
    expect(taken).toHaveTextContent('Taken');
    expect(within(taken).getByRole('link', { name: 'velvetlantern.com' })).toHaveAttribute(
      'href',
      'https://velvetlantern.com',
    );

    expect(item('velvetlantern.band')).toHaveTextContent('Free');
    expect(item('velvetlantern.bandcamp.com')).toHaveTextContent('Free');
    expect(screen.getByRole('link', { name: 'velvetlantern.bandcamp.com' })).toHaveAttribute(
      'href',
      'https://velvetlantern.bandcamp.com',
    );

    const instagram = platform('Instagram');
    expect(instagram).toHaveTextContent('Look it up');
    expect(instagram).not.toHaveTextContent('Could not be checked');
    expect(within(instagram).getByRole('link', { name: '@velvetlantern' })).toHaveAttribute(
      'href',
      'https://www.instagram.com/velvetlantern/',
    );
    expect(platform('TikTok')).toHaveTextContent('Look it up');

    expect(platform('YouTube')).toHaveTextContent('Could not be checked: error');
    expect(item('velvetlantern.music')).toHaveTextContent('Could not be checked: rate limited');
  });

  it('explains what free means, and why some are not checked', () => {
    render(AvailabilityPanel, { availability });
    expect(screen.getByText(/Free means not registered or not in use/)).toBeInTheDocument();
    expect(screen.getByText(/not checked automatically/)).toBeInTheDocument();
  });

  it('leaves out the note on lookups when every entry was checked', () => {
    const checked: Availability[] = availability.filter((a) => a.reason !== 'not_checked');
    render(AvailabilityPanel, { availability: checked });
    expect(screen.queryByText(/not checked automatically/)).not.toBeInTheDocument();
  });

  it('shows a quiet line for a name without a handle', () => {
    render(AvailabilityPanel, { availability: [] });
    expect(screen.getByText('No online handle to check for this name.')).toBeInTheDocument();
    expect(screen.queryByRole('list')).not.toBeInTheDocument();
  });

  it('shows nothing when the result has no availability field', () => {
    const { container } = render(AvailabilityPanel, { availability: undefined });
    expect(container.querySelector('section, ul')).toBeNull();
  });
});

describe('AvailabilityRow', () => {
  it('shows a chip per entry with its status and link', () => {
    render(AvailabilityRow, { availability });
    const row = screen.getByTestId('availability-row');
    expect(within(row).getAllByRole('listitem')).toHaveLength(availability.length);
    expect(row).toHaveTextContent('velvetlantern.com Taken');
    expect(row).toHaveTextContent('velvetlantern.band Free');
    expect(row).toHaveTextContent('Instagram Look it up');
    expect(row).toHaveTextContent('YouTube Could not be checked');
    expect(within(row).getByRole('link', { name: 'velvetlantern.band' })).toHaveAttribute(
      'href',
      'https://velvetlantern.band',
    );
  });

  it('shows nothing for an empty or absent availability', () => {
    expect(render(AvailabilityRow, { availability: [] }).container.querySelector('ul')).toBeNull();
    expect(
      render(AvailabilityRow, { availability: undefined }).container.querySelector('ul'),
    ).toBeNull();
  });
});

describe('the result page', () => {
  const show = (result: CheckResult) =>
    render(CheckPage, {
      name: result.query,
      navigate: () => {},
      load: async () => result,
      now: () => new Date('2026-12-06T12:00:00Z'),
      url: () => 'https://example.test/check/x',
    });

  it('puts the panel on a result with availability, apart from the verdict', async () => {
    show({ ...fixtures.greenFull, availability });
    const panel = await screen.findByTestId('availability');
    expect(panel).toHaveTextContent('velvetlantern.com');
    expect(screen.getByText('Likely free')).toBeInTheDocument();
  });

  it('shows no panel on a result without the field', async () => {
    show(fixtures.greenFull);
    await screen.findByText('Likely free');
    expect(screen.queryByTestId('availability')).not.toBeInTheDocument();
  });
});
