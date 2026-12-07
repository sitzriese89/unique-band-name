<!--
  The compare page (`/compare?names=a,b,c`, SPEC §6.3): one `GET /api/compare` stream for the
  names, and a card per name that fills in when its `result` event arrives, in whatever order
  they come. The route passes the names; tests pass their own `open` (the stream) and `load`
  (a single check, for a card's retry).
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { ApiError, getCheck, type CheckResult } from './api';
  import { openCompare, type CompareEvent, type OpenCompare } from './compare';
  import CompareCard from './CompareCard.svelte';
  import CompareForm from './CompareForm.svelte';
  import CopyLink from './CopyLink.svelte';
  import { sentence } from './format';

  let {
    names,
    navigate,
    open = openCompare,
    load = (n: string) => getCheck(n),
    url = () => window.location.href,
    clipboard,
  }: {
    /** The names of the URL, split, trimmed and without blanks. */
    names: string[];
    navigate: (path: string) => unknown;
    open?: OpenCompare;
    load?: (name: string) => Promise<CheckResult>;
    url?: () => string;
    clipboard?: Pick<Clipboard, 'writeText'>;
  } = $props();

  type Slot = { query: string; event: CompareEvent | null };
  type Status = 'streaming' | 'done' | 'failed';

  // One slot per name, by the event's `index`. Until the events come the slots are the names as
  // the URL gives them; the server may merge spellings of one name, and `done` says how many.
  let slots = $state<Slot[]>([]);
  let status = $state<Status>('streaming');
  let error = $state<unknown>(null);
  let attempt = $state(0);
  // Each stream's cards are new cards, so a card's own retry doesn't outlive its compare.
  let run = $state(0);

  $effect(() => {
    const current = names;
    void attempt;
    slots = current.map((query) => ({ query, event: null }));
    status = 'streaming';
    error = null;
    untrack(() => (run += 1));
    if (current.length === 0) return;
    return open(current, {
      onresult(event) {
        slots[event.index] = { query: event.query, event };
      },
      ondone(count) {
        slots = slots.slice(0, count);
        status = 'done';
      },
      onerror(e) {
        // Keep the names that came; the others won't.
        slots = slots.filter((slot) => slot.event !== null);
        status = 'failed';
        error = e;
      },
    });
  });

  const badRequest = $derived(error instanceof ApiError && error.status === 400);
  const answered = $derived(slots.filter((slot) => slot.event !== null).length);

  const announcement = $derived.by(() => {
    if (names.length === 0) return '';
    if (status === 'failed')
      return badRequest ? "Can't compare these names." : 'The compare failed.';
    if (status === 'done')
      return `All ${slots.length} ${slots.length === 1 ? 'name' : 'names'} checked.`;
    return `Checked ${answered} of ${slots.length} names…`;
  });

  const button =
    'rounded-sm border-2 border-line-strong px-4 py-2 font-display text-lg tracking-wide text-paper uppercase hover:border-accent hover:text-accent';
</script>

<svelte:head>
  <title>Compare names — Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-10 sm:px-8 sm:py-16">
  <p role="status" class="sr-only" data-testid="announcement">{announcement}</p>

  <h1 class="font-display text-headline text-paper uppercase">Compare names</h1>
  <p class="mt-4 max-w-2xl text-lg text-muted">
    Up to five names side by side. Each card fills in as its check finishes.
  </p>

  {#if names.length > 0}
    {#if status === 'failed'}
      <section
        aria-labelledby="compare-failed"
        class="mt-8 flex flex-col items-start gap-3"
        data-testid="compare-failed"
      >
        <h2
          id="compare-failed"
          class="font-display text-3xl tracking-wide text-verdict-red uppercase"
        >
          {badRequest ? "Can't compare these names" : 'Something went wrong'}
        </h2>
        <p class="text-xl text-paper">
          {#if badRequest && error instanceof ApiError}
            {sentence(error.message)}
          {:else if error instanceof ApiError}
            The server had a problem ({error.status}). Try again in a moment.
          {:else}
            Couldn't reach the server. Check your connection and try again.
          {/if}
        </p>
        {#if !badRequest}
          <button type="button" onclick={() => (attempt += 1)} class={button}>Try again</button>
        {/if}
      </section>
    {/if}

    {#if slots.length > 0}
      {#key run}
        <ul class="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-3" data-testid="cards">
          {#each slots as slot, i (i)}
            <li class="flex flex-col *:flex-1">
              <CompareCard query={slot.query} event={slot.event} {load} />
            </li>
          {/each}
        </ul>
      {/key}
      {#if status === 'done'}
        <div class="mt-6">
          <CopyLink url={url()} {clipboard} />
        </div>
      {/if}
    {/if}
  {/if}

  <section aria-labelledby="names-heading" class="mt-12">
    <h2 id="names-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
      {names.length > 0 ? 'Change the names' : 'Your names'}
    </h2>
    <div class="mt-4 max-w-2xl">
      {#key names.join(',')}
        <CompareForm {names} {navigate} />
      {/key}
    </div>
  </section>
</main>
