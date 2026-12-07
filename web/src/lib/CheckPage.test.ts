import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, type CheckResult } from './api';
import CheckPage from './CheckPage.svelte';
import { fixtures } from './fixtures';

const NOW = new Date('2026-12-06T12:00:00Z');

function renderPage(
  load: (name: string) => Promise<CheckResult>,
  name = 'The Blackbird',
  extra: Record<string, unknown> = {},
) {
  const navigate = vi.fn();
  const loadFn = vi.fn(load);
  render(CheckPage, {
    name,
    navigate,
    load: loadFn,
    now: () => NOW,
    url: () => 'https://example.test/check/The%20Blackbird',
    ...extra,
  });
  return { navigate, load: loadFn };
}

const showing = (result: CheckResult) => renderPage(async () => result, result.query);

const matchList = () => document.getElementById('match-list')!;

afterEach(() => {
  vi.useRealTimers();
});

describe('CheckPage while loading', () => {
  it('shows the name and that it is checking, and announces it', async () => {
    renderPage(() => new Promise(() => {}), 'AC/DC');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('AC/DC');
    // No source list: which sources run is the server's choice.
    expect(screen.getByText('Checking the music databases…')).toBeInTheDocument();
    expect(screen.getByTestId('announcement')).toHaveTextContent('Checking AC/DC…');
  });

  it('checks the name it was given', async () => {
    const { load } = renderPage(() => new Promise(() => {}), 'Black Bird');
    expect(load).toHaveBeenCalledExactlyOnceWith('Black Bird');
  });
});

