<script lang="ts">
  import NameForm from '#lib/NameForm.svelte';
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
</script>

<svelte:head>
  <title>Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-12 sm:px-8 sm:py-20">
  <h1 class="font-display text-display text-paper uppercase">
    Is your band name <span class="text-accent">taken?</span>
  </h1>
  <p class="mt-6 max-w-2xl text-lg text-muted sm:text-xl">
    We search music databases such as MusicBrainz, Discogs and Deezer for bands with your name, or
    one close to it, and tell you how free it is.
  </p>

  <div class="mt-10">
    <NameForm navigate={(path) => goto(path)} />
  </div>

  <p class="mt-8 text-base">
    <a
      href={resolve('/compare')}
      class="font-medium text-accent underline underline-offset-2 hover:text-paper"
    >
      Compare names
    </a>
    <span class="text-muted">— up to five side by side.</span>
  </p>
  <p class="mt-3 text-base">
    <a
      href={resolve('/generate')}
      class="font-medium text-accent underline underline-offset-2 hover:text-paper"
    >
      Generate a name
    </a>
    <span class="text-muted">— no name yet? Get a random one that looks free.</span>
  </p>
</main>
