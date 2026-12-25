/** The longest name the API accepts (SPEC §7). */
export const MAX_NAME_LENGTH = 100;

/**
 * The shareable result URL for a name: `/check/<slug>`, where the slug is the trimmed name
 * URL-encoded as typed (SPEC §6.1), e.g. `Black Bird` → `/check/Black%20Bird`.
 */
export function checkPath(name: string): string {
  return `/check/${checkSlug(name)}`;
}

/** The slug of a name's result URL: the trimmed name, URL-encoded (`Black%20Bird`). */
export function checkSlug(name: string): string {
  return encodeURIComponent(name.trim());
}

/** The logo page for a name (SPEC §6.7): `/logo?name=Black%20Bird`, after `/logo`. */
export function logoNameQuery(name: string): string {
  return `?name=${encodeURIComponent(name.trim())}`;
}

/**
 * The shareable compare URL for some names: `/compare?names=a,b,c`, each name trimmed and
 * URL-encoded, blank ones left out (SPEC §6.4). Names can't contain commas (SPEC §7.2).
 */
export function comparePath(names: string[]): string {
  const list = names.map((name) => name.trim()).filter((name) => name !== '');
  return `/compare?names=${list.map((name) => encodeURIComponent(name)).join(',')}`;
}

/**
 * The names of a compare URL's `names` parameter (already URL-decoded): split at commas,
 * trimmed, blank entries left out, as the server reads them (SPEC §7.2).
 */
export function compareNames(param: string | null): string[] {
  if (param === null) return [];
  return param
    .split(',')
    .map((name) => name.trim())
    .filter((name) => name !== '');
}
