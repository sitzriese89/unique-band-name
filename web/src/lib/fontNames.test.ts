// No font of the pages and themes with a reserved name is shipped changed (ADR-59). The logo
// styles' fonts have their own test, `crates/logo/tests/licences.rs`.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { importedSheets } from '../../font-licences.ts';
import { fontRecords } from '../../font-records.ts';
import { themeFonts } from '../../theme-fonts.ts';

const [COPYRIGHT, FAMILY, FULL_NAME, POSTSCRIPT_NAME, LICENCE, TYPOGRAPHIC_FAMILY] = [
  0, 1, 4, 6, 13, 16,
];

/**
 * The files from npm have lost their licence record, where alone a font may reserve a name
 * (Coiny does). So the published file of each was read, with its `OFL.txt` (github.com/google/fonts
 * at d50d12f). A new package is read in the same way before it is added here.
 */
const READ_AS_PUBLISHED = [
  'anton',
  'archivo-narrow',
  'b612',
  'besley',
  'chakra-petch',
  'inter',
  'outfit',
  'shrikhand',
  'stix-two-text',
];

/**
 * The fonts that reserve a name which is not their own, so they may be changed: our renamed one,
 * and STIX Two Text, whose published `OFL.txt` reserves the name of another font.
 */
const ANOTHER_NAME: Record<string, string> = {
  'Bandstand Hand': 'Petaluma',
  'STIX Two Text': 'TM Math',
};

interface Font {
  records: Map<number, string>;
  bytes: Buffer;
  licence: string;
  /** The `@fontsource` package the file is from. */
  from?: string;
}

/** What stands in a licence before its terms, which explain what a reserved name is. */
const head = (licence: string) => licence.split('This Font Software is licensed')[0];

/**
 * Whether a text reserves a name. Righteous has a carriage return between "Reserved" and "Font",
 * which a terminal hides, so it reads there as "ReservedFont Name"; both are read.
 */
const reserves = (text: string) =>
  /(?<!\bno )reserved ?font ?name/i.test(text.replace(/\s+/g, ' '));

const squashed = (text: string) => text.replace(/\s+/g, '').toLowerCase();

/** The script that fetches the fonts shipped whole has the hashes of the published files. */
const published = (bytes: Buffer) =>
  readFileSync('../tools/letters/theme_fonts.py', 'utf8').includes(
    createHash('sha256').update(bytes).digest('hex'),
  );

/** What is wrong with shipping this file. */
function fault({ records, bytes, licence, from }: Font): string | undefined {
  const [family] = (records.get(TYPOGRAPHIC_FAMILY) ?? records.get(FAMILY) ?? '').split('\n');
  const copyright = records.get(COPYRIGHT);
  if (!family || !copyright) return 'it has lost its name or its copyright line';
  const reserving = [head(licence), copyright, head(records.get(LICENCE) ?? '')].filter(reserves);
  if ((reserving.length > 0 || family in ANOTHER_NAME) && !published(bytes)) {
    const other = squashed(ANOTHER_NAME[family] ?? '');
    const names = [FAMILY, FULL_NAME, POSTSCRIPT_NAME, TYPOGRAPHIC_FAMILY];
    const carries = names.some((kind) => squashed(records.get(kind) ?? '').includes(other));
    if (!other || carries || !reserving.every((text) => squashed(text).includes(other))) {
      return 'it has a reserved name and is neither the published file nor under another name';
    }
  }
  if (from && !records.has(LICENCE) && !READ_AS_PUBLISHED.includes(from)) {
    return 'it has lost its licence record, and the published file was not read';
  }
}

const read = (path: string) => readFileSync(path, 'utf8');

function font(path: string, licence: string, from?: string): [string, Font] {
  const bytes = readFileSync(path);
  return [path, { records: fontRecords(bytes), bytes, licence, from }];
}

/** The files in `static/themes/fonts/`, each with its `OFL.txt` if it has one. */
function ownFonts() {
  const folder = 'static/themes/fonts';
  return readdirSync(folder)
    .filter((file) => !file.endsWith('.txt'))
    .map((file) => {
      const licence = `${folder}/${file.replace(/(-ext)?\.\w+$/, '')}-OFL.txt`;
      return font(`${folder}/${file}`, existsSync(licence) ? read(licence) : '');
    });
}

