// SvelteKit scrolls before it restores a snapshot, while the page is still short (ADR-51).
import { tick } from 'svelte';

export async function scrollBack(y: number) {
  await tick();
  // After a reload the names are first laid out in a fallback font, which wraps them
  // differently. Reading the height starts the layout, and with it the loading of the fonts.
  void document.body.offsetHeight;
  await document.fonts?.ready; // jsdom has no `fonts`
  window.scrollTo(0, y);
}
