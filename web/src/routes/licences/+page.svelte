<script lang="ts">
  import fonts from 'virtual:font-licences';

  // Every font the site ships, with its copyright and its licence (ADR-59). The list is made at
  // build time (`font-licences.ts`).
</script>

<svelte:head>
  <title>Fonts and licences — Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-10 sm:px-8 sm:py-16">
  <h1 class="ui-title text-headline">Fonts and licences</h1>
  <div class="mt-4 flex max-w-2xl flex-col gap-4 text-lg text-muted">
    <p>
      The fonts below come with this site, for its pages and for some of the logo styles. Unless
      noted, they are open fonts under the SIL Open Font License 1.1, by the people named. Some are
      cut down to the letters the site needs, and those with a name of their own here are changed.
    </p>
    <p>
      That licence allows logos made with the fonts, without a credit. The other logo styles draw
      letters of their own and use no font.
    </p>
    <p>
      The site itself is open source, under the MIT or the Apache 2.0 licence:
      <a href="https://github.com/sitzriese89/unique-band-name" class="ui-link">its code</a>.
    </p>
  </div>

  <ul class="mt-8 grid gap-3 sm:grid-cols-2">
    {#each fonts as { name, uses, copyright, url } (name)}
      <li class="ui-box ui-box-thin flex flex-col gap-1 px-4 py-3">
        <h2 class="text-lg font-semibold text-paper">{name}</h2>
        <p class="text-muted">{uses.join(', ')}</p>
        <p class="text-sm [overflow-wrap:anywhere]">
          {copyright ?? 'Drawn for this site, under its licence.'}
        </p>
        {#if url}
          <!-- A text file, not a route. -->
          <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
          <a href={url} class="ui-link self-start" data-sveltekit-reload>
            Licence of {name}
          </a>
        {/if}
      </li>
    {/each}
  </ul>
</main>
