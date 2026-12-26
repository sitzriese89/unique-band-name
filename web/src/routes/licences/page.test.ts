import { render, screen, within } from '@testing-library/svelte';
import { readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { fontLicences } from '../../../font-licences.ts';
import Page from './+page.svelte';

const box = (name: string) => {
  const heading = screen.getByRole('heading', { name });
  return within(heading.closest('li') as HTMLElement);
};

describe('/licences', () => {
  it('names each font with its use, its copyright and a link to the whole licence', () => {
    render(Page);
    const coiny = box('Coiny');
    expect(coiny.getByText('Logos')).toBeInTheDocument();
    expect(coiny.getByText(/^Copyright 2015 Marcelo Magalhaes/)).toBeInTheDocument();
    expect(coiny.getByRole('link', { name: 'Licence of Coiny' })).toHaveAttribute(
      'href',
      '/font-licences/coiny.txt',
    );
    // One font in two places is one entry.
    expect(box('Shrikhand').getByText('Theme Rock, Logos')).toBeInTheDocument();
    expect(box('Anton').getByText('Theme Classic, Logos')).toBeInTheDocument();
    expect(box('Tour Dagger').getByText(/^Drawn for this site/)).toBeInTheDocument();
  });

  it('has every font that is in the repository or named by a stylesheet', () => {
    const fonts = fontLicences();
    const names = fonts.map(({ name }) => name.toLowerCase().replaceAll(' ', ''));
    for (const folder of readdirSync('../crates/logo/fonts')) expect(names).toContain(folder);
    const own = readdirSync('static/themes/fonts').filter((file) => file.endsWith('.woff2'));
    for (const file of own) {
      expect(names).toContain(file.replace(/(-ext)?\.woff2$/, '').replaceAll('-', ''));
    }
    const styles = readdirSync('static/themes').filter((file) => file.endsWith('.css'));
    const sheets = styles.map((file) => readFileSync(`static/themes/${file}`, 'utf8')).join();
    for (const [, id] of sheets.matchAll(/fontsource(?:-variable)?\/([a-z0-9-]+)\//g)) {
      expect(names).toContain(id.replaceAll('-', ''));
    }
    expect(names).toContain('inter');
  });

  it('gives the text of an open font licence for each but the own one', () => {
    for (const { name, text, copyright } of fontLicences()) {
      if (name === 'Tour Dagger') continue;
      expect(text, name).toContain('SIL OPEN FONT LICENSE Version 1.1');
      expect(copyright, name).toMatch(/^(Copyright|©) [^\n]+$/);
      expect(text?.startsWith(`\uFEFF${copyright}\n`), name).toBe(true);
    }
  });
});