describe('CheckPage with a result', () => {
  it('shows a green verdict with full confidence and no matches', async () => {
    showing(fixtures.greenFull);
    expect(await screen.findByText('Likely free')).toBeInTheDocument();
    expect(screen.getByText('No matches found.')).toBeInTheDocument();
    expect(screen.queryByTestId('partial-note')).not.toBeInTheDocument();
    expect(screen.getByText('3 days ago')).toHaveAttribute('datetime', '2026-12-03T12:00:00Z');
    expect(screen.getByText(/from the cache/)).toBeInTheDocument();
    expect(screen.getByTestId('announcement')).toHaveTextContent(
      'Likely free. No artist with this name or a close one.',
    );
  });

  it('shows an amber verdict with its matches, classes and source links', async () => {
    showing(fixtures.amberFull);
    expect(await screen.findByText('Used by small acts')).toBeInTheDocument();
    expect(
      screen.getByText('1 artist uses this name and 1 uses a similar one.'),
    ).toBeInTheDocument();
    const [first, second] = within(matchList()).getAllByRole('listitem');
    expect(first).toHaveTextContent('Velvet Lanterns');
    expect(first).toHaveTextContent('Same name');
    expect(first).toHaveTextContent('SE');
    expect(first).toHaveTextContent('2014–2019');
    expect(first).toHaveTextContent('2 releases');
    expect(within(first).getByRole('link', { name: /on MusicBrainz/ })).toHaveAttribute(
      'href',
      'https://musicbrainz.org/artist/3f1c2a8e-5b7d-4e2a-9c61-0d8e7f6a5b41',
    );
    expect(within(first).getByRole('link', { name: /on Discogs/ })).toHaveAttribute(
      'href',
      'https://www.discogs.com/artist/4821733',
    );
    expect(second).toHaveTextContent('The Velvet Lantern');
    expect(second).toHaveTextContent('Similar name');
    expect(screen.getByText(/2 minutes ago/)).toBeInTheDocument();
    expect(screen.queryByText(/from the cache/)).not.toBeInTheDocument();
  });

  it('shows a red verdict and marks the deciding match', async () => {
    showing(fixtures.redFull);
    expect(await screen.findByText('Taken by a known band')).toBeInTheDocument();
    expect(screen.getByText('Blackbird (GB, 1998–) has 12 releases.')).toBeInTheDocument();
    const deciding = screen.getByText('Decides the verdict').closest('li')!;
    expect(deciding).toHaveTextContent('GB');
    expect(deciding).toHaveTextContent('1998–');
    expect(deciding).toHaveTextContent('12 releases');
    expect(deciding).toHaveTextContent('Wikipedia page');
    expect(screen.getAllByText('Decides the verdict')).toHaveLength(1);
    expect(screen.getByText('–2001')).toBeInTheDocument();
  });

  it('shows the counts per source', async () => {
    showing(fixtures.redFull);
    const sources = await screen.findByRole('region', { name: 'Sources' });
    expect(sources).toHaveTextContent('MusicBrainz 2 with the same name, 1 with a similar name');
    expect(sources).toHaveTextContent('Discogs 1 with the same name, 0 with a similar name');
    expect(sources).toHaveTextContent('Deezer 1 with the same name, 0 with a similar name');
  });

  it('names the sources that found matches in the counts', async () => {
    showing(fixtures.redFull);
    expect(await screen.findByTestId('counts')).toHaveTextContent(
      '3 artists with the same name, 1 with a similar name, found on MusicBrainz, Discogs and Deezer.',
    );
  });

  it('leaves sources that found nothing out of the counts', async () => {
    showing(fixtures.amberFull);
    // Deezer answered with no match.
    expect(await screen.findByTestId('counts')).toHaveTextContent(
      '1 artist with the same name, 1 with a similar name, found on MusicBrainz, Discogs, Spotify and Last.fm.',
    );
  });

  it("shows each candidate's numbers with the source they come from", async () => {
    showing(fixtures.amberFull);
    await screen.findByText('Used by small acts');
    const [first, second] = within(matchList()).getAllByRole('listitem');
    const numbers = (item: HTMLElement) =>
      within(item)
        .queryAllByTestId('number')
        .map((n) => n.textContent?.trim());
    // A MusicBrainz candidate's listeners are ListenBrainz's; Last.fm's are its own.
    expect(numbers(first)).toEqual(['27 listeners on ListenBrainz', '312 listeners on Last.fm']);
    expect(numbers(second)).toEqual(['1,250 followers on Spotify', 'Spotify popularity 9 of 100']);
    // Each number stays next to the link of its source.
    const lastfm = within(first).getByRole('link', { name: /on Last\.fm/ }).parentElement!;
    expect(lastfm).toHaveTextContent('Last.fm 312 listeners on Last.fm');
    // Not red by popularity: no number is marked.
    expect(screen.queryByTestId('deciding-number')).not.toBeInTheDocument();
  });

  it('shows Deezer fans and credits ListenBrainz', async () => {
    showing(fixtures.redFull);
    await screen.findByText('Taken by a known band');
    const items = within(matchList()).getAllByRole('listitem');
    expect(items[1]).toHaveTextContent('183 listeners on ListenBrainz');
    expect(items[2]).toHaveTextContent('Deezer 1,181 fans on Deezer');
    expect(items[3]).not.toHaveTextContent(/listeners|fans|followers/);
    expect(screen.getByRole('region', { name: 'Sources' })).toHaveTextContent(
      'Listener counts from ListenBrainz',
    );
    // Red by releases: the match is marked, none of its numbers.
    expect(screen.queryByTestId('deciding-number')).not.toBeInTheDocument();
  });

  it('marks the number that decides a popularity verdict', async () => {
    showing(fixtures.redPopularity);
    expect(await screen.findByText('Taken by a known band')).toBeInTheDocument();
    expect(screen.getByText('Motörhead has 1,124,499 fans on Deezer.')).toBeInTheDocument();
    const deciding = screen.getByText('Decides the verdict').closest('li')!;
    expect(within(deciding).getByRole('link', { name: /on Deezer/ })).toBeInTheDocument();
    const number = within(deciding).getByTestId('deciding-number');
    expect(number).toHaveTextContent('1,124,499 fans on Deezer');
    expect(number).toHaveTextContent('(decides the verdict)');
    expect(screen.getAllByTestId('deciding-number')).toHaveLength(1);
  });

  it('shows unconfigured optional sources quietly, not as failures', async () => {
    // As the maintainer runs the server: Spotify and Last.fm not configured, full confidence.
    showing(fixtures.redFull);
    await screen.findByText('Taken by a known band');
    expect(screen.queryByTestId('partial-note')).not.toBeInTheDocument();
    const sources = screen.getByRole('region', { name: 'Sources' });
    expect(within(sources).queryByRole('heading', { name: 'Spotify' })).not.toBeInTheDocument();
    expect(within(sources).queryByRole('heading', { name: 'Last.fm' })).not.toBeInTheDocument();
    expect(sources).not.toHaveTextContent('Could not be checked');
    expect(screen.getByTestId('not-used')).toHaveTextContent(
      'Not used: Spotify and Last.fm (not set up on this server).',
    );
  });

  it('still shows a configured optional source that failed', async () => {
    const amber = fixtures.amberFull;
    showing({
      ...amber,
      verdict: {
        ...amber.verdict,
        confidence: 'partial',
        based_on: ['musicbrainz', 'discogs', 'lastfm', 'deezer'],
        unavailable: ['spotify'],
      },
      summary: {
        ...amber.summary,
        sources: amber.summary.sources.map((s) =>
          s.source === 'spotify'
            ? { source: 'spotify', status: 'unavailable', reason: 'timeout', message: 'timed out' }
            : s,
        ),
      },
    });
    await screen.findByText('Used by small acts');
    expect(screen.getByRole('region', { name: 'Sources' })).toHaveTextContent(
      'Spotify Could not be checked: timed out',
    );
    expect(screen.queryByTestId('not-used')).not.toBeInTheDocument();
    expect(screen.getByTestId('partial-note')).toHaveTextContent('Spotify could not be checked');
  });

  it('shows the failed and unused sources of a partial popularity verdict apart', async () => {
    showing(fixtures.redPopularity);
    await screen.findByText('Taken by a known band');
    expect(screen.getByTestId('partial-note')).toHaveTextContent(
      'Based on Spotify and Deezer only — MusicBrainz and Discogs could not be checked.',
    );
    const sources = screen.getByRole('region', { name: 'Sources' });
    expect(sources).toHaveTextContent('MusicBrainz Could not be checked: rate limited');
    expect(sources).toHaveTextContent('Discogs Could not be checked: error');
    expect(screen.getByTestId('not-used')).toHaveTextContent('Not used: Last.fm');
    expect(screen.getByTestId('counts')).toHaveTextContent('found on Spotify and Deezer.');
  });

  it('names the missing source of a partial verdict', async () => {
    showing(fixtures.greenPartial);
    expect(await screen.findByText('Likely free')).toBeInTheDocument();
    expect(screen.getByTestId('partial-note')).toHaveTextContent(
      'Lower confidence. Based on MusicBrainz only — Discogs could not be checked.',
    );
    expect(screen.getByRole('region', { name: 'Sources' })).toHaveTextContent(
      'Discogs Could not be checked: not configured',
    );
  });

  it('does not call it free when no source answered', async () => {
    const { load } = showing(fixtures.none);
    expect(await screen.findByText("Couldn't be checked")).toBeInTheDocument();
    expect(screen.queryByText('Likely free')).not.toBeInTheDocument();
    expect(document.querySelector('[data-level]')).toBeNull();
    expect(screen.getByText('MusicBrainz and Discogs could not be checked.')).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Matches' })).not.toBeInTheDocument();
    const sources = screen.getByRole('region', { name: 'Sources' });
    expect(sources).toHaveTextContent('MusicBrainz Could not be checked: rate limited');
    expect(screen.getByTestId('announcement')).toHaveTextContent("Couldn't be checked.");

    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(load).toHaveBeenCalledTimes(2);
  });

  it('shows the first 10 of a long match list and the rest on request', async () => {
    showing(fixtures.redPartialLong);
    expect(await screen.findByText('Taken by a known band')).toBeInTheDocument();
    expect(screen.getByTestId('partial-note')).toBeInTheDocument();
    expect(within(matchList()).getAllByRole('listitem')).toHaveLength(10);
    expect(within(matchList()).queryByText('zMetallica')).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: 'Show all 14 matches' }));
    expect(within(matchList()).getAllByRole('listitem')).toHaveLength(14);
    expect(within(matchList()).getByText('zMetallica')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Show all/ })).not.toBeInTheDocument();
  });

  it('always shows the trademark disclaimer with its links', async () => {
    showing(fixtures.greenFull);
    const trademarks = await screen.findByRole('region', { name: 'Trademarks' });
    expect(trademarks).toHaveTextContent(
      'This is not legal advice. A free name here can still be a registered trademark.',
    );
    expect(within(trademarks).getByRole('link', { name: /USPTO/ })).toHaveAttribute(
      'href',
      'https://tmsearch.uspto.gov/',
    );
    expect(within(trademarks).getByRole('link', { name: /EUIPO/ })).toHaveAttribute(
      'href',
      'https://euipo.europa.eu/eSearch/',
    );
  });
});

