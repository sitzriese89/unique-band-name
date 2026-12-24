<!--
  The shortlist page (`/shortlist`, SPEC §6.6, ADR-55): the saved names, each in the box of the
  generator's list (`NameEntry`), so it can be checked in place. No name is checked by itself.
  Up to five can be chosen and compared. "Remove" leaves "Undo" in the name's place; "Remove all"
  asks first. The route keeps `capture()` for Back; tests pass their own `load`.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { tick, untrack } from 'svelte';
  import { getCheck, type CheckResult } from './api';
  import { MAX_COMPARE_NAMES } from './compare';
  import ConfirmButton from './ConfirmButton.svelte';
  import { rateLimitMessage } from './format';
  import { emptyBox, type NameBox } from './nameBox';
  import NameEntry from './NameEntry.svelte';
  import { comparePath } from './paths';
  import { scrollBack } from './scrollBack';
  import { shortlist } from './shortlist.svelte';
  import { buttonStyle, linkStyle } from './styles';
  import { Wait } from './wait.svelte';

  let {
    navigate,
    load = getCheck,
  }: {
    navigate: (path: string) => unknown;
    load?: (name: string) => Promise<CheckResult>;
  } = $props();

  const names = $derived(shortlist.names);

  /** `/compare` splits names at commas (SPEC §7.2). */
  const comparable = (name: string) => !name.includes(',');

  // The answers of the checks, by name. A removed name keeps its box, for Undo. The prefix keeps
  // a name like "constructor" apart from what every object has.
  const boxKey = (name: string) => `:${name}`;
  let boxes = $state<Record<string, NameBox>>({});
  $effect.pre(() => {
    const current = names;
    untrack(() => {
      for (const name of current) boxes[boxKey(name)] ??= emptyBox();
    });
  });

  // All names are chosen at the start, if `/compare` can take them all.
  let picked = $state<string[]>(
    shortlist.names.length <= MAX_COMPARE_NAMES ? shortlist.names.filter(comparable) : [],
  );
  const chosen = $derived(
    names.filter((name) => picked.includes(name)).slice(0, MAX_COMPARE_NAMES),
  );
  let compareNote = $state('');

  /** The latest removal, which can be undone. */
  let removed = $state<{ name: string; index: number } | null>(null);
  const undoable = $derived(removed && !shortlist.has(removed.name) ? removed : null);

  /** What is listed: the names, and "Undo" in the place of the removed one. */
  const rows = $derived.by(() => {
    const rows: { name: string; gone: boolean }[] = names.map((name) => ({ name, gone: false }));
    if (undoable) rows.splice(undoable.index, 0, { name: undoable.name, gone: true });
    return rows;
  });

  let said = $state('');
  const wait = new Wait();

  let title: HTMLHeadingElement;
  let undoButton = $state<HTMLButtonElement>();
  let list = $state<HTMLUListElement>();

  async function remove(name: string) {
    const index = shortlist.remove(name);
    if (index === null) return;
    removed = { name, index };
    compareNote = '';
    said = `Removed ${name}.`;
    await tick();
    undoButton?.focus();
  }

  async function undo() {
    if (!undoable) return;
    const { name, index } = undoable;
    shortlist.restore(name, index);
    // The list may have filled up in another tab: then Undo stays.
    if (!shortlist.has(name)) {
      said = `Your shortlist is full. ${name} was not brought back.`;
      return;
    }
    removed = null;
    said = `${name} is back.`;
    await tick();
    list?.querySelector<HTMLElement>(`[data-row="${shortlist.names.indexOf(name)}"]`)?.focus();
  }

  async function removeAll() {
    shortlist.clear();
    removed = null;
    compareNote = '';
    said = 'Removed all names.';
    await tick();
    title.focus();
  }

  function choose(event: Event & { currentTarget: HTMLInputElement }, name: string) {
    const box = event.currentTarget;
    compareNote = '';
    if (!box.checked) {
      picked = chosen.filter((n) => n !== name);
    } else if (chosen.length < MAX_COMPARE_NAMES) {
      picked = [...chosen, name];
    } else {
      box.checked = false;
      compareNote = `You can compare up to ${MAX_COMPARE_NAMES} names at once. Untick one to choose another.`;
      said = compareNote;
    }
  }

  function compare() {
    if (chosen.length === 0) {
      compareNote = 'Tick at least one name.';
      said = compareNote;
      return;
    }
    navigate(comparePath(chosen));
  }

  export interface Snapshot {
    boxes: Record<string, NameBox>;
    picked: string[];
    scrollY: number;
  }

  /** What Back brings back: the answers, the choice and the place. */
  export function capture(): Snapshot {
    return {
      boxes: $state.snapshot(boxes),
      picked: $state.snapshot(picked),
      scrollY: window.scrollY,
    };
  }

  export function restore(taken: Snapshot) {
    boxes = { ...boxes, ...taken.boxes };
    picked = taken.picked;
    scrollBack(taken.scrollY);
  }

  const id = $props.id();
