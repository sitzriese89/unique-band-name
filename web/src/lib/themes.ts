// The looks a visitor can choose (ADR-57). A theme is one stylesheet, `static/themes/<id>.css`,
// with its fonts, and one entry here. The first entry is the default and has no stylesheet.

export interface Theme {
  /** Stored in the browser and set as `<html data-theme>`. Lowercase letters, digits, `-`. */
  id: string;
  /** Short English UI text for the switcher. */
  name: string;
  scheme: 'light' | 'dark';
  /** The colour of the browser around the page: the theme's `--color-ink`. */
  color?: string;
}

export const THEMES: readonly Theme[] = [
  { id: 'classic', name: 'Classic', scheme: 'dark' },
  { id: 'metal', name: 'Metal', scheme: 'dark', color: '#1b1a1a' },
  { id: 'rock', name: 'Rock', scheme: 'light', color: '#80c9bc' },
  { id: 'pop', name: 'Pop', scheme: 'dark', color: '#531dc8' },
  { id: 'jazz', name: 'Jazz', scheme: 'light', color: '#faf6e9' },
  { id: 'hiphop', name: 'Hip-hop', scheme: 'light', color: '#c9ced3' },
];

/** The ids with a stylesheet, for the script of `app.html`. */
export const bootIds = () =>
  THEMES.slice(1)
    .map((theme) => theme.id)
    .join(' ');
