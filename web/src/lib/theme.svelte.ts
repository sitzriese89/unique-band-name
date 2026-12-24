// The chosen theme (SPEC §9, ADR-57): its id is kept in `localStorage`, and its stylesheet is
// loaded only when it is chosen. The script in app.html does the first part of this before the
// first paint.
import { version } from '$app/env';
import { THEMES, type Theme } from './themes';

export const THEME_KEY = 'ubn.theme';

/** What became of a choice: `replaced` by a later one before its stylesheet was there. */
export type Shown = 'shown' | 'failed' | 'replaced';

const themeById = (id: string | null): Theme => THEMES.find((t) => t.id === id) ?? THEMES[0];

const stylesheets = () => document.querySelectorAll<HTMLLinkElement>('link[data-theme-css]');

/** Resolves once the stylesheet of the theme is there, `false` if it can't be had. */
function load(id: string): Promise<boolean> {
  let link = [...stylesheets()].find((l) => l.dataset.themeCss === id);
  if (link?.sheet) return Promise.resolve(true);
  if (!link) {
    link = document.createElement('link');
    link.rel = 'stylesheet';
    link.dataset.themeCss = id;
    link.href = `/themes/${id}.css?v=${version}`;
    document.head.append(link);
  }
  const wanted = link;
  return new Promise((resolve) => {
    wanted.addEventListener('load', () => resolve(true), { once: true });
    wanted.addEventListener(
      'error',
      () => {
        wanted.remove();
        resolve(false);
      },
      { once: true },
    );
  });
}

function show({ id, color }: Theme) {
  const root = document.documentElement;
  if (id === THEMES[0].id) delete root.dataset.theme;
  else root.dataset.theme = id;
  for (const link of stylesheets()) if (link.dataset.themeCss !== id) link.remove();

  let meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  if (!color) return meta?.remove();
  if (!meta) {
    meta = document.createElement('meta');
    meta.name = 'theme-color';
    document.head.append(meta);
  }
  meta.content = color;
}

export class ThemeState {
  /** The id of the look on screen. */
  current = $state(THEMES[0].id);

  #storage: () => Storage;
  #latest = 0;

  constructor(storage: () => Storage) {
    this.#storage = storage;
    globalThis.window?.addEventListener('storage', this.#onStorage);
  }

  /** Stops following other tabs. */
  close() {
    globalThis.window?.removeEventListener('storage', this.#onStorage);
  }

  /** Shows the stored theme. */
  async open(): Promise<void> {
    let id: string | null = null;
    try {
      id = this.#storage().getItem(THEME_KEY);
    } catch {
      // A browser that stores nothing gets the default.
    }
    const theme = themeById(id);
    // A failed load leaves the page as it was, and the stored choice for the next one.
    if ((await this.#apply(theme)) === 'failed') show(themeById(this.current));
  }

  /** Shows a theme and keeps it, if its stylesheet can be had. */
  async choose(id: string): Promise<Shown> {
    const theme = themeById(id);
    const shown = await this.#apply(theme);
    if (shown !== 'shown') return shown;
    try {
      this.#storage().setItem(THEME_KEY, theme.id);
    } catch {
      // Then it lasts as long as the page.
    }
    return shown;
  }

  async #apply(theme: Theme): Promise<Shown> {
    const request = ++this.#latest;
    const loaded = theme.id === THEMES[0].id || (await load(theme.id));
    if (request !== this.#latest) return 'replaced';
    if (!loaded) return 'failed';
    show(theme);
    this.current = theme.id;
    return 'shown';
  }

  // `null` is another tab clearing everything.
  #onStorage = (event: StorageEvent) => {
    if (event.key === THEME_KEY || event.key === null) this.open();
  };
}

/** The theme of this page. */
export const theme = new ThemeState(() => window.localStorage);
