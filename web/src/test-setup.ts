import '@testing-library/jest-dom/vitest';
import { afterEach } from 'vitest';
import { shortlist } from './lib/shortlist.svelte';

// The shortlist is one for the whole app (ADR-55): each test starts with an empty one.
afterEach(() => {
  localStorage.clear();
  shortlist.open();
});
