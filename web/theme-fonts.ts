// The fonts of the themes that come from npm (ADR-57). A theme's stylesheet in `static/themes/`
// points at them as `fontsource/<package>/<file>` (`fontsource-variable/…` for a variable font);
// only the files named there are served and built, each package with its licence.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import type { Plugin } from 'vite';

const themes = join(import.meta.dirname, 'static/themes');
const modules = join(import.meta.dirname, 'node_modules');

/** The files the themes ask for, by their path under `/themes/`, with where they come from. */
export function themeFonts(): Map<string, string> {
  const files = new Map<string, string>();
  for (const sheet of readdirSync(themes).filter((name) => name.endsWith('.css'))) {
    const css = readFileSync(join(themes, sheet), 'utf8');
    for (const [, path, kind, name, file] of css.matchAll(
      /url\('((fontsource(?:-variable)?)\/([a-z0-9-]+)\/([a-z0-9-]+\.woff2))'\)/g,
    )) {
      files.set(path, join(modules, `@${kind}`, name, 'files', file));
      files.set(`${kind}/${name}/LICENSE`, join(modules, `@${kind}`, name, 'LICENSE'));
    }
  }
  return files;
}

export function themeFontsPlugin(): Plugin {
  return {
    name: 'theme-fonts',
    configureServer(server) {
      server.middlewares.use('/themes', (request, response, next) => {
        const file = themeFonts().get((request.url ?? '').slice(1).split('?')[0]);
        if (!file) return next();
        response.setHeader('Content-Type', file.endsWith('.woff2') ? 'font/woff2' : 'text/plain');
        response.end(readFileSync(file));
      });
    },
    generateBundle() {
      if (this.environment.name !== 'client') return;
      for (const [path, file] of themeFonts()) {
        this.emitFile({ type: 'asset', fileName: `themes/${path}`, source: readFileSync(file) });
      }
    },
  };
}