describe('CheckPage with an error', () => {
  it('shows the API message for a bad name and links home, without a retry', async () => {
    renderPage(
      () =>
        Promise.reject(
          new ApiError(400, 'nothing_to_compare', 'the name has no letters or digits', null),
        ),
      '!!!',
    );
    expect(await screen.findByText("Can't check this name")).toBeInTheDocument();
    expect(screen.getByTestId('failure')).toHaveTextContent('The name has no letters or digits.');
    expect(screen.getByRole('link', { name: 'Back to the start' })).toHaveAttribute('href', '/');
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument();
  });

  it('counts down the wait after too many checks, and retries', async () => {
    vi.useFakeTimers();
    let calls = 0;
    const { load } = renderPage(() => {
      calls += 1;
      return calls === 1
        ? Promise.reject(new ApiError(429, 'rate_limited', 'too many checks', 30))
        : Promise.resolve(fixtures.redFull);
    });
    await vi.waitFor(() => expect(screen.getByTestId('failure')).toBeInTheDocument());
    expect(screen.getByTestId('failure')).toHaveTextContent(
      'Too many new checks — try again in 30 s.',
    );
    const retry = screen.getByRole('button', { name: 'Try again' });
    expect(retry).toBeDisabled();
    expect(retry).toHaveAccessibleDescription('Too many new checks — try again in 30 s.');

    await vi.advanceTimersByTimeAsync(3000);
    expect(screen.getByTestId('failure')).toHaveTextContent('try again in 27 s.');
    expect(retry).toBeDisabled();

    await vi.advanceTimersByTimeAsync(27_000);
    expect(screen.getByTestId('failure')).toHaveTextContent('you can try again now.');
    expect(retry).toBeEnabled();
    expect(retry).not.toHaveAccessibleDescription();

    await fireEvent.click(retry);
    expect(load).toHaveBeenCalledTimes(2);
    await vi.waitFor(() => expect(screen.getByText('Taken by a known band')).toBeInTheDocument());
  });

  it('allows a retry right away after too many checks without a Retry-After', async () => {
    renderPage(() => Promise.reject(new ApiError(429, 'rate_limited', 'too many checks', null)));
    expect(await screen.findByTestId('failure')).toHaveTextContent(
      'Too many new checks — try again in a minute.',
    );
    expect(screen.getByRole('button', { name: 'Try again' })).toBeEnabled();
  });

  it('offers a retry when the server cannot be reached', async () => {
    let calls = 0;
    const { load } = renderPage(() => {
      calls += 1;
      return calls === 1
        ? Promise.reject(new TypeError('Failed to fetch'))
        : new Promise<CheckResult>(() => {});
    });
    expect(await screen.findByText('Something went wrong')).toBeInTheDocument();
    expect(screen.getByTestId('failure')).toHaveTextContent("Couldn't reach the server.");

    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(load).toHaveBeenCalledTimes(2);
    expect(screen.getByText('Checking again…')).toBeInTheDocument();
  });

  it('names the status of a server error', async () => {
    renderPage(() => Promise.reject(new ApiError(502, null, 'bad gateway', null)));
    expect(await screen.findByTestId('failure')).toHaveTextContent(
      'The server had a problem (502).',
    );
    expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument();
  });
});

