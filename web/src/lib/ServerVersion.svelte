<script lang="ts">
  import { getHealth, type Health } from './api';

  let { load = getHealth }: { load?: () => Promise<Health> } = $props();

  const health = $derived(load());
</script>

<p class="mt-6 text-sm text-gray-600">
  {#await health}
    Checking the server…
  {:then { version }}
    Server version {version}
  {:catch}
    <span role="alert">The server is not reachable.</span>
  {/await}
</p>
