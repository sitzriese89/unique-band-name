<!--
  A list of generated names that no source was asked about (SPEC §6.5, ADR-51). It says so on
  every entry and gives no verdict. "Check" leads to the name's result page, "Keep" hands a word
  the server marks `keepable` to the page, unless it is `included`: that one was asked for.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import type { ListedName } from './api';
  import { checkSlug } from './paths';

  let {
    names,
    held,
    onkeep,
  }: {
    names: ListedName[];
    /** Whether Keep has to wait. */
    held: boolean;
    onkeep: (word: string) => void;
  } = $props();

  let heading: HTMLHeadingElement;

  /** Puts the focus and the view at the start of the list. */
  export function focusHeading() {
    heading.focus({ preventScroll: true });
    // jsdom has no `scrollIntoView`.
    heading.scrollIntoView?.({ block: 'start' });
  }

  const offered = (entry: ListedName) => entry.words.filter((w) => w.keepable && !w.included);
</script>

<section aria-labelledby="names-heading" class="mt-12" data-testid="names">
  <h2
    bind:this={heading}
    id="names-heading"
    tabindex="-1"
    class="scroll-mt-4 font-display text-3xl tracking-wide text-paper uppercase"
  >
    {names.length}
    {names.length === 1 ? 'name' : 'names'}, not checked yet
  </h2>
  <p class="mt-2 text-muted">
    Some may be taken already: Check finds out.
    {#if names.some((entry) => offered(entry).length > 0)}
      Keep makes a new list with that word.
    {/if}
  </p>
  <ul class="mt-4 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
    {#each names as entry (entry.name)}
      <li
        class="flex min-w-0 flex-col gap-2 rounded-sm border-2 border-line-strong bg-surface px-3 py-2"
        data-testid="name"
      >
        <h3 class="font-display text-xl break-words text-paper uppercase">{entry.name}</h3>
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <span class="text-sm text-muted">Not checked</span>
          <a
            href={resolve('/check/[slug]', { slug: checkSlug(entry.name) })}
            aria-label="Check {entry.name}"
            class="font-medium text-accent underline underline-offset-2 hover:text-paper focus-visible:outline-offset-2"
          >
            Check
          </a>
          {#if offered(entry).length > 0}
            <ul class="flex max-w-full flex-wrap gap-1.5" aria-label="Keep a word of {entry.name}">
              {#each offered(entry) as w, i (i)}
                <li class="max-w-full">
                  <button
                    type="button"
                    onclick={() => onkeep(w.text)}
                    aria-disabled={held ? 'true' : undefined}
                    class="max-w-full rounded-sm border-2 border-line-strong px-2 py-0.5 text-sm break-words text-paper hover:border-accent hover:text-accent aria-disabled:cursor-not-allowed aria-disabled:opacity-60"
                  >
                    Keep {w.text}
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
</section>
