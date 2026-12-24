<!--
  One name of the list (SPEC §6.5, ADR-53). "Check" asks `GET /api/check` for the name the box
  shows and puts the answer on the same line. The name can be changed in place; an answer only
  ever stands next to the name it is for. A new list or leaving the page removes the box, and
  with it every answer still to come.

  The shortlist page shows the same box for a saved name (ADR-55), with its own controls in place
  of "Save", "Edit" and "Undo" (`actions`) and no words to keep.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { onDestroy, tick, type Snippet } from 'svelte';
  import { ApiError, type CheckResult, type ListedName } from './api';
  import { rateLimitMessage, sentence } from './format';
  import { answerFor, type NameBox } from './nameBox';
  import { MAX_NAME_LENGTH, checkSlug } from './paths';
  import SaveButton from './SaveButton.svelte';
  import SaveNote from './SaveNote.svelte';
  import { linkStyle } from './styles';
  import { VERDICTS } from './verdict';
  import VerdictBadge from './VerdictBadge.svelte';

  let {
    entry,
    box = $bindable(),
    held = false,
    waitLeft,
    waitId,
    load,
    onkeep = () => {},
    onlimit,
    onsay,
    heading = 'h3',
    before,
    actions,
  }: {
    entry: ListedName;
    box: NameBox;
    /** Whether Keep has to wait. */
    held?: boolean;
    /** Seconds until the next check may be asked for, `null` without a wait. */
    waitLeft: number | null;
    /** The id of the page's text about the wait. */
    waitId: string;
    load: (name: string) => Promise<CheckResult>;
    onkeep?: (word: string) => void;
    /** A check was refused for this many seconds. */
    onlimit: (seconds: number) => void;
    /** Tells screen readers about an answer. */
    onsay: (message: string) => void;
    /** The level of the name's heading. */
    heading?: 'h2' | 'h3';
    /** What stands before the name. */
    before?: Snippet;
    /** The controls after the name. With them the name can't be changed here. */
    actions?: Snippet;
  } = $props();

  const id = $props.id();

  const shown = $derived(box.changed ?? entry.name);
  const answer = $derived(answerFor(box, shown));
  const waiting = $derived(waitLeft !== null && waitLeft > 0);
  const offered = $derived(entry.words.filter((w) => w.keepable && !w.included));

  /** The name being checked, and the name whose check did not get an answer. */
  let pending = $state<string | null>(null);
  let failure = $state<{ name: string; limited: boolean; message?: string } | null>(null);
  const failed = $derived(failure?.name === shown ? failure : null);

  let editing = $state(false);
  let draft = $state('');
  let fieldError = $state('');

  let field = $state<HTMLInputElement>();
  let line = $state<HTMLElement>();
  /** What comes after an answer: "More info" or a new try. */
  let next = $state<HTMLElement>();
  let editButton = $state<HTMLButtonElement>();

  let gone = false;
  onDestroy(() => (gone = true));

  /** Focuses what the line offers, or the line while there is nothing to press. */
  async function focusLine() {
    await tick();
    (next ?? line)?.focus({ preventScroll: true });
  }

  /** `before` is the changed name to go back to if the server refuses this one. */
  async function check(before = box.changed) {
    const name = shown;
    if (waiting || pending === name) return;
    pending = name;
    failure = null;
    onsay('');
    // The pressed button leaves the line, so the line holds the focus until the answer.
    await tick();
    line?.focus({ preventScroll: true });
    try {
      const { verdict } = await load(name);
      if (gone || shown !== name) return;
      const { level, confidence } = verdict;
      box.answers = [...box.answers.filter((a) => a.name !== name), { name, level, confidence }];
      const words = confidence === 'none' ? "Couldn't be checked" : VERDICTS[level].label;
      onsay(`${name}: ${words}${confidence === 'partial' ? ', lower confidence' : ''}.`);
    } catch (error) {
      if (gone || shown !== name) return;
      const refused = error instanceof ApiError && error.status === 400;
      if (refused && !actions) {
        box.changed = before;
        openField(name, sentence(error.message));
        return;
      }
      const limited = error instanceof ApiError && error.status === 429;
      const message = refused ? sentence(error.message) : undefined;
      failure = { name, limited, message };
      if (limited) {
        const seconds = error.retryAfter ?? 60;
        onlimit(seconds);
        onsay(`${name}: ${rateLimitMessage(seconds)}`);
      } else {
        onsay(`${name}: ${message ?? "Couldn't check."}`);
      }
    } finally {
      if (pending === name) pending = null;
    }
    // Only if the visitor has not moved on meanwhile.
    if (document.activeElement === line) focusLine();
  }

  async function openField(value: string, error = '') {
    draft = value;
    fieldError = error;
    editing = true;
    await tick();
    field?.focus();
  }

  async function closeField() {
    editing = false;
    await tick();
    editButton?.focus({ preventScroll: true });
  }

  function escape(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.isComposing) return;
    event.preventDefault();
    closeField();
  }

  /** Whether the typed name has its answer or gets one without a new check. */
  const settled = (name: string) =>
    pending === name || (answerFor(box, name)?.confidence ?? 'none') !== 'none';
  const typed = $derived(draft.trim());
  const blocked = $derived(typed === '' || (waiting && !settled(typed)));

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (blocked) return;
    const before = box.changed;
    box.changed = typed === entry.name ? null : typed;
    editing = false;
    if (settled(typed)) focusLine();
    else check(before);
  }

  async function undo() {
    box.changed = null;
    await tick();
    editButton?.focus({ preventScroll: true });
  }

  const link = `${linkStyle} focus-visible:outline-offset-2`;
  const action = `${link} cursor-pointer aria-disabled:cursor-not-allowed aria-disabled:opacity-60`;
  const small =
    'rounded-sm border-2 border-line-strong px-2 py-0.5 text-sm text-paper hover:border-accent hover:text-accent aria-disabled:cursor-not-allowed aria-disabled:opacity-60';
