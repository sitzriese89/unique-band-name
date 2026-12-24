#!/usr/bin/env node
// The blind sheet for logos (M12.1): one page that shows logos one at a time, shuffled, to mark
// as good, fine or bad, and the counts of the marks. CONTRIBUTING.md has the workflow.
//
//   node scripts/logo-sheet.mjs sheet SHEET.html KEY.tsv FOLDER... [--shuffle N]
//   node scripts/logo-sheet.mjs report MARKS.json KEY.tsv
//
// A folder holds SVG files and a `key.tsv`: file, run, style, name and seed, tab-separated, one
// line per file. A file that exists is never overwritten. Exit code 0 when done, 1 when refused,
// 2 on bad usage. Self-test: node --test scripts/logo-sheet.test.mjs

import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const MARKS = ['good', 'fine', 'bad'];
/** A style meets the bar with these shares of its marked logos, from this many on. */
const BAR = { logos: 30, goodPercent: 50, badPercent: 20 };

// ---- SVG ----

const ELEMENTS = new Set([
  'svg', 'g', 'path', 'rect', 'circle', 'ellipse', 'line', 'polyline', 'polygon',
]);
/** Left out of the page with all they hold: they are not drawn and may name the logo. */
const UNDRAWN = new Set(['title', 'desc', 'metadata']);
const DROPPED = /^(xmlns(:.+)?|xml:space|version|id|class|role|data-.+|aria-.+)$/;
const NUMBERS = /^[\d\s,.eE+-]*$/;
const WORD = /^[a-zA-Z-]+$/;
const PAINT = /^(?!.*url)[#\w\s(),.%-]+$/i;
const VALUES = {
  viewBox: NUMBERS,
  preserveAspectRatio: /^[a-zA-Z ]+$/,
  d: /^[MmZzLlHhVvCcSsQqTtAa\d\s,.eE+-]*$/,
  transform: /^(\s|,|(matrix|translate|scale|rotate|skewX|skewY)\([\d\s,.eE+-]*\))*$/,
  points: NUMBERS,
  x: NUMBERS, y: NUMBERS, width: NUMBERS, height: NUMBERS, rx: NUMBERS, ry: NUMBERS,
  cx: NUMBERS, cy: NUMBERS, r: NUMBERS, x1: NUMBERS, y1: NUMBERS, x2: NUMBERS, y2: NUMBERS,
  fill: PAINT, stroke: PAINT,
  'stroke-width': NUMBERS, 'stroke-miterlimit': NUMBERS, 'stroke-linecap': WORD,
  'stroke-linejoin': WORD, 'fill-rule': WORD, 'clip-rule': WORD,
  opacity: NUMBERS, 'fill-opacity': NUMBERS, 'stroke-opacity': NUMBERS,
};

const TAG =
  /<(\/?)([A-Za-z_][\w:.-]*)((?:\s+[A-Za-z_][\w:.-]*\s*=\s*(?:"[^"<]*"|'[^'<]*'))*)\s*(\/?)>|([^<]+)/y;
const ATTRIBUTE = /([A-Za-z_][\w:.-]*)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;

function refuse(name, attributes) {
  const tag = name.toLowerCase().replace(/^.*:/, '');
  if (tag === 'script') throw new Error('it has a script');
  if (tag === 'a') throw new Error('it has a link');
  if (tag === 'foreignobject') throw new Error('it has a foreign object');
  for (const [attribute] of attributes) {
    if (/^on/i.test(attribute)) throw new Error(`it has an event handler (${attribute})`);
    if (/(^|:)href$/i.test(attribute)) throw new Error('it has a link');
  }
}

function cleanAttributes(tag, attributes, root) {
  let out = '';
  for (const [name, value] of attributes) {
    if (DROPPED.test(name) || (root && (name === 'width' || name === 'height'))) continue;
    if (!Object.hasOwn(VALUES, name)) throw new Error(`it has the attribute ${name} on <${tag}>`);
    if (!VALUES[name].test(value)) throw new Error(`it has an unexpected ${name} on <${tag}>`);
    // One colour for every logo: white on the page.
    const paint = (name === 'fill' || name === 'stroke') && value !== 'none';
    out += ` ${name}="${paint ? 'currentColor' : value}"`;
  }
  return out;
}

/**
 * The SVG as it goes into the page: only shapes, without names, ids or comments, in one colour.
 * Throws on anything else, so that nothing in a file can run, load or tell where it is from.
 */
export function cleanSvg(text) {
  const source = text
    .replace(/^\uFEFF/, '')
    .replace(/^\s*<\?xml[^>]*\?>/, '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .trim();
  const open = [];
  let out = '';
  let roots = 0;
  TAG.lastIndex = 0;
  while (TAG.lastIndex < source.length) {
    const match = TAG.exec(source);
    if (!match) throw new Error('it is not well-formed SVG');
    const [, closing, name, attributeText, selfClosing, content] = match;
    const hidden = open.some((tag) => UNDRAWN.has(tag));
    if (content !== undefined) {
      if (!hidden && content.trim()) throw new Error('it has text');
      continue;
    }
    if (closing) {
      if (attributeText || open.pop() !== name) throw new Error('it is not well-formed SVG');
      if (!hidden && !UNDRAWN.has(name)) out += `</${name}>`;
      continue;
    }
    const attributes = [...attributeText.matchAll(ATTRIBUTE)].map((a) => [a[1], a[2] ?? a[3]]);
    refuse(name, attributes);
    const root = open.length === 0;
    if (root) {
      roots += 1;
      if (name !== 'svg' || roots > 1) throw new Error('it is not one <svg> element');
      if (!attributes.some(([a]) => a === 'viewBox')) throw new Error('its <svg> has no viewBox');
    }
    if (!selfClosing) open.push(name);
    if (hidden || UNDRAWN.has(name)) continue;
    if (!ELEMENTS.has(name)) throw new Error(`it has the element <${name}>`);
    const fill = root && !attributes.some(([a]) => a === 'fill') ? ' fill="currentColor"' : '';
    out += `<${name}${cleanAttributes(name, attributes, root)}${fill}${selfClosing ? '/' : ''}>`;
  }
  if (open.length > 0 || roots !== 1) throw new Error('it is not well-formed SVG');
  return out;
}

// ---- the sheet ----

/** The lines of a tab-separated file that are not empty and not comments. */
const tsvRows = (text) =>
  text
    .split(/\r?\n/)
    .filter((line) => line.trim() && !line.startsWith('#'))
    .map((line) => line.split('\t'));

function readFolder(folder) {
  const rows = tsvRows(readFileSync(join(folder, 'key.tsv'), 'utf8'));
  const listed = new Set();
  const logos = rows.map((fields) => {
    const [file, run, style, name, seed] = fields;
    if (fields.length !== 5 || fields.some((field) => !field.trim())) {
      throw new Error(`${folder}/key.tsv: a line needs file, run, style, name and seed: ${file}`);
    }
    if (/[/\\]/.test(file) || listed.has(file)) {
      throw new Error(`${folder}/key.tsv: ${file} is listed twice or is not a plain file name`);
    }
    listed.add(file);
    const path = join(folder, file);
    try {
      return { run, style, name, seed, file: path, svg: cleanSvg(readFileSync(path, 'utf8')) };
    } catch (error) {
      throw new Error(`${path} is refused: ${error.message}`);
    }
  });
  const extra = readdirSync(folder).find((f) => f.toLowerCase().endsWith('.svg') && !listed.has(f));
  if (extra) throw new Error(`${folder}: ${extra} is not in key.tsv`);
  return logos;
}

/** A small seeded random number generator (mulberry32), so that a seed fixes the order. */
function random(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

function shuffled(items, seed) {
  const out = [...items];
  const next = random(seed);
  for (let i = out.length - 1; i > 0; i -= 1) {
    const j = Math.floor(next() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** The page and the key of a sheet with every logo of `folders`. */
export function buildSheet(folders, { shuffle = 1 } = {}) {
  const logos = shuffled(folders.flatMap(readFolder), shuffle);
  if (logos.length === 0) throw new Error('there are no logos in the folders');
  const id = createHash('sha256')
    .update(JSON.stringify(logos.map((l) => [l.run, l.style, l.name, l.seed, l.svg])))
    .digest('hex')
    .slice(0, 16);
  const data = JSON.stringify({ id, logos: logos.map((l) => l.svg) }).replaceAll('<', '\\u003c');
  const template = readFileSync(new URL('logo-sheet.html', import.meta.url), 'utf8');
  const key = [
    `# logo sheet ${id}`,
    '# number\trun\tstyle\tname\tseed\tfile',
    ...logos.map((l, i) => [i + 1, l.run, l.style, l.name, l.seed, l.file].join('\t')),
  ];
  return { html: template.replace('{{DATA}}', () => data), key: `${key.join('\n')}\n` };
}

// ---- the report ----

export function parseKey(text) {
  const id = /^# logo sheet (\S+)/.exec(text)?.[1];
  const rows = tsvRows(text).map(([number, run, style, name, seed, file]) => ({
    number: Number(number), run, style, name, seed, file,
  }));
  if (!id || rows.length === 0 || rows.some((row, i) => row.number !== i + 1 || !row.file)) {
    throw new Error('this is not a key file of a logo sheet, or it is damaged');
  }
  return { id, rows };
}

export function parseMarks(text) {
  const broken = (why) => new Error(`this marks file can't be read: ${why}`);
  const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value);
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    throw broken('it is not JSON');
  }
  if (!isObject(data) || typeof data.sheet !== 'string' || !isObject(data.marks)) {
    throw broken('it needs "sheet" and "marks"');
  }
  for (const [number, entry] of Object.entries(data.marks)) {
    const good =
      /^[1-9]\d*$/.test(number) &&
      isObject(entry) &&
      (entry.mark === undefined || MARKS.includes(entry.mark));
    if (!good) throw broken(`the entry of logo ${number} is wrong`);
  }
  return data;
}

function barVerdict({ good, fine, bad }) {
  const marked = good + fine + bad;
  if (marked < BAR.logos) return `too few to tell (${marked} marked, ${BAR.logos} needed)`;
  const meets = good * 100 >= BAR.goodPercent * marked && bad * 100 <= BAR.badPercent * marked;
  return meets ? 'meets the bar' : 'below the bar';
}

function count(rows, marks, field) {
  const groups = new Map();
  for (const row of rows) {
    const label = field ? row[field] : 'all logos';
    const group = groups.get(label) ?? {
      label, logos: 0, good: 0, fine: 0, bad: 0, unmarked: 0, unreadable: 0,
    };
    const entry = marks[row.number];
    group.logos += 1;
    group[entry?.mark ?? 'unmarked'] += 1;
    if (entry?.unreadable) group.unreadable += 1;
    groups.set(label, group);
  }
  return [...groups.values()].sort((a, b) => a.label.localeCompare(b.label, 'en'));
}

export function buildReport({ sheet, marks }, { id, rows }) {
  if (sheet !== id) {
    throw new Error(
      `the marks and the key are not of the same sheet (marks: ${sheet}, key: ${id})`,
    );
  }
  const unknown = Object.keys(marks).find((number) => Number(number) > rows.length);
  if (unknown) throw new Error(`the marks name logo ${unknown}, which the key does not have`);
  return {
    total: count(rows, marks)[0],
    runs: count(rows, marks, 'run'),
    styles: count(rows, marks, 'style').map((row) => ({ ...row, bar: barVerdict(row) })),
    names: count(rows, marks, 'name'),
  };
}

export function formatReport({ total, runs, styles, names }) {
  const width = Math.max(9, ...[...runs, ...styles, ...names].map((row) => row.label.length));
  const share = (n, of) => (of ? `${n} (${Math.round((100 * n) / of)}%)` : `${n}`).padStart(10);
  const line = (row) => {
    const marked = row.good + row.fine + row.bad;
    return [
      row.label.padEnd(width),
      String(row.logos).padStart(5),
      share(row.good, marked),
      share(row.fine, marked),
      share(row.bad, marked),
      String(row.unmarked).padStart(8),
      share(row.unreadable, row.logos),
      ...(row.bar ? [` ${row.bar}`] : []),
    ].join(' ');
  };
  const head = (title) =>
    `\n${title.padEnd(width)} logos       good       fine        bad unmarked unreadable`;
  const marked = total.good + total.fine + total.bad;
  return [
    `Logo sheet: ${total.logos} logos on the sheet, ${marked} marked, ${total.unmarked} unmarked.`,
    'The shares of good, fine and bad are of the marked logos, of unreadable of all logos.',
    'A few logos say little: read the counts.',
    `The bar for a style: at least ${BAR.goodPercent}% good and at most ${BAR.badPercent}% bad, of ${BAR.logos} or more marked logos.`,
    head('Total'),
    line(total),
    head('By run'),
    ...runs.map(line),
    head('By style'),
    ...styles.map(line),
    head('By name'),
    ...names.map(line),
    '',
  ].join('\n');
}

// ---- the command line ----

const USAGE = `usage: logo-sheet.mjs sheet SHEET.html KEY.tsv FOLDER... [--shuffle N]
       logo-sheet.mjs report MARKS.json KEY.tsv`;

function main(argv) {
  let args;
  try {
    args = parseArgs({ args: argv, allowPositionals: true, options: { shuffle: { type: 'string' } } });
  } catch {
    args = { values: {}, positionals: [] };
  }
  const [command, ...files] = args.positionals;
  const shuffle = args.values.shuffle ?? '1';
  if (command === 'sheet' && files.length >= 3 && /^\d+$/.test(shuffle)) {
    const [htmlFile, keyFile, ...folders] = files;
    // Both are checked first, so that a refusal leaves no half of a sheet.
    const taken = [htmlFile, keyFile].find((file) => existsSync(file));
    if (taken) throw new Error(`${taken} exists; use a new name`);
    const { html, key } = buildSheet(folders, { shuffle: Number(shuffle) });
    writeFileSync(keyFile, key, { flag: 'wx' });
    writeFileSync(htmlFile, html, { flag: 'wx' });
    console.log(`${parseKey(key).rows.length} logos in ${htmlFile}, the key in ${keyFile}`);
    return 0;
  }
  if (command === 'report' && files.length === 2 && args.values.shuffle === undefined) {
    const marks = parseMarks(readFileSync(files[0], 'utf8'));
    process.stdout.write(formatReport(buildReport(marks, parseKey(readFileSync(files[1], 'utf8')))));
    return 0;
  }
  console.error(USAGE);
  return 2;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
