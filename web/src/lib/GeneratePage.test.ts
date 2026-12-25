import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  ApiError,
  type CheckResult,
  type GenerateAttempt,
  type GenerateWord,
  type Level,
  type ListedName,
  type Idea,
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

/** A stand-in for `GET /api/names`: the test answers each request. */
function fakeLists() {
  const requests: {
    options: GenerateOptions;
    signal: AbortSignal;
    answer: (names: string[], entries?: ListedName[]) => Promise<void>;
    fail: (error: unknown) => Promise<void>;
  }[] = [];
  const load = vi.fn((options: GenerateOptions, signal: AbortSignal) => {
    let resolve!: (names: ListedName[]) => void;
    let reject!: (error: unknown) => void;
    const promise = new Promise<ListedName[]>((res, rej) => {
      resolve = res;
      reject = rej;
    });
    requests.push({
      options,
      signal,
      async answer(names, entries) {
        resolve(entries ?? names.map((name) => ({ name, words: wordsOf(name) })));
        await tick();
      },
      async fail(error) {
        reject(error);
        await tick();
      },
    });
    return promise;
  });
  return { load, requests, last: () => requests.at(-1)! };
}

/** A few ideas, as `GET /api/ideas` lists them. */
const ideaList: Idea[] = [
  { id: 'invented-word', label: 'Invented word', example: 'Moitu' },
  { id: 'state-falling-apart', label: 'State falling apart', example: 'Collapse of Mercy' },
  { id: 'clash', label: 'Clash', example: 'Pale Rust' },
];

/** The levels, as `GET /api/levels` lists them. */
const levelList: Level[] = [
  { id: 'one', label: 'One word', example: 'Moitu', words: '1' },
  { id: 'short', label: 'Short', example: 'Pale Rust', words: '2' },
  { id: 'phrase', label: 'Phrase', example: 'Collapse of Mercy', words: '3 to 5' },
  { id: 'sentence', label: 'Sentence', example: 'Before We Burn', words: '3 or more' },
];

