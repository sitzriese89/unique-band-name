/** The longest name the API accepts (SPEC §7). */
export const MAX_NAME_LENGTH = 100;

/**
 * The shareable result URL for a name: `/check/<slug>`, where the slug is the trimmed name
 * URL-encoded as typed (SPEC §6.1), e.g. `Black Bird` → `/check/Black%20Bird`.
 */
export function checkPath(name: string): string {
  return `/check/${encodeURIComponent(name.trim())}`;
}
