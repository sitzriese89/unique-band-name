<!-- The header of every page: the site name and the pages. -->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { shortlist } from './shortlist.svelte';

  const count = $derived(shortlist.names.length);
  const link = 'text-paper hover:text-accent';
</script>

<header class="border-b border-line">
  <div
    class="mx-auto flex max-w-5xl flex-wrap items-baseline justify-between gap-x-6 gap-y-2 px-5 py-4 sm:px-8"
  >
    <a
      href={resolve('/')}
      class="font-display text-2xl tracking-wide text-paper uppercase hover:text-accent"
    >
      Unique Band Name
    </a>
    <nav aria-label="Main">
      <ul class="flex items-baseline gap-4 text-sm font-medium sm:gap-5 sm:text-base">
        <li><a href={resolve('/compare')} class={link}>Compare</a></li>
        <li><a href={resolve('/generate')} class={link}>Generate a name</a></li>
        <li>
          <a
            href={resolve('/shortlist')}
            aria-label={count === 0
              ? 'Shortlist'
              : `Shortlist, ${count} ${count === 1 ? 'name' : 'names'}`}
            class="inline-flex items-baseline gap-1 {link}"
          >
            Shortlist
            <!-- Always there, with room for three digits, so that nothing moves. -->
            <span
              aria-hidden="true"
              data-testid="shortlist-count"
              class={[
                'inline-block min-w-[4ch] rounded-sm border border-line-strong text-center text-xs tabular-nums',
                count === 0 && 'invisible',
              ]}
            >
              {count}
            </span>
          </a>
        </li>
      </ul>
    </nav>
  </div>
</header>
