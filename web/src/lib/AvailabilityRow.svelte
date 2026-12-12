<!--
  The compact availability row of a compare card (SPEC §6.3): a chip per platform and handle
  with its status in words, linked. Nothing when `availability` is absent or empty.
-->
<script lang="ts">
  import type { Availability } from './api';
  import { PLATFORM_NAMES, availabilityLabel, availabilityStatus } from './format';

  let { availability }: { availability: Availability[] | undefined } = $props();

  // A handle alone (@blackbird) doesn't say where; the platform's name does.
  const chipLabel = (entry: Availability) =>
    entry.platform === 'domain' || entry.platform === 'bandcamp'
      ? availabilityLabel(entry)
      : PLATFORM_NAMES[entry.platform];

  const chips = $derived(
    (availability ?? []).map((entry) => ({ entry, ...availabilityStatus(entry) })),
  );
</script>

{#if chips.length > 0}
  <ul
    class="flex flex-wrap gap-1.5"
    aria-label="Online availability"
    data-testid="availability-row"
  >
    {#each chips as { entry, kind } (entry.platform + entry.handle)}
      <li class="rounded-sm border border-line-strong px-2 py-0.5 text-xs">
        <!-- External address from the API, not a route to resolve(). -->
        <!-- eslint-disable svelte/no-navigation-without-resolve -->
        <a
          href={entry.url}
          target="_blank"
          rel="noopener noreferrer"
          class="text-accent underline underline-offset-2 hover:text-paper"
        >
          {chipLabel(entry)}
        </a>
        <!-- eslint-enable svelte/no-navigation-without-resolve -->
        <span
          class={kind === 'free' || kind === 'taken' ? 'font-semibold text-paper' : 'text-muted'}
          data-status={kind}
        >
          {kind === 'failed' ? 'Could not be checked' : availabilityStatus(entry).text}
        </span>
      </li>
    {/each}
  </ul>
{/if}
