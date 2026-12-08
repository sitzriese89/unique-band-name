import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CheckResult, GenerateAttempt } from './api';
import { fixtures } from './fixtures';
import type { GenerateHandlers } from './generate';
import GeneratePage from './GeneratePage.svelte';

/** A stand-in for the event stream: the test sends the events. */
function fakeStream() {
  const stream = {
    handlers: null as GenerateHandlers | null,
    closed: false,
    open: vi.fn((handlers: GenerateHandlers) => {
      stream.handlers = handlers;
      stream.closed = false;
      return () => {
        stream.closed = true;
      };
    }),
    async attempt(attempt: GenerateAttempt) {
      stream.handlers!.onattempt(attempt);
      await tick();
    },
    async done(name: string | null) {
      stream.handlers!.ondone({ name });
      await tick();
    },
    async fail(error: unknown) {
      stream.handlers!.onerror(error);
      await tick();
    },
  };
  return stream;
}

function renderPage() {
  const stream = fakeStream();
  const { unmount } = render(GeneratePage, { open: stream.open });
  return { stream, unmount };
}

const tried = (index: number, result: CheckResult): GenerateAttempt => ({
  index,
  query: result.query,
  key: result.key,
  result,
});

const refused = (index: number, query: string): GenerateAttempt => ({
  index,
  query,
  key: query.toLowerCase(),
  error: 'rate_limited',
  message: 'Too many new checks from your address. Try again in 42 seconds.',
  retry_after: 42,
});

const button = (name: string) => screen.getByRole('button', { name });
const tries = () => within(screen.getByTestId('tries')).queryAllByTestId('try');
const announcement = () => screen.getByTestId('announcement');

async function generate(stream: ReturnType<typeof fakeStream>, label = 'Generate a name') {
  await fireEvent.click(button(label));
  expect(stream.open).toHaveBeenCalled();
}

afterEach(() => {
  vi.useRealTimers();
});