/** The files from npm that the themes' stylesheets name. */
function fontsOfThemes() {
  const files = themeFonts();
  return [...files]
    .filter(([path]) => !path.endsWith('/LICENSE'))
    .map(([path, file]) => {
      const [kind, name] = path.split('/');
      return font(file, read(files.get(`${kind}/${name}/LICENSE`)!), name);
    });
}

/** The files from npm that the pages import: every one their stylesheets name. */
function fontsOfPages() {
  return importedSheets('src').flatMap((path) => {
    const [scope, name, sheet = 'index'] = path.split('/');
    const folder = `node_modules/${scope}/${name}`;
    const css = read(`${folder}/${sheet.replace(/\.css$/, '')}.css`);
    return [...css.matchAll(/url\(\.\/(files\/[^)]+)\)/g)].map(([, file]) =>
      font(`${folder}/${file}`, read(`${folder}/LICENSE`), name),
    );
  });
}

describe('the fonts of the pages and the themes', () => {
  it.each([
    ['own', ownFonts],
    ['themes', fontsOfThemes],
    ['pages', fontsOfPages],
  ])('%s: none with a reserved name is shipped changed', (_, list) => {
    const fonts = list();
    expect(fonts.length).toBeGreaterThan(0);
    const faults = fonts.flatMap(([path, one]) => {
      const wrong = fault(one);
      return wrong ? [`${path.replace(/.*node_modules[\\/]/, '')}: ${wrong}`] : [];
    });
    expect(faults).toEqual([]);
  });
});

describe('the rule for a reserved name', () => {
  const reserved =
    'it has a reserved name and is neither the published file nor under another name';
  const of = (family: string, copyright: string, from?: string): Font => ({
    records: new Map([
      [COPYRIGHT, copyright],
      [FAMILY, family],
    ]),
    bytes: Buffer.from('not a published file'),
    licence: '',
    from,
  });

  it('reads a reservation in each spelling', () => {
    for (const line of [
      'with Reserved Font Name "A".',
      'with ReservedFont Name "Righteous"',
      'with Reserved\rFont Name "Righteous"',
      'with reserved fontname ‘B’',
      'with Reserved\nFont Names "C" and "D".',
    ]) {
      expect(reserves(`Copyright 2020 E, ${line}`), line).toBe(true);
    }
    expect(reserves('Copyright 2020 E, with no Reserved Font Name.')).toBe(false);
    const terms = 'Copyright 2020 E\nThis Font Software is licensed … Reserved Font Name';
    expect(reserves(head(terms))).toBe(false);
  });

  it('allows the published file whole, and no other', () => {
    const bytes = readFileSync('static/themes/fonts/righteous.ttf');
    const licence = read('static/themes/fonts/righteous-OFL.txt');
    const records = fontRecords(bytes);
    expect(records.get(COPYRIGHT)).toMatch(/Reserved\rFont Name "Righteous"/);
    expect(fault({ records, bytes, licence })).toBeUndefined();
    const changed = Buffer.from(bytes);
    changed[changed.length - 1] ^= 1;
    expect(fault({ records, bytes: changed, licence })).toBe(reserved);
  });

  it('allows a changed font only under another name', () => {
    const petaluma = 'Copyright 2018 S, with Reserved Font Name "Petaluma".';
    expect(fault(of('Bandstand Hand', petaluma))).toBeUndefined();
    expect(fault(of('Petaluma Script', petaluma))).toBe(reserved);
    // A name that is not on the list, or one more reservation, is for a person to read.
    expect(fault(of('Another Hand', petaluma))).toBe(reserved);
    expect(fault(of('Bandstand Hand', 'with Reserved Font Name "Bandstand"'))).toBe(reserved);
    expect(fault(of('Source Serif 4', 'with Reserved Font Name ‘Source’.'))).toBe(reserved);
  });

  it('wants the published file read for a package without a licence record', () => {
    expect(fault(of('New Face', 'Copyright 2020 N', 'new-face'))).toBe(
      'it has lost its licence record, and the published file was not read',
    );
  });
});
