<!--
  The names of a compare: up to five fields. Submitting goes to the shareable compare URL,
  `/compare?names=a,b,c` (SPEC §6.4). No name at all, or a comma in one, is refused with a
  message (the API splits names at commas).
-->
<script lang="ts">
  import { MAX_COMPARE_NAMES } from './compare';
  import { MAX_NAME_LENGTH, comparePath } from './paths';

  let {
    names = [],
    navigate,
  }: {
    /** The names to start with (those of the current compare). */
    names?: string[];
    navigate: (path: string) => unknown;
  } = $props();

  // Filled from `names` once: the page re-creates the form when the compare changes.
  let fields = $state(Array.from({ length: MAX_COMPARE_NAMES }, (_, i) => names[i] ?? ''));
  let error = $state('');
  let invalid = $state<number[]>([]);

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const withComma = fields.flatMap((name, i) => (name.includes(',') ? [i] : []));
    if (withComma.length > 0) {
      error = "Band names can't contain commas.";
      invalid = withComma;
      return;
    }
    if (fields.every((name) => name.trim() === '')) {
      error = 'Type at least one band name.';
      invalid = [0];
      return;
    }
    error = '';
    invalid = [];
    navigate(comparePath(fields));
  }

  function clear() {
    error = '';
    invalid = [];
  }
</script>

<form onsubmit={submit} novalidate class="flex flex-col gap-4">
  <fieldset class="flex flex-col gap-3">
    <legend class="sr-only">Band names to compare</legend>
    {#each fields, i (i)}
      <div>
        <label for="compare-name-{i}" class="sr-only">Band name {i + 1}</label>
        <input
          id="compare-name-{i}"
          type="text"
          bind:value={fields[i]}
          oninput={clear}
          maxlength={MAX_NAME_LENGTH}
          placeholder={i === 0 ? 'First band name' : `Name ${i + 1} (optional)`}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          aria-invalid={invalid.includes(i) ? 'true' : undefined}
          aria-describedby={invalid.includes(i) ? 'compare-error' : undefined}
          class="w-full rounded-sm border-2 border-line-strong bg-surface px-4 py-2 text-xl font-semibold text-paper placeholder:text-faint focus:border-accent focus-visible:outline-offset-2"
        />
      </div>
    {/each}
  </fieldset>
  {#if error}
    <p id="compare-error" role="alert" class="text-base font-medium text-verdict-red">{error}</p>
  {/if}
  <button
    type="submit"
    class="self-start rounded-sm bg-accent px-6 py-3 font-display text-2xl tracking-wide text-ink uppercase hover:bg-paper"
  >
    Compare
  </button>
</form>
