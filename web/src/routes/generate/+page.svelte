<script lang="ts">
  import GeneratePage from '#lib/GeneratePage.svelte';
  import { generateOptions } from '#lib/generate.ts';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';

  // `/generate?pattern=nouns-of-mass&word=fox` (SPEC §6.5) fills the controls; it doesn't start
  // generating.
  const options = $derived(generateOptions(page.url.searchParams));
</script>

<GeneratePage
  pattern={options.pattern}
  word={options.word}
  navigate={(path) => goto(path, { replace: true, reset: false })}
/>
