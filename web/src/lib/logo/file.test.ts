import { afterEach, describe, expect, it, vi } from 'vitest';
import { fileName, fitted, safeName, save, toPng } from './file';

describe('safeName', () => {
  it.each([
    ['Mörk Tånd', 'Mörk Tånd'],
    ['AC/DC', 'AC-DC'],
    ['a\\b:c*d?e"f<g>h|i', 'a-b-cdefgh-i'],
    ['Rock & Roll', 'Rock & Roll'],
    ['What? "No"', 'What No'],
    ['a * b', 'a b'],
    ['...And Oceans', 'And Oceans'],
    ['R.E.M.', 'R.E.M'],
    ['Go! ', 'Go!'],
    ['-rf', 'rf'],
    ['a\u0000b\u202Ec\u200Bd', 'abcd'],
    ['a\t\nb', 'a b'],
    // One character, however it was typed.
    ['Mo\u0308rk', 'Mörk'],
    ['CON', '_CON'],
    ['nul.fusion', '_nul.fusion'],
    ['Com1', '_Com1'],
    ['Con Artists', 'Con Artists'],
    ['Console', 'Console'],
    ['1349', '1349'],
    ['!!!', '!!!'],
    ['???', 'logo'],
    ['...', 'logo'],
    ['', 'logo'],
  ])('makes %j into %j', (name, safe) => {
    expect(safeName(name)).toBe(safe);
  });

  it('is short enough for a file system, also without a cut character', () => {
    expect(safeName('a'.repeat(100))).toHaveLength(50);
    expect(safeName('😀'.repeat(100))).toBe('😀'.repeat(50));
    expect(safeName(`${'a'.repeat(49)}. b`)).toBe('a'.repeat(49));
    const longest = fileName(
      { name: '😀'.repeat(100), style: 'Tree roots' },
      { mark: true, ink: 'colour', pixels: 512 },
    );
    expect(new TextEncoder().encode(longest).length).toBeLessThanOrEqual(255);
  });
});

describe('fileName', () => {
  it('says the name, the style and the variant', () => {
    const logo = { name: 'AC/DC', style: 'Bat wing' };
    expect(fileName(logo, { mark: false, ink: 'black' })).toBe('AC-DC - Bat wing - black.svg');
    expect(fileName(logo, { mark: false, ink: 'colour', pixels: 3000 })).toBe(
      'AC-DC - Bat wing - colour 3000px.png',
    );
    expect(fileName(logo, { mark: true, ink: 'white', pixels: 32 })).toBe(
      'AC-DC - Bat wing - mark white 32px.png',
    );
  });
});

describe('fitted', () => {
  it('gives the longer side the size, for a wide logo and a high one', () => {
    expect(fitted(2000, 500, 3000)).toEqual({ width: 3000, height: 750 });
    expect(fitted(300, 900, 3000)).toEqual({ width: 1000, height: 3000 });
    expect(fitted(5000, 10, 32)).toEqual({ width: 32, height: 1 });
  });
});

describe('with a browser', () => {
  const urls = { made: [] as Blob[], gone: [] as string[] };
  function stubUrls() {
    urls.made = [];
    urls.gone = [];
    URL.createObjectURL = (blob) => `blob:${urls.made.push(blob as Blob)}`;
    URL.revokeObjectURL = (url) => void urls.gone.push(url);
  }
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  /** jsdom loads no picture and has no canvas: both say what they are told to do. */
  function stubCanvas({ loads = true, context = true, gives = true } = {}) {
    stubUrls();
    vi.stubGlobal(
      'Image',
      class {
        onload = () => {};
        onerror = () => {};
        set src(_: string) {
          queueMicrotask(() => (loads ? this.onload() : this.onerror()));
        }
      },
    );
    const drawImage = vi.fn();
    let size: number[] = [];
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
      () => (context ? { drawImage } : null) as never,
    );
    vi.spyOn(HTMLCanvasElement.prototype, 'toBlob').mockImplementation(function (
      this: HTMLCanvasElement,
      done,
      type,
    ) {
      size = [this.width, this.height];
      done(gives ? new Blob(['png'], { type }) : null);
    });
    return { drawImage, size: () => size };
  }
  const svg =
    '<svg xmlns="x" width="200" height="100" viewBox="0 0 200 100"><path width="1"/></svg>';

  it('draws the SVG as a PNG at the size asked for, on nothing', async () => {
    const { drawImage, size } = stubCanvas();
    const png = await toPng(svg, 3000, 1500);
    expect(png.type).toBe('image/png');
    expect(size()).toEqual([3000, 1500]);
    // Only the logo is drawn, so the ground stays transparent.
    expect(drawImage).toHaveBeenCalledExactlyOnceWith(expect.anything(), 0, 0, 3000, 1500);
    expect(await urls.made[0].text()).toBe(
      svg.replace('width="200" height="100"', 'width="3000" height="1500"'),
    );
    expect(urls.gone).toEqual(['blob:1']);
  });

  it.each([{ loads: false }, { context: false }, { gives: false }])(
    'rejects when the browser refuses: %j',
    async (how) => {
      stubCanvas(how);
      await expect(toPng(svg, 32, 32)).rejects.toThrow();
      expect(urls.gone).toEqual(['blob:1']);
    },
  );

  it('saves a file under its name and lets go of it later', async () => {
    stubUrls();
    vi.useFakeTimers();
    const clicked: string[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      clicked.push(this.download, this.href);
    });
    save(new Blob(['x']), 'Morra.svg');
    expect(clicked).toEqual(['Morra.svg', 'blob:1']);
    expect(document.querySelector('a')).toBeNull();
    expect(urls.gone).toEqual([]);
    vi.runAllTimers();
    expect(urls.gone).toEqual(['blob:1']);
  });
});
