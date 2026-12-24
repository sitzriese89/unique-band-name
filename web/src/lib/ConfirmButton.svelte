<!--
  A button that asks first, in the page: it turns into the question with "yes" and "Cancel". The
  focus goes to "Cancel", and back to the button after it.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { buttonStyle } from './styles';

  let {
    label,
    question,
    confirm,
    onconfirm,
  }: { label: string; question: string; confirm: string; onconfirm: () => void } = $props();

  let asking = $state(false);
  let first = $state<HTMLButtonElement>();
  let cancelButton = $state<HTMLButtonElement>();

  async function ask() {
    asking = true;
    await tick();
    cancelButton?.focus();
  }

  async function cancel() {
    asking = false;
    await tick();
    first?.focus();
  }

  function yes() {
    asking = false;
    onconfirm();
  }
</script>

{#if asking}
  <div
    role="group"
    aria-label={label}
    class="flex flex-wrap items-center gap-3"
    data-testid="confirm"
  >
    <p class="text-paper">{question}</p>
    <button type="button" onclick={yes} class={buttonStyle}>{confirm}</button>
    <button type="button" bind:this={cancelButton} onclick={cancel} class={buttonStyle}>
      Cancel
    </button>
  </div>
{:else}
  <button type="button" bind:this={first} onclick={ask} class={buttonStyle}>{label}</button>
{/if}
