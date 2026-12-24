// The shortlist page (`/shortlist`, SPEC §6.6, ADR-55).
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError, type CheckResult } from './api';
import { fixtures } from './fixtures';
import { SHORTLIST_KEY, shortlist } from './shortlist.svelte';
import ShortlistPage from './ShortlistPage.svelte';

function fakeChecks() {
  const requests: {
    answer: (result: CheckResult) => Promise<void>;
    fail: (error: unknown) => Promise<void>;
  }[] = [];
  const load = vi.fn((name: string) => {
    void name;
    let resolve!: (result: CheckResult) => void;
    let reject!: (error: unknown) => void;
    const promise = new Promise<CheckResult>((res, rej) => {
      resolve = res;
      reject = rej;
    });
    const settled = async () => {
      for (let i = 0; i < 4; i++) await tick();
    };
    requests.push({
      async answer(result) {
        resolve(result);
        await settled();
      },
      async fail(error) {
        reject(error);
        await settled();
      },
    });
    return promise;
  });
  return { load, requests, last: () => requests.at(-1)! };
}

function page(names: string[] = ['Pale Rust', 'Quiet Moon']) {
  for (const name of names) shortlist.save(name);
  const checks = fakeChecks();
  const navigate = vi.fn();
  const view = render(ShortlistPage, { load: checks.load, navigate });
  return { ...view, checks, navigate };
}

const button = (name: string | RegExp) => screen.getByRole('button', { name });
const noButton = (name: string | RegExp) => screen.queryByRole('button', { name });
const tickbox = (name: string) => screen.getByRole('checkbox', { name: `Compare ${name}` });
const entries = () => screen.queryAllByTestId('name');
const shown = () => entries().map((e) => within(e).getByRole('heading', { level: 2 }).textContent);
const compare = () => button(/^Compare/);
const said = () => screen.getByTestId('shortlist-announcement');
const press = async (element: HTMLElement) => {
  await fireEvent.click(element);
  await tick();
  await tick();
};
const many = (n: number) => Array.from({ length: n }, (_, i) => `Name ${i + 1}`);

beforeEach(() => vi.stubGlobal('scrollTo', vi.fn()));
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('the names', () => {
  it('lists them as saved, and checks none by itself', () => {
    const { checks } = page();
    expect(shown()).toEqual(['Pale Rust', 'Quiet Moon']);
    expect(checks.load).not.toHaveBeenCalled();
    expect(entries()[0]).toHaveTextContent('Not checked');
    expect(noButton('Edit Pale Rust')).toBeNull();
    expect(noButton('Keep Rust')).toBeNull();
    expect(noButton(/^Save/)).toBeNull();
  });

  it('checks a name in place, with More info, and stores no verdict', async () => {
    const { checks } = page();
    await press(button('Check Pale Rust'));
    expect(checks.load).toHaveBeenCalledExactlyOnceWith('Pale Rust');
    await checks.last().answer(fixtures.redFull);
    expect(entries()[0]).toHaveTextContent('Taken by a known band');
    const more = screen.getByRole('link', { name: 'More info about Pale Rust' });
    expect(more).toHaveAttribute('href', '/check/Pale%20Rust');
    expect(more).toHaveFocus();
    expect(said()).toHaveTextContent('Pale Rust: Taken by a known band.');
    expect(localStorage.getItem(SHORTLIST_KEY)).toBe(
      '{"version":1,"names":["Pale Rust","Quiet Moon"]}',
    );
  });

  it('shows why a saved name cannot be checked', async () => {
    const { checks } = page(['???']);
    await press(button('Check ???'));
    await checks.last().fail(new ApiError(400, 'bad_query', 'the name has no letters', null));
    expect(entries()[0]).toHaveTextContent('The name has no letters.');
    expect(screen.queryByRole('textbox')).toBeNull();
  });

  it('takes a name that every object has a property of', async () => {
    const { checks } = page(['constructor', '__proto__']);
    await press(button('Check constructor'));
    await checks.last().answer(fixtures.greenFull);
    expect(entries()[0]).toHaveTextContent('Likely free');
    expect(entries()[1]).toHaveTextContent('Not checked');
  });

  it('shares one wait after a refused check', async () => {
    vi.useFakeTimers();
    const { checks } = page();
    await press(button('Check Pale Rust'));
    await checks.last().fail(new ApiError(429, 'rate_limited', 'too many', 42));
    for (const held of [button('Check Quiet Moon'), button('Try to check Pale Rust again')]) {
      expect(held).toHaveAttribute('aria-disabled', 'true');
      expect(held).toHaveAccessibleDescription('Too many new checks — try again in 42 s.');
      await fireEvent.click(held);
    }
    expect(checks.load).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(42_000);
    expect(button('Check Quiet Moon')).not.toHaveAttribute('aria-disabled');
  });

  it('follows another tab', async () => {
    page();
    localStorage.setItem(SHORTLIST_KEY, '{"version":1,"names":["Quiet Moon","Soft Iron"]}');
    window.dispatchEvent(new StorageEvent('storage', { key: SHORTLIST_KEY }));
    await tick();
    expect(shown()).toEqual(['Quiet Moon', 'Soft Iron']);
  });
});

