/** The traffic-light verdict levels (SPEC §5.1). */
export type VerdictLevel = 'green' | 'amber' | 'red';

/** The icon shapes. Each level has its own shape, so the icon reads without its colour. */
export type VerdictIcon = 'check' | 'alert' | 'cross';

/** How each verdict level is shown: always words plus an icon, never colour alone (SPEC §9). */
export const VERDICTS: Record<VerdictLevel, { label: string; icon: VerdictIcon }> = {
  green: { label: 'Likely free', icon: 'check' },
  amber: { label: 'Used by small acts', icon: 'alert' },
  red: { label: 'Taken by a known band', icon: 'cross' },
};
