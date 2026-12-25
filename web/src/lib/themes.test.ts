// The tokens of every look, read from the stylesheets themselves (ADR-57): each theme defines
// what it has to, and every pair of colours that is used has enough contrast (WCAG 2.x).
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { THEMES } from './themes';

type Tokens = Map<string, string>;
type Rule = { selector: string; body: string };

/** The style rules of a stylesheet, those in `@media` included, and no other at-rule. */
function rules(css: string): Rule[] {
  // Comments and strings out, so that no brace or semicolon inside them counts.
  const bare = css.replace(/\/\*[\s\S]*?\*\/|"[^"]*"|'[^'\n]*'/g, (part) =>
    part.startsWith('/*') ? '' : part.replace(/[{};]/g, '_'),
  );
  return [...bare.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .map(([, selector, body]) => ({ selector: selector.trim().replace(/\s+/g, ' '), body }))
    .filter(({ selector }) => !selector.startsWith('@font-face'));
}

const declarations = (body: string): Tokens =>
  new Map(
    [...body.matchAll(/(--[\w-]+|color-scheme)\s*:\s*([^;]+);/g)].map(([, name, value]) => [
      name,
      value.trim(),
    ]),
  );

/** `tokens` with every `var()` replaced, as the browser computes them on one element. */
function computed(tokens: Tokens, inherited: Tokens = new Map()): Tokens {
  const out: Tokens = new Map(inherited);
  const resolve = (value: string): string =>
    value.replace(/var\((--[\w-]+)\)/g, (_, name: string) => {
      const own = tokens.get(name);
      return own === undefined ? (inherited.get(name) ?? '') : resolve(own);
    });
  for (const [name, value] of tokens) out.set(name, resolve(value));
  return out;
}

const appCss = readFileSync('src/app.css', 'utf8');
const classic = declarations(/@theme static \{([\s\S]*?)\n\}/.exec(appCss)![1]);
const themes = THEMES.slice(1);
const file = (id: string) => `static/themes/${id}.css`;
const sheet = (id: string) => rules(readFileSync(file(id), 'utf8'));
const root = (id: string) => `[data-theme='${id}']`;
/**
 * The parts where a theme may give colours new values, with what is checked there: boxes and
 * notes take every pair, the others those that are used in them.
 */
const PARTS = {
  box: ':is(.ui-box, .ui-note)',
  field: ':is(.ui-box, .ui-note) .ui-field',
  button: ':is(.ui-box, .ui-note) .ui-button',
  edges: ':is(.ui-header, .ui-footer)',
};

const own = (id: string, selector: string) =>
  declarations(
    sheet(id)
      .filter((rule) => rule.selector === selector)
      .map((rule) => rule.body)
      .join(''),
  );

/** The computed tokens on the page and in each part; a part inside a box inherits the box's. */
function tokensOf(id: string) {
  const set = (selector: string) =>
    id === THEMES[0].id ? new Map<string, string>() : own(id, selector);
  const page = computed(new Map([...classic, ...set(root(id))]));
  const part = (name: keyof typeof PARTS, parent: Tokens) =>
    computed(set(`${root(id)} ${PARTS[name]}`), parent);
  const box = part('box', page);
  return {
    page,
    box,
    field: part('field', box),
    button: part('button', box),
    edges: part('edges', page),
  };
}

