<!--
  The generator page (`/generate`, SPEC §6.5). "Generate a name" starts a `GET /api/generate`
  stream: each try is listed as its `attempt` event arrives, and the `done` event says which
  name, if any, is offered. "Show many names" asks `GET /api/names` for a list of names that
  were not checked (`NameList`, ADR-51), each of which can be checked in place (ADR-53). The page
  shows the tries or a list, never both.

  The page decides nothing: the name comes from `done.name`, and "Keep" is offered on the words
  the server marks `keepable`. The idea (a picker, from `GET /api/ideas`, no copy here), the
  level (segmented buttons from `GET /api/levels`, no copy here, ADR-45) and the word go to
  every request and into the URL (`/generate?idea=state-falling-apart&word=fox&level=short`),
  which fills the controls but asks for nothing.

  The route passes the URL's idea, level and word and `navigate`, and keeps `capture()` for
  Back; tests pass their own `open` (the stream), `loadNames`, `loadCheck`, `loadIdeas` and
  `loadLevels`.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { tick } from 'svelte';
  import {
    ApiError,
    getCheck,
    getLevels,
    getIdeas,
    type GenerateAttempt,
    type GenerateChecked,
    type GenerateFailed,
    type CheckResult,
    type Level,
    type Idea,
    type ListedName,
  } from './api';
  import { partialNote, rateLimitMessage, sentence } from './format';
  import {
    generatePath,
    getNames,
    openGenerate,
    type LoadNames,
    type OpenGenerate,
    type PageSnapshot,
  } from './generate';
  import { emptyBox, type NameBox } from './nameBox';
  import NameList from './NameList.svelte';
  import { checkSlug } from './paths';
  import { VERDICTS } from './verdict';
  import VerdictBadge from './VerdictBadge.svelte';

  let {
    idea: urlIdea = '',
    level: urlLevel = '',
    word: urlWord = '',
    navigate = () => {},
    open = openGenerate,
    loadNames = getNames,
    loadCheck = getCheck,
    loadIdeas = getIdeas,
    loadLevels = getLevels,
  }: {
    /** The idea id of the URL, which fills the picker once the list has loaded. */
    idea?: string;
    /** The level id of the URL, which fills the level buttons once the list has loaded. */
    level?: string;
    /** The word of the URL, which fills the field. */
    word?: string;
    /** Puts the setup in the URL (replacing the entry) when generating or asking for a list. */
    navigate?: (path: string) => unknown;
    open?: OpenGenerate;
    loadNames?: LoadNames;
    loadCheck?: (name: string) => Promise<CheckResult>;
    loadIdeas?: () => Promise<Idea[]>;
    loadLevels?: () => Promise<Level[]>;
  } = $props();

  // Typing overrides it; going back or forward to another setup refills the field.
  let word = $derived(urlWord);
  let idea = $derived(urlIdea);
  let level = $derived(urlLevel);

  // The list of ideas comes from the API (ADR-27). While it loads, an idea from the URL is
  // held; once it has, an id the list doesn't have, and every id after a failed load, is Any.
  let ideas = $state.raw<Idea[]>([]);
  let ideasStatus = $state<'loading' | 'ready' | 'failed'>('loading');
  const chosenIdea = $derived(ideas.find((p) => p.id === idea));
  const chosen = $derived(chosenIdea?.id ?? '');
  const optionText = (p: Idea) => `${p.label} — ${p.example}`;
  const holding = $derived(ideasStatus === 'loading' && idea.trim() !== '');

  $effect(() => {
    let current = true;
    loadIdeas().then(
      (list) => {
        if (!current) return;
        ideas = list;
        ideasStatus = 'ready';
      },
      () => {
        if (current && ideas.length === 0) ideasStatus = 'failed';
      },
    );
    return () => {
      current = false;
    };
  });

  // The same for the levels (ADR-44): held while the list loads, then an unknown id is Any.
  let levels = $state.raw<Level[]>([]);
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
        if (current && levels.length === 0) levelsStatus = 'failed';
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
  let close: (() => void) | null = null;

  // The list of names, which stays until another one or a generation replaces it.
  let names = $state.raw<ListedName[] | null>(null);
  let boxes = $state<NameBox[]>([]);
  let listStatus = $state<'idle' | 'loading' | 'failed'>('idle');
  let nameList = $state<ReturnType<typeof NameList>>();
  let request: AbortController | null = null;

  // Why the latest request failed, of either kind.
  let error = $state<unknown>(null);

  // The server's message for a bad setup (a `400`), shown by its field: a bad idea by the
  // picker, a bad level or a level that doesn't fit by the level buttons, anything else,
  // `word_does_not_fit` included, by the word field. `bad_query` can't
  // come from the page and stays a general failure.
  const rejected = $derived(
    error instanceof ApiError && error.status === 400 && error.code !== 'bad_query' ? error : null,
  );
  const ideaRejected = $derived(
    rejected && (rejected.code === 'empty_idea' || rejected.code === 'unknown_idea'),
  );
  const ideaError = $derived(rejected && ideaRejected ? sentence(rejected.message) : '');
  const levelRejected = $derived(
    rejected &&
      (rejected.code === 'empty_level' ||
        rejected.code === 'unknown_level' ||
        rejected.code === 'level_does_not_fit'),
  );
  const levelError = $derived(rejected && levelRejected ? sentence(rejected.message) : '');
  const wordError = $derived(
    rejected && !ideaRejected && !levelRejected ? sentence(rejected.message) : '',
  );

  /** The setup to ask with, which also goes into the URL. */
  function ask() {
    const options = { idea: chosen, level: chosenLevel, word };
    navigate(generatePath(options));
    error = null;
    return options;
  }

  function clearTries() {
    attempts = [];
    name = null;
  }

  function start() {
    if (busy) return;
    close?.();
    const options = ask();
    clearTries();
    names = null;
    listStatus = 'idle';
    waitLeft = null;
    status = 'running';
    close = open(options, {
      onattempt(attempt) {
        attempts.push(attempt);
      },
      ondone(done) {
        name = done.name;
        status = 'done';
        waitLeft = limited?.retry_after ?? null;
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

  /** "Keep" on a word of a try: ask for it and generate again, unless the page is busy. */
  function keep(text: string) {
    if (busy) return;
    word = text;
    start();
  }

  /**
   * Asks for a list. It costs no checks, so a rate-limit wait doesn't hold it back. A newer
   * request replaces one that has not answered. What the page shows stays until the list is there.
   */
  function showNames({ toList = false } = {}) {
    if (listHeld) return;
    request?.abort();
    const current = (request = new AbortController());
    const options = ask();
    listStatus = 'loading';
    loadNames(options, current.signal).then(
      (list) => {
        if (request !== current) return;
        request = null;
        boxes = list.map(emptyBox);
        names = list;
        listStatus = 'idle';
        clearTries();
        status = 'idle';
        // Keep's button left with the old list: go to the start of the new one.
        if (toList) tick().then(() => nameList?.focusHeading());
      },
      (e) => {
        if (request !== current) return;
        request = null;
        error = e;
        listStatus = 'failed';
      },
    );
  }

  function keepInList(text: string) {
    if (listHeld) return;
    word = text;
    showNames({ toList: true });
  }

  /** What Back brings back (ADR-51). The route keeps it in the history entry. */
  export function capture(): PageSnapshot {
    return {
      idea,
      level,
      word,
      names,
      boxes: $state.snapshot(boxes),
      ideas,
      levels,
      scrollY: window.scrollY,
    };
  }

  /** Stops the stream and the request for a list. */
  function stop() {
    close?.();
    close = null;
    request?.abort();
    request = null;
  }

  /** Puts a captured page back in place of what it shows, without asking for anything. */
  export function restore(taken: PageSnapshot) {
    stop();
    clearTries();
    status = 'idle';
    listStatus = 'idle';
    error = null;
    ({ idea, level, word } = taken);
    // A snapshot from before the checks in the list has no boxes.
    boxes = (taken.names ?? []).map((_, i) => taken.boxes?.[i] ?? emptyBox());
    names = taken.names;
    // The controls take room above the list, so they come back with it and not when loaded.
    if (taken.ideas.length > 0) {
      ideas = taken.ideas;
      ideasStatus = 'ready';
    }
    if (taken.levels.length > 0) {
      levels = taken.levels;
      levelsStatus = 'ready';
    }
    if (taken.names) scrollBack(taken.scrollY);
  }

  /** SvelteKit scrolls before it restores, while the page is still short (ADR-51). */
  async function scrollBack(y: number) {
    await tick();
    // After a reload the names are first laid out in a fallback font, which wraps them
    // differently. Reading the height starts the layout, and with it the loading of the fonts.
    void document.body.offsetHeight;
    await document.fonts?.ready; // jsdom has no `fonts`
    window.scrollTo(0, y);
  }

  // Leaving the page stops them too.
  $effect(() => stop);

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

  // Seconds until a new generation may start, counting down. It goes on when a list has
  // replaced the refused try.
  let waitLeft = $state<number | null>(null);
  const waiting = $derived(waitLeft !== null && waitLeft > 0);
  $effect(() => {
    if (!waiting) return;
    const timer = setInterval(() => {
      if (waitLeft !== null) waitLeft -= 1;
    }, 1000);
    return () => clearInterval(timer);
  });
  /** A check in the list was refused. The limit is the visitor's, so everything waits. */
  function limit(seconds: number) {
    waitLeft = Math.max(waitLeft ?? 0, seconds);
  }

  // A list is not to be had now: a generation is running, or an idea or level from the URL is
  // still loading.
  const listHeld = $derived(status === 'running' || holding || holdingLevel);
  // Not now to generate: the same, a list is loading, or a wait is on.
  const busy = $derived(listHeld || listStatus === 'loading' || waiting);

  /** One try's outcome in words, for the announcement. */
  function outcome(attempt: GenerateAttempt): string {
    if (!checked(attempt)) {
      return attempt.error === 'rate_limited' ? 'too many new checks' : "couldn't be checked";
    }
    const { verdict } = attempt.result;
    return verdict.confidence === 'none' ? "couldn't be checked" : VERDICTS[verdict.level].label;
  }

  const announcement = $derived.by(() => {
    if (listStatus === 'loading') return 'Making a list of names…';
    if (listStatus === 'failed') {
      return rejected ? "Can't generate with these options." : "Couldn't make a list of names.";
    }
    if (names) {
      // Once a name is checked this would not be true; the list says each answer itself.
      if (boxes.some((box) => box.answers.length > 0)) return '';
      return `${names.length} ${names.length === 1 ? 'name' : 'names'}, not checked yet.`;
    }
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
    <div class="grid w-full gap-4 sm:grid-cols-[3fr_2fr] sm:items-start">
      <div class="min-w-0">
        <label for="generate-idea" class="block text-sm font-semibold text-muted"> Idea </label>
        <!--
          A select can't wrap its text, so long labels were cut off. The select stays, unseen,
          on top of a box that shows the chosen option and can wrap it.
        -->
        <div class="relative mt-1">
          <select
            id="generate-idea"
            value={chosen}
            onchange={(e) => (idea = e.currentTarget.value)}
            disabled={ideasStatus === 'loading'}
            aria-invalid={ideaError ? 'true' : undefined}
            aria-describedby={[
              ideaError ? 'generate-idea-error' : '',
              ideasStatus === 'failed' ? 'generate-idea-note' : '',
            ]
              .filter(Boolean)
              .join(' ') || undefined}
            class="peer absolute inset-0 z-10 w-full cursor-pointer bg-surface text-xl text-paper opacity-0 disabled:cursor-not-allowed"
          >
            <option value="">Any</option>
            {#each ideas as p (p.id)}
              <option value={p.id}>{optionText(p)}</option>
            {/each}
          </select>
          <div
            aria-hidden="true"
            class="flex min-h-[calc(var(--text-input)*1.1+1.5rem+4px)] items-center gap-3 rounded-sm border-2 border-line-strong bg-surface px-4 py-2 text-xl font-semibold text-paper peer-focus:border-accent peer-focus-visible:outline-3 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-accent peer-disabled:opacity-60 sm:text-2xl"
            data-testid="chosen-idea"
          >
            <span class="min-w-0 flex-1 break-words">
              {chosenIdea ? optionText(chosenIdea) : 'Any'}
            </span>
            <svg class="size-4 shrink-0" viewBox="0 0 16 16" fill="none">
              <path d="m3 6 5 5 5-5" stroke="currentColor" stroke-width="2" />
            </svg>
          </div>
        </div>
        {#if ideaError}
          <p
            id="generate-idea-error"
            role="alert"
            class="mt-2 text-base font-medium text-verdict-red"
          >
            {ideaError}
          </p>
        {/if}
        {#if ideasStatus === 'failed'}
          <p id="generate-idea-note" class="mt-2 text-sm text-muted" data-testid="ideas-failed">
            The ideas couldn't be loaded, so the idea is Any.
          </p>
        {/if}
      </div>
      <div class="min-w-0">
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

    <div class="flex flex-wrap items-center gap-3">
      <!-- One button throughout, so keyboard focus stays on it from one name to the next. -->
      <button
        type="submit"
        aria-disabled={busy ? 'true' : undefined}
        aria-describedby={waiting
          ? status === 'done'
            ? 'generate-none-text'
            : 'generate-wait'
          : undefined}
        class="rounded-sm bg-accent px-6 py-3 font-display text-input tracking-wide text-ink uppercase hover:bg-paper aria-disabled:cursor-not-allowed aria-disabled:opacity-60 aria-disabled:hover:bg-accent"
      >
        {label}
      </button>
      <button
        type="button"
        onclick={() => showNames()}
        aria-disabled={listHeld ? 'true' : undefined}
        class="rounded-sm border-2 border-line-strong px-4 py-3 font-display text-lg tracking-wide text-paper uppercase hover:border-accent hover:text-accent aria-disabled:cursor-not-allowed aria-disabled:opacity-60"
      >
        Show many names
      </button>
    </div>
    {#if waiting && status !== 'done'}
      <!-- A list has replaced the refused try, which said how long to wait. -->
      <p id="generate-wait" class="text-paper">{rateLimitMessage(waitLeft)}</p>
    {/if}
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
  {/if}

  {#if error !== null && !rejected}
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

  {#if names}
    <NameList
      bind:this={nameList}
      {names}
      bind:boxes
      held={listHeld}
      {waitLeft}
      waitId="generate-wait"
      load={loadCheck}
      onkeep={keepInList}
      onlimit={limit}
    />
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