describe('CheckPage around the result', () => {
  it('copies the link to the result', async () => {
    const writeText = vi.fn(async () => {});
    renderPage(async () => fixtures.redFull, 'The Blackbird', { clipboard: { writeText } });
    await fireEvent.click(await screen.findByRole('button', { name: 'Copy link' }));
    expect(writeText).toHaveBeenCalledExactlyOnceWith('https://example.test/check/The%20Blackbird');
    expect(await screen.findByText(/Link copied/)).toBeInTheDocument();
  });

  it('shows the link to copy by hand when the clipboard fails', async () => {
    const writeText = vi.fn(() => Promise.reject(new Error('denied')));
    renderPage(async () => fixtures.redFull, 'The Blackbird', { clipboard: { writeText } });
    await fireEvent.click(await screen.findByRole('button', { name: 'Copy link' }));
    expect(await screen.findByLabelText('Link to this result')).toHaveValue(
      'https://example.test/check/The%20Blackbird',
    );
  });

  it('checks another name from the form on the page', async () => {
    const { navigate } = renderPage(() => new Promise(() => {}));
    await fireEvent.input(screen.getByLabelText('Band name'), { target: { value: 'AC/DC' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Check' }));
    expect(navigate).toHaveBeenCalledExactlyOnceWith('/check/AC%2FDC');
  });
});

describe('CheckPage variants', () => {
  /** Shows `result` for the page's own check; variant checks answer with `answer`. */
  function withVariants(
    result: CheckResult,
    answer: (name: string) => Promise<CheckResult> = async () => fixtures.amberFull,
  ) {
    return renderPage(
      (name) => (name === result.query ? Promise.resolve(result) : answer(name)),
      result.query,
    );
  }

  const variantList = () => screen.getByTestId('variants');
  const item = (name: string) =>
    within(variantList())
      .getByRole('button', { name: `Check ${name}` })
      .closest('li')!;

  it('lists the variants of a taken name without checking any of them', async () => {
    const { load } = withVariants(fixtures.redFull);
    expect(await screen.findByRole('heading', { name: 'Try a variant' })).toBeInTheDocument();
    const buttons = within(variantList()).getAllByRole('button');
    expect(buttons.map((b) => b.textContent?.trim())).toEqual(fixtures.redFull.variants);
    expect(within(variantList()).getAllByText('Not checked yet')).toHaveLength(8);
    // Only the page's own name was checked.
    expect(load).toHaveBeenCalledExactlyOnceWith('The Blackbird');
  });

  it('links each variant to its full result', async () => {
    withVariants(fixtures.redFull);
    await screen.findByTestId('variants');
    expect(
      within(variantList()).getByRole('link', { name: 'Full result for The Blackbird Band' }),
    ).toHaveAttribute('href', '/check/The%20Blackbird%20Band');
  });

  it('checks a variant inline on a click, once per click', async () => {
    let finish: (result: CheckResult) => void = () => {};
    const { load } = withVariants(
      fixtures.redFull,
      () => new Promise((resolve) => (finish = resolve)),
    );
    await screen.findByTestId('variants');
    await fireEvent.click(screen.getByRole('button', { name: 'Check The Blackbird Band' }));
    expect(load).toHaveBeenCalledTimes(2);
    expect(load).toHaveBeenLastCalledWith('The Blackbird Band');
    expect(item('The Blackbird Band')).toHaveTextContent('Checking…');

    finish(fixtures.greenFull);
    await vi.waitFor(() =>
      expect(within(item('The Blackbird Band')).getByText('Likely free')).toBeInTheDocument(),
    );
    expect(item('The Blackbird Band')).toHaveTextContent('No artist with this name or a close one');
    // The page's own verdict is unchanged, and no other variant was checked.
    expect(screen.getByText('Taken by a known band')).toBeInTheDocument();
    expect(within(variantList()).getAllByText('Not checked yet')).toHaveLength(7);

    // A checked variant is not checked again; another click checks another one.
    await fireEvent.click(screen.getByRole('button', { name: 'Check The Blackbird Band' }));
    expect(load).toHaveBeenCalledTimes(2);
    await fireEvent.click(screen.getByRole('button', { name: 'Check The Blackbird Club' }));
    expect(load).toHaveBeenCalledTimes(3);
    expect(load).toHaveBeenLastCalledWith('The Blackbird Club');
  });

  it('says when a variant check was rate limited, and retries on the next click', async () => {
    let calls = 0;
    const { load } = withVariants(fixtures.amberFull, () => {
      calls += 1;
      return calls === 1
        ? Promise.reject(new ApiError(429, 'rate_limited', 'too many checks', 42))
        : Promise.resolve(fixtures.redFull);
    });
    await screen.findByTestId('variants');
    const button = screen.getByRole('button', { name: 'Check Velvet Lantern' });
    await fireEvent.click(button);
    await vi.waitFor(() =>
      expect(item('Velvet Lantern')).toHaveTextContent('Too many new checks. Try again in 42 s.'),
    );
    // The page itself still shows its result.
    expect(screen.getByText('Used by small acts')).toBeInTheDocument();

    await fireEvent.click(button);
    expect(load).toHaveBeenCalledTimes(3);
    await vi.waitFor(() =>
      expect(within(item('Velvet Lantern')).getByText('Taken by a known band')).toBeInTheDocument(),
    );
  });

  it('says when a variant could not be reached or checked', async () => {
    withVariants(fixtures.amberFull, async (name) => {
      if (name === 'Velvet Lantern') throw new TypeError('Failed to fetch');
      return fixtures.none;
    });
    await screen.findByTestId('variants');
    await fireEvent.click(screen.getByRole('button', { name: 'Check Velvet Lantern' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Check Velvet Lanterns Club' }));
    await vi.waitFor(() =>
      expect(item('Velvet Lantern')).toHaveTextContent("Couldn't reach the server."),
    );
    await vi.waitFor(() =>
      expect(item('Velvet Lanterns Club')).toHaveTextContent("Couldn't be checked."),
    );
    // "Couldn't be checked" is not a verdict: it is never shown as free, and can be retried.
    expect(within(item('Velvet Lanterns Club')).queryByText('Likely free')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Check Velvet Lanterns Club' })).toBeEnabled();
  });

  it('shows no variants for a green result', async () => {
    showing(fixtures.greenFull);
    await screen.findByText('Likely free');
    expect(screen.queryByRole('heading', { name: 'Try a variant' })).not.toBeInTheDocument();
  });

  it('shows no variants when no source answered', async () => {
    showing({ ...fixtures.none, variants: ['The Blackbird'] });
    await screen.findByTestId('unchecked');
    expect(screen.queryByTestId('variants')).not.toBeInTheDocument();
  });
});