describe('removing', () => {
  it('leaves Undo in its place with the focus, and undoing brings the name back', async () => {
    page(['A', 'B', 'C']);
    await press(button('Remove B'));
    expect(shortlist.names).toEqual(['A', 'C']);
    expect(shown()).toEqual(['A', 'C']);
    const removed = screen.getByTestId('removed');
    expect(removed).toHaveTextContent('Removed B');
    expect(removed.previousElementSibling).toBe(entries()[0]);
    expect(button('Undo removing B')).toHaveFocus();
    expect(said()).toHaveTextContent('Removed B.');

    await press(button('Undo removing B'));
    expect(shown()).toEqual(['A', 'B', 'C']);
    expect(shortlist.names).toEqual(['A', 'B', 'C']);
    expect(screen.queryByTestId('removed')).toBeNull();
    expect(button('Remove B')).toHaveFocus();
  });

  it('can undo only the latest removal', async () => {
    page(['A', 'B', 'C']);
    await press(button('Remove A'));
    await press(button('Remove C'));
    expect(noButton('Undo removing A')).toBeNull();
    await press(button('Undo removing C'));
    expect(shown()).toEqual(['B', 'C']);
  });

  it('keeps the answer of a name that is removed and brought back', async () => {
    const { checks } = page(['A']);
    await press(button('Check A'));
    await checks.last().answer(fixtures.greenFull);
    await press(button('Remove A'));
    expect(screen.getByTestId('empty')).toBeInTheDocument();
    expect(button('Undo removing A')).toHaveFocus();
    await press(button('Undo removing A'));
    expect(entries()[0]).toHaveTextContent('Likely free');
  });

  it('removes all only after asking, in the page', async () => {
    page();
    await press(button('Remove all'));
    expect(shortlist.names).toHaveLength(2);
    expect(screen.getByTestId('confirm')).toHaveTextContent('Remove all 2 names?');
    expect(button('Cancel')).toHaveFocus();
    await press(button('Cancel'));
    expect(shortlist.names).toHaveLength(2);
    expect(button('Remove all')).toHaveFocus();

    await press(button('Remove all'));
    await press(button('Yes, remove all'));
    expect(shortlist.names).toEqual([]);
    expect(screen.getByRole('heading', { level: 1 })).toHaveFocus();
    expect(screen.getByTestId('empty')).toBeInTheDocument();
  });
});

