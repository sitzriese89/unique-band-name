<!-- The footer of every page: the disclaimer (SPEC §5.4) and, small, the server version. -->
<script lang="ts">
  import { getHealth, type Health } from './api';
  import ServerVersion from './ServerVersion.svelte';

  let { loadHealth = getHealth }: { loadHealth?: () => Promise<Health> } = $props();
</script>

<footer class="border-t border-line">
  <div class="mx-auto flex max-w-5xl flex-col gap-2 px-5 py-6 text-sm sm:px-8">
    <p class="text-muted">
      This is not legal advice. A free name here can still be a registered trademark.
    </p>
    <ServerVersion load={loadHealth} />
  </div>
</footer>
