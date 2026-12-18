import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ApiError,
  type CheckResult,
  type GenerateAttempt,
  type GenerateWord,
  type Level,
  type Pattern,
} from './api';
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

/** A few patterns, as `GET /api/patterns` lists them. */
const patternList: Pattern[] = [
  { id: 'adjective-noun', label: 'Adjective Noun', example: 'Scarlet Town' },
  { id: 'nouns-of-mass', label: 'Nouns of Mass', example: 'Oars of Eventide' },
  { id: 'compound', label: 'Compound', example: 'Moonlight' },
];

/** The levels, as `GET /api/levels` lists them. */
const levelList: Level[] = [
  { id: 'one', label: 'One word', example: 'Moonlight', words: '1' },
  { id: 'short', label: 'Short', example: 'Scarlet Town', words: '2' },
  { id: 'phrase', label: 'Phrase', example: 'Oars of Eventide', words: '3 to 5' },
  { id: 'sentence', label: 'Sentence', example: 'Wolves Chase the Moon', words: '3 or more' },
];

function renderPage(
  props: {
    pattern?: string;
    level?: string;
    word?: string;
    loadPatterns?: () => Promise<Pattern[]>;
    loadLevels?: () => Promise<Level[]>;
  } = {},
) {
  const stream = fakeStream();
  const navigate = vi.fn();
  const loadPatterns = props.loadPatterns ?? vi.fn(async () => patternList);
  const loadLevels = props.loadLevels ?? vi.fn(async () => levelList);
  const { unmount } = render(GeneratePage, {
    open: stream.open,
    navigate,
    loadPatterns,
    loadLevels,
    ...props,
  });
  return { stream, navigate, unmount, loadPatterns };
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

  describe('word and Keep', () => {
    const word = () => screen.getByLabelText(/Include a word/);

    it('has no mood control', () => {
      renderPage();
      expect(screen.queryByLabelText('Mood')).not.toBeInTheDocument();
    });

    it('sends the word, and puts it in the URL', async () => {
      const { stream, navigate } = renderPage();
      await fireEvent.input(word(), { target: { value: ' fox ' } });
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', word: ' fox ', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox');
    });

    it('sends nothing for an empty word', async () => {
      const { stream, navigate } = renderPage();
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it('fills the word from the URL without generating', async () => {
      const { stream } = renderPage({ word: 'fox' });
      expect(word()).toHaveValue('fox');
      await tick();
      expect(stream.open).not.toHaveBeenCalled();
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', word: 'fox', level: '' });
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
      const { stream, navigate } = renderPage();
      await generate(stream);
      await stream.attempt(tried(0, fixtures.redFull));
      await stream.done(null);

      await fireEvent.click(within(tries()[0]).getByRole('button', { name: 'Keep Blackbird' }));
      expect(word()).toHaveValue('Blackbird');
      expect(stream.open).toHaveBeenCalledTimes(2);
      expect(stream.options).toEqual({ pattern: '', word: 'Blackbird', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=Blackbird');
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

  describe('pattern picker', () => {
    const picker = () => screen.getByLabelText('Pattern') as HTMLSelectElement;
    const optionNames = () =>
      within(picker())
        .getAllByRole('option')
        .map((o) => o.textContent);
    const choose = (id: string) => fireEvent.change(picker(), { target: { value: id } });

    it('offers Any and every pattern from the API, with label and example', async () => {
      renderPage();
      expect(await screen.findByRole('option', { name: /Nouns of Mass/ })).toBeVisible();
      expect(optionNames()).toEqual([
        'Any',
        'Adjective Noun — Scarlet Town',
        'Nouns of Mass — Oars of Eventide',
        'Compound — Moonlight',
      ]);
      expect(picker()).toHaveValue('');
      expect(picker()).toBeEnabled();
    });

    it('sends no pattern for Any, and the chosen one with the word', async () => {
      const { stream, navigate } = renderPage();
      await screen.findByRole('option', { name: /Nouns of Mass/ });
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');

      await stream.done(null);
      await choose('nouns-of-mass');
      await fireEvent.input(screen.getByLabelText(/Include a word/), { target: { value: 'fox' } });
      await fireEvent.click(button('Try again'));
      expect(stream.options).toEqual({ pattern: 'nouns-of-mass', word: 'fox', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?pattern=nouns-of-mass&word=fox');

      // Back to Any: the parameter is left out again.
      await stream.done(null);
      await choose('');
      await fireEvent.click(button('Try again'));
      expect(stream.options).toEqual({ pattern: '', word: 'fox', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox');
    });

    it('fills the picker from the URL without generating', async () => {
      const { stream } = renderPage({ pattern: 'nouns-of-mass', word: 'fox', level: '' });
      await waitFor(() => expect(picker()).toHaveValue('nouns-of-mass'));
      expect(screen.getByLabelText(/Include a word/)).toHaveValue('fox');
      expect(stream.open).not.toHaveBeenCalled();
      await generate(stream);
      expect(stream.options).toEqual({ pattern: 'nouns-of-mass', word: 'fox', level: '' });
    });

    it('falls back to Any for an id the list does not have, and the URL drops it', async () => {
      const { stream, navigate } = renderPage({ pattern: 'no-such-pattern' });
      await waitFor(() => expect(picker()).toBeEnabled());
      expect(picker()).toHaveValue('');
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it('holds a pattern from the URL while the list loads, and waits to generate', async () => {
      let resolve!: (list: Pattern[]) => void;
      const loadPatterns = () => new Promise<Pattern[]>((r) => (resolve = r));
      const { stream } = renderPage({ pattern: 'compound', loadPatterns });
      expect(picker()).toBeDisabled();
      expect(button('Generate a name')).toHaveAttribute('aria-disabled', 'true');
      await fireEvent.click(button('Generate a name'));
      expect(stream.open).not.toHaveBeenCalled();

      resolve(patternList);
      await waitFor(() => expect(picker()).toHaveValue('compound'));
      expect(button('Generate a name')).not.toHaveAttribute('aria-disabled');
      await generate(stream);
      expect(stream.options).toEqual({ pattern: 'compound', word: '', level: '' });
    });

    it('does not wait for the list when the URL has no pattern', async () => {
      const { stream } = renderPage({ loadPatterns: () => new Promise<Pattern[]>(() => {}) });
      expect(button('Generate a name')).not.toHaveAttribute('aria-disabled');
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', word: '', level: '' });
    });

    it('still works with Any when the list fails to load, and says so', async () => {
      const loadPatterns = vi.fn(async () => {
        throw new ApiError(500, null, 'GET /api/patterns failed with status 500', null);
      });
      const { stream, navigate } = renderPage({ pattern: 'compound', loadPatterns });
      expect(await screen.findByTestId('patterns-failed')).toHaveTextContent(
        "The patterns couldn't be loaded, so the pattern is Any.",
      );
      expect(optionNames()).toEqual(['Any']);
      expect(picker()).toBeEnabled();
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it.each([
      ['empty_pattern', 'the pattern is empty'],
      ['unknown_pattern', 'there is no pattern "x"'],
    ])('shows a %s 400 by the picker', async (code, message) => {
      const { stream } = renderPage();
      await screen.findByRole('option', { name: /Compound/ });
      await generate(stream);
      await stream.fail(new ApiError(400, code, message, null));
      const text = message[0].toUpperCase() + message.slice(1) + '.';
      expect(screen.getByRole('alert')).toHaveTextContent(text);
      expect(picker()).toHaveAttribute('aria-invalid', 'true');
      expect(picker()).toHaveAccessibleDescription(text);
      expect(screen.getByLabelText(/Include a word/)).not.toHaveAttribute('aria-invalid');
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();

      await fireEvent.click(button('Try again'));
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    });

    it('shows word_does_not_fit by the word field, and Keep keeps the pattern', async () => {
      const { stream } = renderPage({ pattern: 'compound', word: 'fox', level: '' });
      await waitFor(() => expect(picker()).toHaveValue('compound'));
      await generate(stream);
      const message = 'the word "fox" does not fit the pattern "Compound"';
      await stream.fail(new ApiError(400, 'word_does_not_fit', message, null));
      const text = 'The word "fox" does not fit the pattern "Compound".';
      expect(screen.getByRole('alert')).toHaveTextContent(text);
      expect(screen.getByLabelText(/Include a word/)).toHaveAttribute('aria-invalid', 'true');
      expect(picker()).not.toHaveAttribute('aria-invalid');
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();

      // A word kept from an earlier name goes out with the same pattern.
      await fireEvent.click(button('Try again'));
      await stream.attempt(tried(0, fixtures.redFull));
      await stream.done(null);
      await fireEvent.click(within(tries()[0]).getByRole('button', { name: 'Keep Blackbird' }));
      expect(stream.options).toEqual({ pattern: 'compound', word: 'Blackbird', level: '' });
      expect(picker()).toHaveValue('compound');
    });
  });

  describe('level control', () => {
    const group = () => screen.getByRole('group', { name: 'Length' });
    const radio = (name: string) =>
      within(group()).getByRole('radio', { name }) as HTMLInputElement;
    const choose = (name: string) => fireEvent.click(radio(name));

    it('offers Any and every level from the API, Any chosen', async () => {
      renderPage();
      await screen.findByRole('radio', { name: 'Phrase' });
      expect(
        within(group())
          .getAllByRole('radio')
          .map((r) => (r as HTMLInputElement).labels?.[0].textContent?.trim()),
      ).toEqual(['Any', 'One word', 'Short', 'Phrase', 'Sentence']);
      expect(radio('Any')).toBeChecked();
      expect(radio('Phrase')).toBeEnabled();
    });

    it('sends the chosen level and puts it in the URL; Any leaves it out', async () => {
      const { stream, navigate } = renderPage();
      await screen.findByRole('radio', { name: 'Short' });
      await choose('Short');
      await fireEvent.input(screen.getByLabelText(/Include a word/), { target: { value: 'fox' } });
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', level: 'short', word: 'fox' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox&level=short');

      await stream.done(null);
      await choose('Any');
      await fireEvent.click(button('Try again'));
      expect(stream.options).toEqual({ pattern: '', level: '', word: 'fox' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox');
    });

    it('fills the control from the URL without generating', async () => {
      const { stream } = renderPage({ level: 'sentence', pattern: 'compound' });
      await waitFor(() => expect(radio('Sentence')).toBeChecked());
      expect(stream.open).not.toHaveBeenCalled();
      await generate(stream);
      expect(stream.options).toEqual({ pattern: 'compound', level: 'sentence', word: '' });
    });

    it('treats a level the list does not have as Any, and the URL drops it', async () => {
      const { stream, navigate } = renderPage({ level: 'epic' });
      await waitFor(() => expect(radio('Any')).toBeEnabled());
      expect(radio('Any')).toBeChecked();
      await generate(stream);
      expect(stream.options).toEqual({ pattern: '', level: '', word: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it('holds a level from the URL while the list loads, and waits to generate', async () => {
      let resolve!: (list: Level[]) => void;
      const loadLevels = () => new Promise<Level[]>((r) => (resolve = r));
      const { stream } = renderPage({ level: 'phrase', loadLevels });
      expect(button('Generate a name')).toHaveAttribute('aria-disabled', 'true');
      await fireEvent.click(button('Generate a name'));
      expect(stream.open).not.toHaveBeenCalled();
      resolve(levelList);
      await waitFor(() => expect(radio('Phrase')).toBeChecked());
      await generate(stream);
      expect(stream.options?.level).toBe('phrase');
    });

    it('still works with Any when the list fails to load, and says so', async () => {
      const loadLevels = vi.fn(async () => {
        throw new ApiError(500, null, 'GET /api/levels failed with status 500', null);
      });
      const { stream } = renderPage({ level: 'short', loadLevels });
      expect(await screen.findByTestId('levels-failed')).toHaveTextContent(
        "The lengths couldn't be loaded, so the length is Any.",
      );
      expect(within(group()).getAllByRole('radio')).toHaveLength(1);
      await generate(stream);
      expect(stream.options?.level).toBe('');
    });

    it.each([
      ['unknown_level', 'there is no level "epic"'],
      ['level_does_not_fit', 'the pattern "Compound" makes no name of the level "sentence"'],
    ])("shows a %s 400 by the control, in the server's words", async (code, message) => {
      const { stream } = renderPage({ level: 'sentence', pattern: 'compound' });
      await waitFor(() => expect(radio('Sentence')).toBeChecked());
      await generate(stream);
      await stream.fail(new ApiError(400, code, message, null));
      const text = message[0].toUpperCase() + message.slice(1) + '.';
      expect(screen.getByRole('alert')).toHaveTextContent(text);
      expect(group()).toHaveAccessibleDescription(text);
      expect(screen.getByLabelText(/Include a word/)).not.toHaveAttribute('aria-invalid');
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();

      await choose('Short');
      await fireEvent.click(button('Try again'));
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    });
  });
});