</script>

<svelte:head>
  <title>Shortlist — Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-10 sm:px-8 sm:py-16">
  <p role="status" class="sr-only" data-testid="shortlist-announcement">{said}</p>

  <h1 bind:this={title} tabindex="-1" class="font-display text-headline text-paper uppercase">
    Shortlist
  </h1>
  <p class="mt-4 max-w-2xl text-lg text-muted">
    The names you saved, kept in this browser only. A name is checked when you ask.
  </p>

  {#if shortlist.problem}
    <div
      class="mt-6 flex max-w-2xl flex-col items-start gap-3 rounded-sm border-2 border-line-strong px-4 py-3 text-paper"
      data-testid="storage-note"
    >
      {#if shortlist.problem === 'unsaved'}
        <p>
          This browser isn't storing your shortlist: it is lost when you close or reload the page.
        </p>
      {:else}
        <p>
          The shortlist stored in this browser can't be read, perhaps because a newer version of the
          site saved it (reload the page to get that). It is left as it is, and names you save now
          are lost when you close or reload the page.
        </p>
        <ConfirmButton
          label="Discard the stored list"
          question="Discard it? The names in it are lost."
          confirm="Yes, discard it"
          onconfirm={() => shortlist.discard()}
        />
      {/if}
    </div>
  {/if}

  {#if names.length === 0}
    <p class="mt-8 text-xl text-paper" data-testid="empty">
      No names saved yet. <a href={resolve('/generate')} class={linkStyle}>Generate a name</a>
    </p>
  {:else}
    <div class="mt-8 flex flex-col items-start gap-3">
      <p class="text-muted">
        Tick up to {MAX_COMPARE_NAMES} names to compare them.
      </p>
      <div class="flex flex-wrap items-center gap-3">
        <button
          type="button"
          onclick={compare}
          aria-disabled={chosen.length === 0 ? 'true' : undefined}
          class={buttonStyle}
        >
          {chosen.length === 0
            ? 'Compare'
            : `Compare ${chosen.length} ${chosen.length === 1 ? 'name' : 'names'}`}
        </button>
        <ConfirmButton
          label="Remove all"
          question="Remove all {names.length} {names.length === 1 ? 'name' : 'names'}?"
          confirm="Yes, remove all"
          onconfirm={removeAll}
        />
      </div>
      {#if compareNote}
        <p class="text-paper" data-testid="compare-note">{compareNote}</p>
      {/if}
      {#if wait.waiting}
        <p id="{id}-wait" class="text-paper">{rateLimitMessage(wait.left)}</p>
      {/if}
    </div>
  {/if}

  {#if rows.length > 0}
    <ul bind:this={list} class="mt-4 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
      {#each rows as row (row.name)}
        {#if row.gone}
          <li
            class="flex min-w-0 flex-wrap items-center justify-between gap-2 rounded-sm border-2 border-dashed border-line-strong px-3 py-2 text-paper"
            data-testid="removed"
          >
            <span class="min-w-0 break-words">Removed {row.name}</span>
            <button
              type="button"
              bind:this={undoButton}
              onclick={undo}
              aria-label="Undo removing {row.name}"
              class="{linkStyle} cursor-pointer"
            >
              Undo
            </button>
          </li>
        {:else if boxes[boxKey(row.name)]}
          {@const index = names.indexOf(row.name)}
          <NameEntry
            entry={{ name: row.name, words: [] }}
            bind:box={boxes[boxKey(row.name)]}
            heading="h2"
            waitLeft={wait.left}
            waitId="{id}-wait"
            {load}
            onlimit={(seconds) => wait.limit(seconds)}
            onsay={(message) => (said = message)}
          >
            {#snippet before()}
              <span class="flex flex-col pt-1.5">
                <input
                  type="checkbox"
                  checked={chosen.includes(row.name)}
                  onchange={(event) => choose(event, row.name)}
                  disabled={!comparable(row.name)}
                  aria-label="Compare {row.name}"
                  aria-describedby={comparable(row.name) ? undefined : `${id}-comma-${index}`}
                  class="size-4 accent-accent disabled:cursor-not-allowed"
                />
                {#if !comparable(row.name)}
                  <span id="{id}-comma-{index}" class="sr-only">
                    Has a comma, so it can't be compared.
                  </span>
                {/if}
              </span>
            {/snippet}
            {#snippet actions()}
              <button
                type="button"
                data-row={index}
                onclick={() => remove(row.name)}
                aria-label="Remove {row.name}"
                class="{linkStyle} cursor-pointer"
              >
                Remove
              </button>
            {/snippet}
          </NameEntry>
        {/if}
      {/each}
    </ul>
    {#if names.some((name) => !comparable(name))}
      <p class="mt-3 text-sm text-muted">
        A name with a comma can't be compared: its box can't be ticked.
      </p>
    {/if}
  {/if}
</main>
