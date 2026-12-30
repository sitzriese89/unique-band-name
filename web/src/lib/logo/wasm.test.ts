// The built engine draws what the crate draws natively: the logos pinned by the tests of
// `crates/logo`. `pnpm test` builds it first; without it this is skipped, except in CI.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { instantiate } from './wasm';

const file = join(import.meta.dirname, 'engine.wasm');
const golden = join(import.meta.dirname, '../../../../crates/logo/tests/golden/morra.svg');

/** FNV-1a, as `crates/logo/tests/logo.rs` pins long SVGs. */
function print(text: string): bigint {
  let hash = 0xcbf29ce484222325n;
  for (const byte of new TextEncoder().encode(text)) {
    hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  }
  return hash;
}

const fonts = join(import.meta.dirname, '../../../../crates/logo/fonts');
/** Reads a font as the worker loads it. */
const readFont = vi.fn(async (id: string) => {
  const name = readdirSync(join(fonts, id)).find((entry) => entry.endsWith('.ttf'));
  return new Uint8Array(readFileSync(join(fonts, id, name ?? '')));
});

describe.skipIf(!existsSync(file) && !process.env.CI)('the built engine', () => {
  let engine: Awaited<ReturnType<typeof instantiate>>;
  beforeAll(async () => {
    engine = await instantiate(readFileSync(file), readFont);
  });

  const svg = async (name: string, seed: number, slider: number, style = 'groove') => {
    const drawing = await engine.draw({ name, style, seed, slider });
    if (drawing.kind !== 'logo') throw new Error(drawing.kind);
    return drawing.svg;
  };

  it('has the styles of the crate', () => {
    expect(engine.styles()).toEqual([
      { id: 'groove', name: 'Groove' },
      { id: 'bat-wing', name: 'Bat wing' },
      { id: 'splinter', name: 'Splinter' },
      { id: 'spearhead', name: 'Spearhead' },
      { id: 'rot', name: 'Rot' },
      { id: 'shards', name: 'Shards' },
      { id: 'claw', name: 'Claw' },
      { id: 'tree', name: 'Tree' },
      { id: 'tree-roots', name: 'Tree roots' },
      { id: 'cut', name: 'Cut' },
      { id: 'stack', name: 'Stack' },
      { id: 'script', name: 'Script' },
      { id: 'paper', name: 'Paper' },
      { id: 'bubble', name: 'Bubble' },
      { id: 'badge', name: 'Badge' },
    ]);
  });

  it('gives the same SVG as the crate does natively', async () => {
    expect(await svg('Morra', 1, 0.5)).toBe(readFileSync(golden, 'utf8').trimEnd());
    expect(print(await svg('Mörk Tånd', 7, 0))).toBe(0xc178b62fcf09e957n);
    expect(print(await svg('Café Größe', 2, 0.5))).toBe(0x57e5316e5a7d110en);
    expect(print(await svg('Fall & Rise of the 1000 Suns', 3, 1))).toBe(0x39d8012baa7e9d1en);
  });

  it('draws a metal logo as the crate does natively', async () => {
    const name = 'Fall & Rise of the 1000 Suns';
    expect(print(await svg(name, 3, 0.75, 'spearhead'))).toBe(0x069f07d40ba0f126n);
    expect(readFont).not.toHaveBeenCalled();
  });

  it('draws every build of Cut as the crate does natively', async () => {
    const pinned: [string, number, number, bigint][] = [
      ['Mörk Tånd', 0, 0.5, 0xca07f5055d4f7321n],
      ['Pale Hammer', 1, 0.5, 0x0f917bbff3de2a23n],
      ['Fracture of the Aeon', 2, 1, 0x35c8119ba2cd56ben],
      ['Morra', 3, 0, 0xc25f3b4b4d2c801fn],
      ['Children of the Long Night', 4, 0.5, 0x478ee4c97dd9c59fn],
      ['1666 & Æsir', 5, 1, 0x8a85cb7ea54e56e3n],
    ];
    for (const [name, seed, slider, expected] of pinned) {
      expect(print(await svg(name, seed, slider, 'cut'))).toBe(expected);
    }
    expect(readFont).not.toHaveBeenCalled();
  });

  it('draws the styles from fonts as the crate does, and loads a font once, when needed', async () => {
    const long = 'Fall & Rise of the 1000 Suns';
    expect(print(await svg('Morra', 0, 0.5, 'stack'))).toBe(0x0da9c3e6d0a848dbn);
    expect(readFont.mock.calls).toEqual([['anton']]);
    expect(print(await svg('Café Größe', 0, 0.5, 'script'))).toBe(0x905b12c60b7515c7n);
    expect(print(await svg('Mörk Tånd', 2, 0.5, 'paper'))).toBe(0x88ebdb898df9385an);
    expect(print(await svg(long, 1, 1, 'bubble'))).toBe(0x9f0148d48c397cden);
    const loaded = readFont.mock.calls.map(([id]) => id);
    expect(loaded.toSorted()).toEqual(['anton', 'bevan', 'coiny', 'delagothicone', 'oleoscript']);
  });

  it('fails when a font does not load, and draws once it does', async () => {
    const request = { name: 'Morra', style: 'bubble', seed: 0, slider: 0.5 };
    readFont.mockRejectedValueOnce(new Error('offline'));
    await expect(engine.draw(request)).rejects.toThrow('offline');
    readFont.mockResolvedValueOnce(new Uint8Array(20));
    await expect(engine.draw(request)).rejects.toThrow('bagelfatone');
    expect(await engine.draw(request)).toMatchObject({ kind: 'logo' });
  });

  it('draws a badge, woven, mirrored and with an emblem, as the crate does natively', async () => {
    expect(print(await svg('Mörk Tånd', 0, 0.5, 'badge'))).toBe(0x01f4bd7f19f3d19bn);
    expect(print(await svg('Mörk Tånd', 1, 0.5, 'badge'))).toBe(0x409db65ef725a257n);
    expect(print(await svg('Café Fox', 0, 0.5, 'badge'))).toBe(0xb47dd1fa03514b45n);
  });

  it('says why it cannot draw a name, and goes on drawing', async () => {
    const kind = (name: string) => engine.draw({ name, style: 'groove', seed: 0, slider: 0.5 });
    expect(await kind('  ')).toEqual({ kind: 'empty' });
    expect(await kind('a'.repeat(101))).toEqual({ kind: 'too-long' });
    expect(await kind('MoЯ')).toEqual({ kind: 'missing-letter', letter: 'Я' });
    expect(await kind('Morra')).toMatchObject({ kind: 'logo' });
    await expect(engine.draw({ name: 'a', style: 'thorn', seed: 0, slider: 0 })).rejects.toThrow(
      'thorn',
    );
  });

  it('refuses names and number codes, also when asked for files', async () => {
    const ask = (name: string, style: string) => ({ name, style, seed: 0, slider: 0.5 });
    expect(await engine.draw(ask('Dead/Nazis', 'paper'))).toEqual({
      kind: 'refused',
      part: 'Nazis',
    });
    expect(await engine.draw(ask('14/88', 'groove'))).toEqual({ kind: 'refused', part: '14/88' });
    expect(await engine.draw(ask('Class of 88', 'shards'))).toEqual({
      kind: 'refused-number',
      number: '88',
    });
    expect(await engine.draw(ask('Class of 88', 'groove'))).toMatchObject({ kind: 'logo' });
    await expect(engine.files(ask('Sieg Heil', 'groove'))).rejects.toThrow();
    await expect(engine.files(ask('Class of 88', 'tree'))).rejects.toThrow();
  });

  it('refuses "Lynch" before a group of people, for logos and files', async () => {
    const ask = (name: string) => ({ name, style: 'groove', seed: 0, slider: 0.5 });
    expect(await engine.draw(ask('Lynch all the Jews'))).toEqual({
      kind: 'refused',
      part: 'Lynch all the Jews',
    });
    await expect(engine.files(ask('Lynch all the Jews'))).rejects.toThrow();
    expect(await engine.draw(ask('David Lynch'))).toMatchObject({ kind: 'logo' });
    expect(await engine.draw(ask('Lynch Mob'))).toMatchObject({ kind: 'logo' });
  });

  /** A file of the engine as a document: XML that is not well-formed fails. */
  function parsed(svg: string) {
    const root = new DOMParser().parseFromString(svg, 'image/svg+xml').documentElement;
    expect(root.nodeName).toBe('svg');
    return root;
  }

  it('gives files with a title, a size and nothing but shapes', async () => {
    const request = { name: 'Rock & Roll', style: 'tree', seed: 3, slider: 0.5 };
    const files = await engine.files(request);
    const drawing = await engine.draw(request);
    if (drawing.kind !== 'logo') throw new Error(drawing.kind);
    expect(files).toMatchObject({ width: drawing.width, height: drawing.height, thin: false });

    for (const svg of [...Object.values(files.logo), ...Object.values(files.mark)]) {
      const root = parsed(svg);
      expect([...root.children].map((child) => child.nodeName).slice(0, 2)).toEqual([
        'title',
        'desc',
      ]);
      expect(root.querySelector('title')?.textContent).toBe('Rock & Roll');
      expect([...root.children].slice(2).every((child) => child.nodeName === 'path')).toBe(true);
      expect(root.querySelectorAll('*')).toHaveLength(root.children.length);
      const size = [root.getAttribute('width'), root.getAttribute('height')];
      expect(root.getAttribute('viewBox')).toBe(`0 0 ${size.join(' ')}`);
    }
    const fill = (svg: string) => parsed(svg).querySelector('path')!.getAttribute('fill');
    expect(fill(files.logo.black)).toBe('#000000');
    expect(fill(files.logo.white)).toBe('#ffffff');
    expect(fill(files.mark.colour)).toMatch(/^#(?!000000|ffffff)[0-9a-f]{6}$/);
    const mark = parsed(files.mark.black);
    expect(mark.getAttribute('width')).toBe(mark.getAttribute('height'));
  });

  it('gives files of a name of marks and digits', async () => {
    for (const name of ['1349', '!!!', '24-7', '...']) {
      const files = await engine.files({ name, style: 'groove', seed: 0, slider: 0.5 });
      expect(parsed(files.logo.colour).querySelector('title')?.textContent).toBe(name);
      expect(parsed(files.mark.black).querySelectorAll('path').length).toBeGreaterThan(0);
    }
  });

  it('has no files of a name it cannot draw', async () => {
    const files = engine.files({ name: 'A<B', style: 'groove', seed: 0, slider: 0.5 });
    await expect(files).rejects.toThrow();
  });

  it('is at most 600 KB compressed, with every font', async () => {
    const files = [new Uint8Array(readFileSync(file))];
    for (const id of readdirSync(fonts)) files.push(await readFont(id));
    const sizes = files.map((bytes) => gzipSync(bytes).length);
    expect(sizes.reduce((a, b) => a + b)).toBeLessThanOrEqual(600_000);
  });
});
