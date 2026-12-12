<!--
  Whether the name is free online (SPEC §5.3, §3.9): one row per platform and handle with its
  status in words and a link. Not part of the verdict (ADR-33), so it carries none of its
  colours. `availability` is absent on results that don't look it up: then nothing shows.
-->
<script lang="ts">
  import type { Availability } from './api';
  import { PLATFORM_NAMES, availabilityLabel, availabilityStatus } from './format';

  let { availability }: { availability: Availability[] | undefined } = $props();

  const rows = $derived(
    (availability ?? []).map((entry) => ({ entry, ...availabilityStatus(entry) })),
  );
  const anyLookup = $derived(rows.some((row) => row.kind === 'lookup'));
</script>

{#if availability}
  <section aria-labelledby="availability-heading" class="mt-12" data-testid="availability">
    <h2 id="availability-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
      Online
    </h2>
    {#if rows.length === 0}
      <p class="mt-2 text-muted">No online handle to check for this name.</p>
    {:else}
      <ul class="mt-4 grid gap-3 sm:grid-cols-2">
        {#each rows as { entry, kind, text } (entry.platform + entry.handle)}
          <li class="rounded-sm border border-line-strong bg-surface px-4 py-3">
            <h3 class="text-sm font-semibold text-muted">{PLATFORM_NAMES[entry.platform]}</h3>
            <p class="break-all">
              <!-- External address from the API, not a route to resolve(). -->
              <!-- eslint-disable svelte/no-navigation-without-resolve -->
              <a
                href={entry.url}
                target="_blank"
                rel="noopener noreferrer"
                class="font-medium text-accent underline underline-offset-2 hover:text-paper"
              >
                {availabilityLabel(entry)}
              </a>
              <!-- eslint-enable svelte/no-navigation-without-resolve -->
            </p>
            <p
              class={[
                kind === 'free' || kind === 'taken' ? 'font-semibold text-paper' : 'text-muted',
              ]}
              data-status={kind}
            >
              {text}
            </p>
          </li>
        {/each}
      </ul>
      <p class="mt-3 max-w-3xl text-sm text-faint">
        Free means not registered or not in use: a domain can still cost money, and a platform may
        refuse a name it holds back.
        {#if anyLookup}
          Some platforms are not checked automatically: open the link to look the name up there.
        {/if}
      </p>
    {/if}
  </section>
{/if}