</script>

<li
  class="flex min-w-0 flex-col gap-2 rounded-sm border-2 border-line-strong bg-surface px-3 py-2"
  data-testid="name"
>
  {#if editing}
    <form onsubmit={submit} novalidate class="flex flex-col gap-2">
      <input
        bind:this={field}
        bind:value={draft}
        oninput={() => (fieldError = '')}
        onkeydown={escape}
        type="text"
        maxlength={MAX_NAME_LENGTH}
        autocomplete="off"
        spellcheck="false"
        enterkeyhint="go"
        aria-label="New name for {shown}"
        aria-invalid={fieldError ? 'true' : undefined}
        aria-describedby={fieldError ? `${id}-error` : undefined}
        class="w-full min-w-0 rounded-sm border-2 border-line-strong bg-ink px-2 py-1 text-base font-semibold text-paper focus:border-accent focus-visible:outline-offset-2"
      />
      {#if fieldError}
        <p id="{id}-error" role="alert" class="text-sm font-medium text-verdict-red">
          {fieldError}
        </p>
      {/if}
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="submit"
          onkeydown={escape}
          aria-label="Check the new name for {shown}"
          aria-disabled={blocked ? 'true' : undefined}
          aria-describedby={waiting ? waitId : undefined}
          class={small}
        >
          Check
        </button>
        <button
          type="button"
          onclick={closeField}
          aria-label="Cancel editing {shown}"
          class={small}
        >
          Cancel
        </button>
      </div>
    </form>
  {:else}
    <div class="flex items-start justify-between gap-2">
      {@render before?.()}
      <svelte:element
        this={heading}
        class="min-w-0 flex-1 font-display text-xl break-words text-paper uppercase"
      >
        {shown}
      </svelte:element>
      <div class="flex shrink-0 gap-2 pt-1 text-sm">
        {#if actions}
          {@render actions()}
        {:else}
          {#if box.changed !== null}
            <button
              type="button"
              onclick={undo}
              aria-label="Undo: back to {entry.name}"
              class={action}
            >
              Undo
            </button>
          {/if}
          <SaveButton name={shown} {id} />
          <button
            type="button"
            bind:this={editButton}
            onclick={() => openField(shown)}
            aria-label="Edit {shown}"
            class={action}
          >
            Edit
          </button>
        {/if}
      </div>
    </div>
    <!-- One element in every state, so that it can hold the focus while a check runs. -->
    <div
      bind:this={line}
      tabindex="-1"
      class="flex min-h-7 flex-wrap items-center gap-x-2 gap-y-1 text-sm"
    >
      {#if pending === shown}
        <span class="text-paper">Checking…</span>
      {:else if failed}
        <span id="{id}-failure" class="text-paper">
          {failed.limited ? rateLimitMessage(waitLeft) : (failed.message ?? "Couldn't check")}
        </span>
        <button
          type="button"
          bind:this={next}
          onclick={() => check()}
          aria-label="Try to check {shown} again"
          aria-disabled={waiting ? 'true' : undefined}
          aria-describedby={waiting ? (failed.limited ? `${id}-failure` : waitId) : undefined}
          class={action}
        >
          Try again
        </button>
      {:else if answer}
        {#if answer.confidence === 'none'}
          <span class="font-semibold text-paper">Couldn't be checked</span>
          <button
            type="button"
            onclick={() => check()}
            aria-label="Try to check {shown} again"
            aria-disabled={waiting ? 'true' : undefined}
            aria-describedby={waiting ? waitId : undefined}
            class={action}
          >
            Try again
          </button>
        {:else}
          <VerdictBadge level={answer.level} size="sm" />
          {#if answer.confidence === 'partial'}
            <span class="text-xs text-muted">lower confidence</span>
          {/if}
        {/if}
        <a
          bind:this={next}
          href={resolve('/check/[slug]', { slug: checkSlug(shown) })}
          aria-label="More info about {shown}"
          class={link}
        >
          More info
        </a>
      {:else}
        <span class="text-muted">Not checked</span>
        <button
          type="button"
          onclick={() => check()}
          aria-label="Check {shown}"
          aria-disabled={waiting ? 'true' : undefined}
          aria-describedby={waiting ? waitId : undefined}
          class={action}
        >
          Check
        </button>
      {/if}
    </div>
  {/if}
  {#if !actions}
    <SaveNote name={shown} {id} />
  {/if}
  {#if box.changed === null && offered.length > 0}
    <ul class="flex max-w-full flex-wrap gap-1.5" aria-label="Keep a word of {entry.name}">
      {#each offered as w, i (i)}
        <li class="max-w-full">
          <button
            type="button"
            onclick={() => onkeep(w.text)}
            aria-disabled={held ? 'true' : undefined}
            class="max-w-full break-words {small}"
          >
            Keep {w.text}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</li>
