import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { theme, THEME_KEY } from './theme.svelte';
import ThemeSwitcher from './ThemeSwitcher.svelte';

const select = () => screen.getByRole<HTMLSelectElement>('combobox', { name: 'Theme' });
const link = () => document.querySelector<HTMLLinkElement>('link[data-theme-css]')!;

afterEach(async () => {
  await theme.choose('classic');
  localStorage.clear();
});

describe('ThemeSwitcher', () => {
  it('is a native select, so the keyboard works it, with Classic chosen', () => {
    render(ThemeSwitcher);
    expect(select().tagName).toBe('SELECT');
    expect(select()).not.toHaveAttribute('tabindex');
    expect([...select().options].map((o) => o.text)).toEqual([
      'Classic',
      'Metal',
      'Rock',
      'Pop',
      'Jazz',
      'Hip-hop',
    ]);
    expect(select()).toHaveDisplayValue('Classic');
  });

  it('switches the theme and keeps the focus', async () => {
    render(ThemeSwitcher);
    select().focus();
    await fireEvent.change(select(), { target: { value: 'metal' } });
    link().dispatchEvent(new Event('load'));
    await vi.waitFor(() => expect(document.documentElement).toHaveAttribute('data-theme', 'metal'));
    expect(select()).toHaveDisplayValue('Metal');
    expect(select()).toHaveFocus();
    expect(localStorage.getItem(THEME_KEY)).toBe('metal');
  });

  it('goes back to the look on screen if the theme fails to load', async () => {
    render(ThemeSwitcher);
    await fireEvent.change(select(), { target: { value: 'metal' } });
    link().dispatchEvent(new Event('error'));
    await vi.waitFor(() => expect(select()).toHaveDisplayValue('Classic'));
  });

  it('shows the stored theme', async () => {
    localStorage.setItem(THEME_KEY, 'metal');
    const opened = theme.open();
    link().dispatchEvent(new Event('load'));
    await opened;
    render(ThemeSwitcher);
    expect(select()).toHaveDisplayValue('Metal');
  });
});
