<!--
  The generator page (`/generate`, SPEC §6.5): one button starts a `GET /api/generate` stream,
  each try is listed as its `attempt` event arrives, and the `done` event says which name, if
  any, is offered. The page decides nothing: the name comes from `done.name`. Tests pass their
  own `open` (the stream).
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { ApiError, type GenerateAttempt, type GenerateChecked, type GenerateFailed } from './api';
  import { partialNote, rateLimitMessage, sentence } from './format';
  import { openGenerate, type OpenGenerate } from './generate';
  import { checkSlug } from './paths';
  import { VERDICTS } from './verdict';
  import VerdictBadge from './VerdictBadge.svelte';

  let { open = openGenerate }: { open?: OpenGenerate } = $props();

  type Status = 'idle' | 'running' | 'done' | 'failed';

  let status = $state<Status>('idle');
  let attempts = $state<GenerateAttempt[]>([]);
  let name = $state<string | null>(null);
  let error = $state<unknown>(null);
  let close: (() => void) | null = null;

  function start() {
    if (status === 'running' || waiting) return;
    close?.();
    attempts = [];
    name = null;
    error = null;
    status = 'running';
    close = open({
      onattempt(attempt) {
        attempts.push(attempt);
      },
      ondone(done) {
        name = done.name;
        status = 'done';
        close = null;
      },
      onerror(e) {
        // The tries that came stay.
        error = e;
        status = 'failed';
        close = null;
      },
    });
  }

  // Leaving the page stops the stream.
  $effect(() => () => close?.());

  const checked = (attempt: GenerateAttempt): attempt is GenerateChecked => 'result' in attempt;

  // The try whose name the server offers, for its verdict.
  const found = $derived(
    name === null ? null : (attempts.find((a) => checked(a) && a.query === name) ?? null),
  );
  const foundResult = $derived(found && checked(found) ? found.result : null);

  // A refused try ends the stream: say how long to wait.
  const limited = $derived(
    attempts.find((a): a is GenerateFailed => !checked(a) && a.error === 'rate_limited'),
  );

  // Seconds until a new request may go through, counting down.
  let waitLeft = $state<number | null>(null);
  $effect(() => {
    const seconds = limited?.retry_after;
    if (status !== 'done' || seconds == null) {
      waitLeft = null;
      return;
    }
    waitLeft = seconds;
    const timer = setInterval(() => {
      if (waitLeft !== null && waitLeft > 0) waitLeft -= 1;
    }, 1000);
    return () => clearInterval(timer);
  });
  const waiting = $derived(limited !== undefined && waitLeft !== null && waitLeft > 0);

  /** One try's outcome in words, for the announcement. */
  function outcome(attempt: GenerateAttempt): string {
    if (!checked(attempt)) {
      return attempt.error === 'rate_limited' ? 'too many new checks' : "couldn't be checked";
    }
    const { verdict } = attempt.result;
    return verdict.confidence === 'none' ? "couldn't be checked" : VERDICTS[verdict.level].label;
  }

  const announcement = $derived.by(() => {
    switch (status) {
      case 'idle':
        return '';
      case 'running': {
        const last = attempts.at(-1);
        return last ? `${last.query}: ${outcome(last)}. Trying another name…` : 'Trying a name…';
      }
      case 'done':
        if (name !== null) return `Found a name: ${name}.`;
        if (limited) return rateLimitMessage(limited.retry_after ?? null);
        return `No free name in ${attempts.length} ${attempts.length === 1 ? 'try' : 'tries'}.`;
      case 'failed':
        return 'The generator failed.';
    }
  });

  const label = $derived.by(() => {
    if (status === 'idle') return 'Generate a name';
    if (status === 'running') return 'Generating…';
    if (status === 'done' && name !== null) return 'Another one';
    return 'Try again';
  });

  const failureText = $derived.by(() => {
    if (error instanceof ApiError) {
      return `The server had a problem (${error.status}). Try again in a moment.`;
    }
    return 'Lost the connection to the server. Check your connection and try again.';
  });

  const resultLink =
    'font-medium text-accent underline underline-offset-2 hover:text-paper focus-visible:outline-offset-2';
</script>

