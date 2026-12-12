import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, type CheckResult } from './api';
import type { CompareEvent, CompareHandlers } from './compare';
import ComparePage from './ComparePage.svelte';
import { availability, fixtures } from './fixtures';

/** A stand-in for the event stream: the test sends the events. */
function fakeStream() {
  const stream = {
    names: [] as string[],
    handlers: null as CompareHandlers | null,
    closed: false,
    opens: 0,
    open: vi.fn((names: string[], handlers: CompareHandlers) => {
      stream.names = names;
      stream.handlers = handlers;
      stream.closed = false;
      stream.opens += 1;
      return () => {
        stream.closed = true;
      };
    }),
    async result(event: CompareEvent) {
      stream.handlers!.onresult(event);
      await tick();
    },
    async done(count: number) {
      stream.handlers!.ondone(count);
      await tick();
    },
    async fail(error: unknown) {
      stream.handlers!.onerror(error);
      await tick();
    },
  };
  return stream;
}

function renderPage(
  names: string[],
  load: (name: string) => Promise<CheckResult> = () => new Promise(() => {}),
) {
  const stream = fakeStream();
  const navigate = vi.fn();
  const loadFn = vi.fn(load);
  const { unmount } = render(ComparePage, {
    names,
    navigate,
    open: stream.open,
    load: loadFn,
    url: () => 'https://example.test/compare?names=a,b',
  });
  return { stream, navigate, load: loadFn, unmount };
}

const cards = () => within(screen.getByTestId('cards')).getAllByRole('article');
const card = (name: string) => screen.getByRole('article', { name });

const checked = (index: number, result: CheckResult): CompareEvent => ({
  index,
  query: result.query,
  key: result.key,
  result,
});

afterEach(() => {
  vi.useRealTimers();
});

