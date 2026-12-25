// The built engine draws what the crate draws natively: the logos pinned by the tests of
// `crates/logo`. `pnpm test` builds it first; without it this is skipped, except in CI.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { beforeAll, describe, expect, it } from 'vitest';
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

describe.skipIf(!existsSync(file) && !process.env.CI)('the built engine', () => {
  let engine: Awaited<ReturnType<typeof instantiate>>;
  beforeAll(async () => {
    engine = await instantiate(readFileSync(file));
  });

  const svg = (name: string, seed: number, slider: number) => {
    const drawing = engine.draw({ name, style: 'groove', seed, slider });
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
      { id: 'deep-roots', name: 'Deep roots' },
      { id: 'tree', name: 'Tree' },
      { id: 'tree-roots', name: 'Tree roots' },
    ]);
  });

  it('gives the same SVG as the crate does natively', () => {
    expect(svg('Morra', 1, 0.5)).toBe(readFileSync(golden, 'utf8').trimEnd());
    expect(print(svg('Mörk Tånd', 7, 0))).toBe(0xc178b62fcf09e957n);
    expect(print(svg('Café Größe', 2, 0.5))).toBe(0x57e5316e5a7d110en);
    expect(print(svg('Fall & Rise of the 1000 Suns', 3, 1))).toBe(0x39d8012baa7e9d1en);
  });

  it('draws a metal logo as the crate does natively', () => {
    const drawing = engine.draw({
      name: 'Fall & Rise of the 1000 Suns',
      style: 'spearhead',
      seed: 3,
      slider: 0.75,
    });
    if (drawing.kind !== 'logo') throw new Error(drawing.kind);
    expect(print(drawing.svg)).toBe(0x069f07d40ba0f126n);
  });

  it('says why it cannot draw a name, and goes on drawing', () => {
    const kind = (name: string) => engine.draw({ name, style: 'groove', seed: 0, slider: 0.5 });
    expect(kind('  ')).toEqual({ kind: 'empty' });
    expect(kind('a'.repeat(101))).toEqual({ kind: 'too-long' });
    expect(kind('MoЯ')).toEqual({ kind: 'missing-letter', letter: 'Я' });
    expect(kind('Morra')).toMatchObject({ kind: 'logo' });
    expect(() => engine.draw({ name: 'a', style: 'thorn', seed: 0, slider: 0 })).toThrow('thorn');
  });

  it('is at most 600 KB compressed', () => {
    expect(gzipSync(readFileSync(file)).length).toBeLessThanOrEqual(600_000);
  });
});
