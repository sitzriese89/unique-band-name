<!--
  One name on the compare page (SPEC §6.3): "Checking…" until its `result` event arrives, then
  the verdict, the counts, the top match and a link to the full result; or, if its check
  didn't finish, why, with a retry of this name alone (`GET /api/check`).
-->
<script lang="ts">
  import { ApiError, type CheckResult } from './api';
  import AvailabilityRow from './AvailabilityRow.svelte';
  import type { CompareEvent } from './compare';
  import {
    decidingNumber,
    partialNote,
    rateLimitMessage,
    releases,
    sentence,
    years,
  } from './format';
  import { resolve } from '$app/paths';
  import { checkSlug } from './paths';
  import VerdictBadge from './VerdictBadge.svelte';

  let {
    query,
    event = null,
    load,
  }: {
    /** The name as typed; the event's spelling once it arrives. */
    query: string;
    /** This name's `result` event, `null` while it is being checked. */
    event?: CompareEvent | null;
    /** Checks this name again on its own. */
    load: (name: string) => Promise<CheckResult>;
  } = $props();

  type Failure = { code: string; message: string; retryAfter: number | null };
  type View =
    | { kind: 'checking' }
    | { kind: 'checked'; result: CheckResult }
    | { kind: 'failed'; failure: Failure };

  // A retry of this card replaces what the stream said.
  let retried = $state<View | null>(null);

  const view = $derived.by((): View => {
    if (retried) return retried;
    if (event === null) return { kind: 'checking' };
    if ('result' in event) return { kind: 'checked', result: event.result };
    return {
      kind: 'failed',
      failure: { code: event.error, message: event.message, retryAfter: event.retry_after ?? null },
    };
  });

  async function retry() {
    retried = { kind: 'checking' };
    try {
      retried = { kind: 'checked', result: await load(query) };
    } catch (error) {
      retried = {
        kind: 'failed',
        failure:
          error instanceof ApiError
            ? { code: error.code ?? 'error', message: error.message, retryAfter: error.retryAfter }
            : { code: 'unreachable', message: '', retryAfter: null },
      };
    }
  }

  const failure = $derived(view.kind === 'failed' ? view.failure : null);
  const rateLimited = $derived(failure?.code === 'rate_limited');

  // Seconds until a rate-limited name can be tried again, counting down.
  let waitLeft = $state<number | null>(null);
  $effect(() => {
    if (!rateLimited || failure?.retryAfter == null) {
      waitLeft = null;
      return;
    }
    waitLeft = failure.retryAfter;
    const timer = setInterval(() => {
      if (waitLeft !== null && waitLeft > 0) waitLeft -= 1;
    }, 1000);
    return () => clearInterval(timer);
  });
  const waiting = $derived(rateLimited && waitLeft !== null && waitLeft > 0);

  const failureText = $derived.by(() => {
    if (!failure) return '';
    if (rateLimited) return rateLimitMessage(waitLeft);
    if (failure.code === 'unreachable') return "Couldn't reach the server.";
    return sentence(failure.message);
  });

  // The match the verdict rests on if there is one, otherwise the first (exact ones come first).
  const top = $derived.by(() => {
    if (view.kind !== 'checked') return null;
    const { matches } = view.result.summary;
    return matches[view.result.verdict.deciding_match ?? 0] ?? null;
  });

  const topFacts = $derived(
    top
      ? [top.country, years(top), releases(top.release_count)].filter(
          (fact): fact is string => fact !== null,
        )
      : [],
  );

  // With the `popularity` rule, the number that made the top match red.
  const topNumber = $derived(
    view.kind === 'checked' ? decidingNumber(view.result.verdict, top) : null,
  );

  const id = $props.id();

  const button =
    'self-start rounded-sm border-2 border-line-strong px-3 py-1 font-display text-base tracking-wide text-paper uppercase hover:border-accent hover:text-accent disabled:cursor-not-allowed disabled:opacity-50';
</script>

<article
  aria-labelledby="{id}-name"
  aria-busy={view.kind === 'checking' ? 'true' : undefined}
  data-state={view.kind}
  class={[
    'flex flex-col items-start gap-3 rounded-sm border-2 bg-surface p-5',
    view.kind === 'failed' ? 'border-verdict-red' : 'border-line-strong',
  ]}
>
  <h2 id="{id}-name" class="max-w-full font-display text-3xl break-words text-paper uppercase">
    {query}
  </h2>

  {#if view.kind === 'checking'}
    <p class="flex items-center gap-3 text-paper">
      <span class="flex gap-1.5" aria-hidden="true">
        {#each [0, 150, 300] as delay (delay)}
          <span
            class="size-2.5 rounded-full bg-accent motion-safe:animate-bounce"
            style:animation-delay="{delay}ms"
          ></span>
        {/each}
      </span>
      Checking…
    </p>
  {:else if view.kind === 'failed'}
    <p class="font-display text-xl tracking-wide text-verdict-red uppercase">
      {rateLimited ? 'Slow down' : "Couldn't check"}
    </p>
    <p id="{id}-failure" class="text-paper" data-testid="failure">{failureText}</p>
    <button
      type="button"
      onclick={retry}
      disabled={waiting}
      aria-describedby={waiting ? `${id}-failure` : undefined}
      class={button}
    >
      Try again
    </button>
  {:else}
    {@const { verdict, summary } = view.result}
    {#if verdict.confidence === 'none'}
      <p
        class="rounded-sm border-2 border-line-strong px-3 py-1 font-display text-lg tracking-wide text-paper uppercase"
      >
        Couldn't be checked
      </p>
    {:else}
      <VerdictBadge level={verdict.level} />
    {/if}
    <p class="text-paper">{verdict.reason}.</p>
    {#if partialNote(verdict)}
      <p class="text-sm text-muted" data-testid="partial-note">
        Lower confidence: {partialNote(verdict)}.
      </p>
    {/if}
    {#if verdict.confidence !== 'none'}
      <p class="text-muted" data-testid="counts">
        {summary.counts.exact} with the same name, {summary.counts.near} with a similar name
      </p>
    {/if}
    {#if top}
      <p class="text-sm text-muted" data-testid="top-match">
        Top match: <span class="font-semibold text-paper">{top.name}</span>
        {#if topFacts.length > 0}({topFacts.join(', ')}){/if}
        {#if topNumber}
          <span class="block font-semibold text-paper" data-testid="top-number">
            {topNumber.number.label}
          </span>
        {/if}
      </p>
    {/if}
    <AvailabilityRow availability={view.result.availability} />
  {/if}

  {#if view.kind !== 'checking'}
    <a
      href={resolve('/check/[slug]', { slug: checkSlug(query) })}
      aria-label="Full result for {query}"
      class="mt-auto font-medium text-accent underline underline-offset-2 hover:text-paper"
    >
      Full result
    </a>
  {/if}
</article>
