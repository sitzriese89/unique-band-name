<!--
  The matches of a check, in the order the API gives them (exact first, then by release count).
  Each source link shows that source's own popularity numbers, labelled with where they come
  from; with the `popularity` rule the number that decided (`deciding_metric`) is marked. Long
  lists show the first few and a button for the rest (SPEC §5.3).
-->
<script lang="ts">
  import type { Match, Verdict } from './api';
  import { SOURCE_NAMES, decidingNumber, popularityNumbers, releases, years } from './format';

  let {
    matches,
    verdict,
    initial = 10,
  }: {
    matches: Match[];
    /** The verdict: which match decided it (`deciding_match`), and by what number. */
    verdict: Verdict;
    /** How many to show before "Show all". */
    initial?: number;
  } = $props();

  let expanded = $state(false);
  const shown = $derived(expanded ? matches : matches.slice(0, initial));
  const decider = $derived(decidingNumber(verdict, matches[verdict.deciding_match ?? -1] ?? null));

  function facts(match: Match): string[] {
    return [match.country, years(match), releases(match.release_count)].filter(
      (fact): fact is string => fact !== null,
    );
  }
</script>

<ol class="flex flex-col gap-3" id="match-list">
  {#each shown as match, i (i)}
    {@const deciding = i === verdict.deciding_match}
    <li
      class={[
        'rounded-sm border bg-surface px-4 py-3',
        deciding ? 'border-verdict-red' : 'border-line-strong',
      ]}
    >
      <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <h3 class="text-lg font-semibold break-words text-paper">{match.name}</h3>
        <span
          class={[
            'rounded-sm border px-2 text-xs font-semibold tracking-wide uppercase',
            match.class === 'exact' ? 'border-paper text-paper' : 'border-line-strong text-muted',
          ]}
        >
          {match.class === 'exact' ? 'Same name' : 'Similar name'}
        </span>
        {#if deciding}
          <span class="text-xs font-semibold tracking-wide text-verdict-red uppercase">
            Decides the verdict
          </span>
        {/if}
      </div>
      <p class="mt-1 flex flex-wrap gap-x-3 text-sm text-muted">
        {#each facts(match) as fact (fact)}
          <span>{fact}</span>
        {/each}
        {#if match.has_wiki}
          <span class="inline-flex items-center gap-1 text-paper">
            <svg
              class="size-4"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              aria-hidden="true"
            >
              <circle cx="12" cy="12" r="10" />
              <path d="M2 12h20M12 2c3 3 3 17 0 20M12 2c-3 3-3 17 0 20" />
            </svg>
            Wikipedia page
          </span>
        {/if}
      </p>
      <p class="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-sm">
        {#each match.candidates as candidate, c (c)}
          {@const numbers = popularityNumbers(candidate)}
          <span class="inline-flex flex-wrap items-baseline gap-x-1.5" data-testid="candidate">
            <!-- The artist's page on the source: an external URL, not a route to resolve(). -->
            <!-- eslint-disable svelte/no-navigation-without-resolve -->
            <a
              href={candidate.url}
              target="_blank"
              rel="noopener noreferrer"
              aria-label={`${candidate.name} on ${SOURCE_NAMES[candidate.source]} (opens in a new tab)`}
              class="font-medium text-accent underline underline-offset-2 hover:text-paper"
            >
              {SOURCE_NAMES[candidate.source]}
            </a>
            <!-- eslint-enable svelte/no-navigation-without-resolve -->
            {#each numbers as number (number.metric)}
              {#if deciding && decider?.candidate === c && decider.number.metric === number.metric}
                <span
                  class="rounded-sm border border-verdict-red px-1.5 font-semibold text-paper"
                  data-testid="deciding-number"
                >
                  {number.label}<span class="sr-only"> (decides the verdict)</span>
                </span>
              {:else}
                <span class="text-muted" data-testid="number">{number.label}</span>
              {/if}
            {/each}
          </span>
        {/each}
      </p>
    </li>
  {/each}
</ol>

{#if matches.length > initial && !expanded}
  <button
    type="button"
    onclick={() => (expanded = true)}
    aria-controls="match-list"
    class="mt-4 rounded-sm border-2 border-line-strong px-4 py-2 font-display text-lg tracking-wide text-paper uppercase hover:border-accent hover:text-accent"
  >
    Show all {matches.length} matches
  </button>
{/if}
