<!--
  Saves a name to the shortlist, or removes it (SPEC §6.6, ADR-55). The label and the icon say
  which, not the colour. `SaveNote` with the same `id` says what went wrong.
-->
<script lang="ts">
  import { lastSave } from './saveNote.svelte';
  import { shortlist } from './shortlist.svelte';
  import { buttonStyle, linkStyle } from './styles';

  let { name, id, boxed = false }: { name: string; id: string; boxed?: boolean } = $props();

  const saved = $derived(shortlist.has(name));

  function toggle() {
    let full = false;
    if (saved) shortlist.remove(name);
    else full = !shortlist.save(name);
    Object.assign(lastSave, { by: id, name, full });
  }
</script>

<button
  type="button"
  onclick={toggle}
  aria-label={saved ? `Saved ${name}, press to remove` : `Save ${name}`}
  class={[
    'inline-flex cursor-pointer items-center gap-1',
    boxed ? buttonStyle : [linkStyle, 'focus-visible:outline-offset-2'],
  ]}
>
  <svg
    class="size-[1em] shrink-0"
    viewBox="0 0 16 16"
    fill={saved ? 'currentColor' : 'none'}
    stroke="currentColor"
    stroke-width="1.75"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M3.5 2h9v12L8 10.5 3.5 14z" />
  </svg>
  {saved ? 'Saved' : 'Save'}
</button>
