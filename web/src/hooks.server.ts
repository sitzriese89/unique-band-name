// Runs when the page is built (and by the dev server): the site itself is static (ADR-1).
import { bootIds } from '#lib/themes.ts';
import type { Handle } from '@sveltejs/kit/hooks';

/** Puts the list of themes into the script of app.html (ADR-57). */
export const handle: Handle = ({ event, resolve }) =>
  resolve(event, { transformPageChunk: ({ html }) => html.replace('%themes%', bootIds()) });
