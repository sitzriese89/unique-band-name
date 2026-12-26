import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { Ink, LogoFiles } from './logo/engine';
import LogoDownloads from './LogoDownloads.svelte';

const inked = (what: string) =>
  Object.fromEntries(
    ['black', 'white', 'colour'].map((ink) => [ink, `<svg>${what} ${ink}</svg>`]),
  ) as Record<Ink, string>;

const FILES: LogoFiles = {
  logo: inked('logo'),
  width: 2000,
  height: 500,
  mark: inked('mark'),
  thin: false,
};

function show(props: Record<string, unknown> = {}) {
  const save = vi.fn<(file: Blob, name: string) => void>();
  const toPng = vi.fn(async (svg: string, width: number, height: number) => {
    return new Blob([`png of ${svg} ${width}x${height}`], { type: 'image/png' });
  });
  const view = render(LogoDownloads, {
    files: FILES,
    ready: true,
    name: 'Morra',
    style: 'Groove',
    save,
    toPng,
    ...props,
  });
  /** What was saved last: the name, the type and the content. */
  const saved = async () => {
    const [file, name] = save.mock.lastCall!;
    return [name, file.type, await file.text()];
  };
  return { ...view, save, toPng, saved };
}

const button = (name: string) => screen.getByRole('button', { name });
const settle = () => new Promise((resolve) => setTimeout(resolve));
async function click(name: string) {
  await fireEvent.click(button(name));
  await settle();
}

describe('LogoDownloads', () => {
  it('saves nothing by itself, and each file by its button', async () => {
    const { save, saved } = show();
    expect(save).not.toHaveBeenCalled();

    await click('Logo as SVG');
    expect(await saved()).toEqual([
      'Morra - Groove - black.svg',
      'image/svg+xml',
      '<svg>logo black</svg>',
    ]);
    await click('Logo as PNG, 3000 px');
    expect(await saved()).toEqual([
      'Morra - Groove - black 3000px.png',
      'image/png',
      'png of <svg>logo black</svg> 3000x750',
    ]);
    await click('Small mark as SVG');
    expect(await saved()).toEqual([
      'Morra - Groove - mark black.svg',
      'image/svg+xml',
      '<svg>mark black</svg>',
    ]);
    await click('Small mark as PNG, 512 px');
    expect(await saved()).toEqual([
      'Morra - Groove - mark black 512px.png',
      'image/png',
      'png of <svg>mark black</svg> 512x512',
    ]);
    await click('Small mark as PNG, 32 px');
    expect((await saved())[2]).toBe('png of <svg>mark black</svg> 32x32');
    expect(save).toHaveBeenCalledTimes(5);
    expect(screen.getByRole('status')).toHaveTextContent('Morra - Groove - mark black 32px.png');
  });

  it('gives a logo that is higher than wide 3000 pixels of height', async () => {
    const { toPng } = show({ files: { ...FILES, width: 500, height: 1000 } });
    await click('Logo as PNG, 3000 px');
    expect(toPng).toHaveBeenCalledWith('<svg>logo black</svg>', 1500, 3000);
  });

  it('takes the colour from one group of radio buttons', async () => {
    const { saved } = show();
    const colours = within(screen.getByRole('group', { name: 'Colour' })).getAllByRole('radio');
    expect(colours).toHaveLength(3);
    expect(colours[0]).toBeChecked();

    await fireEvent.click(screen.getByRole('radio', { name: 'White' }));
    await click('Logo as SVG');
    expect((await saved()).slice(0, 1)).toEqual(['Morra - Groove - white.svg']);

    await fireEvent.click(screen.getByRole('radio', { name: 'Colours of the style' }));
    await click('Small mark as PNG, 32 px');
    expect(await saved()).toEqual([
      'Morra - Groove - mark colour 32px.png',
      'image/png',
      'png of <svg>mark colour</svg> 32x32',
    ]);
  });

  it('shows logo and mark at 240, 64 and 32 pixels on a ground they are seen on', async () => {
    show();
    const sizes = () =>
      screen.getAllByRole<HTMLImageElement>('img').map(({ alt, width, height }) => {
        return `${alt}: ${width}x${height}`;
      });
    expect(sizes()).toEqual([
      'Morra, logo at 240 pixels, on white: 240x60',
      'Morra, logo at 64 pixels, on white: 64x16',
      'Morra, logo at 32 pixels, on white: 32x8',
      'Morra, small mark at 240 pixels, on white: 240x240',
      'Morra, small mark at 64 pixels, on white: 64x64',
      'Morra, small mark at 32 pixels, on white: 32x32',
    ]);
    await fireEvent.click(screen.getByRole('radio', { name: 'White' }));
    expect(sizes().every((size) => size.includes('on black'))).toBe(true);
    // Colours have to do on both.
    await fireEvent.click(screen.getByRole('radio', { name: 'Colours of the style' }));
    expect(sizes()).toHaveLength(12);
  });

  it('says in words when the PNG fails, and saves nothing', async () => {
    const toPng = vi.fn().mockRejectedValueOnce(new Error('no canvas'));
    toPng.mockResolvedValue(new Blob(['png']));
    const { save } = show({ toPng });
    await click('Logo as PNG, 3000 px');
    expect(screen.getByRole('alert')).toHaveTextContent("couldn't make the PNG");
    expect(screen.getByRole('status').textContent).toBe('');
    expect(save).not.toHaveBeenCalled();

    await click('Logo as PNG, 3000 px');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(save).toHaveBeenCalledOnce();
  });

  it('gives a name that no file can have another one', async () => {
    const { saved } = show({ name: 'A<B & C/D' });
    await click('Logo as SVG');
    expect((await saved())[0]).toBe('AB & C-D - Groove - black.svg');
  });

  it('has the print hint for thin lines only', async () => {
    const { rerender } = show();
    expect(screen.queryByTestId('thin')).not.toBeInTheDocument();
    await rerender({ files: { ...FILES, thin: true } });
    expect(screen.getByTestId('thin')).toHaveTextContent(
      'thinner than 0.3 mm on a print 30 cm wide',
    );
  });

  it('says what the project does not promise', () => {
    show();
    const terms = screen.getByTestId('terms');
    expect(terms).toHaveTextContent('This is not legal advice.');
    expect(terms).toHaveTextContent('We claim no rights in this logo.');
    expect(terms).toHaveTextContent('It was not compared with real logos');
    expect(terms).toHaveTextContent('may not be protected by copyright');
  });

  it('saves nothing of an older logo', async () => {
    const { save } = show({ ready: false });
    expect(button('Logo as SVG')).toHaveAttribute('aria-disabled', 'true');
    await click('Logo as SVG');
    await click('Small mark as PNG, 32 px');
    expect(save).not.toHaveBeenCalled();
  });
});