describe('GeneratePage', () => {
  it('waits for the button, then shows that it is trying a name', async () => {
    const { stream } = renderPage();
    expect(stream.open).not.toHaveBeenCalled();
    expect(screen.queryByTestId('tries')).not.toBeInTheDocument();

    await generate(stream);
    expect(stream.open).toHaveBeenCalledOnce();
    expect(screen.getByTestId('trying')).toHaveTextContent('Trying a name…');
    expect(announcement()).toHaveTextContent('Trying a name…');
    // Still the same button, but it does nothing while the tries run.
    const running = button('Generating…');
    expect(running).toHaveAttribute('aria-disabled', 'true');
    await fireEvent.click(running);
    expect(stream.open).toHaveBeenCalledOnce();
  });

  it('offers a name that is green on the first try, with its confidence', async () => {
    const { stream } = renderPage();
    await generate(stream);
    const { greenPartial } = fixtures;
    await stream.attempt(tried(0, greenPartial));
    expect(tries()).toHaveLength(1);
    // The page waits for `done` to say which name is offered.
    expect(screen.queryByTestId('found')).not.toBeInTheDocument();
    await stream.done(greenPartial.query);

    const found = screen.getByTestId('found');
    expect(within(found).getByRole('heading', { level: 2 })).toHaveTextContent(greenPartial.query);
    expect(found).toHaveTextContent('Likely free');
    expect(within(found).getByTestId('partial-note')).toHaveTextContent(
      'Lower confidence. Based on MusicBrainz only — Discogs could not be checked.',
    );
    expect(within(found).getByRole('link')).toHaveAttribute('href', '/check/Zorblaxian%20Quintet');
    expect(screen.queryByTestId('trying')).not.toBeInTheDocument();
    expect(announcement()).toHaveTextContent('Found a name: Zorblaxian Quintet.');
    expect(button('Another one')).not.toHaveAttribute('aria-disabled');
  });

  it('lists each try as it arrives and offers the third', async () => {
    const { stream } = renderPage();
    await generate(stream);
    const { redFull, amberFull, greenFull } = fixtures;

    await stream.attempt(tried(0, redFull));
    expect(tries()).toHaveLength(1);
    expect(tries()[0]).toHaveTextContent('Taken by a known band');
    expect(screen.getByTestId('trying')).toHaveTextContent('Trying another name…');
    expect(announcement()).toHaveTextContent(
      'The Blackbird: Taken by a known band. Trying another name…',
    );

    await stream.attempt(tried(1, amberFull));
    await stream.attempt(tried(2, greenFull));
    await stream.done(greenFull.query);

    expect(tries().map((t) => within(t).getByRole('heading').textContent?.trim())).toEqual([
      redFull.query,
      amberFull.query,
      greenFull.query,
    ]);
    expect(tries()[1]).toHaveTextContent('Used by small acts');
    expect(
      within(tries()[0]).getByRole('link', { name: 'Full result for The Blackbird' }),
    ).toHaveAttribute('href', '/check/The%20Blackbird');
    const found = screen.getByTestId('found');
    expect(found).toHaveTextContent(greenFull.query);
    expect(within(found).queryByTestId('partial-note')).not.toBeInTheDocument();
  });

  it('lists the tries and offers to try again when none is green', async () => {
    const { stream } = renderPage();
    await generate(stream);
    const { redFull, none } = fixtures;
    await stream.attempt(tried(0, redFull));
    await stream.attempt({
      index: 1,
      query: 'Lanterns of Ash',
      key: 'lanterns of ash',
      error: 'internal',
      message: 'the check failed',
    });
    await stream.attempt(tried(2, { ...none, query: 'Hollow Pines', key: 'hollow pines' }));
    await stream.done(null);

    expect(screen.queryByTestId('found')).not.toBeInTheDocument();
    expect(screen.getByTestId('no-name')).toHaveTextContent('No free name this time');
    expect(tries()).toHaveLength(3);
    expect(within(tries()[1]).getByTestId('try-failure')).toHaveTextContent('The check failed.');
    // Green but no source answered: not shown as free.
    expect(tries()[2]).toHaveTextContent("Couldn't be checked");
    expect(tries()[2]).not.toHaveTextContent('Likely free');
    expect(announcement()).toHaveTextContent('No free name in 3 tries.');

    // "Try again" starts a new stream with no tries.
    await fireEvent.click(button('Try again'));
    expect(stream.open).toHaveBeenCalledTimes(2);
    expect(tries()).toHaveLength(0);
    expect(screen.getByTestId('trying')).toBeInTheDocument();
  });

  it('says how long to wait when a try is rate limited', async () => {
    vi.useFakeTimers();
    const { stream } = renderPage();
    await generate(stream);
    await stream.attempt(tried(0, fixtures.redFull));
    await stream.attempt(refused(1, 'Velvet Harbor'));
    await stream.done(null);

    const noName = screen.getByTestId('no-name');
    expect(noName).toHaveTextContent('Slow down');
    expect(screen.getByTestId('no-name-text')).toHaveTextContent(
      'Too many new checks — try again in 42 s.',
    );
    expect(tries()[1]).toHaveTextContent('Not checked');
    const again = button('Try again');
    expect(again).toHaveAttribute('aria-disabled', 'true');
    await fireEvent.click(again);
    expect(stream.open).toHaveBeenCalledOnce();

    await vi.advanceTimersByTimeAsync(2_000);
    expect(screen.getByTestId('no-name-text')).toHaveTextContent('try again in 40 s.');
    await vi.advanceTimersByTimeAsync(40_000);
    expect(screen.getByTestId('no-name-text')).toHaveTextContent('you can try again now.');
    expect(button('Try again')).not.toHaveAttribute('aria-disabled');
    await fireEvent.click(button('Try again'));
    expect(stream.open).toHaveBeenCalledTimes(2);
  });

  it('keeps the tries that arrived when the stream breaks', async () => {
    const { stream } = renderPage();
    await generate(stream);
    await stream.attempt(tried(0, fixtures.redFull));
    await stream.fail(new Error('The GET /api/generate stream ended before it was done'));

    expect(tries()).toHaveLength(1);
    expect(tries()[0]).toHaveTextContent('The Blackbird');
    expect(screen.queryByTestId('trying')).not.toBeInTheDocument();
    expect(screen.getByTestId('generate-failed')).toHaveTextContent('Something went wrong');
    expect(announcement()).toHaveTextContent('The generator failed.');
    await fireEvent.click(button('Try again'));
    expect(stream.open).toHaveBeenCalledTimes(2);
  });

  it('stops the stream when the page is left', async () => {
    const { stream, unmount } = renderPage();
    await generate(stream);
    unmount();
    expect(stream.closed).toBe(true);
  });
});
