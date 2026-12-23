<script lang="ts">
  import GeneratePage from '#lib/GeneratePage.svelte';
  import { generateOptions } from '#lib/generate.ts';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';

  // `/generate?idea=state-falling-apart&word=fox&level=short` (SPEC §6.5) fills the controls; it doesn't start
  // generating.
  const options = $derived(generateOptions(page.url.searchParams));
</script>

<GeneratePage
  idea={options.idea}
  level={options.level}
  word={options.word}
  navigate={(path) => goto(path, { replace: true, reset: false })}
/>
