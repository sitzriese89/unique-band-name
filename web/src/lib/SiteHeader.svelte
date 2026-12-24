<!-- The header of every page: the site name and the pages. -->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { shortlist } from './shortlist.svelte';

  const count = $derived(shortlist.names.length);
</script>

<header class="ui-header">
  <div
    class="mx-auto flex max-w-5xl flex-wrap items-baseline justify-between gap-x-6 gap-y-2 px-5 py-4 sm:px-8"
  >
    <a href={resolve('/')} class="ui-site"> Unique Band Name </a>
    <nav aria-label="Main">
      <ul class="flex items-baseline gap-4 text-sm font-medium sm:gap-5 sm:text-base">
        <li><a href={resolve('/compare')} class="ui-nav">Compare</a></li>
        <li><a href={resolve('/generate')} class="ui-nav">Generate a name</a></li>
        <li>
          <a
            href={resolve('/shortlist')}
            aria-label={count === 0
              ? 'Shortlist'
              : `Shortlist, ${count} ${count === 1 ? 'name' : 'names'}`}
            class="ui-nav inline-flex items-baseline gap-1"
          >
            Shortlist
            <!-- Always there, with room for three digits, so that nothing moves. -->
            <span
              aria-hidden="true"
              data-testid="shortlist-count"
              class={[
                'ui-tag inline-block min-w-[4ch] border border-line-strong text-center text-xs tabular-nums',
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
