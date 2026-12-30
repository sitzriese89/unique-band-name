import { render, screen, within } from '@testing-library/svelte';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { fontLicences, importedFonts } from '../../../font-licences.ts';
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

  it('shows the copyright line of each theme font as it was published', () => {
    render(Page);
    // Righteous from its own `OFL.txt`; a browser shows the line break of the rest as a space.
    const righteous = box('Righteous');
    expect(righteous.getByText('Theme Pop')).toBeInTheDocument();
    expect(righteous.getByText(/with Reserved Font Names "Righteous"$/)).toBeInTheDocument();
    const stix = box('STIX Two Text');
    expect(stix.getByText('Theme Jazz')).toBeInTheDocument();
    expect(stix.getByText(/with Reserved Font Name "TM Math"/)).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Source Serif 4' })).not.toBeInTheDocument();
  });

  it('has every font that is in the repository or named by a stylesheet', () => {
    const fonts = fontLicences();
    const names = fonts.map(({ name }) => name.toLowerCase().replaceAll(' ', ''));
    for (const folder of readdirSync('../crates/logo/fonts')) expect(names).toContain(folder);
    const own = readdirSync('static/themes/fonts').filter((file) => !file.endsWith('.txt'));
    for (const file of own) {
      expect(names).toContain(file.replace(/(-ext)?\.(woff2|ttf)$/, '').replaceAll('-', ''));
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

  it('stops for a font without its licence, also one that is on the list already', () => {
    const file = '../crates/logo/fonts/anton/OFL.txt';
    const anton = { name: 'Anton', uses: ['Theme Classic'], file };
    const copy = { name: 'Anton', uses: ['Logos'], file: '../crates/logo/fonts/none/OFL.txt' };
    expect(fontLicences([anton])).toHaveLength(1);
    expect(() => fontLicences([{ ...anton }, copy])).toThrow('Anton has no licence');
  });

  it('finds an imported font in any file and with any quotes', () => {
    const folder = mkdtempSync(join(tmpdir(), 'fonts-'));
    try {
      mkdirSync(join(folder, 'lib'));
      writeFileSync(join(folder, 'a.css'), '@import "@fontsource/one/400.css";');
      writeFileSync(join(folder, 'lib/b.ts'), "import '@fontsource-variable/two';");
      writeFileSync(join(folder, 'lib/C.svelte'), 'import "@fontsource/three";');
      writeFileSync(join(folder, 'lib/b.test.ts'), "import '@fontsource/four';");
      expect(importedFonts(folder).toSorted()).toEqual([
        '@fontsource-variable/two',
        '@fontsource/one',
        '@fontsource/three',
      ]);
    } finally {
      rmSync(folder, { recursive: true });
    }
  });
});
