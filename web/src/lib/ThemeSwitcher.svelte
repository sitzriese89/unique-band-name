<!--
  Chooses the look of the site (ADR-57). A native select, so that the keyboard and screen readers
  work it as they are used to. The switcher stays where it was on screen: a theme changes the
  height of what is above it.
-->
<script lang="ts">
  import { theme } from './theme.svelte';
  import { THEMES } from './themes';

  async function change(event: Event & { currentTarget: HTMLSelectElement }) {
    const select = event.currentTarget;
    const top = select.getBoundingClientRect().top;
    const stay = () => {
      const moved = select.getBoundingClientRect().top - top;
      if (moved !== 0) window.scrollBy({ top: moved, behavior: 'instant' });
    };
    const shown = await theme.choose(select.value);
    // A later choice is still on its way: leave it in the select.
    if (shown === 'replaced') return;
    select.value = theme.current;
    stay();
    // The theme's fonts arrive after its stylesheet. jsdom has no `document.fonts`.
    await document.fonts?.ready;
    stay();
  }
</script>

<div class="flex items-center gap-2">
  <label for="theme" class="ui-label">Theme</label>
  <select id="theme" value={theme.current} onchange={change} class="ui-field px-2 py-1 text-sm">
    {#each THEMES as { id, name } (id)}
      <option value={id}>{name}</option>
    {/each}
  </select>
</div>
