<script lang="ts">
  import ShortlistPage from '#lib/ShortlistPage.svelte';
  import { goto, snapshot } from '$app/navigation';

  // Back from a result page or a compare brings the answers and the choice back (ADR-55).
  let shortlistPage: ReturnType<typeof ShortlistPage>;
  snapshot<ReturnType<typeof shortlistPage.capture>>({
    id: 'shortlist',
    capture: () => shortlistPage.capture(),
    restore: (taken) => shortlistPage.restore(taken),
  });
</script>

<ShortlistPage bind:this={shortlistPage} navigate={(path) => goto(path)} />
