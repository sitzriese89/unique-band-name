<!--
  The result page of a name (`/check/<slug>`, SPEC §6.1): runs the check and shows it loading,
  failed (with a retry where that can help) or done. The route passes the decoded name; tests
  pass their own `load`.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { ApiError, getCheck, type CheckResult } from './api';
  import CheckResultView from './CheckResultView.svelte';
  import NameForm from './NameForm.svelte';
  import { VERDICTS } from './verdict';

  let {
    name,
    navigate,
    load = (n: string) => getCheck(n),
    now = () => new Date(),
    url = () => window.location.href,
    clipboard,
  }: {
    /** The name as typed (the decoded slug). */
    name: string;
    navigate: (path: string) => unknown;
    load?: (name: string) => Promise<CheckResult>;
    now?: () => Date;
    url?: () => string;
    clipboard?: Pick<Clipboard, 'writeText'>;
  } = $props();

  type View =
    | { kind: 'loading'; again: boolean }
    | { kind: 'done'; result: CheckResult; checkedFrom: Date }
    | { kind: 'failed'; error: unknown };

  let attempt = $state(0);
  let view = $state<View>({ kind: 'loading', again: false });

  $effect(() => {
    const current = name;
    view = { kind: 'loading', again: attempt > 0 };
    let stale = false;
    load(current).then(
      (result) => {
        if (!stale) view = { kind: 'done', result, checkedFrom: now() };
      },
      (error: unknown) => {
        if (!stale) view = { kind: 'failed', error };
      },
    );
    return () => {
      stale = true;
    };
  });

  function retry() {
    attempt += 1;
  }

  const apiError = $derived(
    view.kind === 'failed' && view.error instanceof ApiError ? view.error : null,
  );
  const badName = $derived(apiError !== null && apiError.status === 400);
  const rateLimited = $derived(apiError !== null && apiError.status === 429);

  // Seconds until a rate-limited check can be tried again, counting down.
  let waitLeft = $state<number | null>(null);
  $effect(() => {
    if (!rateLimited || apiError?.retryAfter == null) {
      waitLeft = null;
      return;
    }
    waitLeft = apiError.retryAfter;
    const timer = setInterval(() => {
      if (waitLeft !== null && waitLeft > 0) waitLeft -= 1;
    }, 1000);
    return () => clearInterval(timer);
  });

  // A retry before the wait is over would only be refused again.
  const waiting = $derived(rateLimited && waitLeft !== null && waitLeft > 0);

  function sentence(text: string): string {
    const trimmed = text.trim();
    const capital = trimmed.charAt(0).toUpperCase() + trimmed.slice(1);
    return /[.!?]$/.test(capital) ? capital : `${capital}.`;
  }

  const failure = $derived.by(() => {
    if (view.kind !== 'failed') return '';
    if (badName && apiError) return sentence(apiError.message);
    if (rateLimited) {
      if (waitLeft === null) return 'Too many new checks — try again in a minute.';
      if (waitLeft === 0) return 'Too many new checks — you can try again now.';
      return `Too many new checks — try again in ${waitLeft} s.`;
    }
    if (apiError) return `The server had a problem (${apiError.status}). Try again in a moment.`;
    return "Couldn't reach the server. Check your connection and try again.";
  });

  // Announced to screen readers when the page changes state (the visible text shows it too).
  const announcement = $derived.by(() => {
    if (view.kind === 'loading') return `Checking ${name}…`;
    if (view.kind === 'failed') return badName || rateLimited ? failure : 'The check failed.';
    const { verdict } = view.result;
    const label =
      verdict.confidence === 'none' ? "Couldn't be checked" : VERDICTS[verdict.level].label;
    return `${label}. ${verdict.reason}.`;
  });

  const button =
    'rounded-sm border-2 border-line-strong px-4 py-2 font-display text-lg tracking-wide text-paper uppercase hover:border-accent hover:text-accent';
</script>

<svelte:head>
  <title>{name} — Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-10 sm:px-8 sm:py-16">
  <p role="status" class="sr-only" data-testid="announcement">{announcement}</p>

  {#if view.kind === 'loading'}
    <section aria-labelledby="result-name" aria-busy="true" class="flex flex-col items-start gap-5">
      <h1
        id="result-name"
        class={[
          'max-w-full font-display break-words text-paper uppercase',
          name.length > 18 ? 'text-headline' : 'text-display',
        ]}
      >
        {name}
      </h1>
      <p class="flex items-center gap-3 text-xl text-paper sm:text-2xl">
        <span class="flex gap-1.5" aria-hidden="true">
          {#each [0, 150, 300] as delay (delay)}
            <span
              class="size-3 rounded-full bg-accent motion-safe:animate-bounce"
              style:animation-delay="{delay}ms"
            ></span>
          {/each}
        </span>
        <!-- No source list here: which sources run is the server's choice (SPEC §5.2). -->
        {view.again ? 'Checking again…' : 'Checking the music databases…'}
      </p>
      <p class="text-muted">A name nobody has checked lately can take up to 15 seconds.</p>
    </section>
  {:else if view.kind === 'failed'}
    <section aria-labelledby="result-name" class="flex flex-col items-start gap-5">
      <h1
        id="result-name"
        class={[
          'max-w-full font-display break-words text-paper uppercase',
          name.length > 18 ? 'text-headline' : 'text-display',
        ]}
      >
        {name}
      </h1>
      {#if badName}
        <h2 class="font-display text-3xl tracking-wide text-verdict-red uppercase">
          Can't check this name
        </h2>
        <p class="text-xl text-paper" data-testid="failure">{failure}</p>
        <a
          href={resolve('/')}
          class="font-medium text-accent underline underline-offset-2 hover:text-paper"
        >
          Back to the start
        </a>
      {:else}
        <h2 class="font-display text-3xl tracking-wide text-verdict-red uppercase">
          {rateLimited ? 'Slow down' : 'Something went wrong'}
        </h2>
        <p id="failure" class="text-xl text-paper" data-testid="failure">{failure}</p>
        <!-- Disabled while a rate limit counts down; the failure text says how long. -->
        <button
          type="button"
          onclick={retry}
          disabled={waiting}
          aria-describedby={waiting ? 'failure' : undefined}
          class={[button, 'disabled:cursor-not-allowed disabled:opacity-50']}
        >
          Try again
        </button>
      {/if}
    </section>
  {:else}
    <CheckResultView
      result={view.result}
      onretry={retry}
      now={view.checkedFrom}
      url={url()}
      {clipboard}
      {load}
    />
  {/if}

  <section aria-labelledby="another-heading" class="mt-12">
    <h2 id="another-heading" class="font-display text-3xl tracking-wide text-paper uppercase">
      Check another name
    </h2>
    <div class="mt-4">
      {#key name}
        <NameForm {navigate} />
      {/key}
    </div>
  </section>
</main>