<svelte:head>
  <title>Generate a name — Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-10 sm:px-8 sm:py-16">
  <p role="status" class="sr-only" data-testid="announcement">{announcement}</p>

  <h1 class="font-display text-headline text-paper uppercase">Generate a name</h1>
  <p class="mt-4 max-w-2xl text-lg text-muted">
    No name yet? We make up a random one and check it like any other, up to three times, until one
    looks free.
  </p>

  {#if status === 'done' && name !== null}
    <section
      aria-labelledby="generate-found"
      class="mt-10 flex flex-col items-start gap-4"
      data-testid="found"
    >
      <p class="font-display text-xl tracking-wide text-muted uppercase">Your band name</p>
      <h2
        id="generate-found"
        class="max-w-full font-display text-display break-words text-paper uppercase"
      >
        {name}
      </h2>
      {#if foundResult}
        <VerdictBadge level={foundResult.verdict.level} size="lg" />
        <p class="text-xl text-paper">{foundResult.verdict.reason}.</p>
        {#if partialNote(foundResult.verdict)}
          <p class="text-muted" data-testid="partial-note">
            <span class="font-semibold">Lower confidence.</span>
            {partialNote(foundResult.verdict)}.
          </p>
        {/if}
      {/if}
      <a href={resolve('/check/[slug]', { slug: checkSlug(name) })} class="text-lg {resultLink}">
        Full result for {name}
      </a>
    </section>
  {:else if status === 'done'}
    <section
      aria-labelledby="generate-none"
      class="mt-10 flex flex-col items-start gap-3"
      data-testid="no-name"
    >
      <h2
        id="generate-none"
        class={[
          'font-display text-3xl tracking-wide uppercase',
          limited ? 'text-verdict-red' : 'text-paper',
        ]}
      >
        {limited ? 'Slow down' : 'No free name this time'}
      </h2>
      <p id="generate-none-text" class="text-xl text-paper" data-testid="no-name-text">
        {#if limited}
          {rateLimitMessage(waitLeft)}
        {:else}
          None of the names we tried looks free. Try again for new ones.
        {/if}
      </p>
    </section>
  {:else if status === 'failed'}
    <section
      aria-labelledby="generate-failed"
      class="mt-10 flex flex-col items-start gap-3"
      data-testid="generate-failed"
    >
      <h2
        id="generate-failed"
        class="font-display text-3xl tracking-wide text-verdict-red uppercase"
      >
        Something went wrong
      </h2>
      <p class="text-xl text-paper">{failureText}</p>
    </section>
  {/if}

  <!-- One button throughout, so keyboard focus stays on it from one name to the next. -->
  <button
    type="button"
    onclick={start}
    aria-disabled={status === 'running' || waiting ? 'true' : undefined}
    aria-describedby={waiting ? 'generate-none-text' : undefined}
    class="mt-8 rounded-sm bg-accent px-6 py-3 font-display text-input tracking-wide text-ink uppercase hover:bg-paper aria-disabled:cursor-not-allowed aria-disabled:opacity-60 aria-disabled:hover:bg-accent"
  >
    {label}
  </button>

  {#if attempts.length > 0 || status === 'running'}
    <section aria-labelledby="tries-heading" class="mt-12">
      <h2 id="tries-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
        Tries
      </h2>
      <ol class="mt-4 flex flex-col gap-3" data-testid="tries">
        {#each attempts as attempt (attempt.index)}
          <li
            class="flex flex-col items-start gap-2 rounded-sm border-2 border-line-strong bg-surface p-4"
            data-testid="try"
          >
            <h3 class="max-w-full font-display text-2xl break-words text-paper uppercase">
              {attempt.query}
            </h3>
            {#if checked(attempt)}
              {@const { verdict } = attempt.result}
              {#if verdict.confidence === 'none'}
                <p
                  class="rounded-sm border-2 border-line-strong px-3 py-1 font-display text-lg tracking-wide text-paper uppercase"
                >
                  Couldn't be checked
                </p>
              {:else}
                <VerdictBadge level={verdict.level} />
              {/if}
              <p class="text-paper">{verdict.reason}.</p>
              {#if partialNote(verdict)}
                <p class="text-sm text-muted">Lower confidence: {partialNote(verdict)}.</p>
              {/if}
            {:else}
              <p class="font-display text-lg tracking-wide text-verdict-red uppercase">
                {attempt.error === 'rate_limited' ? 'Not checked' : "Couldn't check"}
              </p>
              <!-- The wait for a refused try counts down above, by the button. -->
              <p class="text-paper" data-testid="try-failure">{sentence(attempt.message)}</p>
            {/if}
            <a
              href={resolve('/check/[slug]', { slug: checkSlug(attempt.query) })}
              aria-label="Full result for {attempt.query}"
              class={resultLink}
            >
              Full result
            </a>
          </li>
        {/each}
        {#if status === 'running'}
          <li
            class="flex items-center gap-3 rounded-sm border-2 border-dashed border-line-strong p-4 text-paper"
            aria-busy="true"
            data-testid="trying"
          >
            <span class="flex gap-1.5" aria-hidden="true">
              {#each [0, 150, 300] as delay (delay)}
                <span
                  class="size-2.5 rounded-full bg-accent motion-safe:animate-bounce"
                  style:animation-delay="{delay}ms"
                ></span>
              {/each}
            </span>
            {attempts.length === 0 ? 'Trying a name…' : 'Trying another name…'}
          </li>
        {/if}
      </ol>
    </section>
  {/if}
</main>
