// "Save" wherever a name is shown, and the number in the header (SPEC §6.6, ADR-55).
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { GenerateAttempt, ListedName } from './api';
import CheckPage from './CheckPage.svelte';
import { fixtures } from './fixtures';
import type { GenerateHandlers } from './generate';
import GeneratePage from './GeneratePage.svelte';
import { SHORTLIST_KEY, SHORTLIST_LIMIT, shortlist } from './shortlist.svelte';
import SiteHeader from './SiteHeader.svelte';

const entry = (name: string): ListedName => ({
  name,
  words: name.split(' ').map((text) => ({ text, keepable: true, included: false })),
});

const button = (name: string) => screen.getByRole('button', { name });
const noButton = (name: string) => screen.queryByRole('button', { name });
const save = (name: string) => button(`Save ${name}`);
const saved = (name: string) => button(`Saved ${name}, press to remove`);
const press = async (element: HTMLElement) => {
  await fireEvent.click(element);
  await tick();
};

function page(list = ['Pale Rust', 'Quiet Moon']) {
  let stream!: GenerateHandlers;
  let names = list;
  const view = render(GeneratePage, {
    open: (_, handlers) => {
      stream = handlers;
      return () => {};
    },
    loadNames: async () => names.map(entry),
    loadCheck: async () => fixtures.greenFull,
    loadIdeas: async () => [],
    loadLevels: async () => [],
  });
  return {
    ...view,
    async showNames(next = names) {
      names = next;
      await press(button('Show many names'));
      await tick();
    },
    async generate(tries: string[], found: string | null) {
      await press(button('Generate a name'));
      tries.forEach((query, index) =>
        stream.onattempt({
          index,
          query,
          key: query.toLowerCase(),
          result: { ...fixtures.greenFull, query },
          words: entry(query).words,
        } as GenerateAttempt),
      );
      stream.ondone({ name: found });
      await tick();
    },
  };
}

beforeEach(() => vi.stubGlobal('scrollTo', vi.fn()));
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('Save in the list', () => {
  it('saves the name of its box, says so, and removes it on a second press', async () => {
    const { showNames } = page();
    await showNames();
    expect(save('Pale Rust')).toHaveTextContent('Save');
    await press(save('Pale Rust'));
    expect(shortlist.names).toEqual(['Pale Rust']);
    expect(saved('Pale Rust')).toHaveTextContent('Saved');
    await press(saved('Pale Rust'));
    expect(shortlist.names).toEqual([]);
    expect(save('Pale Rust')).toHaveTextContent('Save');
  });

  it('saves the changed name of a box, not the generated one', async () => {
    const { showNames } = page();
    await showNames();
    await press(button('Edit Pale Rust'));
    const field = screen.getByRole('textbox', { name: 'New name for Pale Rust' });
    await fireEvent.input(field, { target: { value: 'Pale Dust' } });
    await fireEvent.submit(field.closest('form')!);
    await tick();
    await press(save('Pale Dust'));
    expect(shortlist.names).toEqual(['Pale Dust']);
    await press(button('Undo: back to Pale Rust'));
    expect(save('Pale Rust')).toBeInTheDocument();
  });

  it('keeps what is saved through a new list', async () => {
    const { showNames } = page();
    await showNames();
    await press(save('Pale Rust'));
    await showNames(['Soft Iron']);
    expect(shortlist.names).toEqual(['Pale Rust']);
    await showNames(['pale rust']);
    expect(saved('pale rust')).toBeInTheDocument();
  });

  it('says that the list is full, and saves nothing', async () => {
    for (let i = 0; i < SHORTLIST_LIMIT; i++) shortlist.save(`Name ${i}`);
    const { showNames } = page();
    await showNames();
    expect(screen.queryByTestId('save-note')).toBeNull();
    await press(save('Pale Rust'));
    expect(screen.getByTestId('save-note')).toHaveTextContent(
      `Your shortlist is full (${SHORTLIST_LIMIT} names). Remove one to save this name.`,
    );
    expect(shortlist.names).toHaveLength(SHORTLIST_LIMIT);
    expect(save('Pale Rust')).toBeInTheDocument();

    // One note, at the button pressed last.
    await press(save('Quiet Moon'));
    expect(screen.getAllByTestId('save-note')).toHaveLength(1);

    shortlist.remove('Name 0');
    await tick();
    expect(screen.queryByTestId('save-note')).toBeNull();
  });

  it('says that the name is not stored, when the browser stores nothing', async () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('full', 'QuotaExceededError');
    });
    const { showNames } = page();
    await showNames();
    await press(save('Pale Rust'));
    expect(saved('Pale Rust')).toBeInTheDocument();
    expect(screen.getByTestId('save-note')).toHaveTextContent(
      'Not stored in this browser: your shortlist is lost when you close or reload the page.',
    );
  });

  it('points to the shortlist when the stored one cannot be read', async () => {
    localStorage.setItem(SHORTLIST_KEY, 'nonsense');
    shortlist.open();
    const { showNames } = page();
    await showNames();
    await press(save('Pale Rust'));
    expect(within(screen.getByTestId('save-note')).getByRole('link')).toHaveAttribute(
      'href',
      '/shortlist',
    );
    expect(localStorage.getItem(SHORTLIST_KEY)).toBe('nonsense');
  });
});

