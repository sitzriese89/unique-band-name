<!--
  A list of generated names that no source was asked about (SPEC §6.5, ADR-51). Each entry says
  so until its "Check" answers in place (`NameEntry`, ADR-53). "Keep" hands a word the server
  marks `keepable` to the page, unless it is `included`: that one was asked for.
-->
<script lang="ts">
  import type { CheckResult, ListedName } from './api';
  import { answerFor, type NameBox } from './nameBox';
  import NameEntry from './NameEntry.svelte';

  let {
    names,
    boxes = $bindable(),
    held,
    waitLeft,
    waitId,
    load,
    onkeep,
    onlimit,
  }: {
    names: ListedName[];
    /** What each entry keeps, in the order of `names`. */
    boxes: NameBox[];
    /** Whether Keep has to wait. */
    held: boolean;
    waitLeft: number | null;
    waitId: string;
    load: (name: string) => Promise<CheckResult>;
    onkeep: (word: string) => void;
    onlimit: (seconds: number) => void;
  } = $props();

  let heading: HTMLHeadingElement;

  /** Puts the focus and the view at the start of the list. */
  export function focusHeading() {
    heading.focus({ preventScroll: true });
    // jsdom has no `scrollIntoView`.
    heading.scrollIntoView?.({ block: 'start' });
  }

  // The latest answer, for screen readers. A new list starts without one.
  let said = $derived(names && '');

  /** How many of the names shown have an answer. */
  const checked = $derived(
    names.filter((entry, i) => {
      const answer = answerFor(boxes[i], boxes[i].changed ?? entry.name);
      return answer !== undefined && answer.confidence !== 'none';
    }).length,
  );
  const state = $derived.by(() => {
    if (checked === 0) return 'not checked yet';
    if (checked < names.length) return `${checked} checked`;
    return names.length === 1 ? 'checked' : 'all checked';
  });
  const keeps = $derived(names.some((entry) => entry.words.some((w) => w.keepable && !w.included)));
</script>

<section aria-labelledby="names-heading" class="mt-12" data-testid="names">
  <p role="status" class="sr-only" data-testid="check-announcement">{said}</p>
  <h2
    bind:this={heading}
    id="names-heading"
    tabindex="-1"
    class="scroll-mt-4 font-display text-3xl tracking-wide text-paper uppercase"
  >
    {names.length}
    {names.length === 1 ? 'name' : 'names'}, {state}
  </h2>
  <p class="mt-2 text-muted">
    {#if checked === 0}
      Some may be taken already: Check finds out.
    {:else if checked < names.length}
      The others may be taken already: Check finds out.
    {/if}
    {#if keeps}
      Keep makes a new list with that word.
    {/if}
  </p>
  <!-- A new list gets new entries, also for a name it shares with the old one. -->
  {#key names}
    <ul class="mt-4 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
      {#each names as entry, i (entry.name)}
        <NameEntry
          {entry}
          bind:box={boxes[i]}
          {held}
          {waitLeft}
          {waitId}
          {load}
          {onkeep}
          {onlimit}
          onsay={(message) => (said = message)}
        />
      {/each}
    </ul>
  {/key}
</section>
