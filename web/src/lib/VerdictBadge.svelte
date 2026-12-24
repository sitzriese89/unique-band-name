<!--
  The verdict as a badge: verdict colour, an icon whose shape differs per level, and the words.
  The words carry the meaning; colour and icon only repeat it (SPEC §9).
-->
<script lang="ts">
  import { VERDICTS, type VerdictLevel } from './verdict';

  let { level, size = 'md' }: { level: VerdictLevel; size?: 'sm' | 'md' | 'lg' } = $props();

  const sizes = {
    sm: { badge: 'ui-badge-sm', icon: 'size-4' },
    md: { badge: 'ui-badge-md', icon: 'size-5' },
    lg: { badge: 'ui-badge-lg', icon: 'size-8 sm:size-12' },
  };

  const verdict = $derived(VERDICTS[level]);

  const fill: Record<VerdictLevel, string> = {
    green: 'bg-verdict-green',
    amber: 'bg-verdict-amber',
    red: 'bg-verdict-red',
  };
</script>

<span class={['ui-badge', fill[level], sizes[size].badge]} data-level={level}>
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
