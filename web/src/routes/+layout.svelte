<script lang="ts">
  import '@fontsource/anton';
  import '@fontsource-variable/inter/wght.css';
  import '../app.css';
  import SiteFooter from '#lib/SiteFooter.svelte';
  import SiteHeader from '#lib/SiteHeader.svelte';
  import { theme } from '#lib/theme.svelte.ts';

  let { children } = $props();

  theme.open();
</script>

<div class="ui-page flex min-h-dvh flex-col">
  <SiteHeader />

  <div class="flex-1">
    {@render children()}
  </div>

  <SiteFooter />
</div>
