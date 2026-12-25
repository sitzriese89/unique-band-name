<script lang="ts">
  import LogoPage from '#lib/LogoPage.svelte';
  import { logoOptions } from '#lib/logo/url.ts';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';

  // `/logo?name=Morra&style=groove&seed=8&slider=50` (SPEC §6.7). The same URL draws the same
  // logos, so Back needs nothing but the URL.
  const options = $derived(logoOptions(page.url.searchParams));
</script>

<LogoPage
  name={options.name}
  style={options.style}
  seed={options.seed}
  slider={options.slider}
  navigate={(path, { push }) => goto(path, { replace: !push, reset: false })}
/>
