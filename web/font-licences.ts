// The licences of every font the site ships, for the page `/licences` (ADR-59): Classic's fonts,
// those of the themes (ADR-57) and those the logo styles are drawn with. The list is read from
// what is built in, so a new font is on the page by itself, and one without a licence stops the
// build. The page imports the list as `virtual:font-licences`; the texts are served beside it.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { basename, join } from 'node:path';
import type { Plugin } from 'vite';
import { themeFonts } from './theme-fonts.ts';
import { THEMES } from './src/lib/themes.ts';

export interface FontLicence {
  name: string;
  /** Where the site uses the font, such as "Theme Rock". */
  uses: string[];
  /** The copyright lines; none for a font drawn for this site. */
  copyright?: string;
  /** The address of the whole licence. */
  url?: string;
}

/** With the whole text, and the file it is from. */
interface Source extends FontLicence {
  file?: string;
  text?: string;
}

const packages = join(import.meta.dirname, 'node_modules');
const own = join(import.meta.dirname, 'static/themes/fonts');
const logos = join(import.meta.dirname, '../crates/logo/fonts');
const ADDRESS = '/font-licences/';

/**
 * The package of this font leaves out what its published `OFL.txt` says after the holders: the
 * name it reserves, which is not its own. This is the published line.
 */
const PUBLISHED_LINES: Record<string, string> = {
  'STIX Two Text':
    'Copyright 2001-2021 The STIX Fonts Project Authors (https://github.com/stipub/stixfonts), with Reserved Font Name "TM Math". STIX Fonts™ is a trademark of The Institute of Electrical and Electronics Engineers, Inc.',
};

const read = (...path: string[]) => readFileSync(join(...path), 'utf8');
/** `deck-display` as "Deck Display". */
const titled = (id: string) =>
  id.replace(/(^|-)([a-z])/g, (_, __, c) => ` ${c.toUpperCase()}`).trim();

function fromPackage(path: string, use: string): Source {
  const { family } = JSON.parse(read(packages, path, 'metadata.json'));
  return { name: family, uses: [use], file: join(packages, path, 'LICENSE') };
}

/** What the code and stylesheets of a folder import from `@fontsource`, its tests aside. */
export function importedSheets(folder: string): string[] {
  const sheets = new Set<string>();
  for (const file of readdirSync(folder, { recursive: true, encoding: 'utf8' })) {
    if (!/\.(svelte|ts|css)$/.test(file) || /\.test\.ts$/.test(file)) continue;
    for (const [, path] of read(folder, file).matchAll(
      /['"`(]\s*(@fontsource(?:-variable)?\/[a-z0-9-]+(?:\/[a-z0-9.-]+)?)/g,
    )) {
      sheets.add(path);
    }
  }
  return [...sheets];
}

/** The packages of those imports. */
export function importedFonts(folder: string): string[] {
  const names = importedSheets(folder).map((path) => path.split('/', 2).join('/'));
  return [...new Set(names)];
}

function sources(): Source[] {
  const found: Source[] = [];
  // What the app itself imports is there whatever the theme, for Classic.
  for (const path of importedFonts(join(import.meta.dirname, 'src'))) {
    found.push(fromPackage(path, 'Theme Classic'));
  }
  for (const { id, name } of THEMES.slice(1)) {
    const css = read(import.meta.dirname, `static/themes/${id}.css`);
    for (const [path] of themeFonts()) {
      if (path.endsWith('/LICENSE') && css.includes(path.replace('LICENSE', ''))) {
        found.push(fromPackage(`@${path.replace('/LICENSE', '')}`, `Theme ${name}`));
      }
    }
    for (const [, font] of css.matchAll(/url\('fonts\/([a-z-]+?)(?:-ext)?\.(?:woff2|ttf)'\)/g)) {
      const file = join(own, `${font}-OFL.txt`);
      // Tour Dagger is drawn for this site and has its licence (tools/letters).
      const mine = font === 'tour-dagger';
      found.push({ name: titled(font), uses: [`Theme ${name}`], file: mine ? undefined : file });
    }
  }
  for (const folder of readdirSync(logos)) {
    const font = readdirSync(join(logos, folder)).find((file) => file.endsWith('.ttf')) ?? folder;
    const name = basename(font)
      .replace(/[-.].*/, '')
      .replace(/([a-z])([A-Z])/g, '$1 $2');
    found.push({ name, uses: ['Logos'], file: join(logos, folder, 'OFL.txt') });
  }
  return found;
}

/** Every font once, by name, with the text of its licence. */
export function fontLicences(from: Source[] = sources()): Source[] {
  const byName = new Map<string, Source>();
  for (const source of from) {
    // Also for a font that is on the list already: each copy needs its licence.
    if (source.file && !existsSync(source.file)) {
      throw new Error(`${source.name} has no licence: ${source.file}`);
    }
    const known = byName.get(source.name);
    if (known) {
      if (!known.uses.includes(source.uses[0])) known.uses.push(source.uses[0]);
      continue;
    }
    if (source.file) {
      const text = readFileSync(source.file, 'utf8');
      const terms = text.indexOf('This Font Software is licensed');
      if (terms < 0) throw new Error(`the licence of ${source.name} has no terms`);
      // The packages repeat the line for each file of the family.
      const line = text.slice(0, terms).replace(/\s+/g, ' ').trim();
      source.copyright = PUBLISHED_LINES[source.name] ?? line.split(/ \S+\.ttf: /)[0];
      // The mark at the start tells a browser that the file is UTF-8.
      source.text = `\uFEFF${source.copyright}\n\n${text.slice(terms)}`;
      source.url = `${ADDRESS}${source.name.toLowerCase().replaceAll(' ', '-')}.txt`;
    }
    byName.set(source.name, source);
  }
  return [...byName.values()].sort((a, b) => a.name.localeCompare(b.name, 'en'));
}

const MODULE = 'virtual:font-licences';

export function fontLicencesPlugin(): Plugin {
  return {
    name: 'font-licences',
    resolveId: (id) => (id === MODULE ? `\0${MODULE}` : undefined),
    load(id) {
      if (id !== `\0${MODULE}`) return;
      const list = fontLicences().map(({ name, uses, copyright, url }) => ({
        name,
        uses,
        copyright,
        url,
      }));
      return `export default ${JSON.stringify(list)};`;
    },
    configureServer(server) {
      server.middlewares.use((request, response, next) => {
        const text = fontLicences().find(({ url }) => url && url === request.url)?.text;
        if (!text) return next();
        response.setHeader('Content-Type', 'text/plain; charset=utf-8');
        response.end(text);
      });
    },
    generateBundle() {
      if (this.environment.name !== 'client') return;
      for (const { url, text } of fontLicences()) {
        if (url && text) this.emitFile({ type: 'asset', fileName: url.slice(1), source: text });
      }
    },
  };
}
