// The script in app.html that puts the stored theme there before the first paint (ADR-57).
import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import { bootIds, THEMES } from './themes';
import { THEME_KEY } from './theme.svelte';

const template = readFileSync('src/app.html', 'utf8');
const script = /<script>([\s\S]*?)<\/script>/
  .exec(template)![1]
  .replace('%themes%', bootIds())
  .replace('%sveltekit.version%', '123');

function boot(stored: () => string | null) {
  const root = { dataset: {} as Record<string, string> };
  const write = vi.fn<(html: string) => void>();
  const getItem = vi.fn((key: string) => (key === THEME_KEY ? stored() : null));
  new Function('document', 'localStorage', script)({ documentElement: root, write }, { getItem });
  return { root, written: write.mock.calls.join('') };
}

describe('the script of app.html', () => {
  it('knows every theme but the default', () => {
    expect(bootIds().split(' ')).toEqual(THEMES.slice(1).map((t) => t.id));
  });

  it('asks for the stored theme in the head, so the first paint waits for it', () => {
    const { root, written } = boot(() => 'metal');
    expect(root.dataset.theme).toBe('metal');
    expect(written).toContain('href="/themes/metal.css?v=123"');
    expect(written).toContain('data-theme-css="metal"');
    expect(written).toContain('onerror=');
    expect(template.indexOf('%sveltekit.head%')).toBeLessThan(template.indexOf('<script>'));
    expect(template.indexOf('<script>')).toBeLessThan(template.indexOf('</head>'));
  });

  it.each([null, 'classic', 'disco', 'met', 'metal" onload="x'])('does nothing for %j', (id) => {
    const { root, written } = boot(() => id);
    expect(root.dataset).toEqual({});
    expect(written).toBe('');
  });

  it('does nothing, without an error, if storage throws', () => {
    const { written } = boot(() => {
      throw new DOMException('no', 'SecurityError');
    });
    expect(written).toBe('');
  });
});
