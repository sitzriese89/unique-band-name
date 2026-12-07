<!--
  A finished check (SPEC §5.3): the verdict with its reason and confidence, the counts per
  source, the matches, when it was checked, the variants of a taken name (§6.2) and the
  trademark disclaimer (SPEC §5.4).
  With confidence `none` no source answered: it says so and never shows "Likely free" (§5.2).
-->
<script lang="ts">
  import { getCheck, type CheckResult } from './api';
  import CopyLink from './CopyLink.svelte';
  import {
    SOURCE_NAMES,
    UNAVAILABLE_REASONS,
    checkedWhen,
    contributingSources,
    joinWords,
    notUsed,
    partialNote,
  } from './format';
  import MatchList from './MatchList.svelte';
  import VariantList from './VariantList.svelte';
  import VerdictBadge from './VerdictBadge.svelte';

  let {
    result,
    onretry,
    now = new Date(),
    url,
    clipboard,
    load = (n: string) => getCheck(n),
  }: {
    result: CheckResult;
    onretry: () => void;
    /** Checks a variant when it is clicked. */
    load?: (name: string) => Promise<CheckResult>;
    /** The time "Checked … ago" counts from. */
    now?: Date;
    /** The shareable URL of this result. */
    url: string;
    clipboard?: Pick<Clipboard, 'writeText'>;
  } = $props();

  const verdict = $derived(result.verdict);
  const unchecked = $derived(verdict.confidence === 'none');
  const note = $derived(partialNote(verdict));
  const checkedAt = $derived(new Date(result.checked_at));
  const counts = $derived(result.summary.counts);
  const foundOn = $derived(contributingSources(result.summary));
  // Optional sources the server runs without are no failure: listed quietly, apart (§5.3).
  const usedSources = $derived(result.summary.sources.filter((s) => !notUsed(s, verdict)));
  const unusedSources = $derived(result.summary.sources.filter((s) => notUsed(s, verdict)));
  // ListenBrainz isn't a source of its own: credit it where its listener counts show.
  const listenBrainz = $derived(
    result.summary.matches.some((m) =>
      m.candidates.some((c) => c.source === 'musicbrainz' && c.listeners !== null),
    ),
  );

  const button =
    'rounded-sm border-2 border-line-strong px-4 py-2 font-display text-lg tracking-wide text-paper uppercase hover:border-accent hover:text-accent';
</script>

