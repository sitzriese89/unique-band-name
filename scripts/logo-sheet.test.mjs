// Tests of scripts/logo-sheet.mjs. Run: node --test scripts/logo-sheet.test.mjs

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  buildReport,
  buildSheet,
  cleanSvg,
  formatReport,
  parseKey,
  parseMarks,
} from './logo-sheet.mjs';

const script = join(dirname(fileURLToPath(import.meta.url)), 'logo-sheet.mjs');
const temp = mkdtempSync(join(tmpdir(), 'logo-sheet-'));
after(() => rmSync(temp, { recursive: true, force: true }));

const svg = (n) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50"><path d="M${n} 0h10v10z"/></svg>`;

/** A folder of `count` logos with its key; `svgs` overrides the file of an index. */
function folder(dir, { count = 6, run = 'secretrun', svgs = {} } = {}) {
  const path = join(temp, dir);
  mkdirSync(path, { recursive: true });
  const rows = ['# file\trun\tstyle\tname\tseed'];
  for (let i = 0; i < count; i += 1) {
    const file = `secretfile-${i}.svg`;
    writeFileSync(join(path, file), svgs[i] ?? svg(i + 1));
    rows.push([file, run, `secretstyle${i % 2}`, `Secret Name ${i % 3}`, `99000${i}`].join('\t'));
  }
  writeFileSync(join(path, 'key.tsv'), `${rows.join('\n')}\n`);
  return path;
}

/** The key and marks of a sheet: `marks[i]` is `[style, mark, unreadable]`. */
function marked(entries, id = 'abc') {
  const key = [`# logo sheet ${id}`, '# number\trun\tstyle\tname\tseed\tfile'];
  const marks = {};
  entries.forEach(([style, mark, unreadable], i) => {
    key.push([i + 1, 'first', style, 'A Name', i, `${i}.svg`].join('\t'));
    if (mark || unreadable) marks[i + 1] = { ...(mark && { mark }), ...(unreadable && { unreadable }) };
  });
  return { key: parseKey(`${key.join('\n')}\n`), marks: parseMarks(JSON.stringify({ sheet: id, marks })) };
}

const times = (n, entry) => Array.from({ length: n }, () => entry);
const style = (report, name) => report.styles.find((row) => row.label === name);

