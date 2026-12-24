<!--
  The footer of every page: the disclaimer (SPEC §5.4) and, small, the server version and the
  theme switcher (SPEC §9).
-->
<script lang="ts">
  import { getHealth, type Health } from './api';
  import ServerVersion from './ServerVersion.svelte';
  import ThemeSwitcher from './ThemeSwitcher.svelte';

  let { loadHealth = getHealth }: { loadHealth?: () => Promise<Health> } = $props();
</script>

<footer class="ui-footer">
  <div
    class="mx-auto flex max-w-5xl flex-col items-start gap-4 px-5 py-6 text-sm sm:flex-row sm:items-center sm:justify-between sm:px-8"
  >
    <div class="flex flex-col gap-2">
      <p class="text-muted">
        This is not legal advice. A free name here can still be a registered trademark.
      </p>
      <ServerVersion load={loadHealth} />
    </div>
    <ThemeSwitcher />
  </div>
</footer>
