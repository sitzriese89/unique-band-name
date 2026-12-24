<!--
  The verdict as a badge: verdict colour, an icon whose shape differs per level, and the words.
  The words carry the meaning; colour and icon only repeat it (SPEC §9).
-->
<script lang="ts">
  import { VERDICTS, type VerdictLevel } from './verdict';

  let { level, size = 'md' }: { level: VerdictLevel; size?: 'sm' | 'md' | 'lg' } = $props();

  const sizes = {
    sm: { badge: 'gap-1.5 px-2 py-0.5 text-sm', icon: 'size-4' },
    md: { badge: 'gap-2 px-3 py-1 text-lg', icon: 'size-5' },
    lg: { badge: 'gap-2 px-4 py-2 text-3xl sm:text-5xl', icon: 'size-8 sm:size-12' },
  };

  const verdict = $derived(VERDICTS[level]);

  const fill: Record<VerdictLevel, string> = {
    green: 'bg-verdict-green',
    amber: 'bg-verdict-amber',
    red: 'bg-verdict-red',
  };
</script>

<span
  class={[
    'inline-flex items-center rounded-sm font-display tracking-wide text-ink uppercase',
    fill[level],
    sizes[size].badge,
  ]}
  data-level={level}
>
  <svg
    class={sizes[size].icon}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="3"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    data-icon={verdict.icon}
  >
    {#if verdict.icon === 'check'}
      <circle cx="12" cy="12" r="10" stroke-width="2.5" />
      <path d="M7.5 12.5l3 3 6-7" />
    {:else if verdict.icon === 'alert'}
      <path d="M12 2.5L22 20.5H2z" stroke-width="2.5" />
      <path d="M12 9.5v5M12 17.8v.01" />
    {:else}
      <path d="M8 2h8l6 6v8l-6 6H8l-6-6V8z" stroke-width="2.5" />
      <path d="M9 9l6 6M15 9l-6 6" />
    {/if}
  </svg>
  <span>{verdict.label}</span>
</span>