describe('report', () => {
  test('counts marks and shares of the marked logos', () => {
    const { key, marks } = marked([
      ...times(2, ['root', 'good']),
      ['root', 'fine', true],
      ['root', 'bad'],
      ['root'],
      ['cut', undefined, true],
    ]);
    const report = buildReport(marks, key);
    assert.deepEqual(style(report, 'root'), {
      label: 'root',
      logos: 5,
      good: 2,
      fine: 1,
      bad: 1,
      unmarked: 1,
      unreadable: 1,
      bar: 'too few to tell (4 marked, 30 needed)',
    });
    assert.equal(style(report, 'cut').unmarked, 1);
    assert.equal(style(report, 'cut').unreadable, 1);
    assert.equal(report.runs[0].logos, 6);
    assert.equal(report.names[0].label, 'A Name');
    const text = formatReport(report);
    assert.match(text, /6 logos on the sheet, 4 marked, 2 unmarked/);
    assert.match(text, /root\s+5\s+2 \(50%\)\s+1 \(25%\)\s+1 \(25%\)\s+1\s+1 \(20%\)/);
    assert.match(text, /too few to tell/);
  });

  test('judges the bar with 30 or more marked logos', () => {
    const of = (good, fine, bad, unmarked = 0) => {
      const { key, marks } = marked([
        ...times(good, ['s', 'good']),
        ...times(fine, ['s', 'fine']),
        ...times(bad, ['s', 'bad']),
        ...times(unmarked, ['s']),
      ]);
      return style(buildReport(marks, key), 's').bar;
    };
    assert.equal(of(15, 9, 6), 'meets the bar');
    assert.equal(of(14, 10, 6), 'below the bar');
    assert.equal(of(20, 3, 7), 'below the bar');
    assert.match(of(29, 0, 0, 10), /^too few to tell \(29 marked/);
  });

  test('refuses the key of another sheet', () => {
    const { key } = marked([['root', 'good']], 'abc');
    const { marks } = marked([['root', 'good']], 'def');
    assert.throws(() => buildReport(marks, key), /not of the same sheet/);
  });

  test('refuses a mark for a logo the key does not have', () => {
    const { key } = marked([['root', 'good']]);
    const marks = parseMarks('{"sheet":"abc","marks":{"7":{"mark":"good"}}}');
    assert.throws(() => buildReport(marks, key), /logo 7/);
  });

  test('refuses a broken marks file', () => {
    for (const text of [
      'not json',
      '{"sheet":"abc"}',
      '{"marks":{}}',
      '{"sheet":"abc","marks":{"1":{"mark":"great"}}}',
      '{"sheet":"abc","marks":{"1":null}}',
      '{"sheet":"abc","marks":{"x":{"mark":"good"}}}',
    ]) {
      assert.throws(() => parseMarks(text), /marks file/, text);
    }
  });

  test('refuses a broken key', () => {
    assert.throws(() => parseKey('1\tfirst\troot\tA\t1\ta.svg\n'), /key file/);
    assert.throws(() => parseKey('# logo sheet abc\n1\tfirst\n'), /key file/);
  });
});

describe('sheet', () => {
  const dir = folder('logos', { count: 8 });

  test('the same seed gives the same order, another seed another', () => {
    const order = (shuffle) =>
      parseKey(buildSheet([dir], { shuffle }).key).rows.map((row) => row.file);
    assert.deepEqual(order(5), order(5));
    assert.notDeepEqual(order(5), order(6));
    assert.equal(new Set(order(5)).size, 8);
  });

  test('has nothing of the key in the page', () => {
    const withLabels = `<?xml version="1.0"?><!-- secretcomment --><svg xmlns="http://www.w3.org/2000/svg" id="secretid" class="secretclass" data-seed="990001" viewBox="0 0 10 10"><title>Secret Name 0</title><metadata>secretmeta</metadata><path id="secretpath" d="M0 0h1v1z"/></svg>`;
    const { html, key } = buildSheet([folder('labels', { svgs: { 0: withLabels } })]);
    assert.doesNotMatch(html, /secret|99000\d/i);
    assert.match(key, /secretfile-0\.svg/);
  });

  test('draws every paint in one colour', () => {
    const clean = cleanSvg(
      '<svg viewBox="0 0 9 9"><path fill="var(--a,currentColor)" d="M0 0z"/><path fill="#c00" stroke="none" d="M1 1z"/></svg>',
    );
    assert.equal(
      clean,
      '<svg viewBox="0 0 9 9" fill="currentColor"><path fill="currentColor" d="M0 0z"/><path fill="currentColor" stroke="none" d="M1 1z"/></svg>',
    );
  });

  test('takes the SVG of the logo crate', () => {
    // The golden file is what the crate draws (pinned by its tests).
    const golden = new URL('../crates/logo/tests/golden/morra.svg', import.meta.url);
    const clean = cleanSvg(readFileSync(golden, 'utf8'));
    assert.match(clean, /^<svg viewBox="0 0 \d+ \d+" fill="currentColor"><path d="M/);
  });

  test('refuses a dangerous or unknown SVG', () => {
    const inside = (body) => `<svg viewBox="0 0 9 9">${body}</svg>`;
    const cases = [
      [inside('<script>alert(1)</script>'), /script/],
      [inside('<metadata><script/></metadata>'), /script/],
      [inside('<path onload="x()" d="M0 0z"/>'), /event handler/],
      ['<svg onclick="x()" viewBox="0 0 9 9"/>', /event handler/],
      [inside('<a href="https://example.com"><path d="M0 0z"/></a>'), /link/],
      [inside('<path xlink:href="#x" d="M0 0z"/>'), /link/],
      [inside('<foreignObject/>'), /foreign object/i],
      [inside('<image/>'), /element <image>/],
      [inside('<path style="fill:red" d="M0 0z"/>'), /attribute style/],
      [inside('<path fill="url(https://example.com/x)" d="M0 0z"/>'), /fill/],
      [inside('<path d="M0 0z"></g>'), /well-formed/],
      [inside('<![CDATA[x]]>'), /well-formed/],
      ['<!DOCTYPE svg><svg viewBox="0 0 9 9"/>', /well-formed/],
      ['<svg/>', /viewBox/],
      ['<g/>', /<svg>/],
    ];
    for (const [text, message] of cases) assert.throws(() => cleanSvg(text), message, text);
  });

  test('refuses a folder whose key and files do not match', () => {
    const extra = folder('extra');
    writeFileSync(join(extra, 'left-out.svg'), svg(1));
    assert.throws(() => buildSheet([extra]), /left-out\.svg is not in key\.tsv/);
    const missing = folder('missing');
    rmSync(join(missing, 'secretfile-2.svg'));
    assert.throws(() => buildSheet([missing]), /secretfile-2\.svg/);
  });
});

describe('command line', () => {
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });

  test('writes a sheet once and reports its marks', () => {
    const html = join(temp, 'sheet.html');
    const key = join(temp, 'key.tsv');
    const dirs = [folder('one', { run: 'one' }), folder('two', { run: 'two' })];
    const first = run('sheet', html, key, ...dirs);
    assert.equal(first.status, 0, first.stderr);
    const written = readFileSync(html, 'utf8');
    const { id, rows } = parseKey(readFileSync(key, 'utf8'));
    assert.equal(rows.length, 12);
    assert.ok(written.includes(id));

    const again = run('sheet', html, join(temp, 'other-key.tsv'), ...dirs);
    assert.equal(again.status, 1);
    assert.match(again.stderr, /exists/);
    assert.equal(existsSync(join(temp, 'other-key.tsv')), false);
    assert.equal(run('sheet', join(temp, 'other.html'), key, ...dirs).status, 1);
    assert.equal(existsSync(join(temp, 'other.html')), false);
    assert.equal(readFileSync(html, 'utf8'), written);

    const marks = join(temp, 'marks.json');
    writeFileSync(marks, JSON.stringify({ sheet: id, marks: { 1: { mark: 'good' } } }));
    const report = run('report', marks, key);
    assert.equal(report.status, 0, report.stderr);
    assert.match(report.stdout, /12 logos on the sheet, 1 marked, 11 unmarked/);

    writeFileSync(marks, JSON.stringify({ sheet: 'other', marks: {} }));
    const wrong = run('report', marks, key);
    assert.equal(wrong.status, 1);
    assert.match(wrong.stderr, /not of the same sheet/);
  });

  test('exits 2 on bad usage', () => {
    assert.equal(run().status, 2);
    assert.equal(run('sheet', 'a.html').status, 2);
    assert.equal(run('report', 'a').status, 2);
    assert.equal(run('sheet', 'a', 'b', 'c', '--shuffle', 'x').status, 2);
  });
});
