// The name records of a font file: TrueType or OpenType, WOFF or WOFF2. Only as much of each
// format as it takes to reach the `name` table, for the test that no font with a reserved name is
// shipped changed (ADR-59). Node can unpack both web formats by itself.
import { brotliDecompressSync, inflateSync } from 'node:zlib';

/** The `name` table of a WOFF2 file, where all tables are one Brotli stream. */
function woff2NameTable(font: Buffer): Buffer {
  let at = 48;
  const number = () => {
    let value = 0;
    let byte;
    do {
      byte = font[at++];
      value = value * 128 + (byte & 127);
    } while (byte > 127);
    return value;
  };
  let before = 0;
  let name: [start: number, length: number] | undefined;
  for (let table = font.readUInt16BE(12); table > 0; table--) {
    const flags = font[at++];
    // The known tables have numbers; `name` is 5, `glyf` and `loca` are 10 and 11.
    let tag = flags & 63;
    if (tag === 63) {
      const text = font.toString('latin1', at, (at += 4));
      tag = { name: 5, glyf: 10, loca: 11 }[text] ?? 63;
    }
    let length = number();
    // A transformed table has the length it has in the stream after its own.
    const transformed = tag === 10 || tag === 11 ? flags >> 6 === 0 : flags >> 6 !== 0;
    if (transformed) length = number();
    if (tag === 5) name = [before, length];
    before += length;
  }
  if (!name) throw new Error('a font without names');
  const tables = brotliDecompressSync(font.subarray(at, at + font.readUInt32BE(20)));
  return tables.subarray(name[0], name[0] + name[1]);
}

function nameTable(font: Buffer): Buffer {
  const signature = font.toString('latin1', 0, 4);
  if (signature === 'wOF2') return woff2NameTable(font);
  const woff = signature === 'wOFF';
  // A WOFF file has a longer head and longer entries, and packs each table by itself.
  const [count, first, size] = woff
    ? [font.readUInt16BE(12), 44, 20]
    : [font.readUInt16BE(4), 12, 16];
  for (let entry = first; entry < first + count * size; entry += size) {
    if (font.toString('latin1', entry, entry + 4) !== 'name') continue;
    const at = font.readUInt32BE(entry + (woff ? 4 : 8));
    const length = font.readUInt32BE(entry + (woff ? 8 : 12));
    const table = font.subarray(at, at + length);
    return woff && length < font.readUInt32BE(entry + 12) ? inflateSync(table) : table;
  }
  throw new Error('a font without names');
}

/** The texts of a font's records, by their kind: 0 is the copyright, 13 the licence. */
export function fontRecords(font: Buffer): Map<number, string> {
  const table = nameTable(font);
  const strings = table.readUInt16BE(4);
  const texts = new Map<number, Set<string>>();
  for (let record = 0; record < table.readUInt16BE(2); record++) {
    const [platform, , , kind, length, offset] = [0, 2, 4, 6, 8, 10].map((field) =>
      table.readUInt16BE(6 + 12 * record + field),
    );
    const bytes = table.subarray(strings + offset, strings + offset + length);
    // Macintosh records have one byte for a letter, the others UTF-16, big end first.
    const text =
      platform === 1 ? bytes.toString('latin1') : Buffer.from(bytes).swap16().toString('utf16le');
    texts.set(kind, (texts.get(kind) ?? new Set()).add(text));
  }
  return new Map([...texts].map(([kind, set]) => [kind, [...set].join('\n')]));
}