const rgb = (hex: string) => {
  const match = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!match) throw new Error(`Not a #rrggbb colour: "${hex}"`);
  return [0, 2, 4].map((i) => parseInt(match[1].slice(i, i + 2), 16) / 255);
};
const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const luminance = (hex: string) => {
  const [r, g, b] = rgb(hex).map(linear);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a: string, b: string) => {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
};
/** A colour in OKLab, where equal distances look about equally different. */
function oklab(hex: string) {
  const [r, g, b] = rgb(hex).map(linear);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

/** Text, then borders and rings: foreground, background, and what WCAG asks of the pair. */
type Pair = [string, string, number];
const TEXT = 4.5;
const EDGE = 3;
const VERDICTS = ['verdict-green', 'verdict-amber', 'verdict-red'];

function pairs(tokens: Tokens, ground: 'ink' | 'box'): Pair[] {
  const t = (name: string) => tokens.get(`--color-${name}`)!;
  // What is behind a part that has no fill of its own.
  const under = (name: string): string => (t(name) === 'transparent' ? under('ink') : t(name));
  const bg = under(ground);
  const or = (fill: string) => (t(fill) === 'transparent' ? bg : t(fill));
  // `currentColor` around a choice: the text of the label, chosen or not.
  const around = (text: string) =>
    t('choice-focus') === 'currentColor' ? t(text) : t('choice-focus');
  return [
    // Text on the page or in a box. The red is that of error messages and marks.
    ...['paper', 'muted', 'faint', 'accent', 'verdict-red-text'].map((name): Pair => [
      t(name),
      bg,
      TEXT,
    ]),
    [t('link-hover'), or('link-hover-fill'), TEXT],
    // Fields and choices.
    [t('paper'), t('surface'), TEXT],
    [t('faint'), t('surface'), TEXT],
    [t('paper'), under('ink'), TEXT],
    [t('line-strong'), bg, EDGE],
    [t('line-strong'), t('surface'), EDGE],
    [t('field-invalid'), bg, EDGE],
    [t('focus'), bg, EDGE],
    [t('focus'), t('surface'), EDGE],
    [t('on-chosen'), or('chosen'), TEXT],
    [t('chosen-line'), bg, EDGE],
    [around('paper'), bg, EDGE],
    [around('on-chosen'), bg, EDGE],
    // Buttons.
    [t('on-button'), t('button'), TEXT],
    [t('on-button-hover'), t('button-hover'), TEXT],
    [t('on-hover'), or('hover-fill'), TEXT],
    [t('hover-line'), bg, EDGE],
    // Text and icon on each verdict fill.
    ...VERDICTS.map((name): Pair => [t('on-verdict'), t(name), TEXT]),
  ];
}

/** The pairs of a field or a button on a box, and of the header and footer. */
function partPairs(tokens: Tokens, part: 'field' | 'button' | 'edges'): Pair[] {
  const t = (name: string) => tokens.get(`--color-${name}`)!;
  const on = (bg: string, names: string[], needed: number): Pair[] =>
    names.map((name) => [t(name), t(bg), needed]);
  if (part === 'field') {
    return [
      ...on('surface', ['paper', 'faint'], TEXT),
      ...on('surface', ['field-invalid', 'focus'], EDGE),
    ];
  }
  if (part === 'button') return on('surface', ['paper', 'on-hover'], TEXT);
  return [
    ...on('ink', ['paper', 'muted', 'faint', 'accent', 'link-hover'], TEXT),
    ...on('surface', ['paper'], TEXT),
    ...on('ink', ['line-strong', 'focus'], EDGE),
  ];
}

/** `--theme-x` with `--theme-on-x`: a fill of the theme's own and the text on it. */
function ownPairs(tokens: Tokens): Pair[] {
  return [...tokens]
    .filter(([name]) => name.startsWith('--theme-on-'))
    .map(([name, fg]) => [fg, tokens.get(name.replace('--theme-on-', '--theme-'))!, TEXT]);
}

const poor = (checked: Pair[]) =>
  checked
    .map(([fg, bg, needed]) => ({ fg, bg, needed, ratio: contrast(fg, bg) }))
    .filter(({ ratio, needed }) => ratio < needed);

describe('the list of themes', () => {
  it('has a stylesheet for every theme but Classic, and no other', () => {
    expect(themes.every((theme) => existsSync(file(theme.id)))).toBe(true);
    const files = readdirSync('static/themes').filter((name) => name.endsWith('.css'));
    expect(files.sort()).toEqual(themes.map((theme) => `${theme.id}.css`).sort());
  });
});

describe.each(themes)('the theme $name', ({ id, scheme, color }) => {
  it('defines every token it has to', () => {
    const tokens = own(id, root(id));
    const required = [...classic.keys()].filter((name) => name.startsWith('--color-'));
    required.push('--font-display', '--font-sans');
    expect(required.filter((name) => !tokens.has(name))).toEqual([]);
  });

  it('defines no token the site does not have', () => {
    const unknown = sheet(id)
      .flatMap((rule) => [...declarations(rule.body).keys()])
      .filter((name) => name.startsWith('--') && !name.startsWith('--theme-'))
      .filter((name) => !classic.has(name));
    expect(unknown).toEqual([]);
  });

  it('touches nothing unless it is chosen', () => {
    const loose = sheet(id)
      .filter((rule) => !/^(from|to|\d+%)/.test(rule.selector))
      .filter((rule) =>
        rule.selector.split(/,(?![^(]*\))/).some((s) => !s.trim().startsWith(root(id))),
      );
    expect(loose.map((rule) => rule.selector)).toEqual([]);
  });

  it('sets colours again only where the contrast is checked', () => {
    const allowed = [root(id), ...Object.values(PARTS).map((part) => `${root(id)} ${part}`)];
    const elsewhere = sheet(id)
      .filter((rule) => !allowed.includes(rule.selector))
      .filter((rule) => [...declarations(rule.body).keys()].some((n) => n.startsWith('--color-')))
      // Only the colour of a box's own border, which carries no text.
      .filter(
        (rule) => ![...declarations(rule.body).keys()].every((n) => n === '--color-box-line'),
      );
    expect(elsewhere.map((rule) => rule.selector)).toEqual([]);
  });

  it('says whether it is light or dark, and the colour of the browser around it', () => {
    const tokens = own(id, root(id));
    expect(tokens.get('color-scheme')).toBe(scheme);
    expect(tokens.get('--color-ink')).toBe(color);
    expect(luminance(color!) < 0.18 ? 'dark' : 'light').toBe(scheme);
  });
});

describe.each(THEMES)('the colours of $name', ({ id }) => {
  const { page, box, field, button, edges } = tokensOf(id);

  it.each([
    ['on the page', page, 'ink'],
    ['in a box', box, 'box'],
  ] as const)('have enough contrast %s', (_, tokens, ground) => {
    expect(poor(pairs(tokens, ground))).toEqual([]);
  });

  it.each([
    ['in a field on a box', field, 'field'],
    ['on a button on a box', button, 'button'],
    ['in the header and footer', edges, 'edges'],
  ] as const)('have enough contrast %s', (_, tokens, part) => {
    // Without colours of its own the part has those of what it is on.
    if (tokens.get('--color-surface') === page.get('--color-surface')) return;
    expect(poor(partPairs(tokens, part))).toEqual([]);
  });

  it("have enough contrast on fills of the theme's own", () => {
    expect(poor(ownPairs(page))).toEqual([]);
  });

  it('keep the verdicts green, amber and red, and clearly apart from the accent', () => {
    for (const tokens of [page, box]) {
      const hue = (name: string) => {
        const [, a, b] = oklab(tokens.get(`--color-${name}`)!);
        return ((Math.atan2(b, a) * 180) / Math.PI + 360) % 360;
      };
      expect(hue('verdict-green')).toBeGreaterThan(130);
      expect(hue('verdict-green')).toBeLessThan(175);
      expect(hue('verdict-amber')).toBeGreaterThan(55);
      expect(hue('verdict-amber')).toBeLessThan(95);
      expect(hue('verdict-red')).toBeGreaterThan(15);
      expect(hue('verdict-red')).toBeLessThan(40);
      for (const verdict of VERDICTS) {
        for (const other of ['accent', 'button']) {
          const [a, b] = [verdict, other].map((n) => oklab(tokens.get(`--color-${n}`)!));
          expect(Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2])).toBeGreaterThan(0.1);
        }
      }
    }
  });
});
