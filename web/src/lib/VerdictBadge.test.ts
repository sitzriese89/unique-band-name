import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import VerdictBadge from './VerdictBadge.svelte';

describe('VerdictBadge', () => {
  it.each([
    ['green', 'Likely free', 'check', 'bg-verdict-green'],
    ['amber', 'Used by small acts', 'alert', 'bg-verdict-amber'],
    ['red', 'Taken by a known band', 'cross', 'bg-verdict-red'],
  ] as const)('shows %s as words, an icon and its colour', (level, label, icon, colour) => {
    const { container } = render(VerdictBadge, { level });
    const badge = screen.getByText(label).parentElement!;
    expect(badge).toHaveClass(colour);
    expect(badge).toHaveAttribute('data-level', level);
    const svg = container.querySelector('svg')!;
    expect(svg).toHaveAttribute('data-icon', icon);
    expect(svg).toHaveAttribute('aria-hidden', 'true');
  });
});
