<!--
  The variants of a taken name (SPEC §6.2) as chips. Nothing is checked until a chip is clicked
  (ADR-7): a click checks that one variant inline and shows its own verdict, and a link opens
  its full result page. The server generates the list; this only shows it.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { ApiError, getCheck, type CheckResult } from './api';
  import VerdictBadge from './VerdictBadge.svelte';

  let {
    variants,
    load = (n: string) => getCheck(n),
  }: {
    /** The variants from the check result, in the server's order. */
    variants: string[];
    load?: (name: string) => Promise<CheckResult>;
  } = $props();

  type Check =
    | { kind: 'checking' }
    | { kind: 'done'; result: CheckResult }
    | { kind: 'failed'; message: string };

  // One entry per variant that was clicked. The server never lists two with the same spelling.
  let checks = $state<Record<string, Check>>({});

  function failureMessage(error: unknown): string {
    if (error instanceof ApiError) {
      if (error.status === 429) {
        return error.retryAfter === null
          ? 'Too many new checks. Try again in a minute.'
          : `Too many new checks. Try again in ${error.retryAfter} s.`;
      }
      if (error.status === 400) return error.message;
      return `The server had a problem (${error.status}). Try again.`;
    }
    return "Couldn't reach the server. Try again.";
  }

  /** A verdict to keep: anything but "no source answered", which a click can retry. */
  function settled(check: Check | undefined): boolean {
    if (check === undefined) return false;
    if (check.kind === 'checking') return true;
    return check.kind === 'done' && check.result.verdict.confidence !== 'none';
  }

  function checkVariant(variant: string) {
    if (settled(checks[variant])) return;
    checks[variant] = { kind: 'checking' };
    load(variant).then(
      (result) => {
        checks[variant] = { kind: 'done', result };
      },
      (error: unknown) => {
        checks[variant] = { kind: 'failed', message: failureMessage(error) };
      },
    );
  }
</script>

<ul class="mt-4 flex flex-col gap-2" data-testid="variants">
  {#each variants as variant (variant)}
    {@const check = checks[variant]}
    <li
      class="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-sm border border-line-strong bg-surface px-3 py-2"
    >
      <button
        type="button"
        onclick={() => checkVariant(variant)}
        disabled={settled(check)}
        aria-label="Check {variant}"
        class="inline-flex items-center gap-2 rounded-full border-2 border-line-strong px-4 py-1 font-semibold break-all text-paper hover:border-accent hover:text-accent disabled:cursor-default disabled:hover:border-line-strong disabled:hover:text-paper"
      >
        {variant}
      </button>

      <span role="status" class="flex items-center gap-2 text-muted">
        {#if check === undefined}
          <span class="text-sm text-faint">Not checked yet</span>
        {:else if check.kind === 'checking'}
          <span class="flex gap-1" aria-hidden="true">
            {#each [0, 150, 300] as delay (delay)}
              <span
                class="size-2 rounded-full bg-accent motion-safe:animate-bounce"
                style:animation-delay="{delay}ms"
              ></span>
            {/each}
          </span>
          Checking…
        {:else if check.kind === 'failed'}
          <span class="text-paper">{check.message}</span>
        {:else if check.result.verdict.confidence === 'none'}
          <span class="text-paper">Couldn't be checked. Try again.</span>
        {:else}
          <VerdictBadge level={check.result.verdict.level} />
          <span class="text-sm">{check.result.verdict.reason}</span>
        {/if}
      </span>

      <a
        href={resolve('/check/[slug]', { slug: encodeURIComponent(variant) })}
        aria-label="Full result for {variant}"
        class="ml-auto text-sm font-medium text-accent underline underline-offset-2 hover:text-paper"
      >
        Full result
      </a>
    </li>
  {/each}
</ul>