describe('choosing names to compare', () => {
  it('has nothing to choose with no names, and links to the generator', () => {
    page([]);
    expect(screen.getByTestId('empty')).toHaveTextContent('No names saved yet.');
    expect(screen.getByRole('link', { name: 'Generate a name' })).toHaveAttribute(
      'href',
      '/generate',
    );
    expect(screen.queryByRole('checkbox')).toBeNull();
    expect(noButton(/^Compare/)).toBeNull();
    expect(noButton('Remove all')).toBeNull();
  });

  it('compares a single name, chosen from the start', async () => {
    const { navigate } = page(['AC/DC & Friends']);
    expect(tickbox('AC/DC & Friends')).toBeChecked();
    expect(compare()).toHaveTextContent('Compare 1 name');
    await press(compare());
    expect(navigate).toHaveBeenCalledExactlyOnceWith('/compare?names=AC%2FDC%20%26%20Friends');
  });

  it('chooses all of five, and compares those still chosen', async () => {
    const { navigate } = page(many(5));
    for (const name of many(5)) expect(tickbox(name)).toBeChecked();
    await press(tickbox('Name 2'));
    await press(compare());
    expect(navigate).toHaveBeenCalledWith('/compare?names=Name%201,Name%203,Name%204,Name%205');
  });

  it('chooses none of six, and explains the limit when a sixth is chosen', async () => {
    const { navigate } = page(many(6));
    for (const name of many(6)) expect(tickbox(name)).not.toBeChecked();
    for (const name of many(5)) await press(tickbox(name));
    expect(screen.queryByTestId('compare-note')).toBeNull();
    await press(tickbox('Name 6'));
    expect(tickbox('Name 6')).not.toBeChecked();
    const note = 'You can compare up to 5 names at once. Untick one to choose another.';
    expect(screen.getByTestId('compare-note')).toHaveTextContent(note);
    expect(said()).toHaveTextContent(note);
    await press(compare());
    expect(navigate.mock.calls[0][0]).not.toContain('Name%206');

    await press(tickbox('Name 1'));
    expect(screen.queryByTestId('compare-note')).toBeNull();
    await press(tickbox('Name 6'));
    expect(tickbox('Name 6')).toBeChecked();
  });

  it('asks for a name when none is chosen', async () => {
    const { navigate } = page(many(6));
    expect(compare()).toHaveAttribute('aria-disabled', 'true');
    await press(compare());
    expect(navigate).not.toHaveBeenCalled();
    expect(screen.getByTestId('compare-note')).toHaveTextContent('Tick at least one name.');
  });

  it('keeps the choice of a name that is removed and brought back', async () => {
    page(['A', 'B']);
    await press(button('Remove A'));
    expect(compare()).toHaveTextContent('Compare 1 name');
    await press(button('Undo removing A'));
    expect(tickbox('A')).toBeChecked();
  });

  it('cannot choose a name with a comma, which /compare would split', async () => {
    const { navigate } = page(['Earth, Wind & Fire', 'B']);
    expect(tickbox('Earth, Wind & Fire')).toBeDisabled();
    expect(tickbox('Earth, Wind & Fire')).not.toBeChecked();
    expect(tickbox('Earth, Wind & Fire')).toHaveAccessibleDescription(
      "Has a comma, so it can't be compared.",
    );
    await press(compare());
    expect(navigate).toHaveBeenCalledWith('/compare?names=B');
  });
});

describe('Back', () => {
  it('brings back answers and choices, asking for nothing', async () => {
    const first = page(many(6));
    await press(button('Check Name 2'));
    await first.checks.last().answer(fixtures.amberFull);
    await press(tickbox('Name 3'));
    const taken = JSON.parse(JSON.stringify(first.component.capture()));
    first.unmount();

    const checks = fakeChecks();
    const view = render(ShortlistPage, { load: checks.load, navigate: vi.fn() });
    view.component.restore(taken);
    await tick();
    await tick();
    expect(entries()[1]).toHaveTextContent('Used by small acts');
    expect(tickbox('Name 3')).toBeChecked();
    expect(tickbox('Name 2')).not.toBeChecked();
    expect(checks.load).not.toHaveBeenCalled();
    await vi.waitFor(() => expect(window.scrollTo).toHaveBeenCalled());
  });
});

describe('a browser that stores nothing', () => {
  it('says so, and works until the page is closed', async () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new DOMException('blocked', 'SecurityError');
    });
    shortlist.open();
    page();
    expect(screen.getByTestId('storage-note')).toHaveTextContent(
      "This browser isn't storing your shortlist: it is lost when you close or reload the page.",
    );
    await press(button('Remove Pale Rust'));
    expect(shown()).toEqual(['Quiet Moon']);
  });

  it('says that the stored list cannot be read, and discards it only when asked twice', async () => {
    localStorage.setItem(SHORTLIST_KEY, '{"version":9}');
    shortlist.open();
    page([]);
    expect(screen.getByTestId('storage-note')).toHaveTextContent("can't be read");
    await press(button('Discard the stored list'));
    expect(localStorage.getItem(SHORTLIST_KEY)).toBe('{"version":9}');
    await press(button('Cancel'));
    await press(button('Discard the stored list'));
    await press(button('Yes, discard it'));
    expect(screen.queryByTestId('storage-note')).toBeNull();
    expect(localStorage.getItem(SHORTLIST_KEY)).toBe('{"version":1,"names":[]}');
  });
});
