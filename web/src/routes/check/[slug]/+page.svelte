<script lang="ts">
  import CheckPage from '#lib/CheckPage.svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';

  // SvelteKit hands the slug over decoded: `/check/AC%2FDC` gives `AC/DC` (SPEC §6.1).
  const name = $derived(page.params.slug ?? '');
</script>

<CheckPage {name} navigate={(path) => goto(path)} />
