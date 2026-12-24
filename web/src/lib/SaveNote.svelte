<!--
  Why a name was not saved, or not stored, under the `SaveButton` pressed last.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { lastSave } from './saveNote.svelte';
  import { SHORTLIST_LIMIT, shortlist } from './shortlist.svelte';
  import { linkStyle } from './styles';

  let { name, id }: { name: string; id: string } = $props();

  const mine = $derived(lastSave.by === id && lastSave.name === name);
  // Gone once there is room again.
  const full = $derived(mine && lastSave.full && shortlist.names.length >= SHORTLIST_LIMIT);
  const problem = $derived(mine && !lastSave.full ? shortlist.problem : null);
</script>

<!-- Empty almost always: then out of the flow, so that it takes no room. -->
<div aria-live="polite" class="empty:absolute">
  {#if full || problem}
    <p class="text-sm text-paper" data-testid="save-note">
      {#if full}
        Your <a href={resolve('/shortlist')} class={linkStyle}>shortlist</a> is full ({SHORTLIST_LIMIT}
        names). Remove one to save this name.
      {:else if problem === 'unsaved'}
        Not stored in this browser: your shortlist is lost when you close or reload the page.
      {:else}
        Not stored: see your <a href={resolve('/shortlist')} class={linkStyle}>shortlist</a>.
      {/if}
    </p>
  {/if}
</div>
