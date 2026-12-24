// The shortlist in the browser's storage (ADR-55).
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SHORTLIST_KEY, SHORTLIST_LIMIT, Shortlist, shortlist } from './shortlist.svelte';

const store = () => new Shortlist(() => localStorage);
const stored = () => JSON.parse(localStorage.getItem(SHORTLIST_KEY)!) as unknown;
const put = (value: string) => localStorage.setItem(SHORTLIST_KEY, value);
const hundred = () => Array.from({ length: SHORTLIST_LIMIT }, (_, i) => `Name ${i}`);

const fails = (method: 'getItem' | 'setItem') =>
  vi.spyOn(Storage.prototype, method).mockImplementation(() => {
    throw new DOMException('no', 'SecurityError');
  });

/** What another tab does: it writes, and this one gets the event. */
function otherTab(names: string[]) {
  put(JSON.stringify({ version: 1, names }));
  window.dispatchEvent(new StorageEvent('storage', { key: SHORTLIST_KEY }));
}

afterEach(() => vi.restoreAllMocks());

describe('saving and removing', () => {
  it('keeps the names as they were given, newest last, under one key with a version', () => {
    const list = store();
    expect(list.names).toEqual([]);
    expect(list.save('Pale Rust')).toBe(true);
    expect(list.save('  The QUIET moon ')).toBe(true);
    expect(stored()).toEqual({ version: 1, names: ['Pale Rust', 'The QUIET moon'] });
    expect(store().names).toEqual(['Pale Rust', 'The QUIET moon']);
    expect(localStorage.length).toBe(1);
  });

  it('takes names that differ in case or spacing as one, and keeps the first spelling', () => {
    const list = store();
    list.save('Pale  Rust');
    expect(list.save(' pale rust ')).toBe(true);
    expect(list.names).toEqual(['Pale  Rust']);
    expect(list.has('PALE RUST')).toBe(true);
    expect(list.has('PaleRust')).toBe(false);
    list.remove('pale   RUST');
    expect(list.names).toEqual([]);
    expect(stored()).toEqual({ version: 1, names: [] });
  });

  it('saves nothing blank', () => {
    const list = store();
    list.save('   ');
    expect(list.names).toEqual([]);
  });

  it('puts a removed name back where it was', () => {
    const list = store();
    for (const name of ['A', 'B', 'C']) list.save(name);
    expect(list.remove('B')).toBe(1);
    expect(list.remove('B')).toBeNull();
    list.restore('B', 1);
    expect(list.names).toEqual(['A', 'B', 'C']);
  });

  it('removes all', () => {
    const list = store();
    list.save('A');
    list.clear();
    expect(list.names).toEqual([]);
    expect(store().names).toEqual([]);
  });

  it(`refuses a name past ${SHORTLIST_LIMIT}, and takes one already there`, () => {
    put(JSON.stringify({ version: 1, names: hundred() }));
    const list = store();
    expect(list.save('One More')).toBe(false);
    expect(list.save('name 3')).toBe(true);
    expect(list.names).toEqual(hundred());
    list.remove('Name 3');
    expect(list.save('One More')).toBe(true);
    expect(list.names).toHaveLength(SHORTLIST_LIMIT);
  });

  it('loses no name of a stored list that is longer than the limit', () => {
    put(JSON.stringify({ version: 1, names: [...hundred(), 'Extra'] }));
    const list = store();
    list.remove('Name 0');
    expect(list.names).toHaveLength(SHORTLIST_LIMIT);
    expect(list.names).toContain('Extra');
  });
});

describe('a stored value that cannot be read', () => {
  it.each([
    ['broken JSON', '{"version":1,"names":['],
    ['another value', '"hello"'],
    ['null', 'null'],
    ['no version', '{"names":["A"]}'],
    ['a newer version', '{"version":2,"names":["A"],"more":true}'],
    ['names of the wrong kind', '{"version":1,"names":["A",7]}'],
    ['a blank name', '{"version":1,"names":[" "]}'],
    ['names that are no list', '{"version":1,"names":"A"}'],
  ])('is left as it is: %s', (_, value) => {
    put(value);
    const list = store();
    expect(list.names).toEqual([]);
    expect(list.problem).toBe('unreadable');
    expect(list.save('Pale Rust')).toBe(true);
    list.remove('other');
    list.clear();
    list.save('Quiet Moon');
    expect(list.names).toEqual(['Quiet Moon']);
    expect(localStorage.getItem(SHORTLIST_KEY)).toBe(value);
  });

  it('is replaced only when the visitor discards it', () => {
    put('{"version":2}');
    const list = store();
    list.save('Pale Rust');
    list.discard();
    expect(list.problem).toBeNull();
    expect(stored()).toEqual({ version: 1, names: ['Pale Rust'] });
  });
});

describe('storage that fails', () => {
  it('works in memory when reading throws', () => {
    fails('getItem');
    const list = store();
    expect(list.problem).toBe('unsaved');
    list.save('Pale Rust');
    list.save('Quiet Moon');
    list.remove('Pale Rust');
    expect(list.names).toEqual(['Quiet Moon']);
  });

  it('works in memory when the storage itself cannot be reached', () => {
    const list = new Shortlist(() => {
      throw new DOMException('blocked', 'SecurityError');
    });
    list.save('Pale Rust');
    expect(list.names).toEqual(['Pale Rust']);
    expect(list.problem).toBe('unsaved');
  });

  it('keeps the names when writing throws, and stores them once it can', () => {
    const list = store();
    list.save('A');
    const write = fails('setItem');
    list.save('B');
    expect(list.names).toEqual(['A', 'B']);
    expect(list.problem).toBe('unsaved');
    write.mockRestore();
    list.save('C');
    expect(list.problem).toBeNull();
    expect(stored()).toEqual({ version: 1, names: ['A', 'B', 'C'] });
  });
});

describe('another tab', () => {
  it('is followed when it writes', () => {
    shortlist.save('A');
    otherTab(['A', 'B']);
    expect(shortlist.names).toEqual(['A', 'B']);
    localStorage.clear();
    window.dispatchEvent(new StorageEvent('storage', { key: null }));
    expect(shortlist.names).toEqual([]);
  });

  it('is not undone by a save that comes before its event', () => {
    const list = store();
    list.save('A');
    put(JSON.stringify({ version: 1, names: ['A', 'B'] }));
    list.save('C');
    expect(list.names).toEqual(['A', 'B', 'C']);
  });

  it('leaves this tab its unstored names', () => {
    const write = fails('setItem');
    shortlist.save('Mine');
    write.mockRestore();
    otherTab(['Theirs']);
    expect(shortlist.names).toEqual(['Theirs', 'Mine']);
  });

  it('does not matter for another key', () => {
    shortlist.save('A');
    put(JSON.stringify({ version: 1, names: [] }));
    window.dispatchEvent(new StorageEvent('storage', { key: 'something else' }));
    expect(shortlist.names).toEqual(['A']);
  });
});
