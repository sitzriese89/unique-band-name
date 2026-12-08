<script lang="ts">
  import '@fontsource/anton';
  import '@fontsource-variable/inter/wght.css';
  import '../app.css';
  import SiteFooter from '#lib/SiteFooter.svelte';
  import { resolve } from '$app/paths';

  let { children } = $props();
</script>

<div class="flex min-h-dvh flex-col">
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
        <ul class="flex gap-5 text-base font-medium">
          <li><a href={resolve('/compare')} class="text-paper hover:text-accent">Compare</a></li>
          <li>
            <a href={resolve('/generate')} class="text-paper hover:text-accent">Generate a name</a>
          </li>
        </ul>
      </nav>
    </div>
  </header>

  <div class="flex-1">
    {@render children()}
  </div>

  <SiteFooter />
</div>
