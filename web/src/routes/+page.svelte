<script lang="ts">
  import NameForm from '#lib/NameForm.svelte';
  import { goto } from '$app/navigation';
</script>

<svelte:head>
  <title>Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-12 sm:px-8 sm:py-20">
  <h1 class="font-display text-display text-paper uppercase">
    Is your band name <span class="text-accent">taken?</span>
  </h1>
  <p class="mt-6 max-w-2xl text-lg text-muted sm:text-xl">
    We search MusicBrainz and Discogs for bands with your name, or one close to it, and tell you how
    free it is.
  </p>

  <div class="mt-10">
    <NameForm navigate={(path) => goto(path)} />
  </div>

  <p class="mt-8 text-base">
    <span class="text-faint">
      Compare names <span class="text-sm">(coming soon)</span>
    </span>
  </p>
</main>
