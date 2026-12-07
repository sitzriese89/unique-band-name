<script lang="ts">
  import ComparePage from '#lib/ComparePage.svelte';
  import { compareNames } from '#lib/paths.ts';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';

  // `/compare?names=a,b,c` (SPEC §6.4): the parameter comes URL-decoded.
  const names = $derived(compareNames(page.url.searchParams.get('names')));
</script>

<ComparePage {names} navigate={(path) => goto(path)} />
