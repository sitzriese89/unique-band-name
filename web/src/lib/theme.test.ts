// The chosen theme (ADR-57): kept in the browser, shown once its stylesheet has loaded.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { THEME_KEY, ThemeState } from './theme.svelte';

const root = document.documentElement;
const link = () => document.querySelector<HTMLLinkElement>('link[data-theme-css]');
const themeColor = () =>
  document.querySelector('meta[name="theme-color"]')?.getAttribute('content');
// jsdom loads no stylesheet: the test says how the request ended.
const loads = () => link()!.dispatchEvent(new Event('load'));
const failsToLoad = () => link()!.dispatchEvent(new Event('error'));

const state = () => new ThemeState(() => localStorage);

async function chosen(theme: ThemeState, id: string) {
  const done = theme.choose(id);
  loads();
  return done;
}

const storageThrows = (method: 'getItem' | 'setItem') =>
  vi.spyOn(Storage.prototype, method).mockImplementation(() => {
    throw new DOMException('no', 'SecurityError');
  });

const otherTab = (key: string | null) => window.dispatchEvent(new StorageEvent('storage', { key }));

let themes: ThemeState[] = [];
const open = () => {
  const theme = state();
  themes.push(theme);
  return theme;
};

beforeEach(() => (themes = []));
afterEach(() => {
  themes.forEach((theme) => theme.close());
  vi.restoreAllMocks();
  localStorage.clear();
  root.removeAttribute('data-theme');
  document.head.innerHTML = '';
});

describe('Classic', () => {
  it('is the default and loads nothing', async () => {
    const theme = open();
    await theme.open();
    expect(theme.current).toBe('classic');
    expect(root).not.toHaveAttribute('data-theme');
    expect(link()).toBeNull();
    expect(themeColor()).toBeUndefined();
  });

  it('takes a theme away again', async () => {
    const theme = open();
    await chosen(theme, 'metal');
    await theme.choose('classic');
    expect(root).not.toHaveAttribute('data-theme');
    expect(link()).toBeNull();
    expect(themeColor()).toBeUndefined();
    expect(localStorage.getItem(THEME_KEY)).toBe('classic');
  });
});

describe('choosing a theme', () => {
  it('shows it once its stylesheet is there, and keeps only its id', async () => {
    const theme = open();
    const done = theme.choose('metal');
    expect(link()!.getAttribute('href')).toMatch(/^\/themes\/metal\.css\?v=.+/);
    expect(root).not.toHaveAttribute('data-theme');
    loads();
    expect(await done).toBe('shown');
    expect(theme.current).toBe('metal');
    expect(root).toHaveAttribute('data-theme', 'metal');
    expect(themeColor()).toBe('#1b1a1a');
    expect(localStorage.getItem(THEME_KEY)).toBe('metal');
    expect(localStorage.length).toBe(1);
  });

  it('is there again after a reload', async () => {
    localStorage.setItem(THEME_KEY, 'metal');
    const theme = open();
    const done = theme.open();
    loads();
    await done;
    expect(theme.current).toBe('metal');
    expect(root).toHaveAttribute('data-theme', 'metal');
  });

  it('takes the stylesheet the page was loaded with', async () => {
    localStorage.setItem(THEME_KEY, 'metal');
    root.dataset.theme = 'metal';
    document.head.innerHTML = '<link rel="stylesheet" data-theme-css="metal" href="/x.css">';
    const theme = open();
    const done = theme.open();
    expect(document.querySelectorAll('link')).toHaveLength(1);
    loads();
    await done;
    expect(theme.current).toBe('metal');
  });

  it('lets the latest choice win over a slower one', async () => {
    const theme = open();
    const slow = theme.choose('metal');
    const first = link()!;
    await theme.choose('classic');
    first.dispatchEvent(new Event('load'));
    expect(await slow).toBe('replaced');
    expect(theme.current).toBe('classic');
    expect(root).not.toHaveAttribute('data-theme');
    expect(localStorage.getItem(THEME_KEY)).toBe('classic');
  });
});

describe('what can go wrong', () => {
  it.each(['disco', '', 'METAL', '../metal'])('takes the unknown id %j for Classic', async (id) => {
    localStorage.setItem(THEME_KEY, id);
    root.dataset.theme = id;
    const theme = open();
    await theme.open();
    expect(theme.current).toBe('classic');
    expect(root).not.toHaveAttribute('data-theme');
    expect(link()).toBeNull();
  });

  it('starts with Classic if the browser stores nothing, and still switches', async () => {
    storageThrows('getItem');
    storageThrows('setItem');
    const theme = open();
    await theme.open();
    expect(theme.current).toBe('classic');
    await chosen(theme, 'metal');
    expect(root).toHaveAttribute('data-theme', 'metal');
  });

  it('switches if there is no storage at all', async () => {
    const theme = new ThemeState(() => {
      throw new DOMException('no', 'SecurityError');
    });
    themes.push(theme);
    await theme.open();
    await chosen(theme, 'metal');
    expect(theme.current).toBe('metal');
  });

  it('stays as it was if the stylesheet fails to load', async () => {
    const theme = open();
    const done = theme.choose('metal');
    failsToLoad();
    expect(await done).toBe('failed');
    expect(theme.current).toBe('classic');
    expect(root).not.toHaveAttribute('data-theme');
    expect(link()).toBeNull();
    expect(localStorage.getItem(THEME_KEY)).toBeNull();
  });

  it('keeps the stored theme for the next load if it fails at the start', async () => {
    localStorage.setItem(THEME_KEY, 'metal');
    root.dataset.theme = 'metal';
    const theme = open();
    const done = theme.open();
    failsToLoad();
    await done;
    expect(root).not.toHaveAttribute('data-theme');
    expect(localStorage.getItem(THEME_KEY)).toBe('metal');
  });
});

describe('two tabs', () => {
  it('follows the choice made in the other one', async () => {
    const theme = open();
    await theme.open();
    localStorage.setItem(THEME_KEY, 'metal');
    otherTab(THEME_KEY);
    loads();
    await vi.waitFor(() => expect(theme.current).toBe('metal'));

    localStorage.clear();
    otherTab(null);
    await vi.waitFor(() => expect(theme.current).toBe('classic'));
  });

  it('ignores what else the other one stores', async () => {
    const theme = open();
    await theme.open();
    localStorage.setItem(THEME_KEY, 'metal');
    otherTab('ubn.shortlist');
    expect(link()).toBeNull();
  });
});
