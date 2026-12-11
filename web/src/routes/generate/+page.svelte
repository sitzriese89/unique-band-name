<script lang="ts">
  import GeneratePage from '#lib/GeneratePage.svelte';
  import { generateOptions } from '#lib/generate.ts';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';

  // `/generate?word=fox` (SPEC §6.5) fills the field; it doesn't start generating.
  const options = $derived(generateOptions(page.url.searchParams));
</script>

<GeneratePage
  word={options.word}
  navigate={(path) => goto(path, { replace: true, reset: false })}
/>
