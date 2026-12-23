<script lang="ts">
  import GeneratePage from '#lib/GeneratePage.svelte';
  import { generateOptions, type PageSnapshot } from '#lib/generate.ts';
  import { goto, snapshot } from '$app/navigation';
  import { page } from '$app/state';

  // `/generate?idea=state-falling-apart&word=fox&level=short` (SPEC §6.5) fills the controls; it doesn't start
  // generating.
  const options = $derived(generateOptions(page.url.searchParams));

  // Back from a result page brings the list and the controls back (ADR-51).
  let generator: ReturnType<typeof GeneratePage>;
  snapshot<PageSnapshot>({
    id: 'generate',
    capture: () => generator.capture(),
    restore: (taken) => generator.restore(taken),
  });
</script>

<GeneratePage
  bind:this={generator}
  idea={options.idea}
  level={options.level}
  word={options.word}
  navigate={(path) => goto(path, { replace: true, reset: false })}
/>