describe('Save on a generated name', () => {
  it('is on each try and on the found name, which agree', async () => {
    const { generate } = page();
    await generate(['Pale Rust', 'Quiet Moon'], 'Quiet Moon');
    const tries = screen.getAllByTestId('try');
    const found = screen.getByTestId('found');
    await press(within(tries[0]).getByRole('button', { name: 'Save Pale Rust' }));
    await press(within(found).getByRole('button', { name: 'Save Quiet Moon' }));
    expect(shortlist.names).toEqual(['Pale Rust', 'Quiet Moon']);
    expect(
      within(tries[1]).getByRole('button', { name: 'Saved Quiet Moon, press to remove' }),
    ).toBeInTheDocument();
  });
});

describe('Save on a result page', () => {
  it.each([
    ['a checked name', fixtures.redFull],
    ['a name no source could check', fixtures.none],
  ])('saves %s as the page shows it', async (_, result) => {
    render(CheckPage, {
      name: result.query,
      navigate: vi.fn(),
      load: async () => result,
      url: () => 'http://localhost/check/x',
    });
    await press(await screen.findByRole('button', { name: `Save ${result.query}` }));
    expect(shortlist.names).toEqual([result.query]);
    await press(saved(result.query));
    expect(shortlist.names).toEqual([]);
  });

  it('has no Save while the check runs', () => {
    render(CheckPage, {
      name: 'Pale Rust',
      navigate: vi.fn(),
      load: () => new Promise<never>(() => {}),
    });
    expect(noButton('Save Pale Rust')).toBeNull();
  });
});

describe('the header', () => {
  const link = (name: string) => screen.getByRole('link', { name });

  it('links to the shortlist with the number of names', async () => {
    render(SiteHeader);
    expect(link('Shortlist')).toHaveAttribute('href', '/shortlist');
    shortlist.save('A');
    await tick();
    expect(link('Shortlist, 1 name')).toBeInTheDocument();
    shortlist.save('B');
    await tick();
    expect(link('Shortlist, 2 names')).toHaveTextContent('2');
    shortlist.clear();
    await tick();
    expect(link('Shortlist')).toBeInTheDocument();
  });

  it('keeps room for the number, so that the header does not jump', async () => {
    render(SiteHeader);
    const badge = screen.getByTestId('shortlist-count');
    expect(badge).toHaveClass('invisible');
    shortlist.save('A');
    await tick();
    expect(screen.getByTestId('shortlist-count')).toBe(badge);
    expect(badge).not.toHaveClass('invisible');
  });
});