<section aria-labelledby="result-name" class="flex flex-col items-start gap-5">
  <h1
    id="result-name"
    class={[
      'max-w-full font-display break-words text-paper uppercase',
      result.query.length > 18 ? 'text-headline' : 'text-display',
    ]}
  >
    {result.query}
  </h1>

  {#if unchecked}
    <div class="flex flex-col items-start gap-3" data-testid="unchecked">
      <span
        class="inline-flex items-center gap-2 rounded-sm border-2 border-line-strong px-4 py-2 font-display text-3xl tracking-wide text-paper uppercase sm:text-5xl"
      >
        <svg
          class="size-8 sm:size-12"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.5"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <circle cx="12" cy="12" r="10" />
          <path d="M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 17.5v.01" />
        </svg>
        Couldn't be checked
      </span>
      <p class="text-xl text-paper">{verdict.reason}.</p>
      <p class="max-w-2xl text-muted">
        None of the music databases answered, so we can't say whether this name is free. That is
        usually over in a minute.
      </p>
      <button type="button" onclick={onretry} class={button}>Try again</button>
    </div>
  {:else}
    <VerdictBadge level={verdict.level} size="lg" />
    <p class="max-w-3xl text-xl text-paper sm:text-2xl">{verdict.reason}.</p>
    {#if note}
      <p
        class="flex max-w-3xl items-start gap-2 rounded-sm border-2 border-line-strong px-4 py-3 text-paper"
        data-testid="partial-note"
      >
        <svg
          class="mt-0.5 size-5 shrink-0"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.5"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <circle cx="12" cy="12" r="10" />
          <path d="M12 11v6M12 7.5v.01" />
        </svg>
        <span><span class="font-semibold">Lower confidence.</span> {note}.</span>
      </p>
    {/if}
  {/if}

  <p class="text-sm text-faint">
    Checked
    <time datetime={result.checked_at} title={checkedAt.toLocaleString('en-GB')}>
      {checkedWhen(checkedAt, now)}
    </time>{#if result.cached}&nbsp;· from the cache{/if}
  </p>

  {#if !unchecked}
    <CopyLink {url} {clipboard} />
  {/if}
</section>

{#if !unchecked && result.variants.length > 0}
  <section aria-labelledby="variants-heading" class="mt-12">
    <h2 id="variants-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
      Try a variant
    </h2>
    <p class="mt-2 max-w-3xl text-muted">
      Close alternatives to this name. Click one to check it here, or open its full result.
    </p>
    <VariantList variants={result.variants} {load} />
  </section>
{/if}

<section aria-labelledby="sources-heading" class="mt-12">
  <h2 id="sources-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
    Sources
  </h2>
  <ul class="mt-4 grid gap-3 sm:grid-cols-2">
    {#each usedSources as source (source.source)}
      <li class="rounded-sm border border-line-strong bg-surface px-4 py-3">
        <h3 class="font-semibold text-paper">{SOURCE_NAMES[source.source]}</h3>
        {#if source.status === 'available'}
          <p class="text-muted">
            {source.exact} with the same name, {source.near} with a similar name
          </p>
          {#if source.source === 'musicbrainz' && listenBrainz}
            <p class="text-sm text-faint">Listener counts from ListenBrainz</p>
          {/if}
        {:else}
          <p class="text-muted">
            Could not be checked: {UNAVAILABLE_REASONS[source.reason]}
          </p>
        {/if}
      </li>
    {/each}
  </ul>
  {#if unusedSources.length > 0}
    <p class="mt-3 text-sm text-faint" data-testid="not-used">
      Not used: {joinWords(unusedSources.map((s) => SOURCE_NAMES[s.source]))} (not set up on this server).
    </p>
  {/if}
</section>

{#if !unchecked}
  <section aria-labelledby="matches-heading" class="mt-12">
    <h2 id="matches-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
      Matches
    </h2>
    {#if result.summary.matches.length === 0}
      <p class="mt-2 text-muted">No matches found.</p>
    {:else}
      <p class="mt-2 mb-4 text-muted" data-testid="counts">
        {counts.exact}
        {counts.exact === 1 ? 'artist' : 'artists'} with the same name, {counts.near} with a similar name{#if foundOn.length > 0},
          found on {joinWords(foundOn.map((s) => SOURCE_NAMES[s]))}{/if}.
      </p>
      <MatchList matches={result.summary.matches} {verdict} />
    {/if}
  </section>
{/if}

<section
  aria-labelledby="trademarks-heading"
  class="mt-12 rounded-sm border-2 border-line-strong p-5"
>
  <h2 id="trademarks-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
    Trademarks
  </h2>
  <p class="mt-2 text-paper">
    This is not legal advice. A free name here can still be a registered trademark.
  </p>
  <ul class="mt-3 flex flex-col gap-1">
    <li>
      <a
        href="https://tmsearch.uspto.gov/"
        target="_blank"
        rel="noopener noreferrer"
        class="font-medium text-accent underline underline-offset-2 hover:text-paper"
      >
        Search US trademarks (USPTO)
      </a>
    </li>
    <li>
      <a
        href="https://euipo.europa.eu/eSearch/"
        target="_blank"
        rel="noopener noreferrer"
        class="font-medium text-accent underline underline-offset-2 hover:text-paper"
      >
        Search EU trademarks (EUIPO)
      </a>
    </li>
  </ul>
</section>
