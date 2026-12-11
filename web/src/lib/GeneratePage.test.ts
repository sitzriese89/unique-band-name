import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, type CheckResult, type GenerateAttempt, type GenerateWord } from './api';
import { fixtures } from './fixtures';
import type { GenerateHandlers, GenerateOptions } from './generate';
import GeneratePage from './GeneratePage.svelte';

/** A stand-in for the event stream: the test sends the events. */
function fakeStream() {
  const stream = {
    handlers: null as GenerateHandlers | null,
    closed: false,
    options: null as GenerateOptions | null,
    open: vi.fn((options: GenerateOptions, handlers: GenerateHandlers) => {
      stream.options = options;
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

function renderPage(props: { mood?: GenerateOptions['mood']; word?: string } = {}) {
  const stream = fakeStream();
  const navigate = vi.fn();
  const { unmount } = render(GeneratePage, { open: stream.open, navigate, ...props });
  return { stream, navigate, unmount };
}

/** Words of a name: every one keepable unless it is "The". */
const wordsOf = (name: string): GenerateWord[] =>
  name.split(' ').map((text) => ({ text, keepable: text !== 'The', included: false }));

const tried = (index: number, result: CheckResult): GenerateAttempt => ({
  index,
  query: result.query,
  key: result.key,
  result,
  words: wordsOf(result.query),
});

const refused = (index: number, query: string): GenerateAttempt => ({
  index,
  query,
  key: query.toLowerCase(),
  error: 'rate_limited',
  message: 'Too many new checks from your address. Try again in 42 seconds.',
  retry_after: 42,
  words: wordsOf(query),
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
      words: wordsOf('Lanterns of Ash'),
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

  describe('mood, word and Keep', () => {
    const mood = () => screen.getByLabelText('Mood');
    const word = () => screen.getByLabelText(/Include a word/);

    it('sends the mood and the word, and puts them in the URL', async () => {
      const { stream, navigate } = renderPage();
      await fireEvent.change(mood(), { target: { value: 'dark' } });
      await fireEvent.input(word(), { target: { value: ' fox ' } });
      await generate(stream);
      expect(stream.options).toEqual({ mood: 'dark', word: ' fox ' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?mood=dark&word=fox');
    });

    it('sends nothing for Any and an empty word', async () => {
      const { stream, navigate } = renderPage();
      await generate(stream);
      expect(stream.options).toEqual({ mood: 'any', word: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it('fills the controls from the URL without generating', async () => {
      const { stream } = renderPage({ mood: 'folk', word: 'fox' });
      expect(mood()).toHaveValue('folk');
      expect(word()).toHaveValue('fox');
      await tick();
      expect(stream.open).not.toHaveBeenCalled();
      await generate(stream);
      expect(stream.options).toEqual({ mood: 'folk', word: 'fox' });
    });

    it('generates when Enter is pressed in the word field', async () => {
      const { stream } = renderPage();
      await fireEvent.input(word(), { target: { value: 'fox' } });
      await fireEvent.submit(word().closest('form')!);
      expect(stream.open).toHaveBeenCalledOnce();
    });

    it('offers Keep only on keepable words, in tries with a result or an error', async () => {
      const { stream } = renderPage();
      await generate(stream);
      await stream.attempt(tried(0, fixtures.redFull));
      await stream.attempt({
        index: 1,
        query: 'Lanterns of Ash',
        key: 'lanterns of ash',
        error: 'internal',
        message: 'the check failed',
        words: [
          { text: 'Lanterns', keepable: true, included: false },
          { text: 'of', keepable: false, included: false },
          { text: 'Ash', keepable: true, included: false },
        ],
      });
      expect(within(tries()[0]).queryByRole('button', { name: 'Keep The' })).toBeNull();
      expect(within(tries()[0]).getByRole('button', { name: 'Keep Blackbird' })).toBeVisible();
      const keeps = within(tries()[1]).getAllByRole('button');
      expect(keeps.map((b) => b.getAttribute('aria-label'))).toEqual(['Keep Lanterns', 'Keep Ash']);
    });

    it('fills the word on Keep and generates again with it', async () => {
      const { stream, navigate } = renderPage({ mood: 'dark' });
      await generate(stream);
      await stream.attempt(tried(0, fixtures.redFull));
      await stream.done(null);

      await fireEvent.click(within(tries()[0]).getByRole('button', { name: 'Keep Blackbird' }));
      expect(word()).toHaveValue('Blackbird');
      expect(stream.open).toHaveBeenCalledTimes(2);
      expect(stream.options).toEqual({ mood: 'dark', word: 'Blackbird' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?mood=dark&word=Blackbird');
      expect(tries()).toHaveLength(0);
    });

    it('does nothing on Keep while it is generating', async () => {
      const { stream } = renderPage();
      await generate(stream);
      await stream.attempt(tried(0, fixtures.redFull));
      await fireEvent.click(within(tries()[0]).getByRole('button', { name: 'Keep Blackbird' }));
      expect(stream.open).toHaveBeenCalledOnce();
      expect(word()).toHaveValue('');
    });

    it('shows the 400 for a word by the word field, not as a failure', async () => {
      const { stream } = renderPage();
      await fireEvent.input(word(), { target: { value: 'fox9' } });
      await generate(stream);
      await stream.fail(
        new ApiError(400, 'word_not_letters', 'the word may only have letters', null),
      );
      expect(word()).toHaveAttribute('aria-invalid', 'true');
      expect(screen.getByRole('alert')).toHaveTextContent('The word may only have letters.');
      expect(word()).toHaveAccessibleDescription('The word may only have letters.');
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();
      expect(announcement()).toHaveTextContent("Can't generate with these options.");

      // The error goes when the next request starts.
      await fireEvent.click(button('Try again'));
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    });

    it('shows the 400 for a mood by the mood field', async () => {
      const { stream } = renderPage();
      await generate(stream);
      await stream.fail(new ApiError(400, 'unknown_mood', 'unknown mood "x"', null));
      expect(mood()).toHaveAttribute('aria-invalid', 'true');
      expect(mood()).toHaveAccessibleDescription('Unknown mood "x".');
      expect(word()).not.toHaveAttribute('aria-invalid');
    });

    it('says a bad query in the failure section', async () => {
      const { stream } = renderPage();
      await generate(stream);
      await stream.fail(new ApiError(400, 'bad_query', 'the query could not be read', null));
      expect(screen.getByTestId('generate-failed')).toHaveTextContent(
        'The query could not be read.',
      );
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    });
  });
});
