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
    <div class="mx-auto max-w-5xl px-5 py-4 sm:px-8">
      <a
        href={resolve('/')}
        class="font-display text-2xl tracking-wide text-paper uppercase hover:text-accent"
      >
        Unique Band Name
      </a>
    </div>
  </header>

  <div class="flex-1">
    {@render children()}
  </div>

  <SiteFooter />
</div>
