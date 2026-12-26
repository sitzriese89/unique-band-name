// What a visitor takes away from the logo page (SPEC §6.7): the name of a file, a PNG made of an
// SVG, and saving. All of it happens in the browser.
import type { Ink } from './engine';

/** The longer side of the logo as a PNG, in pixels: a wide logo is 25 cm wide at 300 dpi. */
export const LOGO_PIXELS = 3000;
/** The sides of the small mark as a PNG. */
export const MARK_PIXELS = [512, 32];

/** The names Windows keeps for devices, also with an ending. */
const RESERVED = /^(con|prn|aux|nul|(com|lpt)[0-9¹²³]) *(\.|$)/i;

/** `name` as a part of a file name that Windows, macOS and Linux take. */
export function safeName(name: string): string {
  const safe = name
    .normalize('NFC')
    .replace(/[/\\:|]+/g, '-')
    .replace(/[*?"<>]/g, '')
    // Space before control characters: a line break is both. Format characters are invisible.
    .replace(/\s+/g, ' ')
    .replace(/[\p{Cc}\p{Cf}\p{Cs}]/gu, '');
  // A dot in front hides a file, and Windows drops one at the end, as it does a space.
  const trimmed = (text: string) => text.replace(/^[-. ]+|[-. ]+$/g, '');
  // A file name has at most 255 bytes, and a character up to four.
  const short = trimmed([...trimmed(safe)].slice(0, 50).join(''));
  if (short === '') return 'logo';
  return RESERVED.test(short) ? `_${short}` : short;
}

/** `Mörk Tånd - Bat wing - mark black 32px.png` */
export function fileName(
  { name, style }: { name: string; style: string },
  { mark, ink, pixels }: { mark: boolean; ink: Ink; pixels?: number },
): string {
  const variant = [mark && 'mark', ink, pixels && `${pixels}px`].filter(Boolean).join(' ');
  return `${safeName(name)} - ${safeName(style)} - ${variant}.${pixels ? 'png' : 'svg'}`;
}

/** The size in whole pixels at which the longer side is `longest`. */
export function fitted(width: number, height: number, longest: number) {
  const scale = longest / Math.max(width, height);
  const side = (length: number) => Math.max(1, Math.round(length * scale));
  return { width: side(width), height: side(height) };
}

export const svgBlob = (svg: string) => new Blob([svg], { type: 'image/svg+xml' });

function loaded(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("the SVG didn't load"));
    image.src = url;
  });
}

/** `svg`, a file of the engine, as a PNG without a background. Rejects when the canvas refuses. */
export async function toPng(svg: string, width: number, height: number): Promise<Blob> {
  // At the size of the picture: some browsers draw an SVG at its own size and then stretch that.
  const sized = svg.replace(/ width="\d+" height="\d+"/, ` width="${width}" height="${height}"`);
  const url = URL.createObjectURL(svgBlob(sized));
  const canvas = document.createElement('canvas');
  try {
    const image = await loaded(url);
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext('2d');
    if (!context) throw new Error('no canvas');
    context.drawImage(image, 0, 0, width, height);
    const png = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'));
    if (!png) throw new Error('the canvas gave no picture');
    return png;
  } finally {
    URL.revokeObjectURL(url);
    // Safari keeps the memory of a canvas for a while: 36 MB at 3000 by 3000.
    canvas.width = 0;
    canvas.height = 0;
  }
}

/** Hands a file to the browser's downloads. */
export function save(file: Blob, name: string) {
  const url = URL.createObjectURL(file);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  document.body.append(link);
  link.click();
  link.remove();
  // Not at once: a browser may read the file only after the click.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
