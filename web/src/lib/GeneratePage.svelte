<!--
  The generator page (`/generate`, SPEC §6.5): one button starts a `GET /api/generate` stream,
  each try is listed as its `attempt` event arrives, and the `done` event says which name, if
  any, is offered. The page decides nothing: the name comes from `done.name`, and "Keep" is offered
  on the words the server marks `keepable`. The pattern (from `GET /api/patterns`, no copy here)
  (a picker), the level (segmented buttons from `GET /api/levels`, no copy here, ADR-45) and the
  word go to every request and into the URL (`/generate?pattern=nouns-of-mass&word=fox&level=short`),
  which fills the controls but doesn't generate. The route passes the URL's pattern, level and word
  and `navigate`; tests pass their own `open` (the stream), `loadPatterns` and `loadLevels`.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import {
    ApiError,
    getLevels,
    getPatterns,
    type GenerateAttempt,
    type GenerateChecked,
    type GenerateFailed,
    type Level,
    type Pattern,
  } from './api';
  import { partialNote, rateLimitMessage, sentence } from './format';
  import { generatePath, openGenerate, type OpenGenerate } from './generate';
  import { checkSlug } from './paths';
  import { VERDICTS } from './verdict';
  import VerdictBadge from './VerdictBadge.svelte';

  let {
    pattern: urlPattern = '',
    level: urlLevel = '',
    word: urlWord = '',
    navigate = () => {},
    open = openGenerate,
    loadPatterns = getPatterns,
    loadLevels = getLevels,
  }: {
    /** The pattern id of the URL, which fills the picker once the list has loaded. */
    pattern?: string;
    /** The level id of the URL, which fills the level buttons once the list has loaded. */
    level?: string;
    /** The word of the URL, which fills the field. */
    word?: string;
    /** Puts the setup in the URL (replacing the entry) when generating. */
    navigate?: (path: string) => unknown;
    open?: OpenGenerate;
    loadPatterns?: () => Promise<Pattern[]>;
    loadLevels?: () => Promise<Level[]>;
  } = $props();

  // Typing overrides it; going back or forward to another setup refills the field.
  let word = $derived(urlWord);
  let pattern = $derived(urlPattern);
  let level = $derived(urlLevel);

  // The pattern table comes from the API (ADR-27). While it loads, a pattern from the URL is
  // held; once it has, an id the list doesn't have, and every id after a failed load, is Any.
  let patterns = $state<Pattern[]>([]);
  let patternsStatus = $state<'loading' | 'ready' | 'failed'>('loading');
  const chosen = $derived(patterns.some((p) => p.id === pattern) ? pattern : '');
  const holding = $derived(patternsStatus === 'loading' && pattern.trim() !== '');

  $effect(() => {
    let current = true;
    loadPatterns().then(
      (list) => {
        if (!current) return;
        patterns = list;
        patternsStatus = 'ready';
      },
      () => {
        if (current) patternsStatus = 'failed';
      },
    );
    return () => {
      current = false;
    };
  });

  // The same for the levels (ADR-44): held while the list loads, then an unknown id is Any.
  let levels = $state<Level[]>([]);
  let levelsStatus = $state<'loading' | 'ready' | 'failed'>('loading');
  const chosenLevel = $derived(levels.some((l) => l.id === level) ? level : '');
  const holdingLevel = $derived(levelsStatus === 'loading' && level.trim() !== '');

  $effect(() => {
    let current = true;
    loadLevels().then(
      (list) => {
        if (!current) return;
        levels = list;
        levelsStatus = 'ready';
      },
      () => {
        if (current) levelsStatus = 'failed';
      },
    );
    return () => {
      current = false;
    };
  });

  type Status = 'idle' | 'running' | 'done' | 'failed';

  let status = $state<Status>('idle');
  let attempts = $state<GenerateAttempt[]>([]);
  let name = $state<string | null>(null);
  let error = $state<unknown>(null);
  let close: (() => void) | null = null;

  // The server's message for a bad setup (a `400`), shown by its field: a bad pattern by the
  // picker, a bad level or a level that doesn't fit by the level buttons, anything else,
  // `word_does_not_fit` included, by the word field. `bad_query` can't
  // come from the page and stays a general failure.
  const rejected = $derived(
    error instanceof ApiError && error.status === 400 && error.code !== 'bad_query' ? error : null,
  );
  const patternRejected = $derived(
    rejected && (rejected.code === 'empty_pattern' || rejected.code === 'unknown_pattern'),
  );
  const patternError = $derived(rejected && patternRejected ? sentence(rejected.message) : '');
  const levelRejected = $derived(
    rejected &&
      (rejected.code === 'empty_level' ||
        rejected.code === 'unknown_level' ||
        rejected.code === 'level_does_not_fit'),
  );
  const levelError = $derived(rejected && levelRejected ? sentence(rejected.message) : '');
  const wordError = $derived(
    rejected && !patternRejected && !levelRejected ? sentence(rejected.message) : '',
  );

  function start() {
    if (busy) return;
    close?.();
    navigate(generatePath({ pattern: chosen, level: chosenLevel, word }));
    attempts = [];
    name = null;
    error = null;
    status = 'running';
    close = open(
      { pattern: chosen, level: chosenLevel, word },
      {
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
      },
    );
  }

  /** "Keep" on a word: ask for it and generate again, whatever the page is doing. */
  function keep(text: string) {
    if (busy) return;
    word = text;
    start();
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
  // Not now: a generation is running, a wait is on, or a pattern or level from the URL is still loading.
  const busy = $derived(status === 'running' || waiting || holding || holdingLevel);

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
        return rejected ? "Can't generate with these options." : 'The generator failed.';
    }
  });

  const label = $derived.by(() => {
    if (status === 'idle') return 'Generate a name';
    if (status === 'running') return 'Generating…';
    if (status === 'done' && name !== null) return 'Another one';
    return 'Try again';
  });

  const failureText = $derived.by(() => {
    if (error instanceof ApiError && error.status === 400) {
      return sentence(error.message);
    }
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

  <form
    onsubmit={(e) => {
      e.preventDefault();
      start();
    }}
    novalidate
    class="mt-8 flex flex-col items-start gap-4"
  >
    <div class="flex flex-col gap-4 sm:flex-row sm:items-start">
      <div>
        <label for="generate-pattern" class="block text-sm font-semibold text-muted">
          Pattern
        </label>
        <select
          id="generate-pattern"
          value={chosen}
          onchange={(e) => (pattern = e.currentTarget.value)}
          disabled={patternsStatus === 'loading'}
          aria-invalid={patternError ? 'true' : undefined}
          aria-describedby={[
            patternError ? 'generate-pattern-error' : '',
            patternsStatus === 'failed' ? 'generate-pattern-note' : '',
          ]
            .filter(Boolean)
            .join(' ') || undefined}
          class="mt-1 w-full rounded-sm border-2 border-line-strong bg-surface px-4 py-3 text-input font-semibold text-paper focus:border-accent focus-visible:outline-offset-2"
        >
          <option value="">Any</option>
          {#each patterns as p (p.id)}
            <option value={p.id}>{p.label} — {p.example}</option>
          {/each}
        </select>
        {#if patternError}
          <p
            id="generate-pattern-error"
            role="alert"
            class="mt-2 text-base font-medium text-verdict-red"
          >
            {patternError}
          </p>
        {/if}
        {#if patternsStatus === 'failed'}
          <p
            id="generate-pattern-note"
            class="mt-2 text-sm text-muted"
            data-testid="patterns-failed"
          >
            The patterns couldn't be loaded, so the pattern is Any.
          </p>
        {/if}
      </div>
      <div>
        <label for="generate-word" class="block text-sm font-semibold text-muted">
          Include a word (optional)
        </label>
        <input
          id="generate-word"
          type="text"
          bind:value={word}
          maxlength={20}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          aria-invalid={wordError ? 'true' : undefined}
          aria-describedby={wordError ? 'generate-word-error' : undefined}
          class="mt-1 w-full rounded-sm border-2 border-line-strong bg-surface px-4 py-3 text-input font-semibold text-paper placeholder:text-faint focus:border-accent focus-visible:outline-offset-2"
        />
        {#if wordError}
          <p
            id="generate-word-error"
            role="alert"
            class="mt-2 text-base font-medium text-verdict-red"
          >
            {wordError}
          </p>
        {/if}
      </div>
    </div>

    <fieldset
      aria-describedby={[
        levelError ? 'generate-level-error' : '',
        levelsStatus === 'failed' ? 'generate-level-note' : '',
      ]
        .filter(Boolean)
        .join(' ') || undefined}
    >
      <legend class="block text-sm font-semibold text-muted">Length</legend>
      <div class="mt-1 flex flex-wrap gap-2" data-testid="levels">
        {#each [{ id: '', label: 'Any', example: '', words: '' }, ...levels] as l (l.id)}
          <label
            title={l.id === ''
              ? undefined
              : `${l.words} word${l.words === '1' ? '' : 's'}, like ${l.example}`}
            class="cursor-pointer rounded-sm border-2 border-line-strong bg-surface px-4 py-2 text-lg font-semibold text-paper has-checked:border-accent has-checked:text-accent has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-disabled:cursor-not-allowed has-disabled:opacity-60"
          >
            <input
              type="radio"
              name="generate-level"
              value={l.id}
              checked={chosenLevel === l.id}
              onchange={() => (level = l.id)}
              disabled={levelsStatus === 'loading'}
              class="sr-only"
            />
            {l.label}
          </label>
        {/each}
      </div>
      {#if levelError}
        <p
          id="generate-level-error"
          role="alert"
          class="mt-2 text-base font-medium text-verdict-red"
        >
          {levelError}
        </p>
      {/if}
      {#if levelsStatus === 'failed'}
        <p id="generate-level-note" class="mt-2 text-sm text-muted" data-testid="levels-failed">
          The lengths couldn't be loaded, so the length is Any.
        </p>
      {/if}
    </fieldset>

    <!-- One button throughout, so keyboard focus stays on it from one name to the next. -->
    <button
      type="submit"
      aria-disabled={busy ? 'true' : undefined}
      aria-describedby={waiting ? 'generate-none-text' : undefined}
      class="rounded-sm bg-accent px-6 py-3 font-display text-input tracking-wide text-ink uppercase hover:bg-paper aria-disabled:cursor-not-allowed aria-disabled:opacity-60 aria-disabled:hover:bg-accent"
    >
      {label}
    </button>
  </form>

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
  {:else if status === 'failed' && !rejected}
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
            {#if attempt.words.some((w) => w.keepable)}
              <ul
                class="flex flex-wrap items-center gap-2"
                aria-label="Keep a word of {attempt.query}"
              >
                {#each attempt.words.filter((w) => w.keepable) as w, i (i)}
                  <li class="flex items-center gap-2 text-paper">
                    {w.text}
                    <button
                      type="button"
                      onclick={() => keep(w.text)}
                      aria-label="Keep {w.text}"
                      aria-disabled={busy ? 'true' : undefined}
                      class="rounded-sm border-2 border-line-strong px-2 py-0.5 font-display text-sm tracking-wide text-paper uppercase hover:border-accent hover:text-accent aria-disabled:cursor-not-allowed aria-disabled:opacity-60"
                    >
                      Keep
                    </button>
                  </li>
                {/each}
              </ul>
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