function renderPage(
  props: {
    idea?: string;
    level?: string;
    word?: string;
    loadIdeas?: () => Promise<Idea[]>;
    loadLevels?: () => Promise<Level[]>;
  } = {},
) {
  const stream = fakeStream();
  const lists = fakeLists();
  const navigate = vi.fn();
  const loadIdeas = props.loadIdeas ?? vi.fn(async () => ideaList);
  const loadLevels = props.loadLevels ?? vi.fn(async () => levelList);
  const { component, unmount } = render(GeneratePage, {
    open: stream.open,
    loadNames: lists.load,
    navigate,
    loadIdeas,
    loadLevels,
    ...props,
  });
  return { stream, lists, component, navigate, unmount, loadIdeas };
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

beforeEach(() => {
  // jsdom has no scrolling.
  vi.stubGlobal('scrollTo', vi.fn());
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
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
    expect(
      within(found).getByRole('link', { name: 'Full result for Zorblaxian Quintet' }),
    ).toHaveAttribute('href', '/check/Zorblaxian%20Quintet');
    expect(within(found).getByRole('link', { name: 'Make a logo' })).toHaveAttribute(
      'href',
      '/logo?name=Zorblaxian%20Quintet',
    );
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
      expect(stream.options).toEqual({ idea: '', word: ' fox ', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox');
    });

    it('sends nothing for an empty word', async () => {
      const { stream, navigate } = renderPage();
      await generate(stream);
      expect(stream.options).toEqual({ idea: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it('fills the word from the URL without generating', async () => {
      const { stream } = renderPage({ word: 'fox' });
      expect(word()).toHaveValue('fox');
      await tick();
      expect(stream.open).not.toHaveBeenCalled();
      await generate(stream);
      expect(stream.options).toEqual({ idea: '', word: 'fox', level: '' });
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
      const keeps = within(tries()[1]).getAllByRole('button', { name: /^Keep/ });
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
      expect(stream.options).toEqual({ idea: '', word: 'Blackbird', level: '' });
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

  describe('idea picker', () => {
    const picker = () => screen.getByLabelText('Idea') as HTMLSelectElement;
    const optionNames = () =>
      within(picker())
        .getAllByRole('option')
        .map((o) => o.textContent);
    const choose = (id: string) => fireEvent.change(picker(), { target: { value: id } });

    it('offers Any and every idea from the API, with label and example', async () => {
      renderPage();
      expect(await screen.findByRole('option', { name: /State falling apart/ })).toBeVisible();
      expect(optionNames()).toEqual([
        'Any',
        'Invented word — Moitu',
        'State falling apart — Collapse of Mercy',
        'Clash — Pale Rust',
      ]);
      expect(picker()).toHaveValue('');
      expect(picker()).toBeEnabled();
    });

    it('shows the chosen option in full beside the select, which cannot wrap it', async () => {
      renderPage();
      await screen.findByRole('option', { name: /Clash/ });
      expect(screen.getByTestId('chosen-idea')).toHaveTextContent('Any');
      await choose('state-falling-apart');
      expect(screen.getByTestId('chosen-idea')).toHaveTextContent(
        'State falling apart — Collapse of Mercy',
      );
    });

    it('sends no idea for Any, and the chosen one with the word', async () => {
      const { stream, navigate } = renderPage();
      await screen.findByRole('option', { name: /State falling apart/ });
      await generate(stream);
      expect(stream.options).toEqual({ idea: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');

      await stream.done(null);
      await choose('state-falling-apart');
      await fireEvent.input(screen.getByLabelText(/Include a word/), { target: { value: 'fox' } });
      await fireEvent.click(button('Try again'));
      expect(stream.options).toEqual({ idea: 'state-falling-apart', word: 'fox', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?idea=state-falling-apart&word=fox');

      // Back to Any: the parameter is left out again.
      await stream.done(null);
      await choose('');
      await fireEvent.click(button('Try again'));
      expect(stream.options).toEqual({ idea: '', word: 'fox', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox');
    });

    it('fills the picker from the URL without generating', async () => {
      const { stream } = renderPage({ idea: 'state-falling-apart', word: 'fox', level: '' });
      await waitFor(() => expect(picker()).toHaveValue('state-falling-apart'));
      expect(screen.getByLabelText(/Include a word/)).toHaveValue('fox');
      expect(stream.open).not.toHaveBeenCalled();
      await generate(stream);
      expect(stream.options).toEqual({ idea: 'state-falling-apart', word: 'fox', level: '' });
    });

    it('falls back to Any for an id the list does not have, and the URL drops it', async () => {
      const { stream, navigate } = renderPage({ idea: 'no-such-idea' });
      await waitFor(() => expect(picker()).toBeEnabled());
      expect(picker()).toHaveValue('');
      await generate(stream);
      expect(stream.options).toEqual({ idea: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it('holds an idea from the URL while the list loads, and waits to generate', async () => {
      let resolve!: (list: Idea[]) => void;
      const loadIdeas = () => new Promise<Idea[]>((r) => (resolve = r));
      const { stream } = renderPage({ idea: 'clash', loadIdeas });
      expect(picker()).toBeDisabled();
      expect(button('Generate a name')).toHaveAttribute('aria-disabled', 'true');
      await fireEvent.click(button('Generate a name'));
      expect(stream.open).not.toHaveBeenCalled();

      resolve(ideaList);
      await waitFor(() => expect(picker()).toHaveValue('clash'));
      expect(button('Generate a name')).not.toHaveAttribute('aria-disabled');
      await generate(stream);
      expect(stream.options).toEqual({ idea: 'clash', word: '', level: '' });
    });

    it('does not wait for the list when the URL has no idea', async () => {
      const { stream } = renderPage({ loadIdeas: () => new Promise<Idea[]>(() => {}) });
      expect(button('Generate a name')).not.toHaveAttribute('aria-disabled');
      await generate(stream);
      expect(stream.options).toEqual({ idea: '', word: '', level: '' });
    });

    it('still works with Any when the list fails to load, and says so', async () => {
      const loadIdeas = vi.fn(async () => {
        throw new ApiError(500, null, 'GET /api/ideas failed with status 500', null);
      });
      const { stream, navigate } = renderPage({ idea: 'clash', loadIdeas });
      expect(await screen.findByTestId('ideas-failed')).toHaveTextContent(
        "The ideas couldn't be loaded, so the idea is Any.",
      );
      expect(optionNames()).toEqual(['Any']);
      expect(picker()).toBeEnabled();
      await generate(stream);
      expect(stream.options).toEqual({ idea: '', word: '', level: '' });
      expect(navigate).toHaveBeenLastCalledWith('/generate');
    });

    it.each([
      ['empty_idea', 'the idea is empty'],
      ['unknown_idea', 'there is no idea "x"'],
    ])('shows a %s 400 by the picker', async (code, message) => {
      const { stream } = renderPage();
      await screen.findByRole('option', { name: /Clash/ });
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

    it('shows word_does_not_fit by the word field, and Keep keeps the idea', async () => {
      const { stream } = renderPage({ idea: 'clash', word: 'fox', level: '' });
      await waitFor(() => expect(picker()).toHaveValue('clash'));
      await generate(stream);
      const message = 'the word "fox" does not fit the idea "Clash"';
      await stream.fail(new ApiError(400, 'word_does_not_fit', message, null));
      const text = 'The word "fox" does not fit the idea "Clash".';
      expect(screen.getByRole('alert')).toHaveTextContent(text);
      expect(screen.getByLabelText(/Include a word/)).toHaveAttribute('aria-invalid', 'true');
      expect(picker()).not.toHaveAttribute('aria-invalid');
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();

      // A word kept from an earlier name goes out with the same idea.
      await fireEvent.click(button('Try again'));
      await stream.attempt(tried(0, fixtures.redFull));
      await stream.done(null);
      await fireEvent.click(within(tries()[0]).getByRole('button', { name: 'Keep Blackbird' }));
      expect(stream.options).toEqual({ idea: 'clash', word: 'Blackbird', level: '' });
      expect(picker()).toHaveValue('clash');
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
      expect(stream.options).toEqual({ idea: '', level: 'short', word: 'fox' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox&level=short');

      await stream.done(null);
      await choose('Any');
      await fireEvent.click(button('Try again'));
      expect(stream.options).toEqual({ idea: '', level: '', word: 'fox' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=fox');
    });

    it('fills the control from the URL without generating', async () => {
      const { stream } = renderPage({ level: 'sentence', idea: 'clash' });
      await waitFor(() => expect(radio('Sentence')).toBeChecked());
      expect(stream.open).not.toHaveBeenCalled();
      await generate(stream);
      expect(stream.options).toEqual({ idea: 'clash', level: 'sentence', word: '' });
    });

    it('treats a level the list does not have as Any, and the URL drops it', async () => {
      const { stream, navigate } = renderPage({ level: 'epic' });
      await waitFor(() => expect(radio('Any')).toBeEnabled());
      expect(radio('Any')).toBeChecked();
      await generate(stream);
      expect(stream.options).toEqual({ idea: '', level: '', word: '' });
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
      ['level_does_not_fit', 'the idea "Clash" makes no name of the level "sentence"'],
    ])("shows a %s 400 by the control, in the server's words", async (code, message) => {
      const { stream } = renderPage({ level: 'sentence', idea: 'clash' });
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

  describe('list of names', () => {
    const word = () => screen.getByLabelText(/Include a word/);
    const picker = () => screen.getByLabelText('Idea');
    const list = () => screen.getByTestId('names');
    const entries = () => within(list()).queryAllByTestId('name');
    const names = () =>
      entries().map((e) => within(e).getByRole('heading', { level: 3 }).textContent?.trim());
    const showButton = () => button('Show many names');

    async function show(lists: ReturnType<typeof fakeLists>, answer: string[]) {
      await fireEvent.click(showButton());
      await lists.last().answer(answer);
    }

    it('asks for a list with the chosen idea, length and word, and puts them in the URL', async () => {
      const { stream, lists, navigate } = renderPage({ idea: 'clash', level: 'short' });
      await waitFor(() => expect(picker()).toHaveValue('clash'));
      await waitFor(() => expect(screen.getByRole('radio', { name: 'Short' })).toBeChecked());
      await fireEvent.input(word(), { target: { value: 'fox' } });
      expect(lists.load).not.toHaveBeenCalled();

      await fireEvent.click(showButton());
      expect(lists.last().options).toEqual({ idea: 'clash', level: 'short', word: 'fox' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?idea=clash&word=fox&level=short');
      expect(announcement()).toHaveTextContent('Making a list of names…');
      expect(stream.open).not.toHaveBeenCalled();
    });

    it('shows the names in order as not checked, with no verdict', async () => {
      const { lists } = renderPage();
      await show(lists, ['Pale Rust', "The Wolf's Last Winter"]);

      expect(within(list()).getByRole('heading', { level: 2 })).toHaveTextContent(
        '2 names, not checked yet',
      );
      expect(list()).toHaveTextContent('Some may be taken already: Check finds out.');
      expect(names()).toEqual(['Pale Rust', "The Wolf's Last Winter"]);
      for (const entry of entries()) {
        expect(entry).toHaveTextContent('Not checked');
      }
      expect(list().textContent).not.toMatch(/free|available/i);
      expect(button('Check Pale Rust')).toBeInTheDocument();
      expect(button("Check The Wolf's Last Winter")).toBeInTheDocument();
      expect(within(list()).queryByRole('link')).toBeNull();
      expect(
        within(entries()[0])
          .getAllByRole('button', { name: /^Keep/ })
          .map((b) => b.textContent?.trim()),
      ).toEqual(['Keep Pale', 'Keep Rust']);
      expect(within(list()).queryByRole('button', { name: 'Keep The' })).toBeNull();
      expect(announcement()).toHaveTextContent('2 names, not checked yet.');
    });

    it('says one name in the singular', async () => {
      const { lists } = renderPage();
      await show(lists, ['Pale Rust']);
      expect(within(list()).getByRole('heading', { level: 2 })).toHaveTextContent(
        '1 name, not checked yet',
      );
    });

    it('keeps the word and the old list until the new one arrives', async () => {
      const { stream, lists, navigate } = renderPage();
      await show(lists, ['Pale Rust']);

      await fireEvent.click(button('Keep Rust'));
      expect(word()).toHaveValue('Rust');
      expect(lists.last().options).toEqual({ idea: '', level: '', word: 'Rust' });
      expect(navigate).toHaveBeenLastCalledWith('/generate?word=Rust');
      expect(names()).toEqual(['Pale Rust']);
      expect(stream.open).not.toHaveBeenCalled();

      await lists.last().answer(['Quiet Rust']);
      expect(names()).toEqual(['Quiet Rust']);
    });

    it.each([
      ['no connection', new TypeError('failed'), 'Lost the connection to the server.'],
      ['a server error', new ApiError(500, null, 'x', null), 'The server had a problem (500).'],
      [
        'a bad query',
        new ApiError(400, 'bad_query', 'the query could not be read', null),
        'The query could not be read.',
      ],
    ])('keeps the old list after %s, and says so', async (_, error, text) => {
      const { lists } = renderPage();
      await show(lists, ['Pale Rust']);
      await fireEvent.click(button('Keep Rust'));
      await lists.last().fail(error);

      expect(names()).toEqual(['Pale Rust']);
      expect(screen.getByTestId('generate-failed')).toHaveTextContent(text);
      expect(announcement()).toHaveTextContent("Couldn't make a list of names.");

      await fireEvent.click(showButton());
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();
    });

    it.each([
      ['unknown_idea', () => picker()],
      ['level_does_not_fit', () => screen.getByRole('group', { name: 'Length' })],
      ['word_does_not_fit', () => word()],
    ])('shows a %s 400 by its control, and keeps the old list', async (code, control) => {
      const { lists } = renderPage();
      await show(lists, ['Pale Rust']);
      await fireEvent.click(showButton());
      await lists.last().fail(new ApiError(400, code, 'that does not fit', null));

      expect(screen.getByRole('alert')).toHaveTextContent('That does not fit.');
      expect(control()).toHaveAccessibleDescription('That does not fit.');
      expect(names()).toEqual(['Pale Rust']);
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();
      expect(announcement()).toHaveTextContent("Can't generate with these options.");
    });

    it('replaces the tries and the found name, and generating replaces the list', async () => {
      const { stream, lists } = renderPage();
      await generate(stream);
      await stream.attempt(tried(0, fixtures.greenFull));
      await stream.done(fixtures.greenFull.query);

      await fireEvent.click(showButton());
      // They stay until the list is there.
      expect(screen.getByTestId('found')).toBeInTheDocument();
      await lists.last().answer(['Pale Rust']);
      expect(screen.queryByTestId('found')).not.toBeInTheDocument();
      expect(screen.queryByTestId('tries')).not.toBeInTheDocument();
      expect(screen.queryByTestId('no-name')).not.toBeInTheDocument();

      await generate(stream);
      expect(screen.queryByTestId('names')).not.toBeInTheDocument();
      expect(screen.getByTestId('tries')).toBeInTheDocument();
    });

    it('waits while a generation runs, and the other way round', async () => {
      const { stream, lists } = renderPage();
      await generate(stream);
      expect(showButton()).toHaveAttribute('aria-disabled', 'true');
      await fireEvent.click(showButton());
      expect(lists.load).not.toHaveBeenCalled();
      await stream.done(null);

      expect(showButton()).not.toHaveAttribute('aria-disabled');
      await fireEvent.click(showButton());
      expect(button('Try again')).toHaveAttribute('aria-disabled', 'true');
      await fireEvent.click(button('Try again'));
      expect(stream.open).toHaveBeenCalledOnce();
      await lists.last().answer(['Pale Rust']);
      expect(button('Generate a name')).not.toHaveAttribute('aria-disabled');
    });

    it('works during a rate-limit wait, which goes on', async () => {
      vi.useFakeTimers();
      const { stream, lists } = renderPage();
      await generate(stream);
      await stream.attempt(refused(0, 'Velvet Harbor'));
      await stream.done(null);

      expect(showButton()).not.toHaveAttribute('aria-disabled');
      await show(lists, ['Pale Rust']);
      await fireEvent.click(button('Keep Rust'));
      await lists.last().answer(['Quiet Rust']);
      expect(names()).toEqual(['Quiet Rust']);

      const generateButton = button('Generate a name');
      expect(generateButton).toHaveAttribute('aria-disabled', 'true');
      expect(generateButton).toHaveAccessibleDescription(
        'Too many new checks — try again in 42 s.',
      );
      await fireEvent.click(generateButton);
      expect(stream.open).toHaveBeenCalledOnce();

      await vi.advanceTimersByTimeAsync(42_000);
      expect(generateButton).not.toHaveAttribute('aria-disabled');
      expect(screen.queryByText(/Too many new checks/)).not.toBeInTheDocument();
    });

    it('ignores the answer of an older request', async () => {
      const { lists } = renderPage();
      await show(lists, ['Pale Rust']);
      await fireEvent.click(button('Keep Pale'));
      await fireEvent.click(button('Keep Rust'));
      const [, older, newer] = lists.requests;
      expect(older.signal.aborted).toBe(true);

      await newer.answer(['Quiet Rust']);
      await older.answer(['Pale Moon']);
      expect(names()).toEqual(['Quiet Rust']);
      await older.fail(new Error('aborted'));
      expect(screen.queryByTestId('generate-failed')).not.toBeInTheDocument();
    });

    it('stops the request when the page is left', async () => {
      const { lists, unmount } = renderPage();
      await fireEvent.click(showButton());
      unmount();
      expect(lists.last().signal.aborted).toBe(true);
    });

    it('brings back the list and the controls from a snapshot, without a request', async () => {
      const first = renderPage();
      await screen.findByRole('radio', { name: 'Short' });
      await fireEvent.change(picker(), { target: { value: 'clash' } });
      await fireEvent.click(screen.getByRole('radio', { name: 'Short' }));
      await fireEvent.input(word(), { target: { value: 'rust' } });
      await show(first.lists, ['Pale Rust', 'Quiet Rust']);
      const taken = structuredClone(first.component.capture());
      first.unmount();

      const { stream, lists, component } = renderPage();
      component.restore(taken);
      await tick();
      expect(names()).toEqual(['Pale Rust', 'Quiet Rust']);
      expect(word()).toHaveValue('rust');
      await waitFor(() => expect(picker()).toHaveValue('clash'));
      await waitFor(() => expect(screen.getByRole('radio', { name: 'Short' })).toBeChecked());
      expect(lists.load).not.toHaveBeenCalled();
      expect(stream.open).not.toHaveBeenCalled();
    });

    it('puts a snapshot in place of what the page shows, and stops what it asked for', async () => {
      const { stream, lists, component } = renderPage();
      await show(lists, ['Pale Rust']);
      const taken = component.capture();
      await generate(stream);
      await stream.attempt(tried(0, fixtures.redFull));

      component.restore(taken);
      await tick();
      expect(stream.closed).toBe(true);
      expect(names()).toEqual(['Pale Rust']);
      expect(screen.queryByTestId('tries')).not.toBeInTheDocument();
      expect(button('Generate a name')).not.toHaveAttribute('aria-disabled');
    });

    it('offers no Keep for the word that is already in the name because it was asked for', async () => {
      const { lists } = renderPage();
      await fireEvent.click(showButton());
      const words = [
        { text: 'Quiet', keepable: true, included: false },
        { text: 'Wolves', keepable: true, included: true },
      ];
      await lists.last().answer([], [{ name: 'Quiet Wolves', words }]);
      expect(
        within(entries()[0])
          .getAllByRole('button', { name: /^Keep/ })
          .map((b) => b.textContent?.trim()),
      ).toEqual(['Keep Quiet']);
    });

    it('says what Keep does, only when a name has it', async () => {
      const { lists } = renderPage();
      const hint = 'Keep makes a new list with that word.';
      await show(lists, ['Pale Rust']);
      expect(list()).toHaveTextContent(hint);

      await fireEvent.click(showButton());
      const words = [
        { text: 'Sugar', keepable: false, included: false },
        { text: 'Rush', keepable: false, included: false },
      ];
      await lists.last().answer([], [{ name: 'Sugar Rush', words }]);
      expect(list()).toHaveTextContent('Some may be taken already: Check finds out.');
      expect(list()).not.toHaveTextContent(hint);
    });

    it('moves the focus to the heading when the list asked for by Keep arrives', async () => {
      const { lists } = renderPage();
      await show(lists, ['Pale Rust']);
      const keep = button('Keep Rust');
      keep.focus();
      await fireEvent.click(keep);
      expect(keep).toHaveFocus();

      await lists.last().answer(['Quiet Rust']);
      const heading = within(list()).getByRole('heading', { level: 2 });
      await waitFor(() => expect(heading).toHaveFocus());
      expect(heading).toHaveAttribute('tabindex', '-1');
      expect(announcement()).toHaveTextContent('1 name, not checked yet.');
    });

    it('leaves the focus on "Show many names", and on Keep when the request fails', async () => {
      const { lists } = renderPage();
      showButton().focus();
      await show(lists, ['Pale Rust']);
      expect(showButton()).toHaveFocus();

      const keep = button('Keep Rust');
      keep.focus();
      await fireEvent.click(keep);
      await lists.last().fail(new TypeError('failed'));
      await tick();
      expect(keep).toHaveFocus();
    });

    it('scrolls back to where the page was, once the list is there again', async () => {
      const first = renderPage();
      await show(first.lists, ['Pale Rust']);
      vi.stubGlobal('scrollY', 1635);
      const taken = structuredClone(first.component.capture());
      first.unmount();

      let namesThen = 0;
      const scrollTo = vi.fn(() => {
        namesThen = screen.queryAllByTestId('name').length;
      });
      vi.stubGlobal('scrollTo', scrollTo);
      const { component } = renderPage();
      component.restore(taken);
      await waitFor(() => expect(scrollTo).toHaveBeenCalledExactlyOnceWith(0, 1635));
      expect(namesThen).toBe(1);
    });

    it('brings the ideas and lengths back with the list, so that the page is as high', async () => {
      const first = renderPage();
      await screen.findByRole('radio', { name: 'Short' });
      await show(first.lists, ['Pale Rust']);
      const taken = structuredClone(first.component.capture());
      first.unmount();

      const never = () => new Promise<never>(() => {});
      const { component } = renderPage({ loadIdeas: never, loadLevels: never });
      component.restore(taken);
      await tick();
      expect(screen.getByRole('option', { name: /Clash/ })).toBeInTheDocument();
      expect(screen.getByRole('radio', { name: 'Short' })).toBeEnabled();
      expect(picker()).toBeEnabled();
    });
  });
});