describe('ComparePage', () => {
  it('opens one stream for the names and shows a checking card for each', () => {
    const { stream } = renderPage(['Velvet Lanterns', 'Weezer', 'Quiet Fox']);
    expect(stream.open).toHaveBeenCalledOnce();
    expect(stream.names).toEqual(['Velvet Lanterns', 'Weezer', 'Quiet Fox']);
    expect(cards()).toHaveLength(3);
    for (const c of cards()) {
      expect(c).toHaveTextContent('Checking…');
      expect(c).toHaveAttribute('aria-busy', 'true');
    }
    expect(screen.getByTestId('announcement')).toHaveTextContent('Checked 0 of 3 names…');
  });

  it('fills each card on its own, in the order the events come', async () => {
    const { amberFull, redFull, greenFull } = fixtures;
    const { stream } = renderPage([amberFull.query, redFull.query, greenFull.query]);

    await stream.result(checked(2, greenFull));
    expect(card(greenFull.query)).toHaveTextContent('Likely free');
    expect(card(amberFull.query)).toHaveTextContent('Checking…');
    expect(card(redFull.query)).toHaveTextContent('Checking…');
    expect(screen.getByTestId('announcement')).toHaveTextContent('Checked 1 of 3 names…');

    await stream.result(checked(0, amberFull));
    const amber = card(amberFull.query);
    expect(amber).toHaveTextContent('Used by small acts');
    expect(amber).toHaveTextContent(`${amberFull.verdict.reason}.`);
    expect(within(amber).getByTestId('counts')).toHaveTextContent(
      '1 with the same name, 1 with a similar name',
    );
    expect(within(amber).getByTestId('top-match')).toHaveTextContent(
      'Top match: Velvet Lanterns (SE, 2014–2019, 2 releases)',
    );
    expect(card(redFull.query)).toHaveTextContent('Checking…');

    await stream.result(checked(1, redFull));
    await stream.done(3);
    expect(card(redFull.query)).toHaveTextContent('Taken by a known band');
    // Cards stay in the order of the names, not of the events.
    expect(cards().map((c) => within(c).getByRole('heading').textContent?.trim())).toEqual([
      amberFull.query,
      redFull.query,
      greenFull.query,
    ]);
    expect(screen.getByTestId('announcement')).toHaveTextContent('All 3 names checked.');
    expect(screen.getByRole('button', { name: 'Copy link' })).toBeInTheDocument();
  });

  it('shows the match that decides a red verdict as the top match', async () => {
    const { redFull } = fixtures;
    const { stream } = renderPage([redFull.query]);
    await stream.result(checked(0, redFull));
    const decider = redFull.summary.matches[redFull.verdict.deciding_match!];
    expect(within(card(redFull.query)).getByTestId('top-match')).toHaveTextContent(
      `Top match: ${decider.name}`,
    );
    // Red by releases: no number is shown as the deciding one.
    expect(within(card(redFull.query)).queryByTestId('top-number')).not.toBeInTheDocument();
  });

  it('shows the number that made the top match red by popularity', async () => {
    const { redPopularity } = fixtures;
    const { stream } = renderPage([redPopularity.query]);
    await stream.result(checked(0, redPopularity));
    const top = within(card(redPopularity.query)).getByTestId('top-match');
    expect(top).toHaveTextContent('Top match: Motörhead');
    expect(within(top).getByTestId('top-number')).toHaveTextContent('1,124,499 fans on Deezer');
  });

  it('links each card to the full result of its name', async () => {
    const { stream } = renderPage(['AC/DC']);
    await stream.result({ ...checked(0, fixtures.greenFull), query: 'AC/DC' });
    expect(
      within(card('AC/DC')).getByRole('link', { name: 'Full result for AC/DC' }),
    ).toHaveAttribute('href', '/check/AC%2FDC');
  });

  it('says when a name could not be checked by any source, and when only by some', async () => {
    const { none, greenPartial } = fixtures;
    const { stream } = renderPage([none.query, greenPartial.query]);
    await stream.result(checked(0, none));
    await stream.result(checked(1, greenPartial));
    expect(card(none.query)).toHaveTextContent("Couldn't be checked");
    expect(card(none.query)).not.toHaveTextContent('Likely free');
    expect(within(card(greenPartial.query)).getByTestId('partial-note')).toHaveTextContent(
      'Lower confidence: Based on MusicBrainz only — Discogs could not be checked.',
    );
  });

  it('shows an error card for a rate-limited name, counting down, beside the others', async () => {
    vi.useFakeTimers();
    const { greenFull } = fixtures;
    const { stream } = renderPage([greenFull.query, 'Some New Name']);
    await stream.result(checked(0, greenFull));
    await stream.result({
      index: 1,
      query: 'Some New Name',
      key: 'some new name',
      error: 'rate_limited',
      message: 'Too many new checks from your address.',
      retry_after: 2,
    });
    const failed = card('Some New Name');
    expect(failed).toHaveTextContent('Slow down');
    expect(within(failed).getByTestId('failure')).toHaveTextContent(
      'Too many new checks — try again in 2 s.',
    );
    const retry = within(failed).getByRole('button', { name: 'Try again' });
    expect(retry).toBeDisabled();
    expect(card(greenFull.query)).toHaveTextContent('Likely free');

    await vi.advanceTimersByTimeAsync(2000);
    expect(within(failed).getByTestId('failure')).toHaveTextContent(
      'Too many new checks — you can try again now.',
    );
    expect(retry).toBeEnabled();
  });

  it('shows an error card for a name whose check failed, and retries that name alone', async () => {
    const { amberFull, greenFull } = fixtures;
    const { stream, load } = renderPage([amberFull.query, greenFull.query], async () => greenFull);
    await stream.result({
      index: 1,
      query: greenFull.query,
      key: greenFull.key,
      error: 'internal',
      message: 'this name could not be checked',
    });
    const failed = card(greenFull.query);
    expect(failed).toHaveTextContent("Couldn't check");
    expect(within(failed).getByTestId('failure')).toHaveTextContent(
      'This name could not be checked.',
    );
    expect(card(amberFull.query)).toHaveTextContent('Checking…');

    await fireEvent.click(within(failed).getByRole('button', { name: 'Try again' }));
    expect(load).toHaveBeenCalledExactlyOnceWith(greenFull.query);
    expect(await within(card(greenFull.query)).findByText('Likely free')).toBeInTheDocument();
    expect(stream.opens).toBe(1);
  });

  it('keeps the error card if the retry is refused too', async () => {
    const { stream } = renderPage(['Some New Name'], async () => {
      throw new ApiError(429, 'rate_limited', 'Too many new checks.', 30);
    });
    await stream.result({
      index: 0,
      query: 'Some New Name',
      key: 'some new name',
      error: 'internal',
      message: 'this name could not be checked',
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByText('Too many new checks — try again in 30 s.')).toBeInTheDocument();
  });

  it('drops the cards of names the server merged into one', async () => {
    const { greenFull } = fixtures;
    const { stream } = renderPage(['Quiet Fox', 'the quiet fox!', 'Weezer']);
    await stream.result(checked(1, fixtures.redFull));
    await stream.result({ ...checked(0, greenFull), query: 'Quiet Fox' });
    await stream.done(2);
    expect(cards()).toHaveLength(2);
    expect(screen.getByTestId('announcement')).toHaveTextContent('All 2 names checked.');
  });

  it("shows the server's message when it refuses the names", async () => {
    const { stream } = renderPage(['a', 'b', 'c', 'd', 'e', 'f']);
    await stream.fail(new ApiError(400, 'too_many_names', 'at most 5 names, got 6', null));
    const failed = screen.getByTestId('compare-failed');
    expect(failed).toHaveTextContent("Can't compare these names");
    expect(failed).toHaveTextContent('At most 5 names, got 6.');
    expect(screen.queryByTestId('cards')).not.toBeInTheDocument();
    expect(within(failed).queryByRole('button')).not.toBeInTheDocument();
  });

  it('keeps the results that came when the stream breaks, and can start again', async () => {
    const { greenFull } = fixtures;
    const { stream } = renderPage([greenFull.query, 'Weezer']);
    await stream.result(checked(0, greenFull));
    await stream.fail(new TypeError('network error'));
    expect(screen.getByTestId('compare-failed')).toHaveTextContent("Couldn't reach the server.");
    expect(cards()).toHaveLength(1);

    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(stream.open).toHaveBeenCalledTimes(2);
    expect(cards()).toHaveLength(2);
    expect(screen.queryByTestId('compare-failed')).not.toBeInTheDocument();
  });

  it('opens no stream without names and offers the form', () => {
    const { stream } = renderPage([]);
    expect(stream.open).not.toHaveBeenCalled();
    expect(screen.queryByTestId('cards')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Compare' })).toBeInTheDocument();
  });

  it('fills the form with the names being compared', () => {
    renderPage(['Weezer', 'Blackbird']);
    expect(screen.getByLabelText('Band name 1')).toHaveValue('Weezer');
    expect(screen.getByLabelText('Band name 2')).toHaveValue('Blackbird');
    expect(screen.getByLabelText('Band name 3')).toHaveValue('');
  });

  it('closes the stream when the page goes away', () => {
    const { stream, unmount } = renderPage(['Weezer']);
    expect(stream.closed).toBe(false);
    unmount();
    expect(stream.closed).toBe(true);
  });
});

describe('ComparePage availability', () => {
  it('shows a compact availability row on a card, and none without the field', async () => {
    const { greenFull, amberFull } = fixtures;
    const { stream } = renderPage([greenFull.query, amberFull.query]);
    await stream.result(checked(0, { ...greenFull, availability }));
    await stream.result(checked(1, amberFull));
    const row = within(card(greenFull.query)).getByTestId('availability-row');
    expect(row).toHaveTextContent('velvetlantern.com Taken');
    expect(row).toHaveTextContent('Instagram Look it up');
    expect(within(card(amberFull.query)).queryByTestId('availability-row')).not.toBeInTheDocument();
  });
});
