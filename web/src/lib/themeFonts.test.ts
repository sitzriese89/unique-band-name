// Every font a theme names is there to be served (ADR-57).
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { themeFonts } from '../../theme-fonts.ts';
import { THEMES } from './themes';

describe.each(THEMES.slice(1))('the fonts of $name', ({ id }) => {
  const css = readFileSync(`static/themes/${id}.css`, 'utf8');
  const urls = [...css.matchAll(/url\('([^']+)'\)/g)].map(([, url]) => url);

  it('come from this site: a file of the theme or an @fontsource package', () => {
    expect(urls.length).toBeGreaterThan(0);
    const fonts = themeFonts();
    const missing = urls.filter((url) => {
      const source = fonts.get(url);
      return source ? !existsSync(source) : !existsSync(`static/themes/${url}`);
    });
    expect(missing).toEqual([]);
  });

  it('come with the licence of each package', () => {
    const licences = [...themeFonts()].filter(([path]) => path.endsWith('/LICENSE'));
    expect(licences.every(([, source]) => existsSync(source))).toBe(true);
    expect(readdirSync('static/themes')).toContain(`${id}.css`);
  });
});
