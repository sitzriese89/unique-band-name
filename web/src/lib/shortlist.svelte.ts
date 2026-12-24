// The shortlist (SPEC §6.6, ADR-55): names the visitor saved, kept in `localStorage`. Only the
// names are stored, never a verdict. Every change reads the stored list first, so two tabs
// agree. A change that could not be stored is kept here and applied again to what is stored,
// until it can be written or the page is closed.

export const SHORTLIST_KEY = 'ubn.shortlist';
export const SHORTLIST_LIMIT = 100;
const VERSION = 1;

/** Why the list is not stored: the browser won't, or what it holds is not ours to overwrite. */
export type ShortlistProblem = 'unsaved' | 'unreadable';

type Change = (names: string[]) => string[];

/** Names that differ only in case or in spaces around and between them are the same name. */
const nameKey = (name: string) => name.trim().replace(/\s+/g, ' ').toLowerCase();
const sameName = (a: string, b: string) => nameKey(a) === nameKey(b);

const indexOf = (names: string[], name: string) => names.findIndex((n) => sameName(n, name));

/** Puts `name` at `index`, unless it is there already or the list is full. */
const insert =
  (name: string, index: number): Change =>
  (names) => {
    if (name === '' || indexOf(names, name) >= 0 || names.length >= SHORTLIST_LIMIT) return names;
    return names.toSpliced(index, 0, name);
  };

/** The names of a stored value, `null` if it is not a list this version wrote. */
function parse(value: string): string[] | null {
  let data: unknown;
  try {
    data = JSON.parse(value);
  } catch {
    return null;
  }
  const { version, names } = (data ?? {}) as { version?: unknown; names?: unknown };
  if (version !== VERSION || !Array.isArray(names)) return null;
  if (!names.every((n): n is string => typeof n === 'string' && n.trim() !== '')) return null;
  return names.filter((n, i) => indexOf(names, n) === i);
}

export class Shortlist {
  /** The saved names as the visitor saw them, newest last. */
  names = $state.raw<string[]>([]);
  problem = $state<ShortlistProblem | null>(null);

  #storage: () => Storage;
  /** The changes that are not stored yet. */
  #pending: Change[] = [];

  constructor(storage: () => Storage) {
    this.#storage = storage;
    this.open();
  }

  /** Starts over from what is stored. */
  open() {
    this.#pending = [];
    this.refresh();
  }

  /** Reads the stored list again, after another tab wrote it. */
  refresh() {
    const { names, problem } = this.#read();
    this.names = this.#apply(names);
    this.problem = problem ?? (this.#pending.length > 0 ? 'unsaved' : null);
  }

  has(name: string): boolean {
    return indexOf(this.names, name) >= 0;
  }

  /** Saves a name, trimmed. `false` if the list is full. */
  save(name: string): boolean {
    this.#change((names) => insert(name.trim(), names.length)(names));
    return name.trim() === '' || this.has(name);
  }

  /** Removes a name and says where it was, `null` if it was not saved. */
  remove(name: string): number | null {
    let index = -1;
    this.#change((names) => {
      index = indexOf(names, name);
      return index < 0 ? names : names.toSpliced(index, 1);
    });
    // TypeScript does not see the change run.
    return (index as number) < 0 ? null : index;
  }

  /** Puts a removed name back in its place. */
  restore(name: string, index: number) {
    this.#change(insert(name, index));
  }

  clear() {
    this.#change(() => []);
  }

  /** Replaces a stored value that can't be read with this list. Only on the visitor's word. */
  discard() {
    try {
      this.#storage().removeItem(SHORTLIST_KEY);
    } catch {
      return;
    }
    this.#change((names) => names);
  }

  #read(): { names: string[]; problem: ShortlistProblem | null } {
    let value: string | null;
    try {
      value = this.#storage().getItem(SHORTLIST_KEY);
    } catch {
      return { names: [], problem: 'unsaved' };
    }
    if (value === null) return { names: [], problem: null };
    const names = parse(value);
    return names ? { names, problem: null } : { names: [], problem: 'unreadable' };
  }

  #apply(stored: string[]): string[] {
    return this.#pending.reduce((names, change) => change(names), stored);
  }

  #change(change: Change) {
    const { names, problem } = this.#read();
    this.#pending.push(change);
    this.names = this.#apply(names);
    this.problem = problem;
    if (problem) return;
    try {
      const value = JSON.stringify({ version: VERSION, names: this.names });
      this.#storage().setItem(SHORTLIST_KEY, value);
      this.#pending = [];
    } catch {
      this.problem = 'unsaved';
    }
  }
}

/** The shortlist of this browser. */
export const shortlist = new Shortlist(() => window.localStorage);

globalThis.window?.addEventListener('storage', (event) => {
  // `null` is another tab clearing everything.
  if (event.key === SHORTLIST_KEY || event.key === null) shortlist.refresh();
});
