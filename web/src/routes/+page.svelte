<script lang="ts">
  import ServerVersion from '#lib/ServerVersion.svelte';
</script>

<svelte:head>
  <title>Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-2xl p-8">
  <h1 class="text-3xl font-bold">Unique Band Name</h1>
  <p class="mt-2">Is your band name taken? The name check is on its way.</p>
  <ServerVersion />
</main>
