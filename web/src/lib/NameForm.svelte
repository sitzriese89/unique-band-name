<!--
  The big name input of the home page. Submitting a name goes to its result page,
  `/check/<slug>` (SPEC §6.1); an empty name is refused with a message.
-->
<script lang="ts">
  import { MAX_NAME_LENGTH, checkPath } from './paths';

  let { navigate }: { navigate: (path: string) => unknown } = $props();

  let name = $state('');
  let error = $state('');

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (name.trim() === '') {
      error = 'Type a band name first.';
      return;
    }
    error = '';
    navigate(checkPath(name));
  }
</script>

<form onsubmit={submit} novalidate class="flex flex-col gap-4 sm:flex-row sm:items-start">
  <div class="flex-1">
    <label for="band-name" class="sr-only">Band name</label>
    <input
      id="band-name"
      name="name"
      type="text"
      bind:value={name}
      oninput={() => (error = '')}
      maxlength={MAX_NAME_LENGTH}
      placeholder="Your band name"
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error ? 'band-name-error' : undefined}
      class="w-full rounded-sm border-2 border-line-strong bg-surface px-4 py-3 text-input font-semibold text-paper placeholder:text-faint focus:border-accent focus-visible:outline-offset-2"
    />
    {#if error}
      <p id="band-name-error" role="alert" class="mt-2 text-base font-medium text-verdict-red">
        {error}
      </p>
    {/if}
  </div>
  <button
    type="submit"
    class="rounded-sm bg-accent px-6 py-3 font-display text-input tracking-wide text-ink uppercase hover:bg-paper"
  >
    Check
  </button>
</form>
